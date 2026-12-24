use eframe::egui::*;

/// Fast deterministic PRNG (SplitMix64) so hand-drawn strokes never jitter between frames.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9e37_79b9_7f4a_7c15))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform float in [-1.0, 1.0].
    pub fn signed(&mut self) -> f32 {
        let u = (self.next_u64() >> 40) as f32 / ((1u32 << 24) as f32);
        u * 2.0 - 1.0
    }
}

/// Adaptive rounded rectangle points (Excalidraw's exact roundness formula: min(w,h)*0.25 capped at 32).
pub fn rounded_rect_points(r: Rect, rounded: bool) -> Vec<Pos2> {
    if !rounded {
        return vec![
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
    }
    let rad = (r.width().min(r.height()) * 0.25).min(32.0).max(0.0);
    if rad < 1.0 {
        return vec![
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
    }
    let segs = 6;
    let corners = [
        (pos2(r.right() - rad, r.top() + rad), -std::f32::consts::FRAC_PI_2, 0.0),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0, std::f32::consts::FRAC_PI_2),
        (pos2(r.left() + rad, r.bottom() - rad), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (pos2(r.left() + rad, r.top() + rad), std::f32::consts::PI, 3.0 * std::f32::consts::FRAC_PI_2),
    ];
    let mut pts = Vec::with_capacity(4 * (segs + 1));
    for (center, a0, a1) in corners {
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(center + vec2(a.cos() * rad, a.sin() * rad));
        }
    }
    pts
}

/// Rounded or sharp diamond polygon.
pub fn diamond_points(r: Rect, rounded: bool) -> Vec<Pos2> {
    let raw = [
        r.center_top(),
        r.right_center(),
        r.center_bottom(),
        r.left_center(),
    ];
    if !rounded || r.width().min(r.height()) < 8.0 {
        return raw.to_vec();
    }
    let mut pts = Vec::with_capacity(32);
    let corner_frac = 0.16;
    for i in 0..4 {
        let prev = raw[(i + 3) % 4];
        let curr = raw[i];
        let next = raw[(i + 1) % 4];
        let p0 = curr.lerp(prev, corner_frac);
        let p2 = curr.lerp(next, corner_frac);
        for s in 0..=5 {
            let t = s as f32 / 5.0;
            let inv = 1.0 - t;
            let pt = (p0.to_vec2() * (inv * inv)
                + curr.to_vec2() * (2.0 * inv * t)
                + p2.to_vec2() * (t * t))
                .to_pos2();
            pts.push(pt);
        }
    }
    pts
}

/// Smooth quadratic spline through control points (for curved Excalidraw arrows/lines).
pub fn smooth_curve(pts: &[Pos2]) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..pts.len() - 1 {
        let p0 = if i == 1 {
            pts[0]
        } else {
            pts[i - 1].lerp(pts[i], 0.5)
        };
        let p1 = pts[i];
        let p2 = if i == pts.len() - 2 {
            pts[i + 1]
        } else {
            pts[i].lerp(pts[i + 1], 0.5)
        };
        let steps = 12;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let inv = 1.0 - t;
            let v = p0.to_vec2() * (inv * inv)
                + p1.to_vec2() * (2.0 * inv * t)
                + p2.to_vec2() * (t * t);
            out.push(v.to_pos2());
        }
    }
    out
}

/// Catmull-Rom spline that passes through every control point, so a curve goes exactly where
/// its bend handles are.
pub fn curve_through(pts: &[Pos2]) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    const STEPS: usize = 16;
    let n = pts.len();
    let mut out = vec![pts[0]];
    for i in 0..n - 1 {
        let (p1, p2) = (pts[i], pts[i + 1]);
        let before = if i == 0 { p1 } else { pts[i - 1] };
        let after = if i + 2 < n { pts[i + 2] } else { p2 };
        // Tangents are limited to the segment length so uneven spacing never makes loops.
        let len = p1.distance(p2);
        let limit = |v: Vec2| if v.length() > len { v.normalized() * len } else { v };
        let c1 = p1 + limit((p2 - before) * 0.5) / 3.0 * 1.2;
        let c2 = p2 - limit((after - p1) * 0.5) / 3.0 * 1.2;
        for s in 1..=STEPS {
            let t = s as f32 / STEPS as f32;
            let u = 1.0 - t;
            out.push(
                (p1.to_vec2() * (u * u * u)
                    + c1.to_vec2() * (3.0 * u * u * t)
                    + c2.to_vec2() * (3.0 * u * t * t)
                    + p2.to_vec2() * (t * t * t))
                    .to_pos2(),
            );
        }
    }
    out
}

/// For an arrowhead at the first (`at_start`) or last point: the point `back` units along the
/// path, which gives the head its direction, and the total path length.
pub fn head_base(pts: &[Pos2], at_start: bool, back: f32) -> (Pos2, f32) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let at = |i: usize| if at_start { pts[i] } else { pts[pts.len() - 1 - i] };
    let mut left = back.min(total);
    for i in 0..pts.len() - 1 {
        let (a, b) = (at(i), at(i + 1));
        let len = a.distance(b);
        if len >= left && len > 1e-4 {
            return (a.lerp(b, left / len), total);
        }
        left -= len;
    }
    (at(pts.len() - 1), total)
}

/// Smoothly fillets interior corners of an orthogonal elbow arrow polyline (Excalidraw Elbow style).
pub fn round_orthogonal_corners(pts: &[Pos2], max_radius: f32) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 6);
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let prev = pts[i - 1];
        let curr = pts[i];
        let next = pts[i + 1];
        let v_in = curr - prev;
        let v_out = next - curr;
        let len_in = v_in.length();
        let len_out = v_out.length();
        if len_in < 1.0 || len_out < 1.0 {
            out.push(curr);
            continue;
        }
        let d_in = v_in / len_in;
        let d_out = v_out / len_out;
        // Skip rounding nearly-collinear segments.
        if d_in.dot(d_out).abs() > 0.995 {
            out.push(curr);
            continue;
        }
        let rad = max_radius.min(len_in * 0.45).min(len_out * 0.45);
        if rad < 1.0 {
            out.push(curr);
            continue;
        }
        let p0 = curr - d_in * rad;
        let p2 = curr + d_out * rad;
        out.push(p0);
        let steps = 6;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let inv = 1.0 - t;
            let v = p0.to_vec2() * (inv * inv)
                + curr.to_vec2() * (2.0 * inv * t)
                + p2.to_vec2() * (t * t);
            out.push(v.to_pos2());
        }
    }
    out.push(*pts.last().unwrap());
    out
}

/// Rough.js-inspired double-stroke organic path generator.
/// Returns 1 stroke for roughness == 0 (Architect), or 2 subtle overlapping sketchy passes
/// for roughness >= 1 (Artist / Cartoonist) — producing the exact Excalidraw look!
pub fn rough_strokes(points: &[Pos2], closed: bool, rough: f32, scale: f32, seed: u64) -> Vec<Vec<Pos2>> {
    if points.len() < 2 {
        return vec![points.to_vec()];
    }
    let mut base = points.to_vec();
    if closed && base.first() != base.last() {
        base.push(base[0]);
    }
    if rough <= 0.05 {
        return vec![base];
    }

    let mut rng = Rng::new(seed);
    let passes = if rough >= 1.5 { 2 } else { 2 };
    let amp_base = (rough * 1.15).min(2.8) * scale;
    let mut strokes = Vec::with_capacity(passes);

    for pass in 0..passes {
        let pass_mul = if pass == 0 { 1.0 } else { 0.72 };
        let mut out = Vec::with_capacity(base.len() * 2);
        let j0 = vec2(rng.signed(), rng.signed()) * (amp_base * 0.35 * pass_mul);
        out.push(base[0] + j0);

        for pair in base.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let d = b - a;
            let len = d.length();
            if len < 0.001 {
                continue;
            }
            if len > 16.0 * scale {
                let n = vec2(-d.y, d.x) / len;
                let bow = (len * 0.012).min(amp_base * 1.65) * rng.signed() * pass_mul;
                let mid_shift = (rng.signed() * 0.14) + 0.5;
                let ctrl = a + d * mid_shift + n * bow;
                let steps = ((len / (22.0 * scale)).ceil() as usize).clamp(3, 10);
                let end_jitter = vec2(rng.signed(), rng.signed()) * (amp_base * 0.38 * pass_mul);
                let b_j = b + end_jitter;
                let a_j = *out.last().unwrap_or(&a);
                for s in 1..=steps {
                    let t = s as f32 / steps as f32;
                    let inv = 1.0 - t;
                    let pt = (a_j.to_vec2() * (inv * inv)
                        + ctrl.to_vec2() * (2.0 * inv * t)
                        + b_j.to_vec2() * (t * t))
                        .to_pos2();
                    out.push(pt);
                }
            } else {
                let jitter = vec2(rng.signed(), rng.signed()) * (amp_base * 0.22 * pass_mul);
                out.push(b + jitter);
            }
        }
        strokes.push(out);
    }
    strokes
}

/// Polygon-clipped diagonal hachure generator with organic sketch wobble.
pub fn hatch(pts: &[Pos2], step: f32, reverse: bool, seed: u64, scale: f32) -> Vec<[Pos2; 2]> {
    if pts.len() < 3 {
        return vec![];
    }
    let sign = if reverse { -1.0 } else { 1.0 };
    let proj = |p: Pos2| p.x + p.y * sign;
    let (lo, hi) = pts
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(proj(*p)), hi.max(proj(*p)))
        });
    let spacing = step.max((hi - lo) / 1200.0).max(1.5);
    let mut k = lo + spacing * 0.7;
    let mut lines = vec![];
    let mut rng = Rng::new(seed ^ 0x51a7_3319);
    while k < hi {
        let mut cross = vec![];
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            let (u, v) = (proj(*a), proj(*b));
            if (u <= k && k < v) || (v <= k && k < u) {
                let t = (k - u) / (v - u);
                cross.push(*a + (*b - *a) * t);
            }
        }
        cross.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in cross.chunks_exact(2) {
            let j1 = vec2(rng.signed(), rng.signed()) * (0.65 * scale);
            let j2 = vec2(rng.signed(), rng.signed()) * (0.65 * scale);
            lines.push([pair[0] + j1, pair[1] + j2]);
        }
        k += spacing;
    }
    lines
}
