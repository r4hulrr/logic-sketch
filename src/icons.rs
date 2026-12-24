use crate::theme::Palette;
use eframe::egui::*;

pub fn icon(p: &Painter, c: Pos2, name: &str, color: Color32) {
    let s = Stroke::new(1.5, color);
    let thin = Stroke::new(1.25, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| c + vec2(*x, *y)).collect(),
            s,
        ));
    };
    match name {
        // A wire with square terminals, as in a schematic editor.
        "wire" => {
            line(&[(-4.0, 5.0), (0.0, 5.0), (0.0, -5.0), (4.0, -5.0)]);
            for d in [vec2(-5.5, 5.0), vec2(5.5, -5.0)] {
                p.rect_stroke(Rect::from_center_size(c + d, vec2(3.4, 3.4)), 0.6, thin, StrokeKind::Middle);
            }
        }
        "path-straight" => line(&[(-6.5, 4.5), (6.5, -4.5)]),
        "path-elbow" => line(&[(-7.0, 4.5), (0.0, 4.5), (0.0, -4.5), (7.0, -4.5)]),
        "path-curved" => {
            let pts = crate::lines::curve_through(
                &[(-7.0, 4.5), (-2.0, 3.2), (2.0, -3.2), (7.0, -4.5)].map(|(x, y)| c + vec2(x, y)),
            );
            p.add(Shape::line(pts, s));
        }
        "dir-none" | "dir-end" | "dir-start" | "dir-both" => {
            line(&[(-7.0, 0.0), (7.0, 0.0)]);
            if matches!(name, "dir-end" | "dir-both") {
                line(&[(3.5, -3.5), (7.0, 0.0), (3.5, 3.5)]);
            }
            if matches!(name, "dir-start" | "dir-both") {
                line(&[(-3.5, -3.5), (-7.0, 0.0), (-3.5, 3.5)]);
            }
        }
        "tip-arrow" => {
            line(&[(-6.5, 0.0), (6.0, 0.0)]);
            line(&[(1.5, -4.5), (6.0, 0.0), (1.5, 4.5)]);
        }
        "tip-triangle" => {
            line(&[(-6.5, 0.0), (0.5, 0.0)]);
            let tri = [(0.0, -4.5), (7.0, 0.0), (0.0, 4.5)].map(|(x, y)| c + vec2(x, y));
            p.add(Shape::convex_polygon(tri.to_vec(), color, Stroke::NONE));
        }
        "tip-bar" => {
            line(&[(-6.5, 0.0), (5.5, 0.0)]);
            line(&[(5.5, -5.0), (5.5, 5.0)]);
        }
        "tip-dot" => {
            line(&[(-6.5, 0.0), (3.0, 0.0)]);
            p.circle_filled(c + vec2(4.0, 0.0), 3.2, color);
        }
        "forward" | "front" | "backward" | "back" => {
            let up = if matches!(name, "forward" | "front") { 1.0 } else { -1.0 };
            let end = matches!(name, "front" | "back");
            let tip = if end { -3.0 } else { -6.0 };
            line(&[(0.0, 6.0 * up), (0.0, tip * up)]);
            line(&[(-4.0, (tip + 4.0) * up), (0.0, tip * up), (4.0, (tip + 4.0) * up)]);
            if end {
                line(&[(-5.5, -6.5 * up), (5.5, -6.5 * up)]);
            }
        }
        "align_left" | "align_center_h" | "align_right" | "align_top" | "align_center_v"
        | "align_bottom" => {
            let flat = matches!(name, "align_left" | "align_center_h" | "align_right");
            // -1, 0, 1: near edge, middle, far edge.
            let k = match name {
                "align_left" | "align_top" => -1.0,
                "align_right" | "align_bottom" => 1.0,
                _ => 0.0,
            };
            let at = |along: f32, across: f32| {
                c + if flat { vec2(along, across) } else { vec2(across, along) }
            };
            p.line_segment([at(k * 6.5, -7.0), at(k * 6.5, 7.0)], thin);
            for (across, len) in [(-3.0, 10.0), (3.0, 6.0)] {
                let mid = k * (4.5 - len * 0.5);
                let half = if flat { vec2(len * 0.5, 1.6) } else { vec2(1.6, len * 0.5) };
                p.rect_filled(Rect::from_center_size(at(mid, across), half * 2.0), 0.8, color);
            }
        }
        "lock" => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(0.0, 2.5), vec2(10.0, 7.5)),
                1.5,
                s,
                StrokeKind::Middle,
            );
            line(&[(-3.0, -1.0), (-3.0, -4.5), (-1.5, -6.5), (1.5, -6.5), (3.0, -4.5), (3.0, -1.0)]);
        }
        "unlock" => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(0.0, 2.5), vec2(10.0, 7.5)),
                1.5,
                s,
                StrokeKind::Middle,
            );
            line(&[(-3.0, -1.0), (-3.0, -4.5), (-1.5, -6.5), (1.5, -6.5), (3.0, -5.0)]);
        }
        "select" => {
            line(&[(-4.5, -6.5), (5.5, 1.0), (1.0, 2.0), (-1.0, 6.5), (-4.5, -6.5)]);
        }
        "hand" => {
            line(&[
                (-5.5, 0.5),
                (-4.0, -1.0),
                (-2.0, 1.0),
                (-2.0, -5.5),
                (-0.2, -6.5),
                (1.0, -2.0),
                (1.8, -5.5),
                (3.5, -4.5),
                (4.2, -1.0),
                (6.0, -1.0),
                (5.5, 4.5),
                (2.5, 6.5),
                (-1.5, 6.5),
                (-5.5, 0.5),
            ]);
        }
        "rectangle" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(13.0, 11.0)),
                2.5,
                s,
                StrokeKind::Middle,
            );
        }
        "diamond" => line(&[(0.0, -7.0), (7.0, 0.0), (0.0, 7.0), (-7.0, 0.0), (0.0, -7.0)]),
        "ellipse" => {
            p.circle_stroke(c, 6.5, s);
        }
        "arrow" => {
            line(&[(-6.5, 0.0), (6.5, 0.0)]);
            line(&[(2.0, -4.5), (6.5, 0.0), (2.0, 4.5)]);
        }
        "line" => line(&[(-6.5, 0.0), (6.5, 0.0)]),
        "freedraw" => {
            line(&[
                (-5.5, 5.5),
                (-4.5, 1.8),
                (2.5, -5.5),
                (5.5, -2.5),
                (-1.8, 4.5),
                (-5.5, 5.5),
            ]);
        }
        "text" => {
            line(&[(-4.5, 6.0), (0.0, -6.0), (4.5, 6.0)]);
            line(&[(-2.8, 2.0), (2.8, 2.0)]);
        }
        "image" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(14.0, 11.5)),
                2.0,
                s,
                StrokeKind::Middle,
            );
            line(&[(-5.5, 3.8), (-1.8, 0.0), (1.0, 2.8), (3.8, -0.8), (6.0, 1.8)]);
            p.circle_filled(c + vec2(-2.8, -2.6), 1.1, color);
        }
        "eraser" => {
            line(&[
                (-5.5, 2.0),
                (0.8, -5.5),
                (6.5, -0.5),
                (1.0, 5.5),
                (-2.2, 5.5),
                (-5.5, 2.0),
            ]);
            line(&[(-2.5, -1.0), (2.8, 3.6)]);
        }
        "frame" => {
            line(&[(-4.0, -7.0), (-4.0, 7.0)]);
            line(&[(4.0, -7.0), (4.0, 7.0)]);
            line(&[(-7.0, -4.0), (7.0, -4.0)]);
            line(&[(-7.0, 4.0), (7.0, 4.0)]);
        }
        "laser" => {
            line(&[(-6.0, 6.0), (3.0, -3.0)]);
            p.circle_filled(c + vec2(4.0, -4.0), 2.2, color);
            line(&[(4.0, -7.5), (4.0, -6.2)]);
            line(&[(7.5, -4.0), (6.2, -4.0)]);
        }
        "more" => {
            p.circle_filled(c + vec2(0.0, -4.5), 1.3, color);
            p.circle_filled(c, 1.3, color);
            p.circle_filled(c + vec2(0.0, 4.5), 1.3, color);
        }
        "menu" => {
            line(&[(-6.0, -4.5), (6.0, -4.5)]);
            line(&[(-6.0, 0.0), (6.0, 0.0)]);
            line(&[(-6.0, 4.5), (6.0, 4.5)]);
        }
        "side" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(14.5, 11.5)),
                2.0,
                s,
                StrokeKind::Middle,
            );
            line(&[(-2.5, -5.5), (-2.5, 5.5)]);
        }
        "library" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(13.0, 13.0)),
                2.0,
                thin,
                StrokeKind::Middle,
            );
            line(&[(0.0, -6.0), (0.0, 6.0)]);
            line(&[(-4.0, -2.5), (-2.0, -2.5)]);
            line(&[(-4.0, 1.0), (-2.0, 1.0)]);
            line(&[(2.0, -2.5), (4.0, -2.5)]);
        }
        "undo" => {
            line(&[(-5.5, -1.0), (1.5, -1.0), (4.5, 0.5), (5.0, 3.5), (2.5, 5.5), (-2.0, 5.5)]);
            line(&[(-2.0, -4.5), (-5.5, -1.0), (-2.0, 2.5)]);
        }
        "redo" => {
            line(&[(5.5, -1.0), (-1.5, -1.0), (-4.5, 0.5), (-5.0, 3.5), (-2.5, 5.5), (2.0, 5.5)]);
            line(&[(2.0, -4.5), (5.5, -1.0), (2.0, 2.5)]);
        }
        "help" => {
            p.circle_stroke(c, 7.0, thin);
            p.text(
                c + vec2(0.0, 0.5),
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(11.5),
                color,
            );
        }
        "hachure" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(12.0, 12.0)), 2.0, thin, StrokeKind::Middle);
            line(&[(-4.5, 0.0), (0.0, -4.5)]);
            line(&[(-4.5, 4.5), (4.5, -4.5)]);
            line(&[(0.0, 4.5), (4.5, 0.0)]);
        }
        "cross-hatch" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(12.0, 12.0)), 2.0, thin, StrokeKind::Middle);
            line(&[(-4.5, 4.5), (4.5, -4.5)]);
            line(&[(-4.5, -4.5), (4.5, 4.5)]);
        }
        "solid" => {
            p.rect_filled(Rect::from_center_size(c, vec2(12.0, 12.0)), 2.0, color);
        }
        "sharp" => {
            line(&[(-5.0, 5.0), (-5.0, -5.0), (5.0, -5.0)]);
        }
        "round" => {
            line(&[(-5.0, 5.0), (-5.0, -1.0), (-3.5, -3.5), (-1.0, -5.0), (5.0, -5.0)]);
        }
        "stroke-thin" => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(1.2, color));
        }
        "stroke-bold" => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(2.5, color));
        }
        "stroke-extra" => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(4.2, color));
        }
        "line-solid" => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(1.6, color));
        }
        "line-dashed" => {
            p.line_segment([c + vec2(-6.0, 0.0), c + vec2(-2.0, 0.0)], Stroke::new(1.6, color));
            p.line_segment([c + vec2(2.0, 0.0), c + vec2(6.0, 0.0)], Stroke::new(1.6, color));
        }
        "line-dotted" => {
            for dx in [-5.0, -1.7, 1.7, 5.0] {
                p.circle_filled(c + vec2(dx, 0.0), 1.1, color);
            }
        }
        "rough-0" => {
            line(&[(-6.0, 2.0), (-2.0, -2.0), (2.0, 2.0), (6.0, -2.0)]);
        }
        "rough-1" => {
            line(&[(-6.0, 2.0), (-3.0, -2.5), (0.0, 1.5), (3.0, -2.0), (6.0, 1.0)]);
        }
        "rough-2" => {
            line(&[(-6.0, 3.0), (-3.5, -3.5), (-1.0, 3.0), (1.5, -3.0), (4.0, 2.5), (6.0, -2.0)]);
        }
        "mark" => {
            line(&[(-6.5, -2.5), (0.0, -6.5), (6.5, -2.5), (0.0, 1.5), (-6.5, -2.5)]);
            line(&[(-6.5, 1.5), (0.0, 5.5), (6.5, 1.5)]);
        }
        _ => {}
    }
}

/// Excalidraw-style square toolbar icon button with optional tiny bottom-right shortcut badge.
pub fn toolbar_button(
    ui: &mut Ui,
    name: &str,
    tooltip: &str,
    hint: &str,
    active: bool,
    pal: Palette,
) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let p = ui.painter();
    if active || resp.hovered() {
        p.rect_filled(r, 7.0, if active { pal.active_bg } else { pal.hover });
    }
    let fg = if active { pal.active_fg } else { pal.text };
    icon(p, r.center(), name, fg);
    if !hint.is_empty() {
        p.text(
            pos2(r.right() - 3.5, r.bottom() - 2.0),
            Align2::RIGHT_BOTTOM,
            hint,
            FontId::proportional(9.0),
            if active {
                pal.active_fg.gamma_multiply(0.8)
            } else {
                pal.text_muted
            },
        );
    }
    resp.on_hover_text(tooltip)
}

/// Compact square icon button used inside floating property panels & controls.
pub fn small_icon_button(
    ui: &mut Ui,
    name: &str,
    tooltip: &str,
    active: bool,
    pal: Palette,
) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let p = ui.painter();
    let bg = if active {
        pal.active_bg
    } else if resp.hovered() {
        pal.hover
    } else if pal.dark {
        Color32::from_rgb(44, 44, 52)
    } else {
        Color32::from_rgb(242, 242, 247)
    };
    p.rect_filled(r, 6.0, bg);
    icon(p, r.center(), name, if active { pal.active_fg } else { pal.text });
    resp.on_hover_text(tooltip)
}

/// Bold, solid-filled sculptural monochrome brand marks (4 selectable concepts).
pub fn brand_logo(p: &Painter, c: Pos2, style: u8, fg: Color32, bg: Color32) {
    match style % 4 {
        // 1: Solid AND-gate silhouette with crisp negative-space diagonal nib cutout
        0 => {
            let mut pts = vec![c + vec2(-7.5, -7.5), c + vec2(-0.5, -7.5)];
            for i in 0..=14 {
                let a = -std::f32::consts::FRAC_PI_2
                    + (i as f32 / 14.0) * std::f32::consts::PI;
                pts.push(c + vec2(-0.5 + a.cos() * 7.5, a.sin() * 7.5));
            }
            pts.push(c + vec2(-7.5, 7.5));
            p.add(Shape::convex_polygon(pts, fg, Stroke::NONE));
            // Diagonal negative-space pen-nib cutout
            let nib = vec![
                c + vec2(-8.0, 6.0),
                c + vec2(-2.2, 0.2),
                c + vec2(3.2, -2.8),
                c + vec2(0.2, 2.6),
                c + vec2(-5.5, 8.2),
            ];
            p.add(Shape::convex_polygon(nib, bg, Stroke::NONE));
            p.circle_filled(c + vec2(-0.3, 0.3), 1.35, fg);
        }
        // 2: Ultra-clean solid NAND-gate capsule + dot
        1 => {
            let mut pts = vec![c + vec2(-8.5, -6.5), c + vec2(-3.0, -6.5)];
            for i in 0..=14 {
                let a = -std::f32::consts::FRAC_PI_2
                    + (i as f32 / 14.0) * std::f32::consts::PI;
                pts.push(c + vec2(-3.0 + a.cos() * 6.5, a.sin() * 6.5));
            }
            pts.push(c + vec2(-8.5, 6.5));
            p.add(Shape::convex_polygon(pts, fg, Stroke::NONE));
            p.circle_filled(c + vec2(6.5, 0.0), 2.3, fg);
        }
        // 3: Angular circuit-trace "L" ending in a sleek nib tip
        2 => {
            // Vertical bar
            p.rect_filled(
                Rect::from_min_max(c + vec2(-7.5, -7.5), c + vec2(-4.0, 3.2)),
                0.5,
                fg,
            );
            // Chamfered corner + horizontal bar
            let corner = vec![
                c + vec2(-7.5, 3.0),
                c + vec2(-4.0, 3.0),
                c + vec2(-2.0, 4.5),
                c + vec2(-2.0, 7.5),
                c + vec2(-4.5, 7.5),
            ];
            p.add(Shape::convex_polygon(corner, fg, Stroke::NONE));
            p.rect_filled(
                Rect::from_min_max(c + vec2(-2.2, 4.3), c + vec2(1.0, 7.5)),
                0.5,
                fg,
            );
            // Sleek pointed nib on right
            let nib = vec![
                c + vec2(2.2, 3.2),
                c + vec2(8.2, 5.8),
                c + vec2(2.2, 8.4),
            ];
            p.add(Shape::convex_polygon(nib, fg, Stroke::NONE));
            p.circle_filled(c + vec2(4.2, 5.8), 1.0, bg);
        }
        // 4: Diamond logic node fused with a fountain stylus nib
        _ => {
            let diamond = vec![
                c + vec2(0.0, -8.2),
                c + vec2(5.2, -3.2),
                c + vec2(0.0, 1.5),
                c + vec2(-5.2, -3.2),
            ];
            p.add(Shape::convex_polygon(diamond, fg, Stroke::NONE));
            let nib = vec![
                c + vec2(-3.6, 0.4),
                c + vec2(3.6, 0.4),
                c + vec2(0.0, 8.2),
            ];
            p.add(Shape::convex_polygon(nib, fg, Stroke::NONE));
            p.line_segment([c + vec2(0.0, 3.0), c + vec2(0.0, 8.2)], Stroke::new(1.1, bg));
            p.circle_filled(c + vec2(0.0, 2.7), 1.15, bg);
        }
    }
}
