use crate::{bindings, paint::*, scene::*, theme};
use eframe::egui::*;
use serde_json::{json, Value};

#[derive(Clone)]
pub struct TextEditState {
    pub index: usize,
    pub container: Option<usize>,
    pub text: String,
    pub is_new: bool,
    pub just_opened: bool,
}

#[derive(Default)]
pub enum Gesture {
    #[default]
    Idle,
    Pan,
    Marquee(Pos2),
    Draw {
        index: usize,
        start: Pos2,
    },
    Move {
        start: Pos2,
        original: Vec<(usize, Pos2)>,
        checkpointed: bool,
    },
    Resize {
        index: usize,
        handle: usize, // 0..4 corners, 4..8 edges
        original: Value,
    },
    MultiResize {
        handle: usize,
        orig_box: Rect,
        originals: Vec<(usize, Value)>,
    },
    Rotate {
        index: usize,
    },
    DragPoint {
        index: usize,
        point_idx: usize,
    },
    DragElbowSegment {
        index: usize,
        seg_idx: usize,
    },
    Erase {
        trail: Vec<Pos2>,
        marked: Vec<usize>,
    },
    Laser,
}

#[derive(Clone)]
pub struct CopiedStyle {
    pub stroke_color: String,
    pub background_color: String,
    pub fill_style: String,
    pub stroke_width: f32,
    pub stroke_style: String,
    pub roughness: u8,
    pub opacity: f32,
    pub roundness: Value,
    pub font_family: i64,
    pub font_size: f32,
    pub text_align: String,
}

pub struct Editor {
    pub tool: &'static str,
    pub color: String,
    pub fill: String,
    pub fill_style: &'static str,
    pub width: f32,
    pub stroke_style: &'static str,
    pub roughness: u8,
    pub rounded: bool,
    pub opacity: f32,
    pub font_family: i64,
    pub font_size: f32,
    pub text_align: &'static str,
    pub start_arrowhead: Option<&'static str>,
    pub end_arrowhead: Option<&'static str>,
    pub arrow_curved: bool,
    pub elbowed: bool,

    pub gesture: Gesture,
    pub edit: Option<TextEditState>,
    pub images: Images,
    pub grid: bool,
    pub snap_to_objects: bool,
    pub sticky: bool,
    pub copied_style: Option<CopiedStyle>,

    pub laser_trail: Vec<(Pos2, f64)>,
    pub snap_guides: Vec<[Pos2; 2]>,
    pub bind_hover: Option<usize>,
    pub context_menu_pos: Option<Pos2>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            tool: "select",
            color: "#1e1e1e".into(),
            fill: "transparent".into(),
            fill_style: "hachure",
            width: 2.0,
            stroke_style: "solid",
            roughness: 1,
            rounded: true,
            opacity: 100.0,
            font_family: 5, // Excalifont
            font_size: 20.0,
            text_align: "left",
            start_arrowhead: None,
            end_arrowhead: Some("arrow"),
            arrow_curved: true,
            elbowed: false,

            gesture: Gesture::Idle,
            edit: None,
            images: Images::new(),
            grid: false,
            snap_to_objects: true,
            sticky: false,
            copied_style: None,

            laser_trail: vec![],
            snap_guides: vec![],
            bind_hover: None,
            context_menu_pos: None,
        }
    }
}

impl Editor {
    pub fn sync_from_element(&mut self, e: &Value) {
        let k = kind(e);
        if !matches!(k, "image" | "frame") {
            if let Some(s) = e["strokeColor"].as_str() {
                self.color = s.into();
            }
        }
        if is_container_shape(e) {
            if let Some(s) = e["backgroundColor"].as_str() {
                self.fill = s.into();
            }
            self.fill_style = match e["fillStyle"].as_str() {
                Some("solid") => "solid",
                Some("cross-hatch") => "cross-hatch",
                _ => "hachure",
            };
        }
        if !matches!(k, "text" | "image" | "frame") {
            self.width = num(e, "strokeWidth", 2.0);
            self.stroke_style = match e["strokeStyle"].as_str() {
                Some("dashed") => "dashed",
                Some("dotted") => "dotted",
                _ => "solid",
            };
            self.roughness = (num(e, "roughness", 1.0).round() as u8).min(2);
        }
        // Only sync corner roundness from shapes that actually use Excalidraw's Edges setting
        // so selecting text, frames, images, or logic-gate polylines never turns rectangles sharp!
        if matches!(k, "rectangle" | "diamond") {
            self.rounded = is_rounded(e);
        }
        self.opacity = num(e, "opacity", 100.0);
        if k == "text" {
            if let Some(ff) = e["fontFamily"].as_i64() {
                self.font_family = ff;
            }
            if e["fontSize"].is_number() {
                self.font_size = num(e, "fontSize", 20.0);
            }
            self.text_align = match e["textAlign"].as_str() {
                Some("center") => "center",
                Some("right") => "right",
                _ => "left",
            };
        }
        if k == "arrow" {
            self.start_arrowhead = match e["startArrowhead"].as_str() {
                Some("arrow") => Some("arrow"),
                Some("triangle") => Some("triangle"),
                Some("bar") => Some("bar"),
                Some("dot") => Some("dot"),
                _ => None,
            };
            self.end_arrowhead = match e["endArrowhead"].as_str() {
                Some("arrow") => Some("arrow"),
                Some("triangle") => Some("triangle"),
                Some("bar") => Some("bar"),
                Some("dot") => Some("dot"),
                _ => None,
            };
            self.elbowed = e["elbowed"] == true;
            self.arrow_curved = !self.elbowed && is_rounded(e);
        }
    }

    pub fn copy_style(&mut self, t: &Tab) {
        let Some(&i) = t.sel.first() else { return };
        let e = &t.elems()[i];
        self.copied_style = Some(CopiedStyle {
            stroke_color: e["strokeColor"].as_str().unwrap_or("#1e1e1e").into(),
            background_color: e["backgroundColor"].as_str().unwrap_or("transparent").into(),
            fill_style: e["fillStyle"].as_str().unwrap_or("hachure").into(),
            stroke_width: num(e, "strokeWidth", 2.0),
            stroke_style: e["strokeStyle"].as_str().unwrap_or("solid").into(),
            roughness: num(e, "roughness", 1.0) as u8,
            opacity: num(e, "opacity", 100.0),
            roundness: e["roundness"].clone(),
            font_family: e["fontFamily"].as_i64().unwrap_or(self.font_family),
            font_size: num(e, "fontSize", self.font_size),
            text_align: e["textAlign"].as_str().unwrap_or("left").into(),
        });
    }

    pub fn paste_style(&mut self, t: &mut Tab) {
        let Some(style) = self.copied_style.clone() else {
            return;
        };
        if t.sel.is_empty() {
            return;
        }
        t.checkpoint();
        for &i in &t.sel.clone() {
            let e = &mut t.elems_mut()[i];
            if e["locked"] == true {
                continue;
            }
            e["strokeColor"] = json!(style.stroke_color);
            e["backgroundColor"] = json!(style.background_color);
            e["fillStyle"] = json!(style.fill_style);
            e["strokeWidth"] = json!(style.stroke_width);
            e["strokeStyle"] = json!(style.stroke_style);
            e["roughness"] = json!(style.roughness);
            e["opacity"] = json!(style.opacity);
            e["roundness"] = style.roundness.clone();
            if kind(e) == "text" {
                e["fontFamily"] = json!(style.font_family);
                e["fontSize"] = json!(style.font_size);
                e["textAlign"] = json!(style.text_align);
                let txt = e["text"].as_str().unwrap_or("").to_owned();
                set_text_metrics(e, &txt);
            }
            touch(e);
        }
    }

    fn snap_grid(&self, p: Pos2) -> Pos2 {
        if self.grid {
            pos2((p.x / 20.0).round() * 20.0, (p.y / 20.0).round() * 20.0)
        } else {
            p
        }
    }

    pub fn begin_text_edit(&mut self, t: &mut Tab, text_idx: usize, container: Option<usize>, is_new: bool) {
        let existing = t.elems()[text_idx]["text"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        self.edit = Some(TextEditState {
            index: text_idx,
            container,
            text: existing,
            is_new,
            just_opened: true,
        });
    }

    pub fn commit_text_edit(&mut self, t: &mut Tab) {
        let Some(state) = self.edit.take() else {
            return;
        };
        let trimmed_empty = state.text.trim().is_empty();
        if trimmed_empty {
            if state.is_new {
                if let Some(e) = t.elems_mut().get_mut(state.index) {
                    e["isDeleted"] = json!(true);
                    touch(e);
                }
                if let Some(ci) = state.container {
                    if let Some(tid) = t.elems().get(state.index).and_then(|e| e["id"].as_str()).map(String::from) {
                        if let Some(arr) = t.elems_mut()[ci]["boundElements"].as_array_mut() {
                            arr.retain(|b| b["id"].as_str() != Some(tid.as_str()));
                        }
                    }
                    t.sel = vec![ci];
                } else {
                    t.sel.clear();
                }
            } else {
                t.checkpoint();
                if let Some(e) = t.elems_mut().get_mut(state.index) {
                    e["isDeleted"] = json!(true);
                    touch(e);
                }
            }
        } else {
            if let Some(e) = t.elems_mut().get_mut(state.index) {
                set_text_metrics(e, &state.text);
                touch(e);
            }
            if let Some(ci) = state.container {
                bindings::sync_bound_text_position(t, ci, state.index);
            }
        }
    }

    fn start_pointer(
        &mut self,
        t: &mut Tab,
        w: Pos2,
        pos: Pos2,
        r: Rect,
        shift: bool,
        ctrl: bool,
        alt: bool,
    ) {
        self.context_menu_pos = None;
        self.snap_guides.clear();
        self.bind_hover = None;

        if self.tool == "hand" {
            self.gesture = Gesture::Pan;
            return;
        }
        if self.tool == "laser" {
            self.gesture = Gesture::Laser;
            return;
        }
        if self.tool == "eraser" {
            let mut marked = vec![];
            if let Some(i) = t.elems().iter().rposition(|e| hit(e, w, 7.0 / t.zoom)) {
                marked.push(i);
            }
            self.gesture = Gesture::Erase {
                trail: vec![pos],
                marked,
            };
            return;
        }

        if self.tool == "select" {
            // 1. Check arrow/line vertex, elbow-segment, or midpoint handles if single linear element selected.
            if t.sel.len() == 1 {
                let i = t.sel[0];
                if visible(&t.elems()[i]) && t.elems()[i]["locked"] != true {
                    if matches!(kind(&t.elems()[i]), "arrow" | "line") {
                        let pts = points(&t.elems()[i]);
                        let is_elbow = t.elems()[i]["elbowed"] == true;
                        if is_elbow && pts.len() >= 2 {
                            // Check start and end endpoints first
                            for pi in [0, pts.len() - 1] {
                                if world_to_screen(pts[pi], r, t).distance(pos) < 9.5 {
                                    t.checkpoint();
                                    self.gesture = Gesture::DragPoint {
                                        index: i,
                                        point_idx: pi,
                                    };
                                    return;
                                }
                            }
                            // Check interior orthogonal segment slide handles
                            if pts.len() >= 4 {
                                for seg_idx in 1..pts.len() - 2 {
                                    let a = world_to_screen(pts[seg_idx], r, t);
                                    let b = world_to_screen(pts[seg_idx + 1], r, t);
                                    if a.distance(b) > 14.0 && a.lerp(b, 0.5).distance(pos) < 8.5 {
                                        t.checkpoint();
                                        self.gesture = Gesture::DragElbowSegment {
                                            index: i,
                                            seg_idx,
                                        };
                                        return;
                                    }
                                }
                            }
                        } else {
                            for (pi, wp) in pts.iter().enumerate() {
                                if world_to_screen(*wp, r, t).distance(pos) < 9.5 {
                                    t.checkpoint();
                                    self.gesture = Gesture::DragPoint {
                                        index: i,
                                        point_idx: pi,
                                    };
                                    return;
                                }
                            }
                            // Midpoint insert handle (lets user bend a 2-point arrow into a curved arrow!)
                            if pts.len() == 2 {
                                let mid = pts[0].lerp(pts[1], 0.5);
                                if world_to_screen(mid, r, t).distance(pos) < 8.5 {
                                    t.checkpoint();
                                    let new_pts = vec![pts[0], mid, pts[1]];
                                    set_points(&mut t.elems_mut()[i], &new_pts);
                                    self.gesture = Gesture::DragPoint {
                                        index: i,
                                        point_idx: 1,
                                    };
                                    return;
                                }
                            }
                        }
                    }

                    // 2. Check rotate handle, 4 corners, and full 4 edges on single element.
                    let h = handles(&t.elems()[i], r, t);
                    if let Some(h_idx) = hit_box_handle(&h, pos, true) {
                        t.checkpoint();
                        self.gesture = if h_idx == 8 {
                            Gesture::Rotate { index: i }
                        } else {
                            Gesture::Resize {
                                index: i,
                                handle: h_idx,
                                original: t.elems()[i].clone(),
                            }
                        };
                        return;
                    }
                }
            } else if t.sel.len() > 1 {
                // Multi-selection corner & full edge resize handles.
                if let Some(mb) = self.selection_bounds(t) {
                    let mh = handles_for_rect(mb, 0.0, r, t);
                    if let Some(h_idx) = hit_box_handle(&mh, pos, false) {
                        t.checkpoint();
                        let originals = t
                            .sel
                            .iter()
                            .map(|&i| (i, t.elems()[i].clone()))
                            .collect();
                        self.gesture = Gesture::MultiResize {
                            handle: h_idx,
                            orig_box: mb,
                            originals,
                        };
                        return;
                    }
                }
            }

            // 3. Hit test elements (ignore bound text directly so clicking a box selects the box!).
            let hit_index = t.elems().iter().rposition(|e| {
                e["containerId"].is_null() && hit(e, w, 6.0 / t.zoom)
            });

            if let Some(i) = hit_index {
                if !shift && !t.sel.contains(&i) {
                    t.sel.clear();
                }
                let group = t.elems()[i]["groupIds"]
                    .as_array()
                    .and_then(|a| a.last())
                    .cloned();
                let ids: Vec<_> = t
                    .elems()
                    .iter()
                    .enumerate()
                    .filter(|(n, e)| {
                        visible(e)
                            && e["locked"] != true
                            && (*n == i
                                || group.as_ref().is_some_and(|g| {
                                    e["groupIds"].as_array().is_some_and(|a| a.contains(g))
                                }))
                    })
                    .map(|(n, _)| n)
                    .collect();
                for n in ids {
                    if !t.sel.contains(&n) {
                        t.sel.push(n);
                    } else if shift {
                        t.sel.retain(|j| *j != n);
                    }
                }
                if let Some(&first) = t.sel.first() {
                    let e = t.elems()[first].clone();
                    self.sync_from_element(&e);
                }

                // Collect elements to move (selection + bound text + frame children).
                let mut moving = t.sel.clone();
                let sel_ids: Vec<String> = t
                    .sel
                    .iter()
                    .filter_map(|&idx| t.elems()[idx]["id"].as_str().map(String::from))
                    .collect();
                // If a frame is selected, also move elements inside the frame.
                let frame_rects: Vec<Rect> = t
                    .sel
                    .iter()
                    .filter(|&&idx| kind(&t.elems()[idx]) == "frame")
                    .map(|&idx| box_of(&t.elems()[idx]))
                    .collect();
                for (n, e) in t.elems().iter().enumerate() {
                    if !visible(e) || e["locked"] == true || moving.contains(&n) {
                        continue;
                    }
                    let bound_to_sel = e["containerId"]
                        .as_str()
                        .is_some_and(|cid| sel_ids.iter().any(|s| s == cid));
                    let inside_frame = kind(e) != "frame"
                        && frame_rects.iter().any(|fr| fr.contains_rect(box_of(e)));
                    if bound_to_sel || inside_frame {
                        moving.push(n);
                    }
                }
                let original = moving.iter().map(|&idx| (idx, xy(&t.elems()[idx]))).collect();
                self.gesture = Gesture::Move {
                    start: w,
                    original,
                    checkpointed: false,
                };
            } else {
                if !shift {
                    t.sel.clear();
                }
                self.gesture = Gesture::Marquee(w);
            }
        } else {
            // Drawing a new element!
            let start = self.snap_grid(w);
            t.checkpoint();
            let i = t.elems().len();
            let mut e = element(self.tool, start, &self.color, self.width, &self.fill);
            e["roughness"] = json!(self.roughness);
            e["strokeStyle"] = json!(self.stroke_style);
            e["fillStyle"] = json!(self.fill_style);
            e["opacity"] = json!(self.opacity);
            if !self.rounded {
                e["roundness"] = Value::Null;
            }
            if self.tool == "arrow" {
                e["startArrowhead"] = self
                    .start_arrowhead
                    .map(|s| json!(s))
                    .unwrap_or(Value::Null);
                e["endArrowhead"] = self
                    .end_arrowhead
                    .map(|s| json!(s))
                    .unwrap_or(Value::Null);
                e["elbowed"] = json!(self.elbowed);
                e["roundness"] = if self.elbowed || self.arrow_curved {
                    json!({"type": 2})
                } else {
                    Value::Null
                };
            }
            if self.tool == "text" {
                e["fontFamily"] = json!(self.font_family);
                e["fontSize"] = json!(self.font_size);
                e["textAlign"] = json!(self.text_align);
            }
            t.elems_mut().push(e);
            t.sel = vec![i];

            if self.tool == "text" {
                self.begin_text_edit(t, i, None, true);
                if !self.sticky {
                    self.tool = "select";
                }
            } else {
                if self.tool == "arrow" && !ctrl {
                    if let Some(target_idx) = bindings::find_bind_target(t, start, Some(i)) {
                        bindings::set_endpoint_binding(
                            t,
                            i,
                            true,
                            Some(target_idx),
                            start,
                            start,
                            alt,
                        );
                        self.bind_hover = Some(target_idx);
                    }
                }
                self.gesture = Gesture::Draw { index: i, start };
            }
        }
    }

    pub fn selection_bounds(&self, t: &Tab) -> Option<Rect> {
        t.sel
            .iter()
            .filter_map(|&i| t.elems().get(i))
            .filter(|e| visible(e))
            .map(box_of)
            .reduce(|a, b| a.union(b))
    }

    pub fn canvas(
        &mut self,
        ui: &mut Ui,
        t: &mut Tab,
        interactive: bool,
        dark: bool,
        platform_pinch: (f32, Vec2),
    ) -> Rect {
        let pal = theme::Palette::for_mode(dark);
        let (r, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let p = ui.painter_at(r);

        let bg_hex = t.scene["appState"]["viewBackgroundColor"]
            .as_str()
            .unwrap_or("#ffffff");
        p.rect_filled(r, 0.0, theme::canvas_bg(bg_hex, dark));

        let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(r.center());
        let hover = response.hovered() && interactive;
        let smooth_scroll = ui.input(|i| i.smooth_scroll_delta);
        let egui_zoom = ui.input(|i| i.zoom_delta());
        let ctrl = ui.input(|i| i.modifiers.command);
        let shift = ui.input(|i| i.modifiers.shift);
        let alt = ui.input(|i| i.modifiers.alt);
        let dt = ui.input(|i| i.stable_dt);

        // Smooth camera glide for discrete zoom/fit actions.
        if t.animate_camera(dt) {
            ui.ctx().request_repaint();
        }

        // Inspect raw MouseWheel events so touchpad pixel-delta (Point) two-finger swipes are
        // 100% instant 1:1 panning with zero lag and zero accidental zooming!
        let mut touchpad_pan = Vec2::ZERO;
        let mut saw_point_scroll = false;
        let mut saw_line_scroll = false;
        ui.input(|i| {
            for ev in &i.events {
                if let Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } = ev
                {
                    let is_zoom_mod = modifiers.ctrl || modifiers.command || modifiers.mac_cmd;
                    match unit {
                        MouseWheelUnit::Point if !is_zoom_mod => {
                            saw_point_scroll = true;
                            if modifiers.shift {
                                touchpad_pan.x += delta.x + delta.y;
                            } else {
                                touchpad_pan += *delta;
                            }
                        }
                        MouseWheelUnit::Line | MouseWheelUnit::Page if !is_zoom_mod => {
                            saw_line_scroll = true;
                        }
                        _ => {}
                    }
                }
            }
        });

        // Combined Pinch-to-Zoom (native Linux Wayland zwp_pointer_gestures_v1 + macOS/Windows zoom_delta + Ctrl+Scroll).
        let (pinch_zoom, pinch_pan) = platform_pinch;
        let total_zoom = egui_zoom * pinch_zoom;
        let pointer_in_canvas = hover || r.contains(pos);
        if interactive
            && pointer_in_canvas
            && ((total_zoom - 1.0).abs() > 1e-4 || pinch_pan != Vec2::ZERO)
        {
            t.cancel_camera_anim();
            let anchor = screen_to_world(pos, r, t);
            t.zoom = (t.zoom * total_zoom).clamp(0.08, 20.0);
            t.pan = pos - r.min - anchor.to_vec2() * t.zoom + pinch_pan;
        }

        // Pure 2D Trackpad Two-Finger Pan (instant 1:1 for Point deltas, smooth for notched mouse wheel).
        if hover && (total_zoom - 1.0).abs() <= 1e-4 {
            if saw_point_scroll && touchpad_pan != Vec2::ZERO {
                t.cancel_camera_anim();
                t.pan += touchpad_pan;
            } else if (saw_line_scroll || !saw_point_scroll) && smooth_scroll != Vec2::ZERO {
                t.cancel_camera_anim();
                t.pan += smooth_scroll;
            }
        }

        let w = screen_to_world(pos, r, t);
        let delta = ui.input(|i| i.pointer.delta());

        // Right-click context menu trigger.
        if hover && ui.input(|i| i.pointer.secondary_pressed()) {
            let hit_index = t.elems().iter().rposition(|e| {
                e["containerId"].is_null() && hit(e, w, 6.0 / t.zoom)
            });
            if let Some(i) = hit_index {
                if !t.sel.contains(&i) {
                    t.sel = vec![i];
                    let e = t.elems()[i].clone();
                    self.sync_from_element(&e);
                }
            }
            self.context_menu_pos = Some(pos);
        }

        // Pan / Start gesture.
        if hover
            && ui.input(|i| {
                i.pointer.button_pressed(PointerButton::Middle)
                    || (i.key_down(Key::Space) && i.pointer.primary_pressed())
            })
        {
            t.cancel_camera_anim();
            self.gesture = Gesture::Pan;
        } else if hover && ui.input(|i| i.pointer.primary_pressed()) {
            if self.edit.is_some() {
                self.commit_text_edit(t);
            } else {
                self.start_pointer(t, w, pos, r, shift, ctrl, alt);
            }
        }

        // Double-click in Select mode: toggle arrowhead on endpoint handle, edit text,
        // add/edit bound text in shape/arrow, or create text on empty canvas!
        if interactive && response.double_clicked() && self.tool == "select" && self.edit.is_none() {
            // Check double-click on selected arrow's start/end handle to toggle its arrowhead (Excalidraw behavior)
            let mut toggled_head = false;
            if t.sel.len() == 1 {
                let i = t.sel[0];
                if visible(&t.elems()[i]) && kind(&t.elems()[i]) == "arrow" && t.elems()[i]["locked"] != true {
                    let pts = points(&t.elems()[i]);
                    if pts.len() >= 2 {
                        let on_start = world_to_screen(pts[0], r, t).distance(pos) < 10.5;
                        let on_end =
                            world_to_screen(*pts.last().unwrap(), r, t).distance(pos) < 10.5;
                        if on_start || on_end {
                            t.checkpoint();
                            let key = if on_start { "startArrowhead" } else { "endArrowhead" };
                            let next = if t.elems()[i][key].is_null() {
                                json!("arrow")
                            } else {
                                Value::Null
                            };
                            t.elems_mut()[i][key] = next;
                            touch(&mut t.elems_mut()[i]);
                            let snap = t.elems()[i].clone();
                            self.sync_from_element(&snap);
                            self.gesture = Gesture::Idle;
                            toggled_head = true;
                        }
                    }
                }
            }
            if !toggled_head {
            let hit_el = t
                .elems()
                .iter()
                .rposition(|e| e["containerId"].is_null() && hit(e, w, 6.0 / t.zoom));
            if let Some(i) = hit_el {
                match kind(&t.elems()[i]) {
                    "text" => {
                        t.checkpoint();
                        self.begin_text_edit(t, i, None, false);
                    }
                    "rectangle" | "diamond" | "ellipse" | "arrow" => {
                        t.checkpoint();
                        let had = t.bound_text_of(i).is_some();
                        let ti = bindings::ensure_bound_text(t, i, self.font_family, self.font_size);
                        self.begin_text_edit(t, ti, Some(i), !had);
                    }
                    _ => {}
                }
            } else {
                // Double-click empty canvas -> create text element right there!
                t.checkpoint();
                let idx = t.elems().len();
                let mut e = element("text", w, &self.color, 1.0, "transparent");
                e["fontFamily"] = json!(self.font_family);
                e["fontSize"] = json!(self.font_size);
                e["textAlign"] = json!(self.text_align);
                t.elems_mut().push(e);
                t.sel = vec![idx];
                self.begin_text_edit(t, idx, None, true);
            }
            }
        }

        // Active pointer drag updates.
        let now = ui.input(|i| i.time);
        if interactive && ui.input(|i| i.pointer.any_down()) {
            match &mut self.gesture {
                Gesture::Pan => t.pan += delta,
                Gesture::Laser => {
                    if self.laser_trail.last().is_none_or(|(lp, _)| lp.distance(w) * t.zoom > 2.0) {
                        self.laser_trail.push((w, now));
                    }
                }
                Gesture::Erase { trail, marked } => {
                    if trail.last().is_none_or(|lp| lp.distance(pos) > 3.0) {
                        trail.push(pos);
                        if trail.len() > 36 {
                            trail.remove(0);
                        }
                    }
                    if let Some(i) = t.elems().iter().rposition(|e| hit(e, w, 7.0 / t.zoom)) {
                        if !marked.contains(&i) {
                            marked.push(i);
                        }
                    }
                }
                Gesture::Move {
                    start,
                    original,
                    checkpointed,
                } => {
                    let mut d = w - *start;
                    if d.length_sq() > 0.0001 {
                        if !*checkpointed {
                            t.checkpoint();
                            *checkpointed = true;
                            // Detach any moved arrow from shapes that are NOT moving along with it
                            let moving_ids: Vec<String> = original
                                .iter()
                                .filter_map(|(idx, _)| t.elems()[*idx]["id"].as_str().map(String::from))
                                .collect();
                            for (idx, _) in original.iter() {
                                if kind(&t.elems()[*idx]) == "arrow" {
                                    bindings::unbind_arrow_from_stationary(t, *idx, &moving_ids);
                                }
                            }
                        }
                        self.snap_guides.clear();
                        if self.grid {
                            d = vec2((d.x / 20.0).round() * 20.0, (d.y / 20.0).round() * 20.0);
                        } else if self.snap_to_objects && !ctrl && !original.is_empty() {
                            let moving_set: Vec<usize> = original.iter().map(|(i, _)| *i).collect();
                            let first_i = original[0].0;
                            let orig_r = Rect::from_min_size(
                                original[0].1 + d,
                                box_of(&t.elems()[first_i]).size(),
                            );
                            let snap_tol = 6.0 / t.zoom;
                            let mut snap_dx = 0.0_f32;
                            let mut snap_dy = 0.0_f32;
                            let mut best_x = snap_tol;
                            let mut best_y = snap_tol;
                            let mut guide_x = None;
                            let mut guide_y = None;

                            for (idx, other) in t.elems().iter().enumerate() {
                                if !visible(other) || moving_set.contains(&idx) || other["containerId"].is_string() {
                                    continue;
                                }
                                let ob = box_of(other);
                                for mx in [orig_r.left(), orig_r.center().x, orig_r.right()] {
                                    for ox in [ob.left(), ob.center().x, ob.right()] {
                                        let diff = ox - mx;
                                        if diff.abs() < best_x {
                                            best_x = diff.abs();
                                            snap_dx = diff;
                                            let y0 = orig_r.top().min(ob.top()) - 20.0;
                                            let y1 = orig_r.bottom().max(ob.bottom()) + 20.0;
                                            guide_x = Some([pos2(ox, y0), pos2(ox, y1)]);
                                        }
                                    }
                                }
                                for my in [orig_r.top(), orig_r.center().y, orig_r.bottom()] {
                                    for oy in [ob.top(), ob.center().y, ob.bottom()] {
                                        let diff = oy - my;
                                        if diff.abs() < best_y {
                                            best_y = diff.abs();
                                            snap_dy = diff;
                                            let x0 = orig_r.left().min(ob.left()) - 20.0;
                                            let x1 = orig_r.right().max(ob.right()) + 20.0;
                                            guide_y = Some([pos2(x0, oy), pos2(x1, oy)]);
                                        }
                                    }
                                }
                            }
                            d += vec2(snap_dx, snap_dy);
                            if let Some(g) = guide_x {
                                self.snap_guides.push(g);
                            }
                            if let Some(g) = guide_y {
                                self.snap_guides.push(g);
                            }
                        }

                        for (i, p0) in original.iter() {
                            let e = &mut t.elems_mut()[*i];
                            e["x"] = json!(p0.x + d.x);
                            e["y"] = json!(p0.y + d.y);
                        }
                        let indices: Vec<usize> = original.iter().map(|(i, _)| *i).collect();
                        bindings::refresh(t, &indices, false);
                    }
                }
                Gesture::DragPoint { index, point_idx } => {
                    let idx = *index;
                    let pi = *point_idx;
                    let mut target = w;
                    if self.grid {
                        target = pos2((target.x / 20.0).round() * 20.0, (target.y / 20.0).round() * 20.0);
                    }
                    let mut pts = points(&t.elems()[idx]);
                    let last = pts.len().saturating_sub(1);
                    if pi < pts.len() {
                        let is_arrow = kind(&t.elems()[idx]) == "arrow";
                        let is_elbow = is_arrow && t.elems()[idx]["elbowed"] == true;
                        if is_arrow && (pi == 0 || pi == last) {
                            let is_start = pi == 0;
                            if is_elbow {
                                // Collapse temporarily to 2 points so update_arrow_geometry cleanly re-routes
                                let other = if is_start { pts[last] } else { pts[0] };
                                let pair = if is_start { [target, other] } else { [other, target] };
                                set_points(&mut t.elems_mut()[idx], &pair);
                                let target_shape = if ctrl {
                                    None
                                } else {
                                    bindings::find_bind_target(t, target, Some(idx))
                                };
                                self.bind_hover = target_shape;
                                bindings::set_endpoint_binding(
                                    t,
                                    idx,
                                    is_start,
                                    target_shape,
                                    target,
                                    other,
                                    alt,
                                );
                                bindings::update_arrow_geometry(t, idx);
                                // Keep DragPoint's point_idx pointing to the updated end index if routed length changed
                                let new_len = points(&t.elems()[idx]).len();
                                *point_idx = if is_start { 0 } else { new_len.saturating_sub(1) };
                            } else {
                                let other = if is_start { pts[last] } else { pts[0] };
                                pts[pi] = target;
                                set_points(&mut t.elems_mut()[idx], &pts);
                                let target_shape = if ctrl {
                                    None
                                } else {
                                    bindings::find_bind_target(t, target, Some(idx))
                                };
                                self.bind_hover = target_shape;
                                bindings::set_endpoint_binding(
                                    t,
                                    idx,
                                    is_start,
                                    target_shape,
                                    target,
                                    other,
                                    alt,
                                );
                                // Live-orbit the opposite bound endpoint AND snap this endpoint cleanly!
                                bindings::update_arrow_geometry(t, idx);
                            }
                        } else {
                            pts[pi] = target;
                            set_points(&mut t.elems_mut()[idx], &pts);
                            if is_arrow {
                                // Live-update bound endpoints so they follow curved bend direction!
                                bindings::update_arrow_geometry(t, idx);
                            } else if let Some(txt) = t.bound_text_of(idx) {
                                bindings::sync_bound_text_position(t, idx, txt);
                            }
                        }
                    }
                }
                Gesture::DragElbowSegment { index, seg_idx } => {
                    let idx = *index;
                    let mut target = w;
                    if self.grid {
                        target = pos2((target.x / 20.0).round() * 20.0, (target.y / 20.0).round() * 20.0);
                    }
                    bindings::drag_elbow_segment(t, idx, *seg_idx, target);
                }
                Gesture::Rotate { index } => {
                    let idx = *index;
                    let e = &mut t.elems_mut()[idx];
                    let mut a = (w - box_of(e).center()).angle() + std::f32::consts::FRAC_PI_2;
                    if shift {
                        let step = std::f32::consts::PI / 12.0; // 15 deg
                        a = (a / step).round() * step;
                    }
                    e["angle"] = json!(a);
                    bindings::refresh(t, &[idx], false);
                }
                Gesture::Draw { index, start } => {
                    let idx = *index;
                    let zoom = t.zoom;
                    let s0 = *start;
                    let mut end = if self.grid {
                        pos2((w.x / 20.0).round() * 20.0, (w.y / 20.0).round() * 20.0)
                    } else {
                        w
                    };
                    let elem_kind = kind(&t.elems()[idx]).to_owned();
                    if shift {
                        let d = end - s0;
                        if matches!(elem_kind.as_str(), "line" | "arrow") {
                            let step = std::f32::consts::FRAC_PI_4;
                            end = s0 + Vec2::angled((d.angle() / step).round() * step) * d.length();
                        } else {
                            let s = d.x.abs().max(d.y.abs());
                            end = s0 + vec2(s * d.x.signum(), s * d.y.signum());
                        }
                    }
                    match elem_kind.as_str() {
                        "arrow" => {
                            let end_target = if ctrl {
                                None
                            } else {
                                bindings::find_bind_target(t, end, Some(idx))
                            };
                            self.bind_hover = end_target;
                            // Reset to [s0, end] before live-binding & orbiting/routing both ends!
                            set_points(&mut t.elems_mut()[idx], &[s0, end]);
                            // If Ctrl is now pressed during draw, clear startBinding too so user has full freedom
                            if ctrl {
                                bindings::set_endpoint_binding(t, idx, true, None, s0, end, false);
                            } else if t.elems()[idx]["startBinding"]["elementId"].is_string() {
                                // Re-evaluate start focus/fixedPoint smoothly while aiming toward `end`
                                let start_id = t.elems()[idx]["startBinding"]["elementId"]
                                    .as_str()
                                    .map(String::from);
                                if let Some(sid) = start_id {
                                    if let Some(sn) = t.elems().iter().position(|el| {
                                        visible(el) && el["id"].as_str() == Some(sid.as_str())
                                    }) {
                                        bindings::set_endpoint_binding(
                                            t,
                                            idx,
                                            true,
                                            Some(sn),
                                            s0,
                                            end,
                                            alt,
                                        );
                                    }
                                }
                            }
                            bindings::set_endpoint_binding(
                                t,
                                idx,
                                false,
                                end_target,
                                end,
                                s0,
                                alt,
                            );
                            bindings::update_arrow_geometry(t, idx);
                        }
                        "line" => set_points(&mut t.elems_mut()[idx], &[s0, end]),
                        "freedraw" => {
                            let mut pts = points(&t.elems()[idx]);
                            if pts.last().is_none_or(|p| p.distance(w) * zoom > 1.5) {
                                pts.push(w);
                                set_points(&mut t.elems_mut()[idx], &pts);
                            }
                        }
                        _ => {
                            let b = if alt {
                                let d = (end - s0).abs();
                                Rect::from_center_size(s0, d * 2.0)
                            } else {
                                Rect::from_two_pos(s0, end)
                            };
                            set_box(&mut t.elems_mut()[idx], b);
                        }
                    }
                }
                Gesture::Resize {
                    index,
                    handle,
                    original,
                } => {
                    let idx = *index;
                    let b = box_of(original);
                    let a = num(original, "angle", 0.0);
                    let rot_inv = emath::Rot2::from_angle(-a);
                    let rot_fwd = emath::Rot2::from_angle(a);
                    let local_w = b.center() + rot_inv * (w - b.center());

                    let new = if *handle < 4 {
                        let fixed_local = corners(b)[(*handle + 2) % 4];
                        let mut d = local_w - fixed_local;
                        if shift {
                            let ratio = b.width() / b.height().max(0.01);
                            if d.x.abs() > d.y.abs() * ratio {
                                d.y = d.x.abs() / ratio * d.y.signum();
                            } else {
                                d.x = d.y.abs() * ratio * d.x.signum();
                            }
                        }
                        let fixed_world = rotate(fixed_local, b.center(), a);
                        let new_center = fixed_world + rot_fwd * (d * 0.5);
                        Rect::from_center_size(new_center, d.abs().max(Vec2::splat(4.0)))
                    } else {
                        // Edge handle resize (4=Top, 5=Right, 6=Bottom, 7=Left).
                        let mut min = b.min;
                        let mut max = b.max;
                        match *handle {
                            4 => min.y = local_w.y.min(max.y - 4.0),
                            5 => max.x = local_w.x.max(min.x + 4.0),
                            6 => max.y = local_w.y.max(min.y + 4.0),
                            7 => min.x = local_w.x.min(max.x - 4.0),
                            _ => {}
                        }
                        let local_c = (min.to_vec2() + max.to_vec2()) * 0.5;
                        let world_c = rotate(local_c.to_pos2(), b.center(), a);
                        Rect::from_center_size(world_c, (max - min).max(Vec2::splat(4.0)))
                    };

                    let e = &mut t.elems_mut()[idx];
                    if original["points"].is_array() {
                        let pts: Vec<_> = points(original)
                            .iter()
                            .map(|pt| {
                                new.min
                                    + (*pt - b.min) / b.size().max(Vec2::splat(0.01)) * new.size()
                            })
                            .collect();
                        set_points(e, &pts);
                    } else {
                        set_box(e, new);
                        if kind(e) == "text" {
                            e["fontSize"] = json!((num(original, "fontSize", 20.0) * new.height()
                                / b.height().max(1.0))
                            .max(6.0));
                        }
                    }
                    bindings::refresh(t, &[idx], false);
                }
                Gesture::MultiResize {
                    handle,
                    orig_box,
                    originals,
                } => {
                    let new_box = if *handle < 4 {
                        let fixed = corners(*orig_box)[(*handle + 2) % 4];
                        let mut d = w - fixed;
                        let ratio = orig_box.width() / orig_box.height().max(0.01);
                        if shift {
                            if d.x.abs() > d.y.abs() * ratio {
                                d.y = d.x.abs() / ratio * d.y.signum();
                            } else {
                                d.x = d.y.abs() * ratio * d.x.signum();
                            }
                        }
                        Rect::from_two_pos(fixed, fixed + d)
                    } else {
                        let mut min = orig_box.min;
                        let mut max = orig_box.max;
                        match *handle {
                            4 => min.y = w.y.min(max.y - 4.0),
                            5 => max.x = w.x.max(min.x + 4.0),
                            6 => max.y = w.y.max(min.y + 4.0),
                            7 => min.x = w.x.min(max.x - 4.0),
                            _ => {}
                        }
                        Rect::from_min_max(min, max)
                    };
                    let sx = (new_box.width() / orig_box.width().max(1.0)).max(0.05);
                    let sy = (new_box.height() / orig_box.height().max(1.0)).max(0.05);
                    let mut changed = vec![];
                    for (idx, orig) in originals.iter() {
                        let ob = box_of(orig);
                        let rel_min = ob.min - orig_box.min;
                        let nb = Rect::from_min_size(
                            new_box.min + vec2(rel_min.x * sx, rel_min.y * sy),
                            vec2(ob.width() * sx, ob.height() * sy).max(Vec2::splat(2.0)),
                        );
                        let e = &mut t.elems_mut()[*idx];
                        if orig["points"].is_array() {
                            let pts: Vec<_> = points(orig)
                                .iter()
                                .map(|pt| {
                                    let rel = *pt - orig_box.min;
                                    new_box.min + vec2(rel.x * sx, rel.y * sy)
                                })
                                .collect();
                            set_points(e, &pts);
                        } else {
                            set_box(e, nb);
                            if kind(e) == "text" {
                                e["fontSize"] = json!(
                                    (num(orig, "fontSize", 20.0) * sy).clamp(6.0, 96.0)
                                );
                            }
                        }
                        changed.push(*idx);
                    }
                    bindings::refresh(t, &changed, false);
                }
                _ => {}
            }
        }

        // Draw subtle grid dots (matching Excalidraw).
        if self.grid {
            let base = if t.zoom < 0.45 { 100.0 } else { 20.0 };
            let step = base * t.zoom;
            let mut x = r.left() + t.pan.x.rem_euclid(step);
            while x < r.right() {
                let mut y = r.top() + t.pan.y.rem_euclid(step);
                while y < r.bottom() {
                    p.circle_filled(pos2(x, y), 1.0, pal.grid_dot);
                    y += step;
                }
                x += step;
            }
        }

        // Draw all elements (frames first, then shapes/lines, then text on top).
        let erasing: &[usize] = match &self.gesture {
            Gesture::Erase { marked, .. } => marked,
            _ => &[],
        };
        let editing_idx = self.edit.as_ref().map(|s| s.index);

        for (idx, e) in t.elems().iter().enumerate() {
            if kind(e) == "frame" {
                draw(&p, r, t, e, &mut self.images, dark, erasing.contains(&idx));
            }
        }
        for (idx, e) in t.elems().iter().enumerate() {
            if kind(e) != "frame" && editing_idx != Some(idx) {
                draw(&p, r, t, e, &mut self.images, dark, erasing.contains(&idx));
            }
        }

        // Draw shape-hugging Excalidraw sky-blue binding contour around ANY target shape!
        // Works for rounded rects, sharp rects, diamonds, ellipses, closed logic-gate polygons, text, images.
        if let Some(target_idx) = self.bind_hover {
            if let Some(target_el) = t.elems().get(target_idx) {
                let mut contour: Vec<Pos2> = outline(target_el)
                    .into_iter()
                    .map(|pt| world_to_screen(pt, r, t))
                    .collect();
                if contour.len() >= 2 {
                    if contour.first() != contour.last() {
                        contour.push(contour[0]);
                    }
                    let bind_blue = Color32::from_rgb(77, 171, 247); // Excalidraw #4dabf7
                    p.add(Shape::line(
                        contour.clone(),
                        Stroke::new(6.5, bind_blue.gamma_multiply(0.24)),
                    ));
                    p.add(Shape::line(
                        contour,
                        Stroke::new(2.0, bind_blue.gamma_multiply(0.92)),
                    ));
                }
            }
        }

        // Draw alignment snap guides.
        for [a, b] in &self.snap_guides {
            p.line_segment(
                [world_to_screen(*a, r, t), world_to_screen(*b, r, t)],
                Stroke::new(1.0, pal.danger.gamma_multiply(0.85)),
            );
        }

        // Draw selection boxes & handles.
        if self.edit.is_none() {
            if t.sel.len() == 1 {
                let idx = t.sel[0];
                if let Some(e) = t.elems().get(idx) {
                    if visible(e) {
                        let locked = e["locked"] == true;
                        if matches!(kind(e), "arrow" | "line") && !locked {
                            let pts = points(e);
                            let is_elbow = e["elbowed"] == true;

                            // Draw subtle Excalidraw dashed binding tether lines for bound arrow endpoints
                            if kind(e) == "arrow" {
                                for is_start in [true, false] {
                                    if let Some((ep, perim)) = bindings::binding_tether(t, idx, is_start) {
                                        let sp0 = world_to_screen(ep, r, t);
                                        let sp1 = world_to_screen(perim, r, t);
                                        if sp0.distance(sp1) > 4.0 {
                                            p.extend(Shape::dashed_line(
                                                &[sp0, sp1],
                                                Stroke::new(1.2, pal.selection.gamma_multiply(0.7)),
                                                4.0,
                                                3.5,
                                            ));
                                            p.circle(
                                                sp1,
                                                3.0,
                                                pal.canvas,
                                                Stroke::new(1.2, pal.selection.gamma_multiply(0.85)),
                                            );
                                        }
                                    }
                                }
                            }

                            if is_elbow && pts.len() >= 2 {
                                // Start & end circular handles (with hover halo)
                                for pi in [0, pts.len() - 1] {
                                    let sp = world_to_screen(pts[pi], r, t);
                                    if sp.distance(pos) < 10.0 {
                                        p.circle_filled(sp, 8.5, pal.selection.gamma_multiply(0.24));
                                    }
                                    p.circle(sp, 5.0, pal.canvas, Stroke::new(1.5, pal.selection));
                                }
                                // Interior orthogonal segment slide handles
                                if pts.len() >= 4 {
                                    for seg_idx in 1..pts.len() - 2 {
                                        let a = world_to_screen(pts[seg_idx], r, t);
                                        let b = world_to_screen(pts[seg_idx + 1], r, t);
                                        if a.distance(b) > 14.0 {
                                            let mid = a.lerp(b, 0.5);
                                            if mid.distance(pos) < 9.0 {
                                                p.circle_filled(
                                                    mid,
                                                    7.5,
                                                    pal.selection.gamma_multiply(0.24),
                                                );
                                            }
                                            p.circle(
                                                mid,
                                                4.2,
                                                pal.selection.gamma_multiply(0.55),
                                                Stroke::new(1.2, pal.selection),
                                            );
                                        }
                                    }
                                }
                            } else {
                                for wp in &pts {
                                    let sp = world_to_screen(*wp, r, t);
                                    if sp.distance(pos) < 10.0 {
                                        p.circle_filled(sp, 8.5, pal.selection.gamma_multiply(0.24));
                                    }
                                    p.circle(sp, 5.0, pal.canvas, Stroke::new(1.5, pal.selection));
                                }
                                if pts.len() == 2 {
                                    let mid = world_to_screen(pts[0].lerp(pts[1], 0.5), r, t);
                                    if mid.distance(pos) < 9.0 {
                                        p.circle_filled(mid, 7.5, pal.selection.gamma_multiply(0.24));
                                    }
                                    p.circle(
                                        mid,
                                        4.0,
                                        pal.selection.gamma_multiply(0.45),
                                        Stroke::new(1.0, pal.selection),
                                    );
                                }
                            }
                        } else {
                            let h = handles(e, r, t);
                            draw_selection_box(&p, &h, pal, true, locked);
                        }
                    }
                }
            } else if t.sel.len() > 1 {
                for &idx in &t.sel {
                    if let Some(e) = t.elems().get(idx) {
                        if visible(e) {
                            let h = handles(e, r, t);
                            draw_selection_box(&p, &h, pal, false, e["locked"] == true);
                        }
                    }
                }
                if let Some(mb) = self.selection_bounds(t) {
                    let mh = handles_for_rect(mb, 0.0, r, t);
                    draw_selection_box(&p, &mh, pal, true, false);
                }
            }
        }

        // Draw marquee selection box.
        if let Gesture::Marquee(start) = self.gesture {
            let area = Rect::from_two_pos(world_to_screen(start, r, t), pos);
            p.rect_filled(area, 0.0, pal.selection.gamma_multiply(0.10));
            p.rect_stroke(area, 0.0, Stroke::new(1.0, pal.selection), StrokeKind::Inside);
        }

        // Draw eraser fading trail.
        if let Gesture::Erase { trail, .. } = &self.gesture {
            if trail.len() > 1 {
                for (k, seg) in trail.windows(2).enumerate() {
                    let frac = (k + 1) as f32 / trail.len() as f32;
                    p.line_segment(
                        [seg[0], seg[1]],
                        Stroke::new(
                            1.5 + frac * 5.0,
                            Color32::from_rgb(255, 110, 130).gamma_multiply(frac * 0.75),
                        ),
                    );
                }
            }
        }

        // Draw glowing laser pointer trail (fades over 0.9s).
        self.laser_trail.retain(|(_, ts)| now - *ts < 0.9);
        if self.laser_trail.len() > 1 {
            for seg in self.laser_trail.windows(2) {
                let age = (now - seg[1].1) as f32;
                let alpha = (1.0 - age / 0.9).clamp(0.0, 1.0);
                let a = world_to_screen(seg[0].0, r, t);
                let b = world_to_screen(seg[1].0, r, t);
                p.line_segment(
                    [a, b],
                    Stroke::new(6.0 * alpha, Color32::from_rgb(255, 60, 60).gamma_multiply(alpha * 0.35)),
                );
                p.line_segment(
                    [a, b],
                    Stroke::new(2.2 * alpha, Color32::from_rgb(255, 190, 190).gamma_multiply(alpha)),
                );
            }
            ui.ctx().request_repaint();
        }

        // Pointer release finishes gesture.
        if interactive && ui.input(|i| i.pointer.any_released()) {
            self.snap_guides.clear();
            self.bind_hover = None;
            let gesture = std::mem::take(&mut self.gesture);
            match gesture {
                Gesture::Marquee(start) if start.distance(w) * t.zoom > 3.0 => {
                    let area = Rect::from_two_pos(start, w);
                    let ids: Vec<usize> = t
                        .elems()
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            visible(e)
                                && e["locked"] != true
                                && e["containerId"].is_null()
                                && area.intersects(box_of(e))
                        })
                        .map(|(i, _)| i)
                        .collect();
                    for i in ids {
                        if !t.sel.contains(&i) {
                            t.sel.push(i);
                        }
                    }
                    if let Some(&first) = t.sel.first() {
                        let e = t.elems()[first].clone();
                        self.sync_from_element(&e);
                    }
                }
                Gesture::Draw { index, start } => {
                    let e = &mut t.elems_mut()[index];
                    let k = kind(e).to_owned();
                    if start.distance(w) < 2.0 && !matches!(k.as_str(), "line" | "arrow" | "freedraw") {
                        e["width"] = json!(140.0);
                        e["height"] = json!(70.0);
                    }
                    touch(e);
                    if k == "arrow" {
                        // Geometry & bindings were already updated live (respecting Ctrl/Alt).
                        bindings::update_arrow_geometry(t, index);
                    }
                    if !self.sticky && self.tool != "freedraw" {
                        self.tool = "select";
                    }
                }
                Gesture::DragPoint { index, .. } => {
                    touch(&mut t.elems_mut()[index]);
                    if kind(&t.elems()[index]) == "arrow" {
                        bindings::update_arrow_geometry(t, index);
                    }
                }
                Gesture::DragElbowSegment { index, .. } => {
                    touch(&mut t.elems_mut()[index]);
                }
                Gesture::Resize { index, .. } | Gesture::Rotate { index } => {
                    touch(&mut t.elems_mut()[index]);
                    bindings::refresh(t, &[index], false);
                }
                Gesture::MultiResize { originals, .. } => {
                    let ids: Vec<usize> = originals.iter().map(|(i, _)| *i).collect();
                    for &i in &ids {
                        touch(&mut t.elems_mut()[i]);
                    }
                    bindings::refresh(t, &ids, false);
                }
                Gesture::Move {
                    original,
                    checkpointed,
                    ..
                } if checkpointed => {
                    let ids: Vec<usize> = original.iter().map(|(i, _)| *i).collect();
                    for &i in &ids {
                        touch(&mut t.elems_mut()[i]);
                    }
                    bindings::refresh(t, &ids, false);
                }
                Gesture::Erase { marked, .. } if !marked.is_empty() => {
                    t.checkpoint();
                    for idx in marked {
                        if let Some(e) = t.elems_mut().get_mut(idx) {
                            if e["locked"] != true {
                                e["isDeleted"] = json!(true);
                                touch(e);
                                t.sel.retain(|j| *j != idx);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Inline on-canvas text editor (NO modal popup; preserves full natural line width!).
        if let Some(mut state) = self.edit.take() {
            let elem = &t.elems()[state.index];
            let family = theme::element_font_family(elem["fontFamily"].as_i64().unwrap_or(5));
            let raw_font_size = num(elem, "fontSize", 20.0);
            let font_size = (raw_font_size * t.zoom).clamp(10.0, 120.0);
            let lh = num(elem, "lineHeight", 1.25);
            let font_id = FontId::new(font_size, family.clone());
            let txt_color = theme::display_color(
                elem["strokeColor"].as_str().unwrap_or("#1e1e1e"),
                dark,
            );

            // Measure actual longest line width so wide text boxes NEVER collapse narrow!
            let mut max_line_w: f32 = 0.0;
            let mut line_count: usize = 0;
            for line in state.text.split('\n') {
                line_count += 1;
                let g = p.layout_no_wrap(line.to_owned(), font_id.clone(), txt_color);
                max_line_w = max_line_w.max(g.size().x);
            }
            let line_count = line_count.max(1);
            let existing_screen_w = num(elem, "width", 120.0) * t.zoom;

            let (anchor_pos, edit_w) = if let Some(ci) = state.container {
                let cb = box_of(&t.elems()[ci]);
                let sc = world_to_screen(cb.center(), r, t);
                let w_est = (cb.width() * t.zoom - 16.0)
                    .max(max_line_w + 36.0)
                    .max(110.0);
                let h_est = line_count as f32 * font_size * lh;
                (pos2(sc.x - w_est * 0.5, sc.y - h_est * 0.5), w_est)
            } else {
                let sp = world_to_screen(xy(elem), r, t);
                let avail_w = (r.right() - sp.x - 24.0).max(260.0);
                let desired = (max_line_w + 56.0)
                    .max(existing_screen_w + 40.0)
                    .max(200.0)
                    .min(avail_w);
                (sp, desired)
            };

            let mut commit = false;
            let area_resp = Area::new(Id::new("inline-text-editor"))
                .order(Order::Foreground)
                .fixed_pos(anchor_pos)
                .show(ui.ctx(), |ui| {
                    let frame = if state.container.is_none() {
                        Frame::new()
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, pal.selection.gamma_multiply(0.55)))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(4, 2))
                    } else {
                        Frame::NONE
                    };
                    frame.show(ui, |ui| {
                        ui.set_min_width(edit_w);
                        let te = TextEdit::multiline(&mut state.text)
                            .frame(false)
                            .font(font_id.clone())
                            .text_color(txt_color)
                            .desired_width(edit_w)
                            .desired_rows(line_count.max(1));
                        let resp = ui.add(te);
                        if state.just_opened {
                            resp.request_focus();
                            state.just_opened = false;
                        }
                    });
                    if ui.input(|i| {
                        i.key_pressed(Key::Escape)
                            || (i.modifiers.command && i.key_pressed(Key::Enter))
                    }) {
                        commit = true;
                    }
                });
            let _ = area_resp;

            // Update accurate world-space metrics using exact painted galley width!
            let cur_zoom = t.zoom.max(0.05);
            if let Some(e) = t.elems_mut().get_mut(state.index) {
                set_text_metrics(e, &state.text);
                let measured_world_w = (max_line_w / cur_zoom).max(raw_font_size * 0.6);
                let measured_world_h = line_count as f32 * raw_font_size * lh;
                e["width"] = json!(measured_world_w);
                e["height"] = json!(measured_world_h);
            }
            if let Some(ci) = state.container {
                bindings::sync_bound_text_position(t, ci, state.index);
            }

            self.edit = Some(state);
            if commit {
                self.commit_text_edit(t);
            }
        }

        // Dynamic Excalidraw cursors (resize arrows on corners/edges, grab on rotate/points, move on shapes).
        if hover {
            let cur = match &self.gesture {
                Gesture::Pan | Gesture::Rotate { .. } | Gesture::DragPoint { .. } => {
                    CursorIcon::Grabbing
                }
                Gesture::DragElbowSegment { index, seg_idx } => {
                    let pts = t
                        .elems()
                        .get(*index)
                        .map(points)
                        .unwrap_or_default();
                    if *seg_idx + 1 < pts.len()
                        && (pts[*seg_idx].x - pts[*seg_idx + 1].x).abs()
                            < (pts[*seg_idx].y - pts[*seg_idx + 1].y).abs()
                    {
                        CursorIcon::ResizeHorizontal
                    } else {
                        CursorIcon::ResizeVertical
                    }
                }
                Gesture::Move { .. } => CursorIcon::Move,
                Gesture::Resize { index, handle, .. } => {
                    let angle = t
                        .elems()
                        .get(*index)
                        .map(|e| num(e, "angle", 0.0))
                        .unwrap_or(0.0);
                    handle_cursor(*handle, angle)
                }
                Gesture::MultiResize { handle, .. } => handle_cursor(*handle, 0.0),
                _ => match self.tool {
                    "hand" => CursorIcon::Grab,
                    "text" => CursorIcon::Text,
                    "laser" => CursorIcon::PointingHand,
                    "select" => {
                        let mut icon = CursorIcon::Default;
                        if self.edit.is_none() {
                            if t.sel.len() == 1 {
                                let i = t.sel[0];
                                if let Some(e) = t.elems().get(i) {
                                    if visible(e) && e["locked"] != true {
                                        if matches!(kind(e), "arrow" | "line") {
                                            let pts = points(e);
                                            let is_elbow = e["elbowed"] == true;
                                            if is_elbow && pts.len() >= 2 {
                                                let on_end = [0, pts.len() - 1].iter().any(|&pi| {
                                                    world_to_screen(pts[pi], r, t).distance(pos) < 9.5
                                                });
                                                if on_end {
                                                    icon = CursorIcon::Grab;
                                                } else if pts.len() >= 4 {
                                                    for seg_idx in 1..pts.len() - 2 {
                                                        let a = world_to_screen(pts[seg_idx], r, t);
                                                        let b = world_to_screen(pts[seg_idx + 1], r, t);
                                                        if a.distance(b) > 14.0
                                                            && a.lerp(b, 0.5).distance(pos) < 8.5
                                                        {
                                                            icon = if (a.x - b.x).abs() < (a.y - b.y).abs() {
                                                                CursorIcon::ResizeHorizontal
                                                            } else {
                                                                CursorIcon::ResizeVertical
                                                            };
                                                            break;
                                                        }
                                                    }
                                                }
                                            } else {
                                                let on_pt = pts.iter().any(|wp| {
                                                    world_to_screen(*wp, r, t).distance(pos) < 9.5
                                                }) || (pts.len() == 2
                                                    && world_to_screen(pts[0].lerp(pts[1], 0.5), r, t)
                                                        .distance(pos)
                                                        < 8.5);
                                                if on_pt {
                                                    icon = CursorIcon::Grab;
                                                }
                                            }
                                        } else {
                                            let h = handles(e, r, t);
                                            if let Some(h_idx) = hit_box_handle(&h, pos, true) {
                                                icon = handle_cursor(h_idx, num(e, "angle", 0.0));
                                            }
                                        }
                                    }
                                }
                            } else if t.sel.len() > 1 {
                                if let Some(mb) = self.selection_bounds(t) {
                                    let mh = handles_for_rect(mb, 0.0, r, t);
                                    if let Some(h_idx) = hit_box_handle(&mh, pos, false) {
                                        icon = handle_cursor(h_idx, 0.0);
                                    }
                                }
                            }
                            if icon == CursorIcon::Default
                                && t.elems()
                                    .iter()
                                    .any(|e| e["containerId"].is_null() && hit(e, w, 6.0 / t.zoom))
                            {
                                icon = CursorIcon::Move;
                            }
                        }
                        icon
                    }
                    _ => CursorIcon::Crosshair,
                },
            };
            ui.ctx().set_cursor_icon(cur);
        }
        r
    }
}

fn seg_dist_screen(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    (a + d * ((p - a).dot(d) / d.length_sq().max(0.0001)).clamp(0.0, 1.0)).distance(p)
}

/// Hit-tests rotation handle (8), 4 corners (0..4), and all 4 full border edges (4..8).
fn hit_box_handle(h: &[Pos2; 9], pos: Pos2, allow_rotate: bool) -> Option<usize> {
    if allow_rotate && h[8].distance(pos) < 9.5 {
        return Some(8);
    }
    if let Some(c) = h[..4].iter().position(|p| p.distance(pos) < 9.0) {
        return Some(c);
    }
    // Check full top (4), right (5), bottom (6), left (7) edge segments.
    let edges = [(4, h[0], h[1]), (5, h[1], h[2]), (6, h[2], h[3]), (7, h[3], h[0])];
    for (idx, a, b) in edges {
        if seg_dist_screen(pos, a, b) < 6.5 {
            return Some(idx);
        }
    }
    None
}

/// Returns the rotation-aware resize/rotate cursor icon for handle index 0..=8.
fn handle_cursor(handle: usize, angle: f32) -> CursorIcon {
    if handle == 8 {
        return CursorIcon::Grab;
    }
    // Base axis angle in radians (0 = horizontal, pi/4 = NW-SE diagonal, pi/2 = vertical, 3pi/4 = NE-SW).
    let base = match handle {
        0 | 2 => std::f32::consts::FRAC_PI_4,       // TL / BR -> NW-SE
        1 | 3 => 3.0 * std::f32::consts::FRAC_PI_4, // TR / BL -> NE-SW
        4 | 6 => std::f32::consts::FRAC_PI_2,       // Top / Bottom -> Vertical
        _ => 0.0,                                   // Left / Right -> Horizontal
    };
    let a = (base + angle).rem_euclid(std::f32::consts::PI);
    let sector = ((a / std::f32::consts::FRAC_PI_4).round() as usize) % 4;
    match sector {
        0 => CursorIcon::ResizeHorizontal,
        1 => CursorIcon::ResizeNwSe,
        2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

pub fn set_box(e: &mut Value, b: Rect) {
    e["x"] = json!(b.min.x);
    e["y"] = json!(b.min.y);
    e["width"] = json!(b.width());
    e["height"] = json!(b.height());
}
