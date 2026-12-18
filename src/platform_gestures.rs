//! Native platform touchpad gesture support.
//!
//! Upstream `winit 0.30` only emits `WindowEvent::PinchGesture` on macOS/iOS and does not bind
//! Wayland's `zwp_pointer_gestures_v1` protocol on Linux. On Linux Wayland, this module attaches
//! a dedicated, isolated `wl_event_queue` to the live `wl_display` handle and forwards native
//! two-finger touchpad pinch gestures directly into the canvas camera at full frame rate.

#[cfg(target_os = "linux")]
mod imp {
    use eframe::egui::{vec2, Context, Vec2};
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    use std::sync::{Arc, Mutex};
    use wayland_backend::sys::client::Backend;
    use wayland_client::{
        protocol::{wl_pointer, wl_registry, wl_seat},
        Connection, Dispatch, QueueHandle, WEnum,
    };
    use wayland_protocols::wp::pointer_gestures::zv1::client::{
        zwp_pointer_gesture_pinch_v1, zwp_pointer_gestures_v1,
    };

    #[derive(Default)]
    struct SharedDelta {
        zoom: f32,
        pan: Vec2,
    }

    pub struct PlatformGestures {
        shared: Arc<Mutex<SharedDelta>>,
    }

    struct WaylandPinchState {
        ctx: Context,
        shared: Arc<Mutex<SharedDelta>>,
        gestures: Option<zwp_pointer_gestures_v1::ZwpPointerGesturesV1>,
        seat: Option<wl_seat::WlSeat>,
        pointer: Option<wl_pointer::WlPointer>,
        pinch: Option<zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1>,
        last_scale: f64,
        active: bool,
    }

    impl WaylandPinchState {
        fn maybe_bind_pinch(&mut self, qh: &QueueHandle<Self>) {
            if self.pinch.is_some() {
                return;
            }
            if let (Some(gestures), Some(pointer)) = (&self.gestures, &self.pointer) {
                self.pinch = Some(gestures.get_pinch_gesture(pointer, qh, ()));
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for WaylandPinchState {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                if interface == "zwp_pointer_gestures_v1" && state.gestures.is_none() {
                    let g = registry.bind::<zwp_pointer_gestures_v1::ZwpPointerGesturesV1, _, _>(
                        name,
                        version.min(3),
                        qh,
                        (),
                    );
                    state.gestures = Some(g);
                    state.maybe_bind_pinch(qh);
                } else if interface == "wl_seat" && state.seat.is_none() {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(
                        name,
                        version.min(7),
                        qh,
                        (),
                    );
                    state.seat = Some(seat);
                }
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for WaylandPinchState {
        fn event(
            state: &mut Self,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(caps),
            } = event
            {
                if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                    state.maybe_bind_pinch(qh);
                }
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for WaylandPinchState {
        fn event(
            _: &mut Self,
            _: &wl_pointer::WlPointer,
            _: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwp_pointer_gestures_v1::ZwpPointerGesturesV1, ()> for WaylandPinchState {
        fn event(
            _: &mut Self,
            _: &zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
            _: zwp_pointer_gestures_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1, ()>
        for WaylandPinchState
    {
        fn event(
            state: &mut Self,
            _: &zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1,
            event: zwp_pointer_gesture_pinch_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                zwp_pointer_gesture_pinch_v1::Event::Begin { fingers, .. } => {
                    state.last_scale = 1.0;
                    state.active = fingers >= 2;
                }
                zwp_pointer_gesture_pinch_v1::Event::Update { dx, dy, scale, .. } => {
                    if !state.active || !scale.is_finite() || scale <= 0.01 {
                        return;
                    }
                    let factor = (scale / state.last_scale).clamp(0.5, 2.0) as f32;
                    state.last_scale = scale;
                    if let Ok(mut guard) = state.shared.lock() {
                        if guard.zoom <= 0.0 {
                            guard.zoom = 1.0;
                        }
                        guard.zoom *= factor;
                        guard.pan += vec2(dx as f32, dy as f32);
                    }
                    state.ctx.request_repaint();
                }
                zwp_pointer_gesture_pinch_v1::Event::End { .. } => {
                    state.last_scale = 1.0;
                    state.active = false;
                }
                _ => {}
            }
        }
    }

    impl PlatformGestures {
        pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
            let shared = Arc::new(Mutex::new(SharedDelta {
                zoom: 1.0,
                pan: Vec2::ZERO,
            }));

            let display_ptr = cc.display_handle().ok().and_then(|h| match h.as_raw() {
                RawDisplayHandle::Wayland(w) => Some(w.display.as_ptr() as usize),
                _ => None,
            });

            if let Some(addr) = display_ptr {
                let shared_bg = Arc::clone(&shared);
                let ctx_bg = cc.egui_ctx.clone();
                let _ = std::thread::Builder::new()
                    .name("wayland-pinch".into())
                    .spawn(move || {
                        // SAFETY: `addr` is the live Wayland `wl_display*` owned by the main
                        // winit event loop for the lifetime of the application. We attach a
                        // private `EventQueue` so libwayland-client's thread-safe multi-queue
                        // reader isolates our gesture objects from winit's default queue.
                        let backend = unsafe { Backend::from_foreign_display(addr as *mut _) };
                        let conn = Connection::from_backend(backend);
                        let mut queue = conn.new_event_queue::<WaylandPinchState>();
                        let qh = queue.handle();
                        let display = conn.display();
                        let _registry = display.get_registry(&qh, ());

                        let mut state = WaylandPinchState {
                            ctx: ctx_bg,
                            shared: shared_bg,
                            gestures: None,
                            seat: None,
                            pointer: None,
                            pinch: None,
                            last_scale: 1.0,
                            active: false,
                        };

                        if queue.roundtrip(&mut state).is_err() {
                            return;
                        }
                        if queue.roundtrip(&mut state).is_err() {
                            return;
                        }
                        // If the compositor does not advertise pointer gestures, exit quietly.
                        if state.pinch.is_none() {
                            return;
                        }
                        while queue.blocking_dispatch(&mut state).is_ok() {}
                    });
            }

            Self { shared }
        }

        pub fn take_delta(&self) -> (f32, Vec2) {
            if let Ok(mut guard) = self.shared.lock() {
                let z = if guard.zoom > 0.0 { guard.zoom } else { 1.0 };
                let p = guard.pan;
                guard.zoom = 1.0;
                guard.pan = Vec2::ZERO;
                (z, p)
            } else {
                (1.0, Vec2::ZERO)
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use eframe::egui::Vec2;

    pub struct PlatformGestures;

    impl PlatformGestures {
        pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
            Self
        }

        pub fn take_delta(&self) -> (f32, Vec2) {
            (1.0, Vec2::ZERO)
        }
    }
}

pub use imp::PlatformGestures;
