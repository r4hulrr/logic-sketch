//! Line hops: where two unconnected wires cross, one of them arcs over the other, as in printed
//! schematics. A crossing with a dot is a connection, one with an arc is not.
//!
//! Hops are worked out while drawing and are never stored, so files stay plain Excalidraw.

use crate::{
    connect::{end_key, is_connector, junctions, meta},
    paint::outline,
    scene::*,
};
use eframe::egui::*;
use serde_json::Value;
use std::collections::HashMap;

/// An arc of `radius` centred on `at`, a point on the wire.
#[derive(Clone, Copy, Debug)]
pub struct Hop {
    pub at: Pos2,
    pub radius: f32,
}

/// Below this an arc no longer reads as one.
const MIN_RADIUS: f32 = 3.0;

struct Wire {
    index: usize,
    path: Vec<Pos2>,
    area: Rect,
    radius: f32,
}

struct Crossing {
    segment: usize,
    /// Distance along that segment.
    along: f32,
    at: Pos2,
    radius: f32,
}

/// Elbow connectors, and straight ones attached to a pin or another wire. Other crossing lines
/// are ordinary drawing and stay as they are.
fn is_wire(e: &Value) -> bool {
    let wired = |s| {
        let m = meta(e, end_key(s));
        m["pin"].is_string() || m["wire"].is_string()
    };
    visible(e)
        && is_connector(e)
        && (e["elbowed"] == true || (!is_rounded(e) && (wired(true) || wired(false))))
}

/// The hops of every wire, by element index.
pub fn find(t: &Tab) -> HashMap<usize, Vec<Hop>> {
    let mut wires = vec![];
    let mut dots = vec![];
    for (index, e) in t.elems().iter().enumerate().filter(|(_, e)| is_wire(e)) {
        let path = without_midpoints(outline(e));
        if path.len() >= 2 {
            dots.extend(junctions(e));
            let radius = 5.0 + num(e, "strokeWidth", 2.0);
            wires.push(Wire { index, area: Rect::from_points(&path), path, radius });
        }
    }

    let mut found: HashMap<usize, Vec<Crossing>> = HashMap::new();
    for (n, a) in wires.iter().enumerate() {
        for b in wires[n + 1..].iter().filter(|b| b.area.intersects(a.area)) {
            for (i, sa) in a.path.windows(2).enumerate() {
                let near = Rect::from_two_pos(sa[0], sa[1]);
                if !near.intersects(b.area) {
                    continue;
                }
                for (j, sb) in b.path.windows(2).enumerate() {
                    if !near.intersects(Rect::from_two_pos(sb[0], sb[1])) {
                        continue;
                    }
                    let Some(at) = crossing(sa, sb) else { continue };
                    // Touching with an end is a joint, not a crossing.
                    let ends = [a, b].into_iter().flat_map(|w| [w.path[0], w.path[w.path.len() - 1]]);
                    if ends.into_iter().any(|p| p.distance(at) < 2.0) {
                        continue;
                    }
                    let dot = dots.iter().map(|d| d.distance(at) - 5.0).fold(f32::INFINITY, f32::min);
                    let room = |w: &Wire, s: &[Pos2]| {
                        w.radius.min(s[0].distance(at)).min(s[1].distance(at)).min(dot)
                    };
                    // The flatter wire hops, unless a corner or a dot leaves it no room.
                    let flat = |s: &[Pos2]| (s[1].x - s[0].x).abs() / s[0].distance(s[1]);
                    let mut options = [(a, i, sa), (b, j, sb)];
                    if flat(sb) >= flat(sa) {
                        options.reverse();
                    }
                    if let Some((w, segment, s)) =
                        options.into_iter().find(|(w, _, s)| room(w, s) >= MIN_RADIUS)
                    {
                        found.entry(w.index).or_default().push(Crossing {
                            segment,
                            along: s[0].distance(at),
                            at,
                            radius: room(w, s),
                        });
                    }
                }
            }
        }
    }

    found
        .into_iter()
        .map(|(index, mut list)| {
            list.sort_by(|a, b| a.segment.cmp(&b.segment).then(a.along.total_cmp(&b.along)));
            // Wires of one net can lie on top of each other: that is a single hop.
            list.dedup_by(|b, a| a.segment == b.segment && b.along - a.along < 1.5);
            for k in 1..list.len() {
                if list[k - 1].segment == list[k].segment {
                    let half = (list[k].along - list[k - 1].along) * 0.5;
                    list[k - 1].radius = list[k - 1].radius.min(half);
                    list[k].radius = list[k].radius.min(half);
                }
            }
            (index, list.into_iter().map(|c| Hop { at: c.at, radius: c.radius }).collect())
        })
        .collect()
}

/// Drops points in the middle of a straight run, which would look like corners.
fn without_midpoints(path: Vec<Pos2>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::with_capacity(path.len());
    for p in path {
        while let [.., a, b] = out[..] {
            let (u, v) = (b - a, p - b);
            if (u.x * v.y - u.y * v.x).abs() > 0.01 * u.length().max(1.0) || u.dot(v) < 0.0 {
                break;
            }
            out.pop();
        }
        if out.last().is_none_or(|q| q.distance(p) > 0.01) {
            out.push(p);
        }
    }
    out
}

/// Where two segments cross at a clear angle.
fn crossing(a: &[Pos2], b: &[Pos2]) -> Option<Pos2> {
    let (da, db) = (a[1] - a[0], b[1] - b[0]);
    let cross = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
    let d = cross(da, db);
    if d.abs() < 0.3 * da.length() * db.length() || d == 0.0 {
        return None;
    }
    let (s, u) = (cross(b[0] - a[0], db) / d, cross(b[0] - a[0], da) / d);
    ((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&u)).then(|| a[0] + da * s)
}

/// Replaces the stretch around each hop with an arc: upwards on level wires, right on upright ones.
pub fn apply(path: Vec<Pos2>, hops: &[Hop]) -> Vec<Pos2> {
    if hops.is_empty() {
        return path;
    }
    let path = without_midpoints(path);
    const STEPS: usize = 10;
    let mut out = vec![path[0]];
    for s in path.windows(2) {
        let len = s[0].distance(s[1]);
        let dir = (s[1] - s[0]) / len.max(1e-4);
        let mut up = vec2(dir.y, -dir.x);
        if up.y > 0.01 || (up.y.abs() <= 0.01 && up.x < 0.0) {
            up = -up;
        }
        let mut here: Vec<(f32, &Hop)> = hops
            .iter()
            .map(|h| ((h.at - s[0]).dot(dir), h))
            .filter(|(along, h)| {
                *along >= h.radius - 0.1
                    && *along <= len - h.radius + 0.1
                    && (s[0] + dir * *along).distance(h.at) < 0.1
            })
            .collect();
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, h) in here {
            for k in 0..=STEPS {
                let a = std::f32::consts::PI * k as f32 / STEPS as f32;
                out.push(h.at - dir * (a.cos() * h.radius) + up * (a.sin() * h.radius));
            }
        }
        out.push(s[1]);
    }
    out
}
