//! Drawing and re-shaping connectors: arrows, lines and wires.

use crate::{
    bindings,
    connect::{self, *},
    editor::*,
    lines,
    paint::*,
    scene::*,
    theme,
    transform::with_group,
};
use eframe::egui::*;
use serde_json::{json, Value};

/// How a connector travels between its ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathKind {
    Straight,
    Curved,
    Elbow,
}

impl PathKind {
    pub const ALL: [PathKind; 3] = [PathKind::Straight, PathKind::Curved, PathKind::Elbow];

    pub fn of(e: &Value) -> Self {
        if e["elbowed"] == true {
            PathKind::Elbow
        } else if is_rounded(e) {
            PathKind::Curved
        } else {
            PathKind::Straight
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PathKind::Straight => "straight",
            PathKind::Curved => "curved",
            PathKind::Elbow => "elbow",
        }
    }

    pub fn from_name(s: &str) -> Self {
        Self::ALL.into_iter().find(|k| k.name() == s).unwrap_or(PathKind::Curved)
    }

    pub fn next(self) -> Self {
        match self {
            PathKind::Straight => PathKind::Curved,
            PathKind::Curved => PathKind::Elbow,
            PathKind::Elbow => PathKind::Straight,
        }
    }
}

/// A connector being placed click by click.
pub struct MultiPoint {
    pub index: usize,
    /// Corners already clicked, starting with the first point.
    pub committed: Vec<Pos2>,
    pub tool: &'static str,
}

/// A grab point on a selected connector.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip {
    /// Drags an existing point.
    Point(usize),
    /// Bends the given segment (adds a point, or slides an elbow segment).
    Segment(usize),
}

pub fn is_connector_tool(tool: &str) -> bool {
    matches!(tool, "arrow" | "line" | "wire")
}

fn segment_mid(e: &Value, pts: &[Pos2], seg: usize) -> Pos2 {
    if PathKind::of(e) == PathKind::Curved && pts.len() >= 3 {
        let curve = lines::curve_through(pts);
        let per = (curve.len() - 1) / (pts.len() - 1);
        return curve[seg * per + per / 2];
    }
    pts[seg].lerp(pts[seg + 1], 0.5)
}

/// Grips of a connector in screen space, end points first.
pub fn grips(e: &Value, r: Rect, t: &Tab) -> Vec<(Grip, Pos2)> {
    let pts = points(e);
    if pts.len() < 2 {
        return vec![];
    }
    let elbow = e["elbowed"] == true;
    let last = pts.len() - 1;
    let mut out: Vec<(Grip, Pos2)> = vec![];
    for i in [0, last].into_iter().chain(1..last) {
        if !elbow || i == 0 || i == last {
            out.push((Grip::Point(i), world_to_screen(pts[i], r, t)));
        }
    }
    for seg in 0..last {
        let len = pts[seg].distance(pts[seg + 1]) * t.zoom;
        if len > 34.0 {
            out.push((Grip::Segment(seg), world_to_screen(segment_mid(e, &pts, seg), r, t)));
        }
    }
    out
}

pub fn grip_at(e: &Value, pos: Pos2, r: Rect, t: &Tab) -> Option<Grip> {
    grips(e, r, t)
        .into_iter()
        .map(|(g, p)| (g, p.distance(pos), if matches!(g, Grip::Point(_)) { 10.0 } else { 8.5 }))
        .filter(|(_, d, reach)| d < reach)
        .min_by(|a, b| (a.1 - a.2).total_cmp(&(b.1 - b.2)))
        .map(|(g, _, _)| g)
}

/// Segment of the connector closest to `p`.
pub fn nearest_segment(e: &Value, p: Pos2) -> usize {
    let pts = points(e);
    (0..pts.len().saturating_sub(1))
        .min_by(|&a, &b| {
            let d = |i: usize| seg_distance(p, pts[i], pts[i + 1]);
            d(a).total_cmp(&d(b))
        })
        .unwrap_or(0)
}

pub fn segment_cursor(e: &Value, seg: usize) -> CursorIcon {
    let pts = points(e);
    if e["elbowed"] != true || seg + 1 >= pts.len() {
        return CursorIcon::Grab;
    }
    let d = pts[seg] - pts[seg + 1];
    if d.x.abs() < d.y.abs() { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical }
}

impl Editor {
    /// Path style used by the given drawing tool.
    pub fn path_for_tool(&self, tool: &str) -> PathKind {
        match tool {
            "wire" => PathKind::Elbow,
            "line" => self.line_path,
            _ => self.arrow_path,
        }
    }

    /// Creates a connector whose start sits at `start`, attached to `from` if given.
    pub fn start_connector(&mut self, t: &mut Tab, tool: &'static str, start: Pos2, from: Option<Target>) -> usize {
        t.checkpoint();
        let idx = t.elems().len();
        // A wire is an elbow arrow without arrowheads, which Excalidraw also understands.
        let mut e = element(if tool == "line" { "line" } else { "arrow" }, start, &self.color, self.width, "transparent");
        e["roughness"] = json!(self.roughness);
        e["strokeStyle"] = json!(self.stroke_style);
        e["opacity"] = json!(self.opacity);
        if tool == "line" {
            e["backgroundColor"] = json!(self.fill);
            e["fillStyle"] = json!(self.fill_style);
        }
        let heads = if tool == "arrow" { (self.start_arrowhead, self.end_arrowhead) } else { (None, None) };
        e["startArrowhead"] = json!(heads.0);
        e["endArrowhead"] = json!(heads.1);
        let path = self.path_for_tool(tool);
        e["elbowed"] = json!(path == PathKind::Elbow);
        e["roundness"] = if path == PathKind::Straight { Value::Null } else { json!({"type": 2}) };
        t.elems_mut().push(e);
        t.sel = vec![idx];
        self.draw_from = from;
        idx
    }

    /// Follows the pointer with the free end of a connector that starts at `start`.
    pub fn track_connector(&mut self, t: &mut Tab, idx: usize, start: Pos2, end: Pos2, free: bool, alt: bool) {
        if free {
            self.draw_from = None;
        }
        let from = self.draw_from.clone();
        let anchor = from.as_ref().and_then(|f| target_point(t, f)).unwrap_or(start);
        set_points(&mut t.elems_mut()[idx], &[anchor, end]);
        let target = self.pick_target(t, idx, end, Some(anchor), free, alt);
        connect::attach(t, idx, true, from.as_ref(), start, end);
        connect::attach(t, idx, false, target.as_ref(), end, anchor);
        bindings::update_arrow_geometry(t, idx);
        self.hover_target = target;
    }

    fn pick_target(&self, t: &Tab, idx: usize, end: Pos2, other: Option<Pos2>, free: bool, alt: bool) -> Option<Target> {
        if free {
            return None;
        }
        let target = connect::find_target(t, end, idx, other, alt)?;
        // Ignore the shape the arrow just left, unless it clearly loops back.
        if let (Target::Shape { idx: a, .. }, Some(Target::Shape { idx: b, .. })) = (&target, &self.draw_from) {
            let looped = t.elems()[idx]["elbowed"] == true && other.is_some_and(|o| o.distance(end) > 40.0);
            if a == b && !looped {
                return None;
            }
        }
        Some(target)
    }

    // ---------- Click-by-click placement ----------

    /// Turns a connector that was started with a click into click-by-click placement.
    pub fn begin_multi(&mut self, t: &mut Tab, index: usize, start: Pos2) {
        let anchor = self.draw_from.as_ref().and_then(|f| target_point(t, f)).unwrap_or(start);
        self.multi = Some(MultiPoint { index, committed: vec![anchor], tool: self.tool });
    }

    pub fn track_multi(&mut self, t: &mut Tab, cursor: Pos2, free: bool, alt: bool) {
        let Some(m) = &self.multi else { return };
        let (idx, committed) = (m.index, m.committed.clone());
        if committed.len() == 1 {
            return self.track_connector(t, idx, committed[0], cursor, free, alt);
        }
        let last = committed[committed.len() - 1];
        let closing = self.closes_shape(t, cursor);
        let target = if closing { None } else { self.pick_target(t, idx, cursor, Some(last), free, alt) };
        connect::attach(t, idx, false, target.as_ref(), cursor, last);
        if t.elems()[idx]["elbowed"] == true {
            bindings::update_from_corners(t, idx, &committed, cursor);
        } else {
            let mut pts = committed.clone();
            pts.push(if closing { committed[0] } else { cursor });
            set_points(&mut t.elems_mut()[idx], &pts);
            if !closing {
                bindings::update_arrow_geometry(t, idx);
            }
        }
        self.hover_target = target;
    }

    /// A line clicked back onto its first point becomes a closed, fillable shape.
    fn closes_shape(&self, t: &Tab, cursor: Pos2) -> bool {
        self.multi.as_ref().is_some_and(|m| {
            kind(&t.elems()[m.index]) == "line"
                && t.elems()[m.index]["elbowed"] != true
                && m.committed.len() >= 3
                && m.committed[0].distance(cursor) * t.zoom < 11.0
        })
    }

    pub fn click_multi(&mut self, t: &mut Tab, cursor: Pos2, double: bool, free: bool, alt: bool) {
        if double {
            return self.finish_multi(t, false);
        }
        let closing = self.closes_shape(t, cursor);
        self.track_multi(t, cursor, free, alt);
        if closing || self.hover_target.is_some() {
            return self.finish_multi(t, true);
        }
        let Some(m) = &mut self.multi else { return };
        let pts = points(&t.elems()[m.index]);
        if m.committed.last().is_some_and(|p| p.distance(cursor) * t.zoom < 4.0) {
            return;
        }
        // For elbows this also keeps the corner that was routed on the way to the cursor.
        m.committed = pts;
    }

    /// Drops the most recently clicked corner.
    pub fn undo_multi_point(&mut self) {
        if let Some(m) = &mut self.multi {
            if m.committed.len() > 1 {
                m.committed.pop();
            }
        }
    }

    /// Ends click-by-click placement. Without `keep_tail` the part following the pointer is
    /// dropped, and a connector that never got a second point is removed again.
    pub fn finish_multi(&mut self, t: &mut Tab, keep_tail: bool) {
        let Some(m) = self.multi.take() else { return };
        self.hover_target = None;
        self.draw_from = None;
        if m.index >= t.elems().len() {
            return;
        }
        if !keep_tail {
            if m.committed.len() < 2 {
                for s in [true, false] {
                    connect::attach(t, m.index, s, None, Pos2::ZERO, Pos2::ZERO);
                }
                t.cancel_checkpoint();
                t.sel.clear();
                return;
            }
            let end = m.committed[m.committed.len() - 1];
            connect::attach(t, m.index, false, None, end, end);
            set_points(&mut t.elems_mut()[m.index], &m.committed);
        }
        touch(&mut t.elems_mut()[m.index]);
        self.after_draw();
    }

    pub fn after_draw(&mut self) {
        if !self.sticky && self.tool != "freedraw" {
            self.tool = "select";
        }
    }

    // ---------- Editing an existing connector ----------

    /// Moves one point of a connector or small polygon.
    pub fn drag_point(&mut self, t: &mut Tab, idx: usize, point: usize, to: Pos2, free: bool, alt: bool) -> usize {
        let e = &t.elems()[idx];
        let mut pts = points(e);
        let last = pts.len().saturating_sub(1);
        if point > last {
            return point;
        }
        if !is_connector(e) {
            pts[point] = to;
            // First and last point of a closed shape are the same corner.
            if point == 0 || point == last {
                pts[0] = to;
                pts[last] = to;
            }
            set_points(&mut t.elems_mut()[idx], &pts);
            return point;
        }
        let is_end = point == 0 || point == last;
        pts[point] = to;
        if !is_end {
            set_points(&mut t.elems_mut()[idx], &pts);
            bindings::update_arrow_geometry(t, idx);
            return point;
        }
        let is_start = point == 0;
        let other = if is_start { pts[last] } else { pts[0] };
        if e["elbowed"] != true || meta(e, "manual") != true {
            set_points(&mut t.elems_mut()[idx], &pts);
        }
        self.draw_from = None;
        let target = self.pick_target(t, idx, to, Some(other), free, alt);
        connect::attach(t, idx, is_start, target.as_ref(), to, other);
        if target.is_none() && meta(&t.elems()[idx], "manual") == true {
            bindings::move_free_end(t, idx, is_start, to);
        } else {
            bindings::update_arrow_geometry(t, idx);
        }
        self.hover_target = target;
        if is_start { 0 } else { points(&t.elems()[idx]).len().saturating_sub(1) }
    }

    /// Removes a bend that was dragged back into line with its neighbours.
    pub fn merge_straight_point(&mut self, t: &mut Tab, idx: usize, point: usize) {
        let e = &t.elems()[idx];
        let mut pts = points(e);
        if !is_connector(e) || e["elbowed"] == true || point == 0 || point + 1 >= pts.len() {
            return;
        }
        if seg_distance(pts[point], pts[point - 1], pts[point + 1]) * t.zoom < 5.0 {
            pts.remove(point);
            set_points(&mut t.elems_mut()[idx], &pts);
            bindings::update_arrow_geometry(t, idx);
        }
    }

    // ---------- Overlay ----------

    /// Pins and connection highlights drawn above the elements.
    pub fn draw_connection_overlay(&self, p: &Painter, r: Rect, t: &Tab, w: Pos2, hovering: bool, pal: theme::Palette) {
        let blue = Color32::from_rgb(77, 171, 247);
        let connecting = is_connector_tool(self.tool)
            || self.multi.is_some()
            || match &self.gesture {
                Gesture::Draw { index, .. } | Gesture::DragPoint { index, .. } => {
                    t.elems().get(*index).is_some_and(is_connector)
                }
                Gesture::FromPin { .. } => true,
                _ => false,
            };

        // Pins: all of them while connecting, otherwise those of the component under the pointer.
        let pins = if t.zoom < 0.3 {
            vec![]
        } else if connecting {
            let view = Rect::from_min_max(screen_to_world(r.min, r, t), screen_to_world(r.max, r, t));
            connect::pins_in(t, view)
        } else if hovering && self.tool == "select" && matches!(self.gesture, Gesture::Idle) {
            t.elems()
                .iter()
                .rposition(|e| hit(e, w, 6.0 / t.zoom))
                .map(|i| connect::component_pins(t, i))
                .unwrap_or_default()
        } else {
            vec![]
        };
        for pin in &pins {
            p.circle(world_to_screen(pin.pos, r, t), 3.2, pal.canvas, Stroke::new(1.3, blue.gamma_multiply(0.85)));
        }

        let Some(target) = &self.hover_target else { return };
        if let Target::Shape { idx, .. } = target {
            let Some(shape) = t.elems().get(*idx) else { return };
            let mut contour: Vec<Pos2> = outline(shape).into_iter().map(|q| world_to_screen(q, r, t)).collect();
            if contour.len() >= 2 {
                contour.push(contour[0]);
                p.add(Shape::line(contour.clone(), Stroke::new(6.5, blue.gamma_multiply(0.24))));
                p.add(Shape::line(contour, Stroke::new(2.0, blue.gamma_multiply(0.92))));
            }
            for (q, _) in side_anchors(shape) {
                p.circle(world_to_screen(q, r, t), 3.6, pal.canvas, Stroke::new(1.4, blue));
            }
        }
        if let Some(q) = target_point(t, target) {
            let c = world_to_screen(q, r, t);
            p.circle_filled(c, 9.0, blue.gamma_multiply(0.28));
            p.circle(c, 4.6, blue, Stroke::new(1.4, pal.canvas));
        }
        if let Target::Pin(Pin { name: Some(name), pos, .. }) = target {
            let at = world_to_screen(*pos, r, t) + vec2(0.0, -13.0);
            let galley = p.layout_no_wrap(name.clone(), FontId::proportional(11.5), pal.text);
            let label = Rect::from_center_size(at - vec2(0.0, galley.size().y * 0.5), galley.size() + vec2(10.0, 4.0));
            p.rect(label, 4.0, pal.island, Stroke::new(1.0, blue.gamma_multiply(0.6)), StrokeKind::Outside);
            p.galley(label.center() - galley.size() * 0.5, galley, pal.text);
        }
    }

    /// Handles of the single selected connector or small polygon.
    pub fn draw_grips(&self, p: &Painter, r: Rect, t: &Tab, idx: usize, pos: Pos2, pal: theme::Palette) {
        let e = &t.elems()[idx];
        // Dashed tether from a shape-bound end to the exact spot it points at.
        for is_start in [true, false] {
            let Some((a, b)) = bindings::binding_tether(t, idx, is_start) else { continue };
            let (a, b) = (world_to_screen(a, r, t), world_to_screen(b, r, t));
            if a.distance(b) > 4.0 {
                let faint = pal.selection.gamma_multiply(0.7);
                p.extend(Shape::dashed_line(&[a, b], Stroke::new(1.2, faint), 4.0, 3.5));
                p.circle(b, 3.0, pal.canvas, Stroke::new(1.2, faint));
            }
        }
        let hot = grip_at(e, pos, r, t);
        for (grip, c) in grips(e, r, t) {
            if hot == Some(grip) {
                p.circle_filled(c, 9.0, pal.selection.gamma_multiply(0.24));
            }
            match grip {
                Grip::Point(i) => {
                    let attached = is_connector(e)
                        && ((i == 0 && attached_id(e, true).is_some())
                            || (i + 1 == points(e).len() && attached_id(e, false).is_some()));
                    let fill = if attached { pal.selection } else { pal.canvas };
                    p.circle(c, 5.0, fill, Stroke::new(1.5, pal.selection));
                }
                Grip::Segment(_) => {
                    p.circle(c, 3.8, pal.selection.gamma_multiply(0.45), Stroke::new(1.0, pal.selection));
                }
            }
        }
    }

    /// Elements the eraser removes when it touches `i`: the whole component, never just a stub.
    pub fn erase_unit(t: &Tab, i: usize) -> Vec<usize> {
        with_group(t, i)
    }
}
