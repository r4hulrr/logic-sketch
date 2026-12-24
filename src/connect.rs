//! Pins, connection targets and the per-element metadata behind them.
//!
//! Everything Logic Sketch adds to the Excalidraw format lives under
//! `customData.logicSketch`, which Excalidraw preserves and ignores:
//!
//! * `pin: {name, end}` on a component's stub line: which end is the connectable tip.
//! * `start` / `end` on an arrow or line: `{pin, tip}` or `{wire, at}`, the attachment.
//! * `startAuto` / `endAuto`: an elbow end whose side of the shape is chosen automatically.
//! * `manual`: an elbow path the user bent by hand, so it is kept instead of re-routed.

use crate::{bindings, paint::*, scene::*};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn meta<'a>(e: &'a Value, key: &str) -> &'a Value {
    &e["customData"]["logicSketch"][key]
}

pub fn set_meta(e: &mut Value, key: &str, v: Value) {
    if v.is_null() {
        if let Some(m) = e
            .get_mut("customData")
            .and_then(|c| c.get_mut("logicSketch"))
            .and_then(Value::as_object_mut)
        {
            m.remove(key);
        }
        return;
    }
    if !e["customData"].is_object() {
        e["customData"] = json!({});
    }
    if !e["customData"]["logicSketch"].is_object() {
        e["customData"]["logicSketch"] = json!({});
    }
    e["customData"]["logicSketch"][key] = v;
}

pub fn end_key(is_start: bool) -> &'static str {
    if is_start { "start" } else { "end" }
}

fn auto_key(is_start: bool) -> &'static str {
    if is_start { "startAuto" } else { "endAuto" }
}

pub fn binding_key(is_start: bool) -> &'static str {
    if is_start { "startBinding" } else { "endBinding" }
}

pub fn head_key(is_start: bool) -> &'static str {
    if is_start { "startArrowhead" } else { "endArrowhead" }
}

pub fn is_auto(e: &Value, is_start: bool) -> bool {
    meta(e, auto_key(is_start)) == true
}

fn closed_line(e: &Value) -> bool {
    kind(e) == "line" && is_closed_polyline(&points(e))
}

/// Arrows and open lines: anything whose ends can be attached to something.
pub fn is_connector(e: &Value) -> bool {
    kind(e) == "arrow" || (kind(e) == "line" && !closed_line(e))
}

/// Whether a selected element is edited through its points rather than a resize box.
pub fn edits_points(e: &Value) -> bool {
    is_connector(e) || (kind(e) == "line" && e["points"].as_array().is_some_and(|p| p.len() <= 9))
}

/// ID of whatever the given end is attached to: a shape, a pin's stub, or another wire.
pub fn attached_id(e: &Value, is_start: bool) -> Option<&str> {
    let m = meta(e, end_key(is_start));
    m["pin"]
        .as_str()
        .or_else(|| m["wire"].as_str())
        .or_else(|| e[binding_key(is_start)]["elementId"].as_str())
}

pub fn is_attached(e: &Value) -> bool {
    attached_id(e, true).is_some() || attached_id(e, false).is_some()
}

pub fn index_by_id(t: &Tab) -> HashMap<String, usize> {
    t.elems()
        .iter()
        .enumerate()
        .filter(|(_, e)| visible(e))
        .filter_map(|(i, e)| Some((e["id"].as_str()?.to_owned(), i)))
        .collect()
}

// ---------- Pins ----------

#[derive(Clone, Debug)]
pub struct Pin {
    pub elem: usize,
    /// Which of the stub's two points is the connectable tip.
    pub tip: usize,
    pub pos: Pos2,
    /// Unit vector pointing away from the component.
    pub dir: Vec2,
    pub name: Option<String>,
}

fn stub_ends(e: &Value) -> Option<[Pos2; 2]> {
    if kind(e) != "line" || !visible(e) || e["points"].as_array()?.len() != 2 {
        return None;
    }
    if meta(e, "pin").is_null() && innermost_group(e).is_none() {
        return None;
    }
    let p = points(e);
    let (a, b) = (*p.first()?, *p.get(1)?);
    let c = a.lerp(b, 0.5);
    let ang = num(e, "angle", 0.0);
    Some([rotate(a, c, ang), rotate(b, c, ang)])
}

fn innermost_group(e: &Value) -> Option<&str> {
    e["groupIds"].as_array()?.first()?.as_str()
}

fn make_pin(e: &Value, elem: usize, ends: [Pos2; 2], tip: usize) -> Pin {
    let d = ends[tip] - ends[1 - tip];
    Pin {
        elem,
        tip,
        pos: ends[tip],
        dir: if d.length_sq() > 1e-6 { d.normalized() } else { Vec2::X },
        name: meta(e, "pin")["name"].as_str().filter(|s| !s.is_empty()).map(String::from),
    }
}

/// Resolves the pin on element `idx`. Drawings made before pins were tagged still work: in a
/// group, a two-point line with exactly one end touching the body is a stub, its free end a pin.
fn pin_of(t: &Tab, idx: usize, members: &dyn Fn() -> Vec<usize>) -> Option<Pin> {
    let e = &t.elems()[idx];
    let ends = stub_ends(e)?;
    if let Some(tip) = meta(e, "pin")["end"].as_u64() {
        return Some(make_pin(e, idx, ends, (tip as usize).min(1)));
    }
    let tol = (ends[0].distance(ends[1]) * 0.3).max(1.5);
    let mut touch = [false; 2];
    for m in members() {
        let o = &t.elems()[m];
        if m == idx || matches!(kind(o), "text" | "arrow" | "freedraw" | "frame") {
            continue;
        }
        let mut poly = outline(o);
        if kind(o) != "line" && poly.len() > 2 {
            poly.push(poly[0]);
        }
        for (k, p) in ends.iter().enumerate() {
            touch[k] |= poly.windows(2).any(|w| seg_distance(*p, w[0], w[1]) <= tol);
        }
    }
    match touch {
        [true, false] => Some(make_pin(e, idx, ends, 1)),
        [false, true] => Some(make_pin(e, idx, ends, 0)),
        _ => None,
    }
}

fn groups(t: &Tab) -> HashMap<&str, Vec<usize>> {
    let mut map: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in t.elems().iter().enumerate() {
        if visible(e) {
            if let Some(g) = innermost_group(e) {
                map.entry(g).or_default().push(i);
            }
        }
    }
    map
}

/// Elements belonging to the same component (innermost group) as `idx`.
pub fn component_members(t: &Tab, idx: usize) -> Vec<usize> {
    match innermost_group(&t.elems()[idx]) {
        None => vec![idx],
        Some(g) => (0..t.elems().len())
            .filter(|&i| visible(&t.elems()[i]) && innermost_group(&t.elems()[i]) == Some(g))
            .collect(),
    }
}

/// Every pin whose tip lies in `view`.
pub fn pins_in(t: &Tab, view: Rect) -> Vec<Pin> {
    let groups = groups(t);
    (0..t.elems().len())
        .filter(|&i| {
            stub_ends(&t.elems()[i]).is_some_and(|p| view.contains(p[0]) || view.contains(p[1]))
        })
        .filter_map(|i| {
            pin_of(t, i, &|| {
                innermost_group(&t.elems()[i])
                    .and_then(|g| groups.get(g).cloned())
                    .unwrap_or_default()
            })
        })
        .collect()
}

pub fn component_pins(t: &Tab, idx: usize) -> Vec<Pin> {
    let members = component_members(t, idx);
    members.iter().filter_map(|&i| pin_of(t, i, &|| members.clone())).collect()
}

pub fn pin_by_id(t: &Tab, idx: usize, tip: usize) -> Option<Pin> {
    let e = &t.elems()[idx];
    Some(make_pin(e, idx, stub_ends(e)?, tip.min(1)))
}

/// Nearest pin within `radius` world units of `p`.
pub fn find_pin(t: &Tab, p: Pos2, radius: f32) -> Option<Pin> {
    t.elems()
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e["locked"] != true
                && stub_ends(e).is_some_and(|q| q.iter().any(|q| q.distance(p) <= radius))
        })
        .filter_map(|(i, _)| pin_of(t, i, &|| component_members(t, i)))
        .filter(|pin| pin.pos.distance(p) <= radius)
        .min_by(|a, b| a.pos.distance_sq(p).total_cmp(&b.pos.distance_sq(p)))
}

// ---------- Connection targets ----------

#[derive(Clone, Debug)]
pub enum Target {
    Pin(Pin),
    Shape {
        idx: usize,
        /// Exact spot on the outline (normalized), when snapped to a side or forced with Alt.
        fixed: Option<[f32; 2]>,
    },
    Wire {
        idx: usize,
        at: Pos2,
    },
}

pub const SIDES: [[f32; 2]; 4] = [[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]];

/// Midpoints of a shape's four sides, as offered by the arrow tools.
pub fn side_anchors(shape: &Value) -> [(Pos2, [f32; 2]); 4] {
    SIDES.map(|fp| (bindings::anchor_from_fixed_point(shape, fp, 0.0).2, fp))
}

/// What an arrow end at `p` should attach to. `other` is the opposite end's position,
/// `ignore` the arrow itself, and `alt` pins the end to the exact spot on the outline.
pub fn find_target(t: &Tab, p: Pos2, ignore: usize, other: Option<Pos2>, alt: bool) -> Option<Target> {
    let px = 1.0 / t.zoom;
    let other_pin = |pin: &Pin| other.is_some_and(|o| o.distance(pin.pos) < 0.5);
    if let Some(pin) = find_pin(t, p, (15.0 * px).clamp(6.0, 30.0)) {
        if !other_pin(&pin) {
            return Some(Target::Pin(pin));
        }
    }

    let own_id = t.elems().get(ignore).and_then(|e| e["id"].as_str());
    let near_wire = || {
        let mut best: Option<(f32, usize, Pos2)> = None;
        for (i, e) in t.elems().iter().enumerate() {
            if i == ignore
                || !visible(e)
                || e["locked"] == true
                || !matches!(kind(e), "arrow" | "line")
                || !is_connector(e)
                || innermost_group(e).is_some()
                // Never let two wires hang off each other.
                || [true, false].iter().any(|s| {
                    own_id.is_some() && meta(e, end_key(*s))["wire"].as_str() == own_id
                })
            {
                continue;
            }
            let (at, d) = closest_on_path(&outline(e), p);
            if d <= 9.0 * px && best.is_none_or(|b| d < b.0) {
                best = Some((d, i, at));
            }
        }
        best.map(|(_, idx, at)| Target::Wire { idx, at })
    };

    if let Some(idx) = bindings::find_bind_target(t, p, Some(ignore)) {
        let shape = &t.elems()[idx];
        let pins = component_pins(t, idx);
        if !pins.is_empty() && !alt {
            // Anywhere on a component means its nearest pin.
            return pins
                .into_iter()
                .filter(|pin| !other_pin(pin))
                .min_by(|a, b| a.pos.distance_sq(p).total_cmp(&b.pos.distance_sq(p)))
                .map(Target::Pin);
        }
        let (_, _, edge) = bindings::closest_on_perimeter(shape, p);
        let deep_inside = edge > (18.0 * px).clamp(10.0, 32.0) && hit(shape, p, 0.0);
        if deep_inside {
            if let Some(w) = near_wire() {
                return Some(w);
            }
            // Drawing between two spots inside a big container is not a connection to it.
            if other.is_some_and(|o| hit(shape, o, 0.0)) {
                return None;
            }
        }
        let snap = side_anchors(shape)
            .into_iter()
            .find(|(q, _)| q.distance(p) <= 12.0 * px)
            .map(|(_, fp)| fp);
        let fixed = if alt { Some(bindings::fixed_point_from_world(shape, p, false)) } else { snap };
        return Some(Target::Shape { idx, fixed });
    }
    near_wire()
}

/// Attaches (or with `None` detaches) one end of connector `idx`.
pub fn attach(t: &mut Tab, idx: usize, is_start: bool, target: Option<&Target>, cursor: Pos2, other: Pos2) {
    let (shape, link) = match target {
        Some(Target::Shape { idx, .. }) => (Some(*idx), Value::Null),
        Some(Target::Pin(pin)) => (
            None,
            json!({"pin": t.elems()[pin.elem]["id"], "tip": pin.tip}),
        ),
        Some(Target::Wire { idx, at }) => {
            (None, json!({"wire": t.elems()[*idx]["id"], "at": [at.x, at.y]}))
        }
        None => (None, Value::Null),
    };
    set_meta(&mut t.elems_mut()[idx], end_key(is_start), link);
    let fixed = match target {
        Some(Target::Shape { fixed, .. }) => *fixed,
        _ => None,
    };
    bindings::set_endpoint_binding(t, idx, is_start, shape, cursor, other, false);
    let mut auto = false;
    if let Some(s) = shape {
        let elbowed = t.elems()[idx]["elbowed"] == true;
        if let Some(fp) = fixed {
            let b = &mut t.elems_mut()[idx][binding_key(is_start)];
            b["fixedPoint"] = json!(fp);
            b["focus"] = json!(0.0);
        } else if elbowed {
            // Dropped in the middle of the shape: let the router pick the best side.
            let sh = &t.elems()[s];
            let r = box_of(sh);
            let (_, _, edge) = bindings::closest_on_perimeter(sh, cursor);
            auto = hit(sh, cursor, 0.0) && edge > r.width().min(r.height()) * 0.25;
        }
    }
    set_meta(
        &mut t.elems_mut()[idx],
        auto_key(is_start),
        if auto { json!(true) } else { Value::Null },
    );
}

/// The spot highlighted while hovering a target.
pub fn target_point(t: &Tab, target: &Target) -> Option<Pos2> {
    match target {
        Target::Pin(p) => Some(p.pos),
        Target::Wire { at, .. } => Some(*at),
        Target::Shape { idx, fixed } => {
            fixed.map(|fp| bindings::anchor_from_fixed_point(&t.elems()[*idx], fp, 0.0).2)
        }
    }
}

/// Closest point on an open polyline, with its distance.
pub fn closest_on_path(path: &[Pos2], p: Pos2) -> (Pos2, f32) {
    let mut best = (path.first().copied().unwrap_or(p), f32::INFINITY);
    for w in path.windows(2) {
        let d = w[1] - w[0];
        let k = ((p - w[0]).dot(d) / d.length_sq().max(1e-4)).clamp(0.0, 1.0);
        let q = w[0] + d * k;
        if q.distance(p) < best.1 {
            best = (q, q.distance(p));
        }
    }
    best
}

/// Joins to another wire that should carry a schematic junction dot (ends without an arrowhead).
pub fn junctions(e: &Value) -> Vec<Pos2> {
    if !matches!(kind(e), "arrow" | "line") {
        return vec![];
    }
    let joined = |s: bool| meta(e, end_key(s))["wire"].is_string() && e[head_key(s)].is_null();
    if !joined(true) && !joined(false) {
        return vec![];
    }
    let pts = points(e);
    let mut out = vec![];
    if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
        if joined(true) {
            out.push(*a);
        }
        if joined(false) {
            out.push(*b);
        }
    }
    out
}

/// Segments of elbow connectors on other nets than `idx`, which it should not run along.
/// Connectors sharing a pin, a shape or a junction with it may overlap: they are one net.
pub fn other_wires(t: &Tab, idx: usize, skip: &std::collections::HashSet<usize>) -> Vec<Rect> {
    let e = &t.elems()[idx];
    let own = [e["id"].as_str(), attached_id(e, true), attached_id(e, false)];
    let mut out = vec![];
    for (i, o) in t.elems().iter().enumerate() {
        if i == idx || o["elbowed"] != true || !visible(o) || skip.contains(&i) {
            continue;
        }
        let theirs = [o["id"].as_str(), attached_id(o, true), attached_id(o, false)];
        if own.iter().flatten().any(|a| theirs.iter().flatten().any(|b| a == b)) {
            continue;
        }
        out.extend(points(o).windows(2).map(|w| Rect::from_two_pos(w[0], w[1])));
    }
    out
}

/// Bounding boxes the elbow router must go around. Components count as one box including stubs.
pub fn obstacles(t: &Tab) -> Vec<Rect> {
    let mut out = vec![];
    let mut in_component = std::collections::HashSet::new();
    for members in groups(t).values() {
        if !members.iter().any(|&i| pin_of(t, i, &|| members.clone()).is_some()) {
            continue;
        }
        let area = members
            .iter()
            .filter(|&&i| kind(&t.elems()[i]) != "text")
            .map(|&i| Rect::from_points(&outline(&t.elems()[i])))
            .reduce(|a, b| a.union(b));
        out.extend(area);
        in_component.extend(members.iter().copied());
    }
    for (i, e) in t.elems().iter().enumerate() {
        if !in_component.contains(&i)
            && visible(e)
            && e["locked"] != true
            && (matches!(kind(e), "rectangle" | "diamond" | "ellipse" | "image") || closed_line(e))
        {
            out.push(Rect::from_points(&outline(e)));
        }
    }
    out
}
