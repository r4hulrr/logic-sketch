use crate::{connect, hops, lines, paint, scene::*, theme};
use eframe::egui::*;
use serde_json::Value;
use std::{fmt::Write, path::Path};

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub dark_mode: bool,
    pub with_background: bool,
    pub scale: f32,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            dark_mode: true,
            with_background: true,
            scale: 2.0,
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn to_hex(c: Color32) -> String {
    if c == Color32::TRANSPARENT || c.a() == 0 {
        return "none".into();
    }
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn color_svg(e: &Value, key: &str, default: &str, dark: bool) -> String {
    let s = e[key].as_str().unwrap_or(default);
    if s == "transparent" || s == "none" {
        return "none".into();
    }
    to_hex(theme::display_color(s, dark))
}

fn pts_attr(pts: &[Pos2]) -> String {
    pts.iter()
        .map(|p| format!("{:.2},{:.2}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn svg(t: &Tab, opts: ExportOptions) -> Result<String, String> {
    let all: Vec<_> = t.elems().iter().enumerate().filter(|(_, e)| visible(e)).collect();
    let hops = hops::find(t);
    let b = all
        .iter()
        .map(|(_, e)| Rect::from_points(&paint::outline(e)))
        .filter(|b| b.is_finite())
        .reduce(|a, b| a.union(b))
        .ok_or("The drawing is empty.")?
        .expand(24.0);

    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="{:.2} {:.2} {:.2} {:.2}">"#,
        (b.width() * opts.scale).ceil(),
        (b.height() * opts.scale).ceil(),
        b.left(),
        b.top(),
        b.width(),
        b.height()
    );

    if opts.with_background {
        let raw_bg = t.scene["appState"]["viewBackgroundColor"]
            .as_str()
            .unwrap_or("#ffffff");
        let bg = to_hex(theme::canvas_bg(raw_bg, opts.dark_mode));
        write!(
            out,
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{bg}"/>"#,
            b.left(),
            b.top(),
            b.width(),
            b.height()
        )
        .unwrap();
    }

    for (index, e) in all {
        let r = box_of(e);
        let (x, y, w, h) = (r.left(), r.top(), r.width(), r.height());
        let c = r.center();
        let stroke = color_svg(e, "strokeColor", "#1e1e1e", opts.dark_mode);
        let fill = color_svg(e, "backgroundColor", "transparent", opts.dark_mode);
        let width = num(e, "strokeWidth", 2.0);
        let opacity = (num(e, "opacity", 100.0) / 100.0).clamp(0.0, 1.0);
        let dash_attr = match e["strokeStyle"].as_str() {
            Some("dashed") => r#" stroke-dasharray="10 6""#,
            Some("dotted") => r#" stroke-dasharray="2.5 5""#,
            _ => "",
        };

        write!(
            out,
            r#"<g opacity="{opacity:.3}" stroke="{stroke}" stroke-width="{width:.2}" stroke-linecap="round" stroke-linejoin="round"{dash_attr}>"#
        )
        .unwrap();

        match kind(e) {
            "frame" => {
                let frame_stroke = if opts.dark_mode { "#5a5a66" } else { "#b4b4c0" };
                let name = e["name"].as_str().unwrap_or("Frame");
                write!(
                    out,
                    r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" rx="6" fill="none" stroke="{frame_stroke}" stroke-width="1.2"/>"#
                )
                .unwrap();
                write!(
                    out,
                    r#"<text x="{:.2}" y="{:.2}" fill="{frame_stroke}" stroke="none" font-family="sans-serif" font-size="13">{}</text>"#,
                    x + 4.0,
                    y - 6.0,
                    escape(name)
                )
                .unwrap();
            }
            "text" => {
                let f = num(e, "fontSize", 20.0);
                let lh = num(e, "lineHeight", 1.25);
                let font_family = match e["fontFamily"].as_i64().unwrap_or(5) {
                    2 | 6 => "sans-serif",
                    3 | 8 => "monospace",
                    _ => "Excalifont, Virgil, sans-serif",
                };
                let align = e["textAlign"].as_str().unwrap_or("left");
                let (anchor_attr, tx) = match align {
                    "center" => ("middle", c.x),
                    "right" => ("end", x + w),
                    _ => ("start", x),
                };
                let deg = num(e, "angle", 0.0).to_degrees();
                let lines_vec: Vec<&str> = e["text"].as_str().unwrap_or("").split('\n').collect();
                let total_h = lines_vec.len() as f32 * f * lh;
                let start_y = c.y - total_h * 0.5 + f * 0.85;
                write!(out, r#"<g transform="rotate({deg:.2} {:.2} {:.2})">"#, c.x, c.y).unwrap();
                for (i, line) in lines_vec.iter().enumerate() {
                    write!(
                        out,
                        r#"<text x="{tx:.2}" y="{:.2}" text-anchor="{anchor_attr}" fill="{stroke}" stroke="none" font-family="{font_family}" font-size="{f:.2}" xml:space="preserve">{}</text>"#,
                        start_y + i as f32 * f * lh,
                        escape(line)
                    )
                    .unwrap();
                }
                out.push_str("</g>");
            }
            "image" => {
                if let Some(url) = e["fileId"]
                    .as_str()
                    .and_then(|id| t.scene["files"][id]["dataURL"].as_str())
                    .filter(|url| url.starts_with("data:image/"))
                {
                    let deg = num(e, "angle", 0.0).to_degrees();
                    write!(
                        out,
                        r#"<image x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" transform="rotate({deg:.2} {:.2} {:.2})" preserveAspectRatio="none" xlink:href="{}"/>"#,
                        c.x,
                        c.y,
                        escape(url)
                    )
                    .unwrap();
                }
            }
            _ => {
                let crossings = hops.get(&index).map_or(&[][..], Vec::as_slice);
                let pts = hops::apply(paint::outline(e), crossings);
                let closed = !matches!(kind(e), "arrow" | "line" | "freedraw")
                    || (kind(e) == "line" && paint::is_closed_polyline(&pts));
                let seed = e["seed"].as_u64().unwrap_or(1);

                if closed && pts.len() > 2 && fill != "none" {
                    match e["fillStyle"].as_str() {
                        Some("hachure") | Some("cross-hatch") => {
                            let step = 8.0;
                            for seg in lines::hatch(&pts, step, false, seed, 1.0) {
                                write!(
                                    out,
                                    r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{fill}" stroke-width="{:.2}"/>"#,
                                    seg[0].x,
                                    seg[0].y,
                                    seg[1].x,
                                    seg[1].y,
                                    (width * 0.72).max(0.8)
                                )
                                .unwrap();
                            }
                            if e["fillStyle"] == "cross-hatch" {
                                for seg in lines::hatch(&pts, step, true, seed ^ 0x99, 1.0) {
                                    write!(
                                        out,
                                        r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{fill}" stroke-width="{:.2}"/>"#,
                                        seg[0].x,
                                        seg[0].y,
                                        seg[1].x,
                                        seg[1].y,
                                        (width * 0.72).max(0.8)
                                    )
                                    .unwrap();
                                }
                            }
                        }
                        _ => {
                            write!(
                                out,
                                r#"<polygon points="{}" fill="{fill}" stroke="none"/>"#,
                                pts_attr(&pts)
                            )
                            .unwrap();
                        }
                    }
                }

                let rough = if kind(e) == "freedraw" {
                    0.0
                } else {
                    num(e, "roughness", 1.0)
                };
                for pass in lines::rough_strokes(&pts, closed, rough, 1.0, seed) {
                    write!(
                        out,
                        r#"<polyline points="{}" fill="none"/>"#,
                        pts_attr(&pass)
                    )
                    .unwrap();
                }

                for j in connect::junctions(e) {
                    write!(
                        out,
                        r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{stroke}" stroke="none"/>"#,
                        j.x,
                        j.y,
                        width * 0.6 + 2.6
                    )
                    .unwrap();
                }

                if kind(e) == "arrow" && pts.len() > 1 {
                    for (key, tip, at_start) in [
                        ("endArrowhead", pts[pts.len() - 1], false),
                        ("startArrowhead", pts[0], true),
                    ] {
                        let (prev, len) = lines::head_base(&pts, at_start, 15.0);
                        let Some(style) = e[key].as_str() else {
                            continue;
                        };
                        let dist = prev.distance(tip);
                        if dist < 0.5 {
                            continue;
                        }
                        let v = (prev - tip) / dist * 15.0_f32.min(len * 0.45).max(5.0);
                        match style {
                            "arrow" => {
                                let a = tip + emath::Rot2::from_angle(0.45) * v;
                                let b = tip + emath::Rot2::from_angle(-0.45) * v;
                                write!(
                                    out,
                                    r#"<polyline points="{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}" fill="none"/>"#,
                                    a.x, a.y, tip.x, tip.y, b.x, b.y
                                )
                                .unwrap();
                            }
                            "triangle" => {
                                let a = tip + emath::Rot2::from_angle(0.40) * v;
                                let b = tip + emath::Rot2::from_angle(-0.40) * v;
                                write!(
                                    out,
                                    r#"<polygon points="{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}" fill="{stroke}"/>"#,
                                    tip.x, tip.y, a.x, a.y, b.x, b.y
                                )
                                .unwrap();
                            }
                            "bar" => {
                                let perp = vec2(-v.y, v.x) * 0.55;
                                write!(
                                    out,
                                    r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}"/>"#,
                                    tip.x - perp.x,
                                    tip.y - perp.y,
                                    tip.x + perp.x,
                                    tip.y + perp.y
                                )
                                .unwrap();
                            }
                            "dot" => {
                                write!(
                                    out,
                                    r#"<circle cx="{:.2}" cy="{:.2}" r="4.5" fill="{stroke}"/>"#,
                                    tip.x, tip.y
                                )
                                .unwrap();
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    Ok(out)
}

pub fn write(t: &Tab, path: &Path, png: bool, opts: ExportOptions) -> Result<(), String> {
    let s = svg(t, opts)?;
    if !png {
        return atomic(path, s.as_bytes());
    }
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_font_data(theme::EXCALIFONT_BYTES.to_vec());
    options.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&s, &options).map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    if u64::from(size.width()) * u64::from(size.height()) > 64_000_000 {
        return Err("The drawing exceeds 64 megapixels. Export SVG for this size.".into());
    }
    let mut pixels = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or("Cannot allocate export image")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    atomic(path, &pixels.encode_png().map_err(|e| e.to_string())?)
}
