use crate::{
    paint::{hit, is_closed_polyline, outline},
    scene::*,
};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::HashMap;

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
    if matches!(
        kind(e),
        "rectangle" | "diamond" | "ellipse" | "image" | "text"
    ) {
        return true;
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
    let (perim_pt, normal, _) = closest_on_perimeter(shape, world_raw);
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
    if kind(e) != "arrow" {
        return None;
    }
    let key = if is_start { "startBinding" } else { "endBinding" };
    let binding = &e[key];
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

/// Detaches any binding on `arrow_idx` whose target shape is NOT in `moving_ids`
/// (used when the user grabs and drags an arrow's body away on its own).
pub fn unbind_arrow_from_stationary(t: &mut Tab, arrow_idx: usize, moving_ids: &[String]) {
    let arrow_id = match t.elems()[arrow_idx]["id"].as_str() {
        Some(s) => s.to_owned(),
        None => return,
    };
    for key in ["startBinding", "endBinding"] {
        let target_id = t.elems()[arrow_idx][key]["elementId"]
            .as_str()
            .map(String::from);
        if let Some(tid) = target_id {
            if !moving_ids.iter().any(|m| m == &tid) {
                t.elems_mut()[arrow_idx][key] = Value::Null;
                remove_arrow_ref_from_shape(t, &tid, &arrow_id);
            }
        }
    }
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

/// Resolves both endpoints of an arrow (respecting `fixedPoint`, `focus`, live orbiting,
/// and orthogonal elbow routing) and writes updated `points` back onto the arrow element.
pub fn update_arrow_geometry(t: &mut Tab, arrow_idx: usize) {
    let lookup: HashMap<String, usize> = t
        .elems()
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if visible(e) {
                Some((e["id"].as_str()?.to_string(), i))
            } else {
                None
            }
        })
        .collect();
    update_arrow_geometry_with_lookup(t, arrow_idx, &lookup);
}

fn update_arrow_geometry_with_lookup(
    t: &mut Tab,
    arrow_idx: usize,
    lookup: &HashMap<String, usize>,
) {
    let e = &t.elems()[arrow_idx];
    if kind(e) != "arrow" || !visible(e) {
        return;
    }
    let mut pts = points(e);
    if pts.len() < 2 {
        return;
    }
    let elbowed = e["elbowed"] == true;
    let start_b = e["startBinding"].clone();
    let end_b = e["endBinding"].clone();

    let start_shape_idx = start_b["elementId"]
        .as_str()
        .and_then(|id| lookup.get(id).copied());
    let end_shape_idx = end_b["elementId"]
        .as_str()
        .and_then(|id| lookup.get(id).copied());

    let start_gap = start_b["gap"].as_f64().unwrap_or(DEFAULT_GAP as f64) as f32;
    let end_gap = end_b["gap"].as_f64().unwrap_or(DEFAULT_GAP as f64) as f32;
    let start_focus = start_b["focus"].as_f64().unwrap_or(0.0) as f32;
    let end_focus = end_b["focus"].as_f64().unwrap_or(0.0) as f32;
    let start_fp = read_fixed_point(&start_b);
    let end_fp = read_fixed_point(&end_b);

    let last = pts.len() - 1;
    let mut start_pt = pts[0];
    let mut end_pt = pts[last];
    let mut start_normal: Option<Vec2> = None;
    let mut end_normal: Option<Vec2> = None;

    // Reference aim points for dynamic orbiting:
    // For 2-point or elbow arrows, aim toward the opposite fixedPoint/shape center/free endpoint;
    // for curved multi-point arrows (non-elbow), aim toward the adjacent bend control point!
    let aim_for_start = if !elbowed && pts.len() >= 3 {
        pts[1]
    } else if let Some(en) = end_shape_idx {
        let es = &t.elems()[en];
        if let Some(fp) = end_fp {
            anchor_from_fixed_point(es, fp, 0.0).2
        } else {
            shape_center(es)
        }
    } else {
        end_pt
    };

    let aim_for_end = if !elbowed && pts.len() >= 3 {
        pts[last - 1]
    } else if let Some(sn) = start_shape_idx {
        let ss = &t.elems()[sn];
        if let Some(fp) = start_fp {
            anchor_from_fixed_point(ss, fp, 0.0).2
        } else {
            shape_center(ss)
        }
    } else {
        start_pt
    };

    if let Some(sn) = start_shape_idx {
        let ss = &t.elems()[sn];
        let (pt, norm) = if let Some(fp) = start_fp {
            let (p, n, _) = anchor_from_fixed_point(ss, fp, start_gap);
            (p, n)
        } else {
            anchor_with_focus(ss, aim_for_start, start_focus, start_gap)
        };
        start_pt = pt;
        start_normal = Some(norm);
    }

    if let Some(en) = end_shape_idx {
        let es = &t.elems()[en];
        let (pt, norm) = if let Some(fp) = end_fp {
            let (p, n, _) = anchor_from_fixed_point(es, fp, end_gap);
            (p, n)
        } else {
            anchor_with_focus(es, aim_for_end, end_focus, end_gap)
        };
        end_pt = pt;
        end_normal = Some(norm);
    }

    if elbowed {
        let sh = start_normal
            .map(Heading::from_vec)
            .unwrap_or_else(|| Heading::from_vec(end_pt - start_pt));
        let eh = end_normal
            .map(Heading::from_vec)
            .unwrap_or_else(|| Heading::from_vec(start_pt - end_pt));
        let start_box = start_shape_idx.map(|i| box_of(&t.elems()[i]));
        let end_box = end_shape_idx.map(|i| box_of(&t.elems()[i]));
        pts = route_elbow_arrow(start_pt, sh, start_box, end_pt, eh, end_box);
    } else {
        pts[0] = start_pt;
        pts[last] = end_pt;
    }

    let arrow = &mut t.elems_mut()[arrow_idx];
    set_points(arrow, &pts);
    touch(arrow);

    if let Some(txt_idx) = t.bound_text_of(arrow_idx) {
        sync_bound_text_position(t, arrow_idx, txt_idx);
    }
}

/// Switches an arrow cleanly between Straight, Curved, and Elbow modes, immediately
/// re-routing orthogonal bends (for Elbow) or collapsing elbow bends back to clean endpoints.
pub fn apply_arrow_type(t: &mut Tab, arrow_idx: usize, elbowed: bool, curved: bool) {
    if kind(&t.elems()[arrow_idx]) != "arrow" {
        return;
    }
    let pts = points(&t.elems()[arrow_idx]);
    if pts.len() < 2 {
        return;
    }
    let was_elbowed = t.elems()[arrow_idx]["elbowed"] == true;
    {
        let e = &mut t.elems_mut()[arrow_idx];
        e["elbowed"] = json!(elbowed);
        e["roundness"] = if curved || elbowed {
            json!({"type": 2})
        } else {
            Value::Null
        };
        if !elbowed && was_elbowed && pts.len() > 2 {
            // Collapse multi-segment orthogonal path back to clean start -> end
            set_points(e, &[pts[0], *pts.last().unwrap()]);
        }
        touch(e);
    }

    // When switching to Elbow, ensure any bound endpoint has a crisp face fixedPoint if not yet set
    if elbowed {
        let pts_now = points(&t.elems()[arrow_idx]);
        let start_p = pts_now[0];
        let end_p = *pts_now.last().unwrap();
        for (is_start, ep) in [(true, start_p), (false, end_p)] {
            let key = if is_start { "startBinding" } else { "endBinding" };
            let target_id = t.elems()[arrow_idx][key]["elementId"]
                .as_str()
                .map(String::from);
            let has_fp = read_fixed_point(&t.elems()[arrow_idx][key]).is_some();
            if let (Some(tid), false) = (target_id, has_fp) {
                if let Some(shape) = t
                    .elems()
                    .iter()
                    .find(|el| visible(el) && el["id"].as_str() == Some(tid.as_str()))
                    .cloned()
                {
                    let fp = fixed_point_from_world(&shape, ep, true);
                    t.elems_mut()[arrow_idx][key]["fixedPoint"] = json!([fp[0], fp[1]]);
                }
            }
        }
    }

    update_arrow_geometry(t, arrow_idx);
}

/// Slides an interior orthogonal segment of an elbow arrow perpendicular to its direction
/// while maintaining strict 90° corners.
pub fn drag_elbow_segment(t: &mut Tab, arrow_idx: usize, seg_idx: usize, world_pos: Pos2) {
    let mut pts = points(&t.elems()[arrow_idx]);
    if seg_idx == 0 || seg_idx + 2 >= pts.len() {
        return;
    }
    let a = pts[seg_idx];
    let b = pts[seg_idx + 1];
    if (a.x - b.x).abs() < (a.y - b.y).abs() {
        // Vertical segment -> slide horizontally
        pts[seg_idx].x = world_pos.x;
        pts[seg_idx + 1].x = world_pos.x;
    } else {
        // Horizontal segment -> slide vertically
        pts[seg_idx].y = world_pos.y;
        pts[seg_idx + 1].y = world_pos.y;
    }
    set_points(&mut t.elems_mut()[arrow_idx], &pts);
    touch(&mut t.elems_mut()[arrow_idx]);
    if let Some(txt) = t.bound_text_of(arrow_idx) {
        sync_bound_text_position(t, arrow_idx, txt);
    }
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

/// Updates bound arrows AND centers any bound text inside moved/resized/rotated container shapes.
pub fn refresh(t: &mut Tab, indices: &[usize], new_arrow: bool) {
    let changed: HashMap<String, ()> = indices
        .iter()
        .filter_map(|i| t.elems().get(*i))
        .filter_map(|e| Some((e["id"].as_str()?.to_owned(), ())))
        .collect();
    let lookup: HashMap<String, usize> = t
        .elems()
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if visible(e) {
                Some((e["id"].as_str()?.to_string(), i))
            } else {
                None
            }
        })
        .collect();

    // 1. Update bound text positions to stay centered in their containers.
    let len = t.elems().len();
    for i in 0..len {
        let cid = match t.elems()[i]["containerId"].as_str() {
            Some(s) if visible(&t.elems()[i]) && kind(&t.elems()[i]) == "text" => s.to_owned(),
            _ => continue,
        };
        if !changed.contains_key(&cid) {
            continue;
        }
        if let Some(&c_idx) = lookup.get(&cid) {
            sync_bound_text_position(t, c_idx, i);
        }
    }

    // 2. Update all bound arrows connected to any changed shape (or newly created arrows).
    for i in 0..len {
        let e = &t.elems()[i];
        if kind(e) != "arrow" || !visible(e) {
            continue;
        }
        let start_hit = e["startBinding"]["elementId"]
            .as_str()
            .is_some_and(|id| changed.contains_key(id));
        let end_hit = e["endBinding"]["elementId"]
            .as_str()
            .is_some_and(|id| changed.contains_key(id));
        if start_hit || end_hit || (new_arrow && indices.contains(&i)) {
            update_arrow_geometry_with_lookup(t, i, &lookup);
        }
    }
}

pub fn sync_bound_text_position(t: &mut Tab, container_idx: usize, text_idx: usize) {
    let container = &t.elems()[container_idx];
    let center = if kind(container) == "arrow" || kind(container) == "line" {
        let pts = points(container);
        if pts.len() >= 2 {
            // Place arrow label at the exact arc-length midpoint of the polyline!
            let total_len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
            let half = total_len * 0.5;
            let mut acc = 0.0_f32;
            let mut mid_pt = pts[0].lerp(*pts.last().unwrap(), 0.5);
            for w in pts.windows(2) {
                let seg = w[0].distance(w[1]);
                if acc + seg >= half && seg > 1e-4 {
                    let frac = ((half - acc) / seg).clamp(0.0, 1.0);
                    mid_pt = w[0].lerp(w[1], frac);
                    break;
                }
                acc += seg;
            }
            mid_pt
        } else {
            box_of(container).center()
        }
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
