use crate::{lines, scene::*, theme};
use base64::{engine::general_purpose::STANDARD, Engine};
use eframe::egui::*;
use serde_json::Value;
use std::collections::HashMap;

pub type Images = HashMap<String, Option<TextureHandle>>;

pub fn world_to_screen(p: Pos2, r: Rect, t: &Tab) -> Pos2 {
    r.min + t.pan + p.to_vec2() * t.zoom
}

pub fn screen_to_world(p: Pos2, r: Rect, t: &Tab) -> Pos2 {
    ((p - r.min - t.pan) / t.zoom).to_pos2()
}

pub fn corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// Computes world-space geometry for an element's perimeter or path.
pub fn outline(e: &Value) -> Vec<Pos2> {
    let r = box_of(e);
    let a = num(e, "angle", 0.0);
    let rounded = is_rounded(e);
    let pts = match kind(e) {
        "line" | "arrow" => {
            let raw = points(e);
            if e["elbowed"] == true {
                if raw.len() >= 3 {
                    lines::round_orthogonal_corners(&raw, 12.0)
                } else if raw.len() == 2 {
                    let dx = (raw[1].x - raw[0].x).abs();
                    let dy = (raw[1].y - raw[0].y).abs();
                    let ortho = if dx >= dy {
                        let mid_x = (raw[0].x + raw[1].x) * 0.5;
                        vec![
                            raw[0],
                            pos2(mid_x, raw[0].y),
                            pos2(mid_x, raw[1].y),
                            raw[1],
                        ]
                    } else {
                        let mid_y = (raw[0].y + raw[1].y) * 0.5;
                        vec![
                            raw[0],
                            pos2(raw[0].x, mid_y),
                            pos2(raw[1].x, mid_y),
                            raw[1],
                        ]
                    };
                    lines::round_orthogonal_corners(&ortho, 12.0)
                } else {
                    raw
                }
            } else if rounded && raw.len() >= 3 {
                lines::curve_through(&raw)
            } else {
                raw
            }
        }
        "freedraw" => {
            let raw = points(e);
            if raw.len() >= 3 {
                lines::smooth_curve(&raw)
            } else {
                raw
            }
        }
        "ellipse" => (0..64)
            .map(|i| {
                let ang = i as f32 * std::f32::consts::TAU / 64.0;
                r.center() + vec2(ang.cos() * r.width() / 2.0, ang.sin() * r.height() / 2.0)
            })
            .collect(),
        "diamond" => lines::diamond_points(r, rounded),
        "rectangle" => lines::rounded_rect_points(r, rounded),
        _ => corners(r).to_vec(),
    };
    pts.into_iter().map(|p| rotate(p, r.center(), a)).collect()
}

pub fn seg_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    (a + d * ((p - a).dot(d) / d.length_sq().max(0.0001)).clamp(0.0, 1.0)).distance(p)
}

pub fn is_closed_polyline(pts: &[Pos2]) -> bool {
    pts.len() >= 4 && pts.first().unwrap().distance(*pts.last().unwrap()) < 1.5
}

fn point_in_polygon(p: Pos2, pts: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[j];
        if ((a.y > p.y) != (b.y > p.y))
            && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y + 1e-6) + a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn hit(e: &Value, p: Pos2, tol: f32) -> bool {
    if !visible(e) || e["locked"] == true {
        return false;
    }
    if matches!(kind(e), "arrow" | "line" | "freedraw") {
        let pts = outline(e);
        if pts.len() == 1 {
            return pts[0].distance(p) <= tol + 4.0;
        }
        if kind(e) == "line" && is_closed_polyline(&pts) && point_in_polygon(p, &pts) {
            return true;
        }
        return pts
            .windows(2)
            .any(|w| seg_distance(p, w[0], w[1]) <= tol + num(e, "strokeWidth", 2.0) / 2.0);
    }
    if kind(e) == "frame" {
        let r = bounds(e);
        let label_rect = Rect::from_min_size(r.left_top() - vec2(0.0, 22.0), vec2(120.0, 22.0));
        if label_rect.expand(tol).contains(p) {
            return true;
        }
        let border = corners(r);
        return (0..4).any(|i| seg_distance(p, border[i], border[(i + 1) % 4]) <= tol + 4.0);
    }
    let r = bounds(e);
    let local = rotate(p, r.center(), -num(e, "angle", 0.0));
    let half = r.size() / 2.0 + Vec2::splat(tol);
    let d = (local - r.center()) / half.max(Vec2::splat(0.1));
    match kind(e) {
        "ellipse" => d.length_sq() <= 1.0,
        "diamond" => d.x.abs() + d.y.abs() <= 1.0,
        _ => r.expand(tol).contains(local),
    }
}

pub fn draw(
    p: &Painter,
    r: Rect,
    t: &Tab,
    e: &Value,
    images: &mut Images,
    dark: bool,
    dim_for_erase: bool,
    hops: &[crate::hops::Hop],
) {
    if !visible(e) {
        return;
    }
    let project = |pt| world_to_screen(pt, r, t);
    let rect = box_of(e);
    let pts: Vec<_> = crate::hops::apply(outline(e), hops).into_iter().map(project).collect();
    if pts.is_empty()
        || !p
            .clip_rect()
            .intersects(Rect::from_points(&pts).expand(48.0 * t.zoom.max(1.0)))
    {
        return;
    }

    let erase_mul = if dim_for_erase { 0.25 } else { 1.0 };
    let opacity = (num(e, "opacity", 100.0) / 100.0).clamp(0.0, 1.0) * erase_mul;
    let color = |key: &str| {
        theme::display_color(e[key].as_str().unwrap_or("transparent"), dark)
            .gamma_multiply(opacity)
    };
    let stroke_w = (num(e, "strokeWidth", 2.0) * t.zoom).max(0.6);
    let stroke = Stroke::new(stroke_w, color("strokeColor"));
    let fill = color("backgroundColor");

    match kind(e) {
        "frame" => {
            let sr = Rect::from_two_pos(project(rect.min), project(rect.max));
            let pal = theme::Palette::for_mode(dark);
            let frame_color = pal.text_muted.gamma_multiply(0.55 * erase_mul);
            p.rect_stroke(sr, 6.0 * t.zoom, Stroke::new(1.2, frame_color), StrokeKind::Middle);
            let name = e["name"].as_str().unwrap_or("Frame");
            let font = FontId::proportional((13.0 * t.zoom).clamp(9.0, 18.0));
            let label_pos = pos2(sr.left() + 4.0, sr.top() - (18.0 * t.zoom).clamp(13.0, 24.0));
            p.text(label_pos, Align2::LEFT_TOP, name, font, pal.text_muted.gamma_multiply(erase_mul));
            return;
        }
        "image" => {
            let key = e["fileId"].as_str().unwrap_or("");
            let url = t.scene["files"][key]["dataURL"].as_str().unwrap_or("");
            let texture = images.entry(key.to_string()).or_insert_with(|| {
                let (_, data) = url.split_once(',')?;
                let bytes = STANDARD.decode(data).ok()?;
                let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
                Some(p.ctx().load_texture(
                    key,
                    ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    ),
                    TextureOptions::LINEAR,
                ))
            });
            if let Some(tx) = texture {
                let mut mesh = Mesh::with_texture(tx.id());
                let mut uv = corners(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)));
                for (i, v) in uv.iter_mut().enumerate() {
                    if e["scale"][0].as_i64() == Some(-1) {
                        v.x = 1.0 - v.x;
                    }
                    if e["scale"][1].as_i64() == Some(-1) {
                        v.y = 1.0 - v.y;
                    }
                    mesh.vertices.push(epaint::Vertex {
                        pos: pts[i],
                        uv: *v,
                        color: Color32::WHITE.gamma_multiply(opacity),
                    });
                }
                mesh.indices = vec![0, 1, 2, 0, 2, 3];
                p.add(mesh);
                return;
            }
        }
        "text" => {
            let text = e["text"].as_str().unwrap_or("");
            if text.is_empty() {
                return;
            }
            let family = theme::element_font_family(e["fontFamily"].as_i64().unwrap_or(5));
            let font_size = (num(e, "fontSize", 20.0) * t.zoom).max(1.0);
            let font = FontId::new(font_size, family);
            let lh = num(e, "lineHeight", 1.25) * font_size;
            let align = e["textAlign"].as_str().unwrap_or("left");
            let a = num(e, "angle", 0.0);
            let rot = emath::Rot2::from_angle(a);
            let lines_vec: Vec<&str> = text.split('\n').collect();
            let box_w = rect.width() * t.zoom;

            // If bound to an arrow, draw a subtle canvas-colored halo behind the label so it's legible.
            if let Some(cid) = e["containerId"].as_str() {
                if let Some(container) = t.elems().iter().find(|c| c["id"].as_str() == Some(cid)) {
                    if kind(container) == "arrow" || kind(container) == "line" {
                        let bg = theme::canvas_bg(
                            t.scene["appState"]["viewBackgroundColor"]
                                .as_str()
                                .unwrap_or("#ffffff"),
                            dark,
                        );
                        let sr = Rect::from_two_pos(project(rect.min), project(rect.max)).expand(4.0);
                        p.rect_filled(sr, 4.0, bg.gamma_multiply(0.92));
                    }
                }
            }

            let box_center_screen = project(rect.center());
            let total_h = lines_vec.len() as f32 * lh;
            for (idx, line) in lines_vec.iter().enumerate() {
                let galley = p.layout_no_wrap((*line).to_owned(), font.clone(), stroke.color);
                let local_x = match align {
                    "center" => -galley.size().x * 0.5,
                    "right" => box_w * 0.5 - galley.size().x,
                    _ => -box_w * 0.5,
                };
                let local_y = -total_h * 0.5 + idx as f32 * lh;
                let origin = box_center_screen + rot * vec2(local_x, local_y);
                p.add(epaint::TextShape::new(origin, galley, stroke.color).with_angle(a));
            }
            return;
        }
        _ => {}
    }

    let closed = !matches!(kind(e), "arrow" | "line" | "freedraw")
        || (kind(e) == "line" && is_closed_polyline(&pts));
    let seed = e["seed"].as_u64().unwrap_or(1);

    // 1. Fill interior of closed shapes.
    if closed && pts.len() > 2 && fill != Color32::TRANSPARENT {
        match e["fillStyle"].as_str() {
            Some("hachure") => {
                let h_stroke = Stroke::new((stroke_w * 0.72).max(0.75), fill);
                for seg in lines::hatch(&pts, (8.0 * t.zoom).max(3.5), false, seed, t.zoom) {
                    p.line_segment(seg, h_stroke);
                }
            }
            Some("cross-hatch") => {
                let h_stroke = Stroke::new((stroke_w * 0.72).max(0.75), fill);
                for seg in lines::hatch(&pts, (9.0 * t.zoom).max(4.0), false, seed, t.zoom) {
                    p.line_segment(seg, h_stroke);
                }
                for seg in lines::hatch(&pts, (9.0 * t.zoom).max(4.0), true, seed ^ 0x99, t.zoom) {
                    p.line_segment(seg, h_stroke);
                }
            }
            _ => {
                p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            }
        }
    }

    // 2. Stroke outline using deterministic Rough.js-style double passes.
    let rough = if kind(e) == "freedraw" {
        0.0
    } else {
        num(e, "roughness", 1.0)
    };
    let passes = lines::rough_strokes(&pts, closed, rough, t.zoom, seed);
    let dash = match e["strokeStyle"].as_str() {
        Some("dashed") => 10.0,
        Some("dotted") => 2.5,
        _ => 0.0,
    };

    for (pi, path) in passes.into_iter().enumerate() {
        let pass_stroke = if pi == 0 {
            stroke
        } else {
            Stroke::new((stroke_w * 0.85).max(0.5), stroke.color.gamma_multiply(0.88))
        };
        if dash > 0.0 {
            p.extend(Shape::dashed_line(
                &path,
                pass_stroke,
                dash * t.zoom,
                5.5 * t.zoom,
            ));
        } else {
            p.add(Shape::line(path, pass_stroke));
        }
    }

    // 3. Arrowheads (supports arrow, triangle, bar, dot).
    if kind(e) == "arrow" && pts.len() > 1 {
        for (key, at_start) in [("endArrowhead", false), ("startArrowhead", true)] {
            if let Some(style) = e[key].as_str() {
                let tip = if at_start { pts[0] } else { pts[pts.len() - 1] };
                let (base, len) = lines::head_base(&pts, at_start, 15.0 * t.zoom);
                draw_arrowhead(p, tip, base, len, style, stroke, t.zoom);
            }
        }
    }

    // 4. Junction dots where a wire joins another wire.
    for j in crate::connect::junctions(e) {
        let radius = num(e, "strokeWidth", 2.0) * 0.6 + 2.6;
        p.circle_filled(project(j), (radius * t.zoom).max(1.5), stroke.color);
    }
}

fn draw_arrowhead(
    p: &Painter,
    tip: Pos2,
    base: Pos2,
    path_len: f32,
    style: &str,
    stroke: Stroke,
    zoom: f32,
) {
    let dist = base.distance(tip);
    if dist < 0.5 {
        return;
    }
    let dir = (base - tip) / dist;
    let size = (15.0 * zoom).min(path_len * 0.45).max(5.0 * zoom);
    match style {
        "arrow" => {
            let a = tip + emath::Rot2::from_angle(0.45) * (dir * size);
            let b = tip + emath::Rot2::from_angle(-0.45) * (dir * size);
            // Two strokes rather than one sharp mitre, so the tip stays clean at any zoom.
            p.line_segment([a, tip], stroke);
            p.line_segment([b, tip], stroke);
            p.circle_filled(tip, stroke.width * 0.5, stroke.color);
        }
        "triangle" => {
            let a = tip + emath::Rot2::from_angle(0.40) * (dir * size);
            let b = tip + emath::Rot2::from_angle(-0.40) * (dir * size);
            p.add(Shape::convex_polygon(vec![tip, a, b], stroke.color, stroke));
        }
        "bar" => {
            let perp = vec2(-dir.y, dir.x) * (size * 0.55);
            p.line_segment([tip - perp, tip + perp], stroke);
        }
        "dot" => {
            p.circle_filled(tip, (4.5 * zoom).max(2.5), stroke.color);
        }
        _ => {}
    }
}

/// Returns 9 handles in screen coordinates:
/// 0=TL, 1=TR, 2=BR, 3=BL, 4=Top, 5=Right, 6=Bottom, 7=Left, 8=Rotate.
pub fn handles_for_rect(b: Rect, angle: f32, r: Rect, t: &Tab) -> [Pos2; 9] {
    let pad = 4.0 / t.zoom;
    let br = b.expand(pad);
    let local = [
        br.left_top(),
        br.right_top(),
        br.right_bottom(),
        br.left_bottom(),
        br.center_top(),
        br.right_center(),
        br.center_bottom(),
        br.left_center(),
        br.center_top() - vec2(0.0, 24.0 / t.zoom),
    ];
    local.map(|pt| world_to_screen(rotate(pt, b.center(), angle), r, t))
}

pub fn handles(e: &Value, r: Rect, t: &Tab) -> [Pos2; 9] {
    handles_for_rect(box_of(e), num(e, "angle", 0.0), r, t)
}

/// Draws Excalidraw-style crisp selection frame, corner/edge handles, and rotation lollipop.
pub fn draw_selection_box(
    p: &Painter,
    h: &[Pos2; 9],
    pal: theme::Palette,
    show_handles: bool,
    locked: bool,
) {
    let color = if locked { pal.text_muted } else { pal.selection };
    let mut border = h[..4].to_vec();
    border.push(h[0]);
    p.add(Shape::line(border, Stroke::new(1.0, color)));

    if show_handles && !locked {
        // Rotation stem + circle handle
        p.line_segment([h[4], h[8]], Stroke::new(1.0, color));
        p.circle(h[8], 4.5, pal.canvas, Stroke::new(1.4, color));
        // 4 corner square handles (Excalidraw style: canvas fill + lavender border)
        for q in &h[..4] {
            let hr = Rect::from_center_size(*q, vec2(8.0, 8.0));
            p.rect(hr, 2.0, pal.canvas, Stroke::new(1.4, color), StrokeKind::Middle);
        }
    }
}
