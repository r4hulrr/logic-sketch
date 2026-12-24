use crate::{
    connect::{self, *},
    paint::{hit, is_closed_polyline, outline},
    route,
    scene::*,
    transform::world_box,
};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_GAP: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    Up,
    Down,
    Left,
    Right,
}

impl Heading {
    pub fn vec(self) -> Vec2 {
        match self {
            Heading::Up => vec2(0.0, -1.0),
            Heading::Down => vec2(0.0, 1.0),
            Heading::Left => vec2(-1.0, 0.0),
            Heading::Right => vec2(1.0, 0.0),
        }
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Heading::Left | Heading::Right)
    }

    pub fn opposite(self) -> Self {
        match self {
            Heading::Up => Heading::Down,
            Heading::Down => Heading::Up,
            Heading::Left => Heading::Right,
            Heading::Right => Heading::Left,
        }
    }

    pub fn from_vec(v: Vec2) -> Self {
        if v.x.abs() >= v.y.abs() {
            if v.x >= 0.0 {
                Heading::Right
            } else {
                Heading::Left
            }
        } else if v.y >= 0.0 {
            Heading::Down
        } else {
            Heading::Up
        }
    }
}

pub fn bindable(e: &Value) -> bool {
    if !visible(e) {
        return false;
    }
    if matches!(kind(e), "rectangle" | "diamond" | "ellipse" | "image") {
        return true;
    }
    // Labels inside a group belong to the component; arrows must never grab them.
    if kind(e) == "text" {
        return e["groupIds"].as_array().is_none_or(|g| g.is_empty());
    }
    kind(e) == "line" && is_closed_polyline(&points(e))
}

/// Finds the best bindable shape near `pos` (works for rectangles, diamonds, ellipses,
/// closed logic-gate polygons, images, and text).
pub fn find_bind_target(t: &Tab, pos: Pos2, ignore: Option<usize>) -> Option<usize> {
    let margin = (18.0 / t.zoom).clamp(10.0, 32.0);
    // Prefer topmost hit shape; if multiple shapes overlap, pick the one whose perimeter is closest
    // unless one is strictly smaller/nested on top.
    let mut best: Option<(usize, f32)> = None;
    for (n, e) in t.elems().iter().enumerate().rev() {
        if ignore == Some(n) || !bindable(e) || !e["containerId"].is_null() {
            continue;
        }
        if hit(e, pos, margin) {
            let (_, _, dist) = closest_on_perimeter(e, pos);
            // Immediate preference for topmost shape if pointer is inside or right on its edge
            if best.is_none() {
                best = Some((n, dist));
                if dist <= margin * 0.75 {
                    break;
                }
            } else if let Some((_, best_d)) = best {
                if dist + 4.0 < best_d {
                    best = Some((n, dist));
                }
            }
        }
    }
    best.map(|(n, _)| n)
}

pub fn shape_center(shape: &Value) -> Pos2 {
    if kind(shape) == "line" {
        let pts = points(shape);
        if !pts.is_empty() {
            return Rect::from_points(&pts).center();
        }
    }
    box_of(shape).center()
}

/// Exact ray-to-perimeter intersection for ANY bindable shape (rotated rounded rectangles,
/// sharp rectangles, rounded/sharp diamonds, ellipses, closed logic-gate polygons, text, images).
/// Returns `(boundary_point, outward_unit_normal)`.
pub fn ray_hit_perimeter(shape: &Value, origin: Pos2, toward: Pos2) -> (Pos2, Vec2) {
    let center = shape_center(shape);
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let dir_raw = toward - origin;
    let dir = if dir_raw.length_sq() < 1e-6 {
        Vec2::X
    } else {
        dir_raw.normalized()
    };

    if kind(shape) == "ellipse" {
        let rx = (r.width() * 0.5).max(0.5);
        let ry = (r.height() * 0.5).max(0.5);
        let rot_inv = emath::Rot2::from_angle(-a);
        let rot_fwd = emath::Rot2::from_angle(a);
        let lo = rot_inv * (origin - center);
        let ld = rot_inv * dir;
        let qa = (ld.x / rx).powi(2) + (ld.y / ry).powi(2);
        let qb = 2.0 * (lo.x * ld.x / (rx * rx) + lo.y * ld.y / (ry * ry));
        let qc = (lo.x / rx).powi(2) + (lo.y / ry).powi(2) - 1.0;
        let disc = (qb * qb - 4.0 * qa * qc).max(0.0);
        let t = if qa > 1e-8 {
            (-qb + disc.sqrt()) / (2.0 * qa)
        } else {
            0.0
        };
        let lp = if t > 0.0 {
            lo + ld * t
        } else {
            // Fallback from center along ld
            let n = vec2(ld.x / rx, ld.y / ry);
            let s = 1.0 / n.length().max(1e-6);
            ld * s
        };
        let ln = vec2(lp.x / (rx * rx), lp.y / (ry * ry));
        let normal = if ln.length_sq() > 1e-9 {
            (rot_fwd * ln).normalized()
        } else {
            dir
        };
        return (center + rot_fwd * lp, normal);
    }

    let poly = outline(shape);
    if poly.len() < 2 {
        return (center, dir);
    }

    let mut best_t = -1.0_f32;
    let mut best_pt = center;
    let mut best_n = dir;

    let n = poly.len();
    for i in 0..n {
        let p0 = poly[i];
        let p1 = poly[(i + 1) % n];
        let edge = p1 - p0;
        if edge.length_sq() < 1e-6 {
            continue;
        }
        // Solve origin + t * dir = p0 + u * edge
        let denom = dir.x * edge.y - dir.y * edge.x;
        if denom.abs() < 1e-7 {
            continue;
        }
        let diff = p0 - origin;
        let t = (diff.x * edge.y - diff.y * edge.x) / denom;
        let u = (diff.x * dir.y - diff.y * dir.x) / denom;
        if t > 0.0 && (-1e-4..=1.0 + 1e-4).contains(&u) && t > best_t {
            best_t = t;
            best_pt = origin + dir * t;
            let mut en = vec2(edge.y, -edge.x).normalized();
            if en.dot(dir) < 0.0 {
                en = -en;
            }
            best_n = en;
        }
    }

    if best_t > 0.0 {
        (best_pt, best_n)
    } else {
        // Fallback: closest point on perimeter along ray from center
        let (pt, norm, _) = closest_on_perimeter(shape, toward);
        (pt, norm)
    }
}

/// Finds the exact closest point on the rotated perimeter of ANY bindable shape.
/// Returns `(perimeter_point, outward_unit_normal, distance)`.
pub fn closest_on_perimeter(shape: &Value, p: Pos2) -> (Pos2, Vec2, f32) {
    let center = shape_center(shape);
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);

    if kind(shape) == "ellipse" {
        let rx = (r.width() * 0.5).max(0.5);
        let ry = (r.height() * 0.5).max(0.5);
        let rot_inv = emath::Rot2::from_angle(-a);
        let rot_fwd = emath::Rot2::from_angle(a);
        let lp = rot_inv * (p - center);
        // Sample 64 angles and refine around the best angle with golden-section search.
        let mut best_ang = lp.y.atan2(lp.x);
        let mut best_d2 = f32::INFINITY;
        for k in 0..64 {
            let ang = k as f32 * std::f32::consts::TAU / 64.0;
            let ep = vec2(ang.cos() * rx, ang.sin() * ry);
            let d2 = (ep - lp).length_sq();
            if d2 < best_d2 {
                best_d2 = d2;
                best_ang = ang;
            }
        }
        let mut step = std::f32::consts::TAU / 64.0;
        for _ in 0..6 {
            for delta in [-step, step] {
                let ang = best_ang + delta;
                let ep = vec2(ang.cos() * rx, ang.sin() * ry);
                let d2 = (ep - lp).length_sq();
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_ang = ang;
                }
            }
            step *= 0.5;
        }
        let ep = vec2(best_ang.cos() * rx, best_ang.sin() * ry);
        let ln = vec2(ep.x / (rx * rx), ep.y / (ry * ry));
        let normal = if ln.length_sq() > 1e-9 {
            (rot_fwd * ln).normalized()
        } else {
            Vec2::X
        };
        let wp = center + rot_fwd * ep;
        return (wp, normal, wp.distance(p));
    }

    let poly = outline(shape);
    if poly.len() < 2 {
        return (center, Vec2::X, center.distance(p));
    }

    let mut best_d2 = f32::INFINITY;
    let mut best_pt = poly[0];
    let mut best_n = Vec2::X;
    let n = poly.len();

    for i in 0..n {
        let p0 = poly[i];
        let p1 = poly[(i + 1) % n];
        let edge = p1 - p0;
        let len2 = edge.length_sq();
        if len2 < 1e-6 {
            continue;
        }
        let t = ((p - p0).dot(edge) / len2).clamp(0.0, 1.0);
        let proj = p0 + edge * t;
        let d2 = proj.distance_sq(p);
        if d2 < best_d2 {
            best_d2 = d2;
            best_pt = proj;
            let mut en = vec2(edge.y, -edge.x).normalized();
            let from_c = proj - center;
            if from_c.length_sq() > 1e-4 && en.dot(from_c) < 0.0 {
                en = -en;
            }
            best_n = en;
        }
    }

    (best_pt, best_n, best_d2.sqrt())
}

/// Computes the anchor point on `shape`'s exact perimeter facing `toward` with optional Excalidraw `focus`.
pub fn anchor_with_focus(shape: &Value, toward: Pos2, focus: f32, gap: f32) -> (Pos2, Vec2) {
    let center = shape_center(shape);
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let diff = toward - center;
    let dir = if diff.length_sq() < 1e-4 {
        Vec2::X
    } else {
        diff.normalized()
    };

    if focus.abs() < 0.02 {
        let (hit_pt, normal) = ray_hit_perimeter(shape, center, toward);
        return (hit_pt + dir * gap, normal);
    }

    let (edge_mid, _) = ray_hit_perimeter(shape, center, toward);
    let perp = vec2(-dir.y, dir.x);
    let rot_inv = emath::Rot2::from_angle(-a);
    let local_perp = rot_inv * perp;
    let hw = (r.width() * 0.5).max(1.0);
    let hh = (r.height() * 0.5).max(1.0);
    let half_perp = local_perp.x.abs() * hw + local_perp.y.abs() * hh;
    let shifted = edge_mid + perp * (focus.clamp(-0.92, 0.92) * half_perp * 0.85);
    let (hit_pt, normal) = ray_hit_perimeter(shape, center, shifted);
    let out_dir = hit_pt - center;
    let step_dir = if out_dir.length_sq() > 1e-4 {
        out_dir.normalized()
    } else {
        dir
    };
    (hit_pt + step_dir * gap, normal)
}

/// Public convenience wrapper (`focus = 0.0`), used by tests.
#[cfg(test)]
pub fn anchor(shape: &Value, toward: Pos2, gap: f32) -> Pos2 {
    anchor_with_focus(shape, toward, 0.0, gap).0
}

/// Computes Excalidraw `focus` (-0.92..=0.92) from where the user placed/dragged `cursor` on `shape`.
/// Snaps cleanly to 0.0 when near the center axis so standard center-to-center arrows feel effortless.
pub fn compute_focus(shape: &Value, cursor: Pos2, other_pt: Pos2) -> f32 {
    let center = shape_center(shape);
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let diff = other_pt - center;
    if diff.length_sq() < 4.0 {
        return 0.0;
    }
    let dir = diff.normalized();
    let perp = vec2(-dir.y, dir.x);
    let rot_inv = emath::Rot2::from_angle(-a);
    let local_perp = rot_inv * perp;
    let hw = (r.width() * 0.5).max(1.0);
    let hh = (r.height() * 0.5).max(1.0);
    let half_perp = (local_perp.x.abs() * hw + local_perp.y.abs() * hh).max(1.0);

    // Project cursor onto perimeter first so slightly outside drops measure cleanly.
    let (perim_pt, _, _) = closest_on_perimeter(shape, cursor);
    let lat = (perim_pt - center).dot(perp);
    let raw = (lat / (half_perp * 0.85)).clamp(-0.92, 0.92);
    if raw.abs() < 0.16 {
        0.0
    } else {
        raw
    }
}

/// Converts a world cursor point into Excalidraw's normalized `fixedPoint: [fx, fy]` in [0..1, 0..1].
/// Magnets cleanly to cardinal midpoints (0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5) when close or requested.
pub fn fixed_point_from_world(shape: &Value, cursor: Pos2, snap_cardinal_strong: bool) -> [f32; 2] {
    let (perim_pt, _, _) = closest_on_perimeter(shape, cursor);
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let local = rotate(perim_pt, r.center(), -a);
    let mut fx = ((local.x - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0);
    let mut fy = ((local.y - r.top()) / r.height().max(1.0)).clamp(0.0, 1.0);

    let cardinals = [[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]];
    let thresh = if snap_cardinal_strong { 0.24 } else { 0.12 };
    let mut best_d = thresh;
    for [cx, cy] in cardinals {
        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        if d < best_d {
            best_d = d;
            fx = cx;
            fy = cy;
        }
    }
    [fx, fy]
}

/// Resolves an Excalidraw `fixedPoint: [fx, fy]` on `shape` into `(anchor_with_gap, outward_normal, perimeter_pt)`.
pub fn anchor_from_fixed_point(shape: &Value, fp: [f32; 2], gap: f32) -> (Pos2, Vec2, Pos2) {
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let local = pos2(
        r.left() + fp[0].clamp(0.0, 1.0) * r.width(),
        r.top() + fp[1].clamp(0.0, 1.0) * r.height(),
    );
    let world_raw = rotate(local, r.center(), a);
    let (perim_pt, mut normal, _) = closest_on_perimeter(shape, world_raw);
    // Side anchors face straight out, also on the corner of a diamond.
    if connect::SIDES.iter().any(|s| (s[0] - fp[0]).abs() + (s[1] - fp[1]).abs() < 0.001) {
        normal = rotate(pos2(fp[0] - 0.5, fp[1] - 0.5) * 2.0, Pos2::ZERO, a).to_vec2();
    }
    (perim_pt + normal * gap, normal, perim_pt)
}

fn read_fixed_point(binding: &Value) -> Option<[f32; 2]> {
    let arr = binding["fixedPoint"].as_array()?;
    if arr.len() >= 2 {
        Some([arr[0].as_f64()? as f32, arr[1].as_f64()? as f32])
    } else {
        None
    }
}

/// Returns `(arrow_endpoint, target_point_on_shape)` for drawing Excalidraw's subtle dashed
/// binding tether indicator when a bound arrow is selected.
pub fn binding_tether(t: &Tab, arrow_idx: usize, is_start: bool) -> Option<(Pos2, Pos2)> {
    let e = t.elems().get(arrow_idx)?;
    if !is_connector(e) {
        return None;
    }
    let binding = &e[binding_key(is_start)];
    let target_id = binding["elementId"].as_str()?;
    let target = t
        .elems()
        .iter()
        .find(|el| visible(el) && el["id"].as_str() == Some(target_id))?;
    let pts = points(e);
    if pts.len() < 2 {
        return None;
    }
    let ep = if is_start { pts[0] } else { *pts.last()? };
    if let Some(fp) = read_fixed_point(binding) {
        let (_, _, perim_pt) = anchor_from_fixed_point(target, fp, 0.0);
        return Some((ep, perim_pt));
    }
    let focus = binding["focus"].as_f64().unwrap_or(0.0) as f32;
    if focus.abs() >= 0.02 {
        let other = if is_start { *pts.last()? } else { pts[0] };
        let (perim_pt, _) = anchor_with_focus(target, other, focus, 0.0);
        return Some((ep, perim_pt));
    }
    None
}

fn remove_arrow_ref_from_shape(t: &mut Tab, shape_id: &str, arrow_id: &str) {
    for el in t.elems_mut().iter_mut() {
        if el["id"].as_str() == Some(shape_id) {
            if let Some(arr) = el["boundElements"].as_array_mut() {
                arr.retain(|r| r["id"].as_str() != Some(arrow_id));
            }
            touch(el);
            break;
        }
    }
}

fn ensure_arrow_ref_on_shape(t: &mut Tab, shape_idx: usize, arrow_id: &str) {
    let e = &mut t.elems_mut()[shape_idx];
    if !e["boundElements"].is_array() {
        e["boundElements"] = json!([]);
    }
    let refs = e["boundElements"].as_array_mut().unwrap();
    if !refs.iter().any(|r| r["id"].as_str() == Some(arrow_id)) {
        refs.push(json!({"type": "arrow", "id": arrow_id}));
        touch(e);
    }
}

/// Cleanly sets or clears one binding (`startBinding` or `endBinding`) on an arrow,
/// keeping every shape's `boundElements` list in sync.
pub fn set_endpoint_binding(
    t: &mut Tab,
    arrow_idx: usize,
    is_start: bool,
    target_idx: Option<usize>,
    cursor: Pos2,
    other_pt: Pos2,
    force_fixed: bool,
) {
    let key = if is_start { "startBinding" } else { "endBinding" };
    let arrow_id = match t.elems()[arrow_idx]["id"].as_str() {
        Some(s) => s.to_owned(),
        None => return,
    };
    let old_target = t.elems()[arrow_idx][key]["elementId"]
        .as_str()
        .map(String::from);
    let elbowed = t.elems()[arrow_idx]["elbowed"] == true;

    let new_target_id = target_idx.and_then(|n| t.elems()[n]["id"].as_str().map(String::from));

    if old_target != new_target_id {
        if let Some(ref old_id) = old_target {
            // Only remove arrow ref if the other end isn't also bound to the same shape.
            let other_key = if is_start { "endBinding" } else { "startBinding" };
            let other_same = t.elems()[arrow_idx][other_key]["elementId"].as_str()
                == Some(old_id.as_str());
            if !other_same {
                remove_arrow_ref_from_shape(t, old_id, &arrow_id);
            }
        }
    }

    if let (Some(n), Some(tid)) = (target_idx, new_target_id) {
        let shape = t.elems()[n].clone();
        let binding_val = if force_fixed || elbowed {
            let fp = fixed_point_from_world(&shape, cursor, elbowed);
            json!({
                "elementId": tid,
                "focus": 0.0,
                "gap": DEFAULT_GAP,
                "fixedPoint": [fp[0], fp[1]]
            })
        } else {
            let focus = compute_focus(&shape, cursor, other_pt);
            json!({
                "elementId": tid,
                "focus": focus,
                "gap": DEFAULT_GAP,
                "fixedPoint": Value::Null
            })
        };
        t.elems_mut()[arrow_idx][key] = binding_val;
        ensure_arrow_ref_on_shape(t, n, &arrow_id);
    } else {
        t.elems_mut()[arrow_idx][key] = Value::Null;
    }
}

/// Prepares a set of elements for being moved together, so connections survive the move:
/// connectors between two moving things travel along, connectors that also hold on to something
/// stationary stay attached and stretch, and connectors moved on their own let go.
pub fn prepare_move(t: &mut Tab, moving: &mut Vec<usize>) {
    let ids: HashSet<String> = moving
        .iter()
        .filter_map(|&i| t.elems()[i]["id"].as_str().map(String::from))
        .collect();
    let only_connectors = moving.iter().all(|&i| {
        is_connector(&t.elems()[i]) || t.elems()[i]["containerId"].is_string()
    });
    let mut dropped: HashSet<String> = HashSet::new();
    for i in 0..t.elems().len() {
        let e = &t.elems()[i];
        if !visible(e) || !is_connector(e) || !is_attached(e) {
            continue;
        }
        // Some(true) = attached to something moving, Some(false) = to something stationary.
        let ends = [true, false].map(|s| attached_id(e, s).map(|id| ids.contains(id)));
        let selected = moving.contains(&i);
        if ends == [Some(true), Some(true)] {
            if !selected {
                moving.push(i);
            }
        } else if selected && ends.contains(&Some(false)) {
            if only_connectors {
                for (is_start, end) in [(true, ends[0]), (false, ends[1])] {
                    if end == Some(false) {
                        connect::attach(t, i, is_start, None, Pos2::ZERO, Pos2::ZERO);
                    }
                }
            } else {
                dropped.extend(e["id"].as_str().map(String::from));
            }
        }
    }
    moving.retain(|&i| {
        let e = &t.elems()[i];
        let held = |k: &str| e[k].as_str().is_some_and(|id| dropped.contains(id));
        !held("id") && !held("containerId")
    });
}

/// Computes an obstacle-aware 90° orthogonal polyline between `start` and `end`,
/// exiting `start` along `sh` and entering `end` along `eh` (pointing outward from end shape).
pub fn route_elbow_arrow(
    start: Pos2,
    sh: Heading,
    start_box: Option<Rect>,
    end: Pos2,
    eh: Heading,
    end_box: Option<Rect>,
) -> Vec<Pos2> {
    let sv = sh.vec();
    let ev = eh.vec();
    let dist_axis = (end - start).dot(sv);
    let stub = if sh == eh.opposite() && dist_axis > 4.0 {
        (dist_axis * 0.45).clamp(8.0, 26.0)
    } else {
        24.0
    };
    let s1 = start + sv * stub;
    let e1 = end + ev * stub;

    let mut raw: Vec<Pos2> = if sh == eh.opposite() {
        // Opposing headings (e.g. Down -> Up, Right -> Left)
        let in_front = (end - start).dot(sv) > 2.0;
        if in_front {
            if sh.is_horizontal() {
                let mid_x = (start.x + end.x) * 0.5;
                vec![start, pos2(mid_x, start.y), pos2(mid_x, end.y), end]
            } else {
                let mid_y = (start.y + end.y) * 0.5;
                vec![start, pos2(start.x, mid_y), pos2(end.x, mid_y), end]
            }
        } else {
            // Wrapped / passed each other: S-route cleanly outside both shape boxes
            let mut union = Rect::from_two_pos(s1, e1);
            if let Some(sb) = start_box {
                union = union.union(sb.expand(20.0));
            }
            if let Some(eb) = end_box {
                union = union.union(eb.expand(20.0));
            }
            if sh.is_horizontal() {
                let mid_y = if let (Some(sb), Some(eb)) = (start_box, end_box) {
                    if sb.bottom() + 12.0 < eb.top() {
                        (sb.bottom() + eb.top()) * 0.5
                    } else if eb.bottom() + 12.0 < sb.top() {
                        (eb.bottom() + sb.top()) * 0.5
                    } else if (start.y - union.top()).abs() < (union.bottom() - start.y).abs() {
                        union.top()
                    } else {
                        union.bottom()
                    }
                } else {
                    (start.y + end.y) * 0.5
                };
                vec![start, s1, pos2(s1.x, mid_y), pos2(e1.x, mid_y), e1, end]
            } else {
                let mid_x = if let (Some(sb), Some(eb)) = (start_box, end_box) {
                    if sb.right() + 12.0 < eb.left() {
                        (sb.right() + eb.left()) * 0.5
                    } else if eb.right() + 12.0 < sb.left() {
                        (eb.right() + sb.left()) * 0.5
                    } else if (start.x - union.left()).abs() < (union.right() - start.x).abs() {
                        union.left()
                    } else {
                        union.right()
                    }
                } else {
                    (start.x + end.x) * 0.5
                };
                vec![start, s1, pos2(mid_x, s1.y), pos2(mid_x, e1.y), e1, end]
            }
        }
    } else if sh == eh {
        // Same heading (e.g. Right -> Right, Bottom -> Bottom): clean C-bend outside outer extent
        match sh {
            Heading::Right => {
                let x = s1.x.max(e1.x);
                vec![start, pos2(x, start.y), pos2(x, end.y), end]
            }
            Heading::Left => {
                let x = s1.x.min(e1.x);
                vec![start, pos2(x, start.y), pos2(x, end.y), end]
            }
            Heading::Down => {
                let y = s1.y.max(e1.y);
                vec![start, pos2(start.x, y), pos2(end.x, y), end]
            }
            Heading::Up => {
                let y = s1.y.min(e1.y);
                vec![start, pos2(start.x, y), pos2(end.x, y), end]
            }
        }
    } else {
        // Perpendicular headings (e.g. Right -> Up, Down -> Left)
        let corner = if sh.is_horizontal() {
            pos2(end.x, start.y)
        } else {
            pos2(start.x, end.y)
        };
        let s_ok = (corner - start).dot(sv) >= 4.0;
        let e_ok = (corner - end).dot(ev) >= 4.0;
        if s_ok && e_ok {
            vec![start, corner, end]
        } else if sh.is_horizontal() {
            let corner2 = pos2(s1.x, e1.y);
            vec![start, s1, corner2, e1, end]
        } else {
            let corner2 = pos2(e1.x, s1.y);
            vec![start, s1, corner2, e1, end]
        }
    };

    simplify_orthogonal(&mut raw);
    raw
}

fn simplify_orthogonal(pts: &mut Vec<Pos2>) {
    // 1. Drop near-duplicate consecutive vertices
    let mut dedup: Vec<Pos2> = Vec::with_capacity(pts.len());
    for &p in pts.iter() {
        if dedup.last().is_none_or(|prev| prev.distance(p) > 0.75) {
            dedup.push(p);
        }
    }
    // 2. Drop redundant collinear interior vertices
    let mut clean: Vec<Pos2> = Vec::with_capacity(dedup.len());
    for p in dedup {
        while clean.len() >= 2 {
            let a = clean[clean.len() - 2];
            let b = clean[clean.len() - 1];
            let col_x = (a.x - b.x).abs() < 0.75 && (b.x - p.x).abs() < 0.75;
            let col_y = (a.y - b.y).abs() < 0.75 && (b.y - p.y).abs() < 0.75;
            if col_x || col_y {
                clean.pop();
            } else {
                break;
            }
        }
        clean.push(p);
    }
    if clean.len() >= 2 {
        *pts = clean;
    }
}

/// Lookups shared while re-computing one or more connectors.
pub struct Ctx {
    lookup: HashMap<String, usize>,
    obstacles: Vec<Rect>,
    /// Connectors about to be re-routed in the same pass; their current paths are stale.
    pending: HashSet<usize>,
}

impl Ctx {
    pub fn new(t: &Tab) -> Self {
        Self {
            lookup: index_by_id(t),
            obstacles: connect::obstacles(t),
            pending: HashSet::new(),
        }
    }
}

struct EndPoint {
    pos: Pos2,
    normal: Option<Vec2>,
    /// Outline of the attached shape or component, for the fallback router.
    area: Option<Rect>,
}

/// Where one end of connector `idx` is held, or `None` if it is free.
fn resolve_end(t: &Tab, ctx: &Ctx, idx: usize, is_start: bool, aim: Pos2) -> Option<EndPoint> {
    let e = &t.elems()[idx];
    let link = meta(e, end_key(is_start));
    if let Some(id) = link["pin"].as_str() {
        let pin = pin_by_id(t, *ctx.lookup.get(id)?, link["tip"].as_u64().unwrap_or(0) as usize)?;
        return Some(EndPoint { pos: pin.pos, normal: Some(pin.dir), area: None });
    }
    if let Some(id) = link["wire"].as_str() {
        let host = &t.elems()[*ctx.lookup.get(id)?];
        let at = pos2(link["at"][0].as_f64()? as f32, link["at"][1].as_f64()? as f32);
        let (pos, _) = closest_on_path(&outline(host), at);
        return Some(EndPoint { pos, normal: None, area: None });
    }
    let b = &e[binding_key(is_start)];
    let shape = &t.elems()[*ctx.lookup.get(b["elementId"].as_str()?)?];
    let gap = b["gap"].as_f64().unwrap_or(DEFAULT_GAP as f64) as f32;
    let (pos, normal) = if let Some(fp) = read_fixed_point(b) {
        let (p, n, _) = anchor_from_fixed_point(shape, fp, gap);
        (p, n)
    } else {
        let focus = b["focus"].as_f64().unwrap_or(0.0) as f32;
        anchor_with_focus(shape, aim, focus, gap)
    };
    Some(EndPoint { pos, normal: Some(normal), area: Some(box_of(shape)) })
}

/// The point a shape-bound end should face: the next bend, or whatever the other end holds.
fn aim_point(t: &Tab, ctx: &Ctx, idx: usize, for_start: bool, pts: &[Pos2]) -> Pos2 {
    let e = &t.elems()[idx];
    let last = pts.len() - 1;
    if pts.len() >= 3 && e["elbowed"] != true {
        return if for_start { pts[1] } else { pts[last - 1] };
    }
    let other = !for_start;
    let b = &e[binding_key(other)];
    let shape = b["elementId"].as_str().and_then(|id| ctx.lookup.get(id)).map(|&i| &t.elems()[i]);
    match (shape, read_fixed_point(b)) {
        (Some(s), Some(fp)) => anchor_from_fixed_point(s, fp, 0.0).2,
        (Some(s), None) => shape_center(s),
        _ => resolve_end(t, ctx, idx, other, pts[last])
            .map(|p| p.pos)
            .unwrap_or(if other { pts[0] } else { pts[last] }),
    }
}

/// Midpoint of the side of `r` with the most room towards `o`.
fn facing_side(r: Rect, o: Rect) -> Pos2 {
    [
        (r.top() - o.bottom(), r.center_top()),
        (o.left() - r.right(), r.right_center()),
        (o.top() - r.bottom(), r.center_bottom()),
        (r.left() - o.right(), r.left_center()),
    ]
    .into_iter()
    .max_by(|a, b| a.0.total_cmp(&b.0))
    .map_or(r.center(), |s| s.1)
}

/// Re-picks the side for elbow ends that were dropped on a shape's body.
fn choose_auto_sides(t: &mut Tab, ctx: &Ctx, idx: usize, pts: &[Pos2]) {
    for is_start in [true, false] {
        let e = &t.elems()[idx];
        let shape = |s: bool| {
            let id = e[binding_key(s)]["elementId"].as_str()?;
            Some(&t.elems()[*ctx.lookup.get(id)?])
        };
        let (true, Some(own)) = (is_auto(e, is_start), shape(is_start)) else {
            continue;
        };
        let other = shape(!is_start).map(world_box).unwrap_or_else(|| {
            let free = if is_start { pts[pts.len() - 1] } else { pts[0] };
            let p = resolve_end(t, ctx, idx, !is_start, free).map_or(free, |p| p.pos);
            Rect::from_min_max(p, p)
        });
        let fp = fixed_point_from_world(own, facing_side(world_box(own), other), true);
        t.elems_mut()[idx][binding_key(is_start)]["fixedPoint"] = json!(fp);
    }
}

fn route_between(t: &Tab, ctx: &Ctx, idx: usize, s: &EndPoint, e: &EndPoint) -> Vec<Pos2> {
    let (sh, eh) = (s.normal.map(Heading::from_vec), e.normal.map(Heading::from_vec));
    let mut pts = route::route(
        route::End { pos: s.pos, heading: sh },
        route::End { pos: e.pos, heading: eh },
        &ctx.obstacles,
        &connect::other_wires(t, idx, &ctx.pending),
    )
    .unwrap_or_else(|| {
        route_elbow_arrow(
            s.pos,
            sh.unwrap_or_else(|| Heading::from_vec(e.pos - s.pos)),
            s.area,
            e.pos,
            eh.unwrap_or_else(|| Heading::from_vec(s.pos - e.pos)),
            e.area,
        )
    });
    simplify_orthogonal(&mut pts);
    pts
}

/// Moves the ends of a hand-bent elbow path while keeping its bends. Returns `None` when the
/// old shape no longer makes sense, e.g. it would now leave through the attached shape.
fn stretch_manual(old: &[Pos2], s: &EndPoint, e: &EndPoint) -> Option<Vec<Pos2>> {
    let mut p = old.to_vec();
    let n = p.len();
    if n < 3 {
        return None;
    }
    let horizontal = |a: Pos2, b: Pos2| (a.y - b.y).abs() <= (a.x - b.x).abs();
    let (first_h, last_h) = (horizontal(p[0], p[1]), horizontal(p[n - 2], p[n - 1]));
    p[0] = s.pos;
    p[n - 1] = e.pos;
    if n == 3 {
        if first_h == last_h {
            return None;
        }
        p[1] = if first_h { pos2(e.pos.x, s.pos.y) } else { pos2(s.pos.x, e.pos.y) };
    } else {
        if first_h { p[1].y = s.pos.y } else { p[1].x = s.pos.x }
        if last_h { p[n - 2].y = e.pos.y } else { p[n - 2].x = e.pos.x }
    }
    let into = |end: &EndPoint, next: Pos2| end.normal.is_some_and(|v| (next - end.pos).dot(v) < -1.0);
    if into(s, p[1]) || into(e, p[n - 2]) {
        return None;
    }
    Some(p)
}

pub fn update_arrow_geometry(t: &mut Tab, idx: usize) {
    let ctx = Ctx::new(t);
    update_with(t, idx, &ctx);
}

/// Recomputes both ends of a connector from what they are attached to, and re-routes elbows.
pub fn update_with(t: &mut Tab, idx: usize, ctx: &Ctx) {
    let e = &t.elems()[idx];
    if !visible(e) || !is_connector(e) {
        return;
    }
    let mut pts = points(e);
    if pts.len() < 2 {
        return;
    }
    let elbowed = e["elbowed"] == true;
    if elbowed {
        choose_auto_sides(t, ctx, idx, &pts);
    }
    let last = pts.len() - 1;
    let start = resolve_end(t, ctx, idx, true, aim_point(t, ctx, idx, true, &pts));
    let end = resolve_end(t, ctx, idx, false, aim_point(t, ctx, idx, false, &pts));
    let free = |pos| EndPoint { pos, normal: None, area: None };
    let start = start.unwrap_or_else(|| free(pts[0]));
    let end = end.unwrap_or_else(|| free(pts[last]));

    if elbowed {
        let kept = (meta(&t.elems()[idx], "manual") == true)
            .then(|| stretch_manual(&pts, &start, &end))
            .flatten();
        if kept.is_none() {
            set_meta(&mut t.elems_mut()[idx], "manual", Value::Null);
        }
        pts = kept.unwrap_or_else(|| route_between(t, ctx, idx, &start, &end));
    } else {
        pts[0] = start.pos;
        pts[last] = end.pos;
    }
    write_path(t, idx, &pts);
}

/// Drags the unattached end of a hand-bent elbow, keeping its other bends.
pub fn move_free_end(t: &mut Tab, idx: usize, is_start: bool, to: Pos2) {
    let pts = points(&t.elems()[idx]);
    let end = |pos| EndPoint { pos, normal: None, area: None };
    let (s, e) = (end(pts[0]), end(pts[pts.len() - 1]));
    let moved = if is_start { stretch_manual(&pts, &end(to), &e) } else { stretch_manual(&pts, &s, &end(to)) };
    if let Some(pts) = moved {
        write_path(t, idx, &pts);
    }
}

fn write_path(t: &mut Tab, idx: usize, pts: &[Pos2]) {
    let e = &mut t.elems_mut()[idx];
    set_points(e, pts);
    touch(e);
    if let Some(txt) = t.bound_text_of(idx) {
        sync_bound_text_position(t, idx, txt);
    }
}

/// Live path while an elbow is being clicked out corner by corner: the `committed` corners stay
/// put and only the part from the last corner to the cursor is routed.
pub fn update_from_corners(t: &mut Tab, idx: usize, committed: &[Pos2], cursor: Pos2) {
    let Some(&corner) = committed.last() else { return };
    set_points(&mut t.elems_mut()[idx], &[committed[0], cursor]);
    if committed.len() < 2 {
        return update_arrow_geometry(t, idx);
    }
    let ctx = Ctx::new(t);
    choose_auto_sides(t, &ctx, idx, &[corner, cursor]);
    let from = EndPoint { pos: corner, normal: None, area: None };
    let to = resolve_end(t, &ctx, idx, false, corner)
        .unwrap_or(EndPoint { pos: cursor, normal: None, area: None });
    let mut pts = committed.to_vec();
    pts.extend(route_between(t, &ctx, idx, &from, &to).into_iter().skip(1));
    simplify_orthogonal(&mut pts);
    set_meta(&mut t.elems_mut()[idx], "manual", json!(true));
    write_path(t, idx, &pts);
}

/// Switches a connector between Straight, Curved and Elbow, re-routing or collapsing its bends.
pub fn apply_arrow_type(t: &mut Tab, idx: usize, elbowed: bool, curved: bool) {
    if !is_connector(&t.elems()[idx]) {
        return;
    }
    let pts = points(&t.elems()[idx]);
    if pts.len() < 2 {
        return;
    }
    let was_elbowed = t.elems()[idx]["elbowed"] == true;
    let e = &mut t.elems_mut()[idx];
    e["elbowed"] = json!(elbowed);
    e["roundness"] = if curved || elbowed { json!({"type": 2}) } else { Value::Null };
    if elbowed != was_elbowed {
        set_meta(e, "manual", Value::Null);
        for (is_start, key) in [(true, "startAuto"), (false, "endAuto")] {
            if !e[binding_key(is_start)].is_object() {
                continue;
            }
            let has_spot = read_fixed_point(&e[binding_key(is_start)]).is_some();
            if elbowed && !has_spot {
                set_meta(e, key, json!(true));
            } else if !elbowed && meta(e, key) == true {
                e[binding_key(is_start)]["fixedPoint"] = Value::Null;
                set_meta(e, key, Value::Null);
            }
        }
        if was_elbowed && pts.len() > 2 {
            set_points(e, &[pts[0], pts[pts.len() - 1]]);
        }
    }
    touch(e);
    update_arrow_geometry(t, idx);
}

/// Forgets hand-made bends and lets the path be computed again.
pub fn reset_path(t: &mut Tab, idx: usize) {
    let e = &mut t.elems_mut()[idx];
    set_meta(e, "manual", Value::Null);
    let pts = points(e);
    if pts.len() > 2 {
        set_points(e, &[pts[0], pts[pts.len() - 1]]);
    }
    update_arrow_geometry(t, idx);
}

/// Swaps the two ends of a connector, attachments and arrowheads included.
pub fn reverse(t: &mut Tab, idx: usize) {
    let e = &mut t.elems_mut()[idx];
    let mut pts = points(e);
    pts.reverse();
    set_points(e, &pts);
    for (a, b) in [("startBinding", "endBinding"), ("startArrowhead", "endArrowhead")] {
        let tmp = e[a].take();
        e[a] = e[b].take();
        e[b] = tmp;
    }
    for (a, b) in [("start", "end"), ("startAuto", "endAuto")] {
        let (x, y) = (meta(e, a).clone(), meta(e, b).clone());
        set_meta(e, a, y);
        set_meta(e, b, x);
    }
    touch(e);
}

/// Gets an elbow path ready for dragging segment `seg` sideways. The first and last segments
/// are split so a short lead stays on the attached shape. Returns the segment index to drag.
pub fn begin_segment_drag(t: &mut Tab, idx: usize, seg: usize) -> usize {
    let mut pts = points(&t.elems()[idx]);
    let mut seg = seg.min(pts.len().saturating_sub(2));
    let lead = |a: Pos2, b: Pos2| {
        let len = a.distance(b);
        a + (b - a) / len.max(0.01) * (len / 3.0).min(20.0)
    };
    if seg + 2 == pts.len() {
        let n = pts.len();
        let q = lead(pts[n - 1], pts[n - 2]);
        pts.splice(n - 1..n - 1, [q, q]);
    }
    if seg == 0 {
        let q = lead(pts[0], pts[1]);
        pts.splice(1..1, [q, q]);
        seg = 2;
    }
    let e = &mut t.elems_mut()[idx];
    set_points(e, &pts);
    set_meta(e, "manual", json!(true));
    seg
}

/// Slides an interior segment of an elbow path sideways, keeping every corner at 90°.
/// `snap` is the distance (world units) at which it lines up with the neighbouring segments.
pub fn drag_elbow_segment(t: &mut Tab, idx: usize, seg: usize, to: Pos2, snap: f32) {
    let mut pts = points(&t.elems()[idx]);
    if seg == 0 || seg + 2 >= pts.len() {
        return;
    }
    let (a, b) = (pts[seg], pts[seg + 1]);
    let vertical = (a.x - b.x).abs() < (a.y - b.y).abs();
    let along = |p: Pos2| if vertical { p.x } else { p.y };
    let mut v = along(to);
    // The far ends of the two neighbouring segments: lining up with one removes a corner.
    for p in [pts[seg - 1], pts[seg + 2]] {
        if (along(p) - v).abs() < snap {
            v = along(p);
        }
    }
    for p in &mut pts[seg..=seg + 1] {
        if vertical { p.x = v } else { p.y = v }
    }
    write_path(t, idx, &pts);
}

/// Cleans up after a segment drag.
pub fn end_segment_drag(t: &mut Tab, idx: usize) {
    let mut pts = points(&t.elems()[idx]);
    simplify_orthogonal(&mut pts);
    if pts.len() < 3 {
        set_meta(&mut t.elems_mut()[idx], "manual", Value::Null);
    }
    write_path(t, idx, &pts);
}

/// Point halfway along a path.
pub fn path_midpoint(pts: &[Pos2]) -> Pos2 {
    let half = pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * 0.5;
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let seg = w[0].distance(w[1]);
        if acc + seg >= half && seg > 1e-4 {
            return w[0].lerp(w[1], (half - acc) / seg);
        }
        acc += seg;
    }
    pts.first().copied().unwrap_or(Pos2::ZERO)
}

/// Binds both endpoints of a newly created or edited arrow to any shapes they touch
/// and immediately computes clean perimeter anchors / elbow routing.
#[cfg(test)]
pub fn bind_new(t: &mut Tab, i: usize) {
    let pts = points(&t.elems()[i]);
    if pts.len() < 2 {
        return;
    }
    let start = pts[0];
    let end = *pts.last().unwrap();
    let s_target = find_bind_target(t, start, Some(i));
    let e_target = find_bind_target(t, end, Some(i));
    set_endpoint_binding(t, i, true, s_target, start, end, false);
    set_endpoint_binding(t, i, false, e_target, end, start, false);
    update_arrow_geometry(t, i);
}

/// Brings bound text and attached connectors in line after the elements in `indices` changed.
pub fn refresh(t: &mut Tab, indices: &[usize], include_self: bool) {
    let mut changed: HashSet<String> = indices
        .iter()
        .filter_map(|&i| t.elems().get(i)?["id"].as_str().map(String::from))
        .collect();
    let mut ctx = Ctx::new(t);

    // 1. Keep bound text centred in its container.
    for i in 0..t.elems().len() {
        let e = &t.elems()[i];
        if !visible(e) || kind(e) != "text" {
            continue;
        }
        let Some(cid) = e["containerId"].as_str().filter(|c| changed.contains(*c)) else {
            continue;
        };
        if let Some(&c) = ctx.lookup.get(cid) {
            sync_bound_text_position(t, c, i);
        }
    }

    // 2. Update connectors attached to anything that changed, then wires joined onto those.
    let mut done: HashSet<usize> = HashSet::new();
    for round in 0..6 {
        let hits: Vec<usize> = (0..t.elems().len())
            .filter(|i| !done.contains(i))
            .filter(|&i| {
                let e = &t.elems()[i];
                visible(e)
                    && matches!(kind(e), "arrow" | "line")
                    && ([true, false]
                        .iter()
                        .any(|&s| attached_id(e, s).is_some_and(|id| changed.contains(id)))
                        || (include_self && round == 0 && indices.contains(&i)))
            })
            .collect();
        if hits.is_empty() {
            break;
        }
        changed.clear();
        ctx.pending = hits.iter().copied().collect();
        for i in hits {
            ctx.pending.remove(&i);
            update_with(t, i, &ctx);
            done.insert(i);
            changed.extend(t.elems()[i]["id"].as_str().map(String::from));
        }
    }
}

/// After shapes were dropped somewhere new: re-routes automatic elbows they now sit on.
pub fn reroute_around(t: &mut Tab, moved: &[usize]) {
    let blocks: Vec<Rect> = moved
        .iter()
        .map(|&i| &t.elems()[i])
        .filter(|e| visible(e) && bindable(e) && kind(e) != "text")
        .map(|e| Rect::from_points(&outline(e)).shrink(1.0))
        .collect();
    if blocks.is_empty() {
        return;
    }
    let crossing: Vec<usize> = (0..t.elems().len())
        .filter(|&i| {
            let e = &t.elems()[i];
            visible(e)
                && e["elbowed"] == true
                && meta(e, "manual") != true
                && points(e).windows(2).any(|w| {
                    let seg = Rect::from_two_pos(w[0], w[1]);
                    blocks.iter().any(|b| b.intersects(seg))
                })
        })
        .collect();
    if !crossing.is_empty() {
        refresh(t, &crossing, true);
    }
}

pub fn sync_bound_text_position(t: &mut Tab, container_idx: usize, text_idx: usize) {
    let container = &t.elems()[container_idx];
    let on_path = is_connector(container);
    let center = if on_path {
        path_midpoint(&outline(container))
    } else {
        box_of(container).center()
    };
    let angle = num(container, "angle", 0.0);
    let w = num(&t.elems()[text_idx], "width", 40.0);
    let h = num(&t.elems()[text_idx], "height", 24.0);
    let txt = &mut t.elems_mut()[text_idx];
    txt["x"] = json!(center.x - w / 2.0);
    txt["y"] = json!(center.y - h / 2.0);
    txt["angle"] = json!(angle);
    touch(txt);
}

/// Ensures a container shape (rect, diamond, ellipse, or arrow) has a bound text element and returns its index.
pub fn ensure_bound_text(t: &mut Tab, container_idx: usize, font_family: i64, font_size: f32) -> usize {
    if let Some(existing) = t.bound_text_of(container_idx) {
        return existing;
    }
    let container = t.elems()[container_idx].clone();
    let cid = container["id"].as_str().unwrap_or("").to_owned();
    let stroke_color = container["strokeColor"]
        .as_str()
        .unwrap_or("#1e1e1e")
        .to_owned();
    let center = box_of(&container).center();
    let mut txt = element("text", center, &stroke_color, 1.0, "transparent");
    txt["fontFamily"] = json!(font_family);
    txt["fontSize"] = json!(font_size);
    txt["textAlign"] = json!("center");
    txt["verticalAlign"] = json!("middle");
    txt["containerId"] = json!(cid);
    txt["angle"] = container["angle"].clone();
    let tid = txt["id"].clone();
    let idx = t.elems().len();
    t.elems_mut().push(txt);
    {
        let c = &mut t.elems_mut()[container_idx];
        if !c["boundElements"].is_array() {
            c["boundElements"] = json!([]);
        }
        c["boundElements"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "text", "id": tid}));
        touch(c);
    }
    sync_bound_text_position(t, container_idx, idx);
    idx
}
