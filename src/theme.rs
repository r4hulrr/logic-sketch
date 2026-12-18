use eframe::egui::*;

pub const EXCALIFONT_BYTES: &[u8] = include_bytes!("../assets/Excalifont-Regular.ttf");
pub const INTER_BYTES: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");

/// Excalidraw's exact quick stroke colors (light-mode canonical values, saved in JSON).
pub const STROKE_SWATCHES: [&str; 6] = [
    "#1e1e1e", "#e03131", "#2f9e44", "#1971c2", "#f08c00", "#9c36b5",
];

/// Excalidraw's exact quick background fill colors.
pub const FILL_SWATCHES: [&str; 6] = [
    "transparent",
    "#ffc9c9",
    "#b2f2bb",
    "#a5d8ff",
    "#ffec99",
    "#eebefa",
];

/// Canvas background presets (canonical light hex values; dark mode applies Excalidraw's filter).
pub const CANVAS_BG_SWATCHES: [&str; 5] = [
    "#ffffff", "#f8f9fa", "#f5faff", "#fffce8", "#fdf8f6",
];

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub island: Color32,
    pub island_border: Color32,
    pub sidebar: Color32,
    pub sidebar_border: Color32,
    pub tab_bar: Color32,
    pub tab_active: Color32,
    pub chrome_surface: Color32,
    pub chrome_hover: Color32,
    pub chrome_active: Color32,
    pub chrome_border: Color32,
    pub hover: Color32,
    pub active_bg: Color32,
    pub active_fg: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub divider: Color32,
    pub danger: Color32,
    pub selection: Color32,
    pub shadow: Color32,
    pub grid_dot: Color32,
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                canvas: Color32::from_rgb(18, 18, 18),           // #121212 exact Excalidraw dark
                island: Color32::from_rgb(35, 35, 41),           // #232329 exact Excalidraw island
                island_border: Color32::from_rgb(49, 49, 58),    // #31313a subtle hairline
                sidebar: Color32::from_rgb(17, 17, 19),          // #111113 unified obsidian shell
                sidebar_border: Color32::from_rgb(31, 31, 36),   // #1f1f24 whisper hairline
                tab_bar: Color32::from_rgb(17, 17, 19),          // #111113 matches sidebar shell
                tab_active: Color32::from_rgb(30, 30, 35),       // #1e1e23 neutral monochrome active tab
                chrome_surface: Color32::from_rgb(25, 25, 29),   // #19191d subtle button surface
                chrome_hover: Color32::from_rgb(31, 31, 36),     // #1f1f24 soft neutral hover
                chrome_active: Color32::from_rgb(37, 37, 43),    // #25252b Antigravity active pill
                chrome_border: Color32::from_rgb(38, 38, 44),    // #26262c subtle chrome hairline
                hover: Color32::from_rgb(46, 45, 57),            // #2e2d39 Excalidraw island hover
                active_bg: Color32::from_rgb(64, 62, 106),       // #403e6a Excalidraw active tool
                active_fg: Color32::from_rgb(224, 223, 255),     // #e0dfff Excalidraw active icon
                accent: Color32::from_rgb(168, 165, 255),        // #a8a5ff Excalidraw canvas accent
                text: Color32::from_rgb(236, 236, 239),          // #ececef crisp Inter primary text
                text_secondary: Color32::from_rgb(156, 156, 164),// #9c9ca4 clean secondary text
                text_muted: Color32::from_rgb(112, 112, 121),    // #707079 muted labels
                divider: Color32::from_rgb(38, 38, 44),          // #26262c
                danger: Color32::from_rgb(240, 82, 82),          // #f05252
                selection: Color32::from_rgb(168, 165, 255),     // #a8a5ff
                shadow: Color32::from_black_alpha(110),
                grid_dot: Color32::from_rgb(46, 46, 52),
            }
        } else {
            Self {
                dark: false,
                canvas: Color32::from_rgb(255, 255, 255),
                island: Color32::from_rgb(255, 255, 255),
                island_border: Color32::from_rgb(232, 232, 238),
                sidebar: Color32::from_rgb(246, 246, 248),
                sidebar_border: Color32::from_rgb(232, 232, 237),
                tab_bar: Color32::from_rgb(246, 246, 248),
                tab_active: Color32::from_rgb(255, 255, 255),
                chrome_surface: Color32::from_rgb(252, 252, 254),
                chrome_hover: Color32::from_rgb(236, 236, 241),
                chrome_active: Color32::from_rgb(230, 230, 236),
                chrome_border: Color32::from_rgb(224, 224, 231),
                hover: Color32::from_rgb(241, 240, 255),
                active_bg: Color32::from_rgb(224, 223, 255),
                active_fg: Color32::from_rgb(3, 0, 100),
                accent: Color32::from_rgb(105, 101, 219),
                text: Color32::from_rgb(24, 24, 28),
                text_secondary: Color32::from_rgb(92, 92, 104),
                text_muted: Color32::from_rgb(134, 134, 146),
                divider: Color32::from_rgb(228, 228, 234),
                danger: Color32::from_rgb(224, 49, 49),
                selection: Color32::from_rgb(105, 101, 219),
                shadow: Color32::from_black_alpha(28),
                grid_dot: Color32::from_rgb(212, 212, 220),
            }
        }
    }

    pub fn island_frame(&self) -> Frame {
        Frame::new()
            .fill(self.island)
            .stroke(Stroke::new(1.0, self.island_border))
            .corner_radius(CornerRadius::same(8))
            .shadow(Shadow {
                offset: [0, 2],
                blur: 10,
                spread: 0,
                color: self.shadow,
            })
    }
}

/// Applies Excalidraw's exact dark-mode filter: CSS `invert(93%) hue-rotate(180deg)`.
pub fn apply_dark_filter(c: Color32) -> Color32 {
    if c.a() == 0 {
        return c;
    }
    let inv = |v: u8| -> f32 {
        let f = v as f32 / 255.0;
        0.93 * (1.0 - f) + 0.07 * f
    };
    let r = inv(c.r());
    let g = inv(c.g());
    let b = inv(c.b());
    let nr = (-0.574 * r + 1.430 * g + 0.144 * b).clamp(0.0, 1.0);
    let ng = (0.426 * r + 0.430 * g + 0.144 * b).clamp(0.0, 1.0);
    let nb = (0.426 * r + 1.430 * g - 0.856 * b).clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (nr * 255.0).round() as u8,
        (ng * 255.0).round() as u8,
        (nb * 255.0).round() as u8,
        c.a(),
    )
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("transparent") || s.eq_ignore_ascii_case("none") {
        return Some(Color32::TRANSPARENT);
    }
    Color32::from_hex(s).ok()
}

/// Converts a canonical Excalidraw hex color to display color in the current theme.
pub fn display_color(hex: &str, dark: bool) -> Color32 {
    let Some(c) = parse_hex(hex) else {
        return if dark {
            Color32::from_rgb(211, 211, 211)
        } else {
            Color32::from_rgb(30, 30, 30)
        };
    };
    if c == Color32::TRANSPARENT {
        return c;
    }
    if dark {
        apply_dark_filter(c)
    } else {
        c
    }
}

pub fn canvas_bg(scene_bg: &str, dark: bool) -> Color32 {
    if scene_bg.eq_ignore_ascii_case("#ffffff") || scene_bg.is_empty() {
        return Palette::for_mode(dark).canvas;
    }
    display_color(scene_bg, dark)
}

pub fn excalifont_family() -> FontFamily {
    FontFamily::Name("Excalifont".into())
}

/// Maps Excalidraw's numeric `fontFamily` to our registered egui `FontFamily`.
pub fn element_font_family(font_family_id: i64) -> FontFamily {
    match font_family_id {
        2 | 6 => FontFamily::Proportional,
        3 | 8 => FontFamily::Monospace,
        _ => excalifont_family(),
    }
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        FontData::from_static(INTER_BYTES).into(),
    );
    fonts.font_data.insert(
        "Excalifont".to_owned(),
        FontData::from_static(EXCALIFONT_BYTES).into(),
    );
    // Use crisp Inter as primary UI font (with egui's built-in fonts as fallback for symbols).
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "Inter".to_owned());
    }
    fonts.families.insert(
        excalifont_family(),
        vec!["Excalifont".to_owned(), "Inter".to_owned()],
    );
    ctx.set_fonts(fonts);
}

pub fn apply_visuals(ctx: &Context, dark: bool) {
    let pal = Palette::for_mode(dark);
    ctx.set_theme(if dark {
        ThemePreference::Dark
    } else {
        ThemePreference::Light
    });
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(if dark {
        SystemTheme::Dark
    } else {
        SystemTheme::Light
    }));
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = pal.sidebar;
    v.window_fill = pal.island;
    v.window_stroke = Stroke::new(1.0, pal.island_border);
    v.window_corner_radius = CornerRadius::same(10);
    v.window_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: pal.shadow,
    };
    v.menu_corner_radius = CornerRadius::same(8);
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: pal.shadow,
    };
    v.extreme_bg_color = pal.canvas;
    v.faint_bg_color = pal.chrome_surface;
    v.override_text_color = Some(pal.text);
    v.selection.bg_fill = pal.chrome_active;
    v.selection.stroke = Stroke::new(1.0, pal.chrome_border);

    v.widgets.noninteractive.bg_fill = pal.chrome_surface;
    v.widgets.noninteractive.weak_bg_fill = pal.chrome_surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.chrome_border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);

    v.widgets.inactive.bg_fill = pal.chrome_surface;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = pal.chrome_hover;
    v.widgets.hovered.weak_bg_fill = pal.chrome_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.chrome_border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = pal.chrome_active;
    v.widgets.active.weak_bg_fill = pal.chrome_active;
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.chrome_border);
    v.widgets.active.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));
        s.spacing.button_padding = vec2(8.0, 5.0);
        s.spacing.item_spacing = vec2(6.0, 5.0);
    });
}
