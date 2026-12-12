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
