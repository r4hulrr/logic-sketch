//! Obstacle-avoiding orthogonal router for elbow arrows and wires.
//!
//! Builds a sparse grid from the endpoints and the edges of every obstacle, then runs Dijkstra
//! over (cell, direction) so the result is the shortest path with the fewest corners.

use crate::bindings::Heading;
use eframe::egui::*;
use std::{cmp::Ordering, collections::BinaryHeap};

/// Cost of one 90° corner, in world units of extra length.
const BEND_COST: f32 = 50.0;
/// Distance kept between parallel wires, and the price per unit of running closer than that.
const TRACK_GAP: f32 = 12.0;
const OVERLAP_COST: f32 = 4.0;
/// Small nudge towards layouts where wires do not cross.
const CROSSING_COST: f32 = 6.0;
const MAX_TRACKS: usize = 40;
/// Only this many obstacles (nearest first) are considered, which bounds the work per frame.
const MAX_OBSTACLES: usize = 48;

const DIRS: [Heading; 4] = [Heading::Right, Heading::Down, Heading::Left, Heading::Up];

#[derive(Clone, Copy)]
pub struct End {
    pub pos: Pos2,
    /// Direction pointing away from the attached shape. `None` for a free end.
    pub heading: Option<Heading>,
}

struct Item {
    cost: f32,
    state: usize,
}

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Item {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed so that BinaryHeap pops the cheapest item first.
        other.cost.total_cmp(&self.cost).then_with(|| other.state.cmp(&self.state))
    }
}

/// Routes between two ends around `obstacles`, keeping off the segments in `tracks` that belong to
/// other wires. Returns `None` when no clear path exists.
pub fn route(start: End, end: End, obstacles: &[Rect], tracks: &[Rect]) -> Option<Vec<Pos2>> {
    let zone = Rect::from_two_pos(start.pos, end.pos);
    let distance = |r: &Rect| {
        let dx = (r.left() - zone.right()).max(zone.left() - r.right()).max(0.0);
        let dy = (r.top() - zone.bottom()).max(zone.top() - r.bottom()).max(0.0);
        dx.max(dy)
    };
    let mut near: Vec<(f32, Rect)> = obstacles
        .iter()
        .filter_map(|r| trim(*r, start).and_then(|r| trim(r, end)))
        .map(|r| (distance(&r), r))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(MAX_OBSTACLES);
    let near: Vec<Rect> = near.into_iter().map(|(_, r)| r).collect();
    let mut tracks: Vec<Rect> = tracks.iter().copied().filter(|r| distance(r) < 120.0).collect();
    tracks.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    tracks.truncate(MAX_TRACKS);

    // Prefer comfortable clearance; tighten it when shapes sit close together.
    [18.0, 10.0, 4.0]
        .into_iter()
        .find_map(|clearance| route_with(start, end, &near, &tracks, clearance))
}

/// Shapes enclosing an endpoint are ignored, except when the endpoint sits just inside the edge it
/// leaves through: a pin slightly shorter than its neighbour still belongs to a solid component.
fn trim(mut r: Rect, end: End) -> Option<Rect> {
    const NEARLY_OUT: f32 = 12.0;
    let p = end.pos;
    if !r.shrink(1.0).contains(p) {
        return Some(r);
    }
    let (depth, edge) = match end.heading? {
        Heading::Right => (r.right() - p.x, &mut r.max.x),
        Heading::Left => (p.x - r.left(), &mut r.min.x),
        Heading::Down => (r.bottom() - p.y, &mut r.max.y),
        Heading::Up => (p.y - r.top(), &mut r.min.y),
    };
    *edge = if end.heading?.is_horizontal() { p.x } else { p.y };
    (depth <= NEARLY_OUT).then_some(r)
}

fn strictly_inside(r: &Rect, p: Pos2) -> bool {
    const E: f32 = 0.01;
    p.x > r.left() + E && p.x < r.right() - E && p.y > r.top() + E && p.y < r.bottom() - E
}

/// Extra cost of stepping from `a` to `b` next to or across other wires.
fn track_cost(a: Pos2, b: Pos2, tracks: &[Rect]) -> f32 {
    let step = Rect::from_two_pos(a, b);
    let horizontal = step.width() > step.height();
    let mut cost = 0.0;
    for r in tracks {
        // (along, across) coordinates of the step and of the wire segment.
        let (s0, s1, sa, r0, r1, a0, a1) = if horizontal {
            (step.left(), step.right(), a.y, r.left(), r.right(), r.top(), r.bottom())
        } else {
            (step.top(), step.bottom(), a.x, r.top(), r.bottom(), r.left(), r.right())
        };
        if (r1 - r0) >= (a1 - a0) {
            if (sa - a0).abs() < TRACK_GAP - 1.0 {
                cost += (s1.min(r1) - s0.max(r0)).max(0.0) * OVERLAP_COST;
            }
        } else if sa > a0 && sa < a1 && r0 >= s0 && r0 < s1 {
            cost += CROSSING_COST;
        }
    }
    cost
}

fn route_with(
    start: End,
    end: End,
    obstacles: &[Rect],
    tracks: &[Rect],
    clearance: f32,
) -> Option<Vec<Pos2>> {
    // Leads leave each shape straight; when the ends face each other they meet halfway at most.
    let mut lead = clearance;
    if let (Some(a), Some(b)) = (start.heading, end.heading) {
        let ahead = (end.pos - start.pos).dot(a.vec());
        if a == b.opposite() && ahead > 0.0 {
            lead = lead.min(ahead * 0.5);
        }
    }
    let s = start.heading.map_or(start.pos, |h| start.pos + h.vec() * lead);
    let e = end.heading.map_or(end.pos, |h| end.pos + h.vec() * lead);

    let blocks: Vec<Rect> = obstacles
        .iter()
        .map(|r| {
            let grown = r.expand(clearance - 1.0);
            // A neighbour close to a pin must not swallow the pin's own lead.
            if strictly_inside(&grown, s) || strictly_inside(&grown, e) {
                r.expand(1.0)
            } else {
                grown
            }
        })
        .collect();
    let blocked = |p: Pos2| blocks.iter().any(|r| strictly_inside(r, p));
    // The leads themselves must be clear too.
    for (from, to) in [(start.pos, s), (end.pos, e)] {
        if obstacles.iter().any(|r| strictly_inside(r, from.lerp(to, 0.5)) || strictly_inside(r, to)) {
            return None;
        }
    }

    let mid = s.lerp(e, 0.5);
    let axis = |a: f32, b: f32, m: f32, edges: &mut dyn Iterator<Item = f32>| -> Vec<f32> {
        let mut v = vec![a, b, m];
        v.extend(edges);
        v.sort_by(f32::total_cmp);
        v.dedup();
        v
    };
    let beside = |v: f32| [v - TRACK_GAP, v + TRACK_GAP];
    let (upright, level): (Vec<&Rect>, Vec<&Rect>) =
        tracks.iter().partition(|r| r.height() > r.width());
    let xs = axis(
        s.x,
        e.x,
        mid.x,
        &mut blocks
            .iter()
            .flat_map(|r| [r.left(), r.right()])
            .chain(upright.iter().flat_map(|r| beside(r.left()))),
    );
    let ys = axis(
        s.y,
        e.y,
        mid.y,
        &mut blocks
            .iter()
            .flat_map(|r| [r.top(), r.bottom()])
            .chain(level.iter().flat_map(|r| beside(r.top()))),
    );
    let find = |v: &[f32], x: f32| v.iter().position(|y| *y == x);
    let (sx, sy) = (find(&xs, s.x)?, find(&ys, s.y)?);
    let (ex, ey) = (find(&xs, e.x)?, find(&ys, e.y)?);

    let (w, h) = (xs.len(), ys.len());
    let state = |x: usize, y: usize, d: usize| (y * w + x) * 4 + d;
    let mut best = vec![f32::INFINITY; w * h * 4];
    let mut prev = vec![usize::MAX; w * h * 4];
    let mut heap = BinaryHeap::new();
    for (d, dir) in DIRS.iter().enumerate() {
        if start.heading.is_none_or(|sh| sh == *dir) {
            best[state(sx, sy, d)] = 0.0;
            heap.push(Item { cost: 0.0, state: state(sx, sy, d) });
        }
    }

    let goal = w * h * 4;
    let mut goal_cost = f32::INFINITY;
    let mut goal_prev = usize::MAX;
    while let Some(Item { cost, state: cur }) = heap.pop() {
        if cur == goal {
            break;
        }
        if cost > best[cur] {
            continue;
        }
        let (d, cell) = (cur % 4, cur / 4);
        let (x, y) = (cell % w, cell / w);
        if (x, y) == (ex, ey) {
            // The last leg runs from the end lead into the shape.
            let extra = match end.heading {
                None => Some(0.0),
                Some(eh) if DIRS[d] == eh => None,
                Some(eh) if DIRS[d] == eh.opposite() => Some(0.0),
                Some(_) => Some(BEND_COST),
            };
            if let Some(extra) = extra {
                if cost + extra < goal_cost {
                    goal_cost = cost + extra;
                    goal_prev = cur;
                    heap.push(Item { cost: goal_cost, state: goal });
                }
            }
        }
        for (nd, dir) in DIRS.iter().enumerate() {
            if *dir == DIRS[d].opposite() {
                continue;
            }
            let (nx, ny) = match dir {
                Heading::Right if x + 1 < w => (x + 1, y),
                Heading::Left if x > 0 => (x - 1, y),
                Heading::Down if y + 1 < h => (x, y + 1),
                Heading::Up if y > 0 => (x, y - 1),
                _ => continue,
            };
            let (a, b) = (pos2(xs[x], ys[y]), pos2(xs[nx], ys[ny]));
            // Every obstacle edge is a grid line, so one midpoint test decides the whole step.
            if blocked(a.lerp(b, 0.5)) {
                continue;
            }
            let len = a.distance(b);
            // Slight pull towards the middle so equal-length routes bend halfway.
            let off = if dir.is_horizontal() { (a.y - mid.y).abs() } else { (a.x - mid.x).abs() };
            let mut c =
                cost + len * (1.0 + 0.04 * (off / 400.0).min(1.0)) + track_cost(a, b, tracks);
            if nd != d {
                c += BEND_COST;
            }
            let ns = state(nx, ny, nd);
            if c < best[ns] {
                best[ns] = c;
                prev[ns] = cur;
                heap.push(Item { cost: c, state: ns });
            }
        }
    }
    if goal_prev == usize::MAX {
        return None;
    }

    let mut path = vec![end.pos];
    let mut cur = goal_prev;
    while cur != usize::MAX {
        let cell = cur / 4;
        path.push(pos2(xs[cell % w], ys[cell / w]));
        cur = prev[cur];
    }
    path.push(start.pos);
    path.reverse();
    Some(path)
}
