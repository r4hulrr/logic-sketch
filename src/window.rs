use super::*;
use crate::projects::ProjectAction;
use crate::theme::{self, Palette};

impl App {
    fn render_top_tab_bar(&mut self, ctx: &Context, pal: Palette, enabled: bool) {
        if self.zen_mode {
            return;
        }
        TopBottomPanel::top("tabs-bar")
            .exact_height(34.0)
            .frame(
                Frame::new()
                    .fill(pal.tab_bar)
                    .stroke(Stroke::new(1.0, pal.sidebar_border))
                    .inner_margin(Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                ui.horizontal_centered(|ui| {
                    // Collapsible Projects Sidebar toggle button
                    if icons::small_icon_button(
                        ui,
                        "side",
                        "Toggle Projects sidebar (Ctrl+B)",
                        self.side,
                        pal,
                    )
                    .clicked()
                    {
                        self.action(ctx, "side");
                    }
                    ui.add_space(4.0);

                    let mut switch = None;
                    let mut close = None;
                    let mut add = false;

                    ScrollArea::horizontal()
                        .id_salt("tab-strip-scroll")
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for (i, t) in self.tabs.iter().enumerate() {
                                    let is_active = i == self.active;
                                    Frame::new()
                                        .fill(if is_active {
                                            pal.tab_active
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(if is_active {
                                            Stroke::new(1.0, pal.island_border)
                                        } else {
                                            Stroke::NONE
                                        })
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                if t.dirty {
                                                    let (dr, _) = ui.allocate_exact_size(
                                                        vec2(6.0, 6.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        dr.center(),
                                                        3.0,
                                                        pal.accent,
                                                    );
                                                }
                                                let lbl = RichText::new(&t.label)
                                                    .size(12.5)
                                                    .color(if is_active {
                                                        pal.text
                                                    } else {
                                                        pal.text_muted
                                                    });
                                                let resp = ui.add(Button::new(lbl).frame(false));
                                                if resp.clicked() {
                                                    switch = Some(i);
                                                }
                                                if resp.middle_clicked() {
                                                    close = Some(i);
                                                }
                                                if ui
                                                    .add(
                                                        Button::new(
                                                            RichText::new("×")
                                                                .size(12.0)
                                                                .color(pal.text_muted),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .on_hover_text("Close tab (Ctrl+W)")
                                                    .clicked()
                                                {
                                                    close = Some(i);
                                                }
                                            });
                                        });
                                }
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("+").size(15.0).color(pal.text_muted),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("New drawing tab (Ctrl+N)")
                                    .clicked()
                                {
                                    add = true;
                                }
                            });
                        });

                    if add {
                        self.action(ctx, "new");
                    }
                    if let Some(i) = switch {
                        self.switch(i);
                    }
                    if let Some(i) = close {
                        self.switch(i);
                        self.action(ctx, "close");
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let t = &self.tabs[self.active];
                        if t.dirty {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new("Save").size(11.5).color(pal.active_fg),
                                    )
                                    .fill(pal.active_bg)
                                    .corner_radius(5.0),
                                )
                                .on_hover_text("Save (Ctrl+S)")
                                .clicked()
                            {
                                self.action(ctx, "save");
                            }
                        } else if t.path.is_some() {
                            ui.label(RichText::new("Saved").size(11.0).color(pal.text_muted));
                        }
                    });
                });
            });
    }

    fn render_projects_sidebar(&mut self, ctx: &Context, pal: Palette, enabled: bool) {
        if !self.side || self.zen_mode {
            return;
        }
        SidePanel::left("projects-sidebar")
            .resizable(true)
            .default_width(220.0)
            .width_range(165.0..=380.0)
            .frame(
                Frame::new()
                    .fill(pal.sidebar)
                    .stroke(Stroke::new(1.0, pal.sidebar_border))
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    icons::icon(ui.painter(), r.center(), "mark", pal.accent);
                    ui.label(RichText::new("Projects").strong().size(14.0).color(pal.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new(RichText::new("×").color(pal.text_muted)).frame(false))
                            .on_hover_text("Hide sidebar (Ctrl+B)")
                            .clicked()
                        {
                            self.action(ctx, "side");
                        }
                        if ui
                            .add(Button::new(RichText::new("↻").color(pal.text_muted)).frame(false))
                            .on_hover_text("Refresh project folders")
                            .clicked()
                        {
                            for p in &mut self.projects {
                                p.refresh();
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        Button::new(RichText::new("+  Open project folder").size(12.5))
                            .fill(pal.island)
                            .stroke(Stroke::new(1.0, pal.island_border))
                            .corner_radius(6.0),
                    )
                    .clicked()
                {
                    self.action(ctx, "folder");
                }
                ui.add_space(8.0);

                let active_path = self.tabs[self.active].path.clone();
                let mut open_path = None;
                let mut new_in_dir = None;
                let mut remove_idx = None;
                let mut changed = false;

                ScrollArea::vertical()
                    .id_salt("projects-tree")
                    .show(ui, |ui| {
                        if self.projects.is_empty() {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("Open a folder to organize and switch between .excalidraw diagrams across projects.")
                                    .small()
                                    .color(pal.text_muted),
                            );
                        } else {
                            for (i, p) in self.projects.iter_mut().enumerate() {
                                let (act, tog) = p.ui(ui, active_path.as_deref(), pal);
                                changed |= tog;
                                match act {
                                    ProjectAction::Open(path) => open_path = Some(path),
                                    ProjectAction::NewInFolder(dir) => new_in_dir = Some(dir),
                                    ProjectAction::Remove => remove_idx = Some(i),
                                    ProjectAction::None => {}
                                }
                                ui.add_space(4.0);
                            }
                        }

                        if self.tabs.len() > 1 {
                            ui.add_space(14.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("OPEN TABS")
                                    .size(10.5)
                                    .strong()
                                    .color(pal.text_muted),
                            );
                            ui.add_space(4.0);
                            let mut pick_tab = None;
                            for (i, tab) in self.tabs.iter().enumerate() {
                                let is_cur = i == self.active;
                                let txt = format!("{}{}", if tab.dirty { "• " } else { "" }, tab.label);
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 24.0],
                                        Button::new(RichText::new(txt).size(12.5).color(
                                            if is_cur { pal.active_fg } else { pal.text },
                                        ))
                                        .fill(if is_cur {
                                            pal.active_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .corner_radius(5.0),
                                    )
                                    .clicked()
                                {
                                    pick_tab = Some(i);
                                }
                            }
                            if let Some(i) = pick_tab {
                                self.switch(i);
                            }
                        }
                    });

                if let Some(i) = remove_idx {
                    self.projects.remove(i);
                    changed = true;
                }
                if changed {
                    self.prefs();
                }
                if let Some(path) = open_path {
                    self.open(path);
                }
                if let Some(dir) = new_in_dir {
                    self.new_in_folder(dir);
                }
            });
    }

    fn render_floating_islands(&mut self, ctx: &Context, pal: Palette, enabled: bool) {
        let f = self.frame;
        if f.width() < 120.0 || f.height() < 120.0 {
            return;
        }

        // Zen mode exit pill only!
        if self.zen_mode {
            Area::new(Id::new("zen-exit"))
                .fixed_pos(pos2(f.right() - 120.0, f.bottom() - 44.0))
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    pal.island_frame().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                        if ui
                            .add(Button::new("Exit Zen (Alt+Z)").frame(false))
                            .clicked()
                        {
                            self.zen_mode = false;
                        }
                    });
                });
            return;
        }

        // 1. TOP-LEFT FLOATING HAMBURGER MENU BUTTON (≡) — exact Excalidraw!
        let menu_pos = pos2(f.left() + 14.0, f.top() + 14.0);
        Area::new(Id::new("excali-menu-btn"))
            .fixed_pos(menu_pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        if icons::toolbar_button(
                            ui,
                            "menu",
                            "Main menu",
                            "",
                            self.menu_open,
                            pal,
                        )
                        .clicked()
                        {
                            self.menu_open = !self.menu_open;
                        }
                    });
            });

        // Main Hamburger Dropdown Card
        if self.menu_open {
            Area::new(Id::new("excali-menu-popup"))
                .fixed_pos(pos2(f.left() + 14.0, f.top() + 62.0))
                .order(Order::Tooltip)
                .show(ctx, |ui| {
                    pal.island_frame()
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width(225.0);
                            let mut cmd: Option<&str> = None;
                            for (label, shortcut, act) in [
                                ("Open...", "Ctrl+O", "open"),
                                ("Save", "Ctrl+S", "save"),
                                ("Save as...", "Ctrl+Shift+S", "as"),
                                ("Export image...", "Ctrl+Shift+E", "export_dialog"),
                                ("New drawing", "Ctrl+N", "new"),
                                ("Open project folder...", "Ctrl+Shift+O", "folder"),
                                ("Command palette", "Ctrl+/", "palette"),
                            ] {
                                if menu_row(ui, label, shortcut, pal) {
                                    cmd = Some(act);
                                }
                            }
                            ui.separator();
                            if menu_row(
                                ui,
                                if self.side { "Hide Projects sidebar" } else { "Show Projects sidebar" },
                                "Ctrl+B",
                                pal,
                            ) {
                                cmd = Some("side");
                            }
                            if menu_row(
                                ui,
                                if self.editor.grid { "✓  Show grid" } else { "Show grid" },
                                "Ctrl+'",
                                pal,
                            ) {
                                cmd = Some("grid");
                            }
                            if menu_row(
                                ui,
                                if self.editor.snap_to_objects {
                                    "✓  Snap to objects"
                                } else {
                                    "Snap to objects"
                                },
                                "",
                                pal,
                            ) {
                                cmd = Some("snap");
                            }
                            if menu_row(ui, "Zen mode", "Alt+Z", pal) {
                                cmd = Some("zen");
                            }
                            if menu_row(ui, "Clear canvas", "", pal) {
                                cmd = Some("clear");
                            }
                            ui.separator();

                            // Theme segmented toggle (Dark / Light)
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Theme").size(12.0).color(pal.text_muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .selectable_label(!self.dark_mode, "Light")
                                        .clicked()
                                        && self.dark_mode
                                    {
                                        cmd = Some("theme");
                                    }
                                    if ui
                                        .selectable_label(self.dark_mode, "Dark")
                                        .clicked()
                                        && !self.dark_mode
                                    {
                                        cmd = Some("theme");
                                    }
                                });
                            });

                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Canvas background")
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                            ui.horizontal(|ui| {
                                let cur_bg = self.tabs[self.active].scene["appState"]
                                    ["viewBackgroundColor"]
                                    .as_str()
                                    .unwrap_or("#ffffff")
                                    .to_owned();
                                for hex in theme::CANVAS_BG_SWATCHES {
                                    let c = theme::canvas_bg(hex, self.dark_mode);
                                    if color_swatch(ui, c, cur_bg.eq_ignore_ascii_case(hex), pal, hex)
                                        .clicked()
                                    {
                                        self.tabs[self.active].scene["appState"]
                                            ["viewBackgroundColor"] = json!(hex);
                                        self.tabs[self.active].dirty = true;
                                    }
                                }
                            });

                            if let Some(act) = cmd {
                                self.menu_open = false;
                                if act == "palette" {
                                    self.command_palette = Some(String::new());
                                } else {
                                    self.action(ctx, act);
                                }
                            }
                        });
                });
        }

        // 2. TOP-CENTER FLOATING EXCALIDRAW TOOLBAR ISLAND!
        let last_tb_w = ctx.data(|d| d.get_temp::<f32>(Id::new("toolbar-width")).unwrap_or(500.0));
        let toolbar_x = (f.center().x - last_tb_w * 0.5).max(f.left() + 68.0);
        let tb_resp = Area::new(Id::new("excali-toolbar"))
            .fixed_pos(pos2(toolbar_x, f.top() + 12.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            // Lock active tool button (Q)
                            if icons::toolbar_button(
                                ui,
                                if self.editor.sticky { "lock" } else { "unlock" },
                                "Keep selected tool active after drawing — Q",
                                "",
                                self.editor.sticky,
                                pal,
                            )
                            .clicked()
                            {
                                self.editor.sticky = !self.editor.sticky;
                            }
                            ui.separator();

                            for (name, tip, hint) in MAIN_TOOLS {
                                if icons::toolbar_button(
                                    ui,
                                    name,
                                    tip,
                                    hint,
                                    self.editor.tool == name,
                                    pal,
                                )
                                .clicked()
                                {
                                    self.menu_open = false;
                                    self.more_tools_open = false;
                                    if name == "image" {
                                        self.image();
                                    } else {
                                        self.editor.tool = name;
                                        self.editor.gesture = Default::default();
                                    }
                                }
                            }

                            ui.separator();
                            let extra_active =
                                matches!(self.editor.tool, "frame" | "laser") || self.more_tools_open;
                            if icons::toolbar_button(
                                ui,
                                "more",
                                "More tools (Frame, Laser pointer)",
                                "",
                                extra_active,
                                pal,
                            )
                            .clicked()
                            {
                                self.more_tools_open = !self.more_tools_open;
                            }
                        });
                    });
            });
        ctx.data_mut(|d| d.insert_temp(Id::new("toolbar-width"), tb_resp.response.rect.width()));
        let toolbar_w = tb_resp.response.rect.width();

        // More Tools dropdown (Frame, Laser pointer)
        if self.more_tools_open {
            Area::new(Id::new("excali-more-tools"))
                .fixed_pos(pos2(toolbar_x + toolbar_w - 155.0, f.top() + 62.0))
                .order(Order::Tooltip)
                .show(ctx, |ui| {
                    pal.island_frame()
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(155.0);
                            if menu_row(ui, "Frame tool", "F", pal) {
                                self.editor.tool = "frame";
                                self.more_tools_open = false;
                            }
                            if menu_row(ui, "Laser pointer", "K", pal) {
                                self.editor.tool = "laser";
                                self.more_tools_open = false;
                            }
                        });
                });
        }

        // Subtle Excalidraw helper hint centered right beneath toolbar (when canvas is empty or panning)
        if !self.tabs[self.active].has_visible_elements() && !self.more_tools_open {
            let hint_y = f.top() + 64.0;
            let painter = ctx.layer_painter(LayerId::new(Order::Middle, Id::new("canvas-hint")));
            painter.text(
                pos2(f.center().x, hint_y),
                Align2::CENTER_TOP,
                "To move canvas, hold Scroll wheel or Space while dragging, or use the hand tool",
                FontId::proportional(12.0),
                pal.text_muted.gamma_multiply(0.72),
            );
        }

        // 3. TOP-RIGHT FLOATING LIBRARY BUTTON
        Area::new(Id::new("excali-library-btn"))
            .fixed_pos(pos2(f.right() - 102.0, f.top() + 14.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, resp) = ui.allocate_exact_size(vec2(72.0, 24.0), Sense::click());
                            if self.library.open || resp.hovered() {
                                ui.painter().rect_filled(
                                    r.expand(4.0),
                                    6.0,
                                    if self.library.open { pal.active_bg } else { pal.hover },
                                );
                            }
                            let fg = if self.library.open { pal.active_fg } else { pal.text };
                            icons::icon(ui.painter(), pos2(r.left() + 10.0, r.center().y), "library", fg);
                            ui.painter().text(
                                pos2(r.left() + 24.0, r.center().y),
                                Align2::LEFT_CENTER,
                                "Library",
                                FontId::proportional(12.5),
                                fg,
                            );
                            if resp.clicked() {
                                self.action(ctx, "library");
                            }
                        });
                    });
            });

        // 4. LEFT FLOATING PROPERTIES INSPECTOR ISLAND (auto-shown when drawing or element selected!)
        let show_props = !self.menu_open
            && (!self.tabs[self.active].sel.is_empty()
                || !matches!(self.editor.tool, "select" | "hand" | "eraser" | "laser"));
        if show_props {
            Area::new(Id::new("excali-properties"))
                .fixed_pos(pos2(f.left() + 14.0, f.top() + 66.0))
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    if !enabled {
                        ui.disable();
                    }
                    pal.island_frame()
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(202.0);
                            ScrollArea::vertical()
                                .max_height((f.height() - 135.0).max(200.0))
                                .show(ui, |ui| {
                                    self.render_properties_panel(ui, ctx, pal);
                                });
                        });
                });
        }

        // 5. BOTTOM-LEFT FLOATING ZOOM + UNDO/REDO PILLS — EXACT MATCH TO EXCALIDRAW!
        Area::new(Id::new("excali-bottom-left"))
            .fixed_pos(pos2(f.left() + 14.0, f.bottom() - 48.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Zoom pill: [ − ] [ 100% ] [ + ]
                    pal.island_frame()
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if ui
                                    .add_sized([28.0, 26.0], Button::new("−").frame(false))
                                    .on_hover_text("Zoom out (Ctrl+-)")
                                    .clicked()
                                {
                                    self.action(ctx, "zoom_out");
                                }
                                let zoom_pct = format!("{:.0}%", self.tabs[self.active].zoom * 100.0);
                                let z_resp = ui
                                    .add_sized(
                                        [46.0, 26.0],
                                        Button::new(RichText::new(zoom_pct).size(12.0)).frame(false),
                                    )
                                    .on_hover_text("Click to reset 100% · Double-click to Fit (Shift+1)");
                                if z_resp.double_clicked() {
                                    self.action(ctx, "fit");
                                } else if z_resp.clicked() {
                                    self.action(ctx, "zoom_reset");
                                }
                                if ui
                                    .add_sized([28.0, 26.0], Button::new("+").frame(false))
                                    .on_hover_text("Zoom in (Ctrl++)")
                                    .clicked()
                                {
                                    self.action(ctx, "zoom_in");
                                }
                            });
                        });

                    // Undo / Redo pill: [ ↶ ] [ ↷ ]
                    pal.island_frame()
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let can_undo = !self.tabs[self.active].undo.is_empty();
                                let can_redo = !self.tabs[self.active].redo.is_empty();
                                ui.add_enabled_ui(can_undo, |ui| {
                                    if icons::small_icon_button(ui, "undo", "Undo (Ctrl+Z)", false, pal)
                                        .clicked()
                                    {
                                        self.action(ctx, "undo");
                                    }
                                });
                                ui.add_enabled_ui(can_redo, |ui| {
                                    if icons::small_icon_button(
                                        ui,
                                        "redo",
                                        "Redo (Ctrl+Shift+Z)",
                                        false,
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        self.action(ctx, "redo");
                                    }
                                });
                            });
                        });
                });
            });

        // 6. BOTTOM-RIGHT FLOATING HELP (?) BUTTON
        Area::new(Id::new("excali-bottom-right"))
            .fixed_pos(pos2(f.right() - 50.0, f.bottom() - 48.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        if icons::small_icon_button(
                            ui,
                            "help",
                            "Keyboard shortcuts (?)",
                            self.help_open,
                            pal,
                        )
                        .clicked()
                        {
                            self.action(ctx, "help");
                        }
                    });
            });
    }

    fn render_properties_panel(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let t = &self.tabs[self.active];
        let sel_count = t.sel.len();
        let has_arrow = self.editor.tool == "arrow"
            || t.sel.iter().any(|&i| kind(&t.elems()[i]) == "arrow");
        let has_text = self.editor.tool == "text"
            || t.sel.iter().any(|&i| {
                kind(&t.elems()[i]) == "text" || t.bound_text_of(i).is_some()
            });
        let has_shape = matches!(self.editor.tool, "rectangle" | "diamond" | "ellipse")
            || t.sel.iter().any(|&i| is_container_shape(&t.elems()[i]));

        // Stroke color
        section_label(ui, "Stroke", pal);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for hex in theme::STROKE_SWATCHES {
                let c = theme::display_color(hex, self.dark_mode);
                if color_swatch(ui, c, self.editor.color.eq_ignore_ascii_case(hex), pal, hex)
                    .clicked()
                {
                    self.editor.color = hex.into();
                    self.custom_stroke_hex = hex.into();
                    self.apply_prop(|e| e["strokeColor"] = json!(hex));
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("#").small().color(pal.text_muted));
            let resp = ui.add(
                TextEdit::singleline(&mut self.custom_stroke_hex)
                    .desired_width(72.0)
                    .font(FontId::monospace(11.5)),
            );
            if resp.changed() && self.custom_stroke_hex.starts_with('#') && self.custom_stroke_hex.len() == 7 {
                if theme::parse_hex(&self.custom_stroke_hex).is_some() {
                    let hex = self.custom_stroke_hex.clone();
                    self.editor.color = hex.clone();
                    self.apply_prop(|e| e["strokeColor"] = json!(hex));
                }
            }
        });

        // Background color + Fill style (for closed shapes)
        if has_shape {
            ui.add_space(8.0);
            section_label(ui, "Background", pal);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for hex in theme::FILL_SWATCHES {
                    let c = theme::display_color(hex, self.dark_mode);
                    if color_swatch(ui, c, self.editor.fill.eq_ignore_ascii_case(hex), pal, hex)
                        .clicked()
                    {
                        self.editor.fill = hex.into();
                        self.apply_prop(|e| {
                            if kind(e) != "text" {
                                e["backgroundColor"] = json!(hex);
                            }
                        });
                    }
                }
            });

            if self.editor.fill != "transparent" {
                ui.add_space(8.0);
                section_label(ui, "Fill", pal);
                ui.horizontal(|ui| {
                    for (style, tip) in [
                        ("hachure", "Hachure"),
                        ("cross-hatch", "Cross-hatch"),
                        ("solid", "Solid"),
                    ] {
                        if icons::small_icon_button(
                            ui,
                            style,
                            tip,
                            self.editor.fill_style == style,
                            pal,
                        )
                        .clicked()
                        {
                            self.editor.fill_style = style;
                            self.apply_prop(|e| {
                                if kind(e) != "text" {
                                    e["fillStyle"] = json!(style);
                                }
                            });
                        }
                    }
                });
            }
        }

        // Stroke width
        ui.add_space(8.0);
        section_label(ui, "Stroke width", pal);
        ui.horizontal(|ui| {
            for (icon_name, w, tip) in [
                ("stroke-thin", 1.0_f32, "Thin (1px)"),
                ("stroke-bold", 2.0, "Bold (2px)"),
                ("stroke-extra", 4.0, "Extra bold (4px)"),
            ] {
                if icons::small_icon_button(
                    ui,
                    icon_name,
                    tip,
                    (self.editor.width - w).abs() < 0.4,
                    pal,
                )
                .clicked()
                {
                    self.editor.width = w;
                    self.apply_prop(|e| {
                        if kind(e) != "text" {
                            e["strokeWidth"] = json!(w);
                        }
                    });
                }
            }
        });

        // Stroke style
        ui.add_space(8.0);
        section_label(ui, "Stroke style", pal);
        ui.horizontal(|ui| {
            for (icon_name, style, tip) in [
                ("line-solid", "solid", "Solid"),
                ("line-dashed", "dashed", "Dashed"),
                ("line-dotted", "dotted", "Dotted"),
            ] {
                if icons::small_icon_button(
                    ui,
                    icon_name,
                    tip,
                    self.editor.stroke_style == style,
                    pal,
                )
                .clicked()
                {
                    self.editor.stroke_style = style;
                    self.apply_prop(|e| {
                        if kind(e) != "text" {
                            e["strokeStyle"] = json!(style);
                        }
                    });
                }
            }
        });

        // Sloppiness (Roughness)
        ui.add_space(8.0);
        section_label(ui, "Sloppiness", pal);
        ui.horizontal(|ui| {
            for (icon_name, r_val, tip) in [
                ("rough-0", 0u8, "Architect (clean)"),
                ("rough-1", 1u8, "Artist (hand-drawn)"),
                ("rough-2", 2u8, "Cartoonist (sketchy)"),
            ] {
                if icons::small_icon_button(
                    ui,
                    icon_name,
                    tip,
                    self.editor.roughness == r_val,
                    pal,
                )
                .clicked()
                {
                    self.editor.roughness = r_val;
                    self.apply_prop(|e| {
                        if kind(e) != "text" {
                            e["roughness"] = json!(r_val);
                        }
                    });
                }
            }
        });

        // Edges (Sharp / Round)
        ui.add_space(8.0);
        section_label(ui, "Edges", pal);
        ui.horizontal(|ui| {
            if icons::small_icon_button(ui, "sharp", "Sharp corners", !self.editor.rounded, pal)
                .clicked()
            {
                self.editor.rounded = false;
                self.apply_prop(|e| e["roundness"] = Value::Null);
            }
            if icons::small_icon_button(ui, "round", "Round corners", self.editor.rounded, pal)
                .clicked()
            {
                self.editor.rounded = true;
                self.apply_prop(|e| {
                    e["roundness"] = if kind(e) == "rectangle" {
                        json!({"type": 3})
                    } else {
                        json!({"type": 2})
                    };
                });
            }
        });

        // Arrow type & Arrowheads
        if has_arrow {
            ui.add_space(8.0);
            section_label(ui, "Arrow type", pal);
            ui.horizontal(|ui| {
                if pill_btn(ui, "Straight", !self.editor.elbowed && !self.editor.rounded, pal) {
                    self.editor.elbowed = false;
                    self.editor.rounded = false;
                    self.apply_prop(|e| {
                        e["elbowed"] = json!(false);
                        e["roundness"] = Value::Null;
                    });
                }
                if pill_btn(ui, "Curved", !self.editor.elbowed && self.editor.rounded, pal) {
                    self.editor.elbowed = false;
                    self.editor.rounded = true;
                    self.apply_prop(|e| {
                        e["elbowed"] = json!(false);
                        e["roundness"] = json!({"type": 2});
                    });
                }
                if pill_btn(ui, "Elbow", self.editor.elbowed, pal) {
                    self.editor.elbowed = true;
                    self.apply_prop(|e| e["elbowed"] = json!(true));
                }
            });

            ui.add_space(6.0);
            section_label(ui, "Arrowheads (Start / End)", pal);
            let heads: [(Option<&str>, &str); 5] = [
                (None, "—"),
                (Some("arrow"), "→"),
                (Some("triangle"), "▸"),
                (Some("bar"), "|"),
                (Some("dot"), "•"),
            ];
            ui.horizontal(|ui| {
                ui.label(RichText::new("S").small().color(pal.text_muted));
                for (h, lbl) in heads {
                    if pill_btn(ui, lbl, self.editor.start_arrowhead == h, pal) {
                        self.editor.start_arrowhead = h;
                        self.apply_prop(|e| {
                            if kind(e) == "arrow" {
                                e["startArrowhead"] = h.map(|s| json!(s)).unwrap_or(Value::Null);
                            }
                        });
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("E").small().color(pal.text_muted));
                for (h, lbl) in heads {
                    if pill_btn(ui, lbl, self.editor.end_arrowhead == h, pal) {
                        self.editor.end_arrowhead = h;
                        self.apply_prop(|e| {
                            if kind(e) == "arrow" {
                                e["endArrowhead"] = h.map(|s| json!(s)).unwrap_or(Value::Null);
                            }
                        });
                    }
                }
            });
        }

        // Font controls (when text or bound text is active)
        if has_text {
            ui.add_space(8.0);
            section_label(ui, "Font family", pal);
            ui.horizontal(|ui| {
                for (ff, lbl) in [(5, "Hand"), (2, "Normal"), (3, "Code")] {
                    if pill_btn(ui, lbl, self.editor.font_family == ff, pal) {
                        self.editor.font_family = ff;
                        self.apply_prop(|e| {
                            if kind(e) == "text" {
                                e["fontFamily"] = json!(ff);
                                let s = e["text"].as_str().unwrap_or("").to_owned();
                                set_text_metrics(e, &s);
                            }
                        });
                    }
                }
            });
            ui.add_space(6.0);
            section_label(ui, "Font size", pal);
            ui.horizontal(|ui| {
                for (sz, lbl) in [(16.0, "S"), (20.0, "M"), (28.0, "L"), (36.0, "XL")] {
                    if pill_btn(ui, lbl, (self.editor.font_size - sz).abs() < 1.5, pal) {
                        self.editor.font_size = sz;
                        self.apply_prop(|e| {
                            if kind(e) == "text" {
                                e["fontSize"] = json!(sz);
                                let s = e["text"].as_str().unwrap_or("").to_owned();
                                set_text_metrics(e, &s);
                            }
                        });
                    }
                }
            });
            ui.add_space(6.0);
            section_label(ui, "Text align", pal);
            ui.horizontal(|ui| {
                for (al, lbl) in [("left", "Left"), ("center", "Center"), ("right", "Right")] {
                    if pill_btn(ui, lbl, self.editor.text_align == al, pal) {
                        self.editor.text_align = al;
                        self.apply_prop(|e| {
                            if kind(e) == "text" {
                                e["textAlign"] = json!(al);
                            }
                        });
                    }
                }
            });
        }

        // Opacity slider
        ui.add_space(8.0);
        section_label(ui, "Opacity", pal);
        let mut op = self.editor.opacity;
        if ui
            .add(Slider::new(&mut op, 0.0..=100.0).step_by(5.0).show_value(true))
            .changed()
        {
            self.editor.opacity = op;
            self.apply_prop(|e| e["opacity"] = json!(op));
        }

        // Layers & Align & Actions (when something is selected)
        if sel_count > 0 {
            ui.add_space(8.0);
            section_label(ui, "Layers", pal);
            ui.horizontal(|ui| {
                if pill_btn(ui, "⇊", false, pal) {
                    self.action(ctx, "back");
                }
                if pill_btn(ui, "↓", false, pal) {
                    self.action(ctx, "backward");
                }
                if pill_btn(ui, "↑", false, pal) {
                    self.action(ctx, "forward");
                }
                if pill_btn(ui, "⇈", false, pal) {
                    self.action(ctx, "front");
                }
            });

            if sel_count >= 2 {
                ui.add_space(8.0);
                section_label(ui, "Align", pal);
                ui.horizontal(|ui| {
                    for (lbl, act) in [
                        ("⇤", "align_left"),
                        ("↔", "align_center_h"),
                        ("⇥", "align_right"),
                        ("⇡", "align_top"),
                        ("↕", "align_center_v"),
                        ("⇣", "align_bottom"),
                    ] {
                        if pill_btn(ui, lbl, false, pal) {
                            self.action(ctx, act);
                        }
                    }
                });
                if sel_count >= 3 {
                    ui.horizontal(|ui| {
                        if pill_btn(ui, "Dist H", false, pal) {
                            self.action(ctx, "dist_h");
                        }
                        if pill_btn(ui, "Dist V", false, pal) {
                            self.action(ctx, "dist_v");
                        }
                    });
                }
            }

            ui.add_space(8.0);
            section_label(ui, "Actions", pal);
            ui.horizontal_wrapped(|ui| {
                if pill_btn(ui, "Duplicate", false, pal) {
                    self.action(ctx, "duplicate");
                }
                if pill_btn(ui, "Delete", false, pal) {
                    self.action(ctx, "delete");
                }
                if sel_count >= 2 && pill_btn(ui, "Group", false, pal) {
                    self.action(ctx, "group");
                }
                if pill_btn(ui, "Ungroup", false, pal) {
                    self.action(ctx, "ungroup");
                }
                if pill_btn(ui, "Lock", false, pal) {
                    self.action(ctx, "lock_toggle");
                }
                if pill_btn(ui, "Flip H", false, pal) {
                    self.action(ctx, "flip_h");
                }
                if pill_btn(ui, "Flip V", false, pal) {
                    self.action(ctx, "flip_v");
                }
            });
        }
    }

    fn render_context_menu(&mut self, ctx: &Context, pal: Palette) {
        let Some(pos) = self.editor.context_menu_pos else {
            return;
        };
        let has_sel = !self.tabs[self.active].sel.is_empty();
        let mut close = false;
        let mut act: Option<&str> = None;

        Area::new(Id::new("canvas-context-menu"))
            .fixed_pos(pos)
            .order(Order::Tooltip)
            .show(ctx, |ui| {
                pal.island_frame()
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(210.0);
                        if has_sel {
                            for (lbl, sc, cmd) in [
                                ("Duplicate", "Ctrl+D", "duplicate"),
                                ("Copy styles", "Ctrl+Alt+C", "copy_style"),
                                ("Paste styles", "Ctrl+Alt+V", "paste_style"),
                                ("Bring to front", "Ctrl+Shift+]", "front"),
                                ("Bring forward", "Ctrl+]", "forward"),
                                ("Send backward", "Ctrl+[", "backward"),
                                ("Send to back", "Ctrl+Shift+[", "back"),
                                ("Group selection", "Ctrl+G", "group"),
                                ("Ungroup", "Ctrl+Shift+G", "ungroup"),
                                ("Flip horizontal", "", "flip_h"),
                                ("Flip vertical", "", "flip_v"),
                                ("Lock / Unlock", "Ctrl+Shift+L", "lock_toggle"),
                                ("Add to library", "", "lib_add"),
                                ("Delete", "Del", "delete"),
                            ] {
                                if menu_row(ui, lbl, sc, pal) {
                                    act = Some(cmd);
                                    close = true;
                                }
                            }
                        } else {
                            for (lbl, sc, cmd) in [
                                ("Select all", "Ctrl+A", "all"),
                                ("Zoom to fit", "Shift+1", "fit"),
                                ("Reset zoom (100%)", "Ctrl+0", "zoom_reset"),
                                ("Toggle grid", "Ctrl+'", "grid"),
                                ("Toggle Zen mode", "Alt+Z", "zen"),
                                ("Export image...", "Ctrl+Shift+E", "export_dialog"),
                            ] {
                                if menu_row(ui, lbl, sc, pal) {
                                    act = Some(cmd);
                                    close = true;
                                }
                            }
                        }
                    });
            });

        if let Some(cmd) = act {
            if cmd == "lib_add" {
                if let Err(e) = self.library.add_selection(&self.tabs[self.active]) {
                    self.message = Some(e);
                }
            } else {
                self.action(ctx, cmd);
            }
        }
        if close {
            self.editor.context_menu_pos = None;
        }
    }

    fn render_dialogs(&mut self, ctx: &Context, pal: Palette) {
        // Export PNG / SVG modal
        if self.export_dialog {
            let mut open = true;
            Window::new("Export image")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(300.0);
                    ui.checkbox(&mut self.export_opts.with_background, "Include background");
                    ui.checkbox(&mut self.export_opts.dark_mode, "Dark mode colors");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Scale:");
                        for s in [1.0, 2.0, 3.0] {
                            if pill_btn(
                                ui,
                                &format!("{s:.0}x"),
                                (self.export_opts.scale - s).abs() < 0.1,
                                pal,
                            ) {
                                self.export_opts.scale = s;
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("  Export PNG  ").color(pal.active_fg))
                                    .fill(pal.active_bg),
                            )
                            .clicked()
                        {
                            self.export_dialog = false;
                            self.export_file(true);
                        }
                        if ui.button("  Export SVG  ").clicked() {
                            self.export_dialog = false;
                            self.export_file(false);
                        }
                    });
                });
            if !open {
                self.export_dialog = false;
            }
        }

        // Command Palette (Ctrl+/)
        if let Some(mut query) = self.command_palette.take() {
            let mut close = false;
            let mut run_cmd: Option<&str> = None;
            Window::new("Command palette")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_TOP, vec2(0.0, 90.0))
                .show(ctx, |ui| {
                    ui.set_width(360.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut query)
                            .hint_text("Type a command...")
                            .desired_width(350.0),
                    );
                    resp.request_focus();
                    ui.separator();
                    let commands = [
                        ("Toggle Dark / Light Theme", "", "theme"),
                        ("Toggle Projects Sidebar", "Ctrl+B", "side"),
                        ("Toggle Grid", "Ctrl+'", "grid"),
                        ("Toggle Snap to Objects", "", "snap"),
                        ("Toggle Zen Mode", "Alt+Z", "zen"),
                        ("Toggle Library", "", "library"),
                        ("New Drawing Tab", "Ctrl+N", "new"),
                        ("Open Drawing...", "Ctrl+O", "open"),
                        ("Open Project Folder...", "Ctrl+Shift+O", "folder"),
                        ("Save Drawing", "Ctrl+S", "save"),
                        ("Export Image (PNG / SVG)...", "Ctrl+Shift+E", "export_dialog"),
                        ("Zoom to Fit", "Shift+1", "fit"),
                        ("Reset Zoom (100%)", "Ctrl+0", "zoom_reset"),
                        ("Clear Canvas", "", "clear"),
                        ("Keyboard Shortcuts", "?", "help"),
                    ];
                    let q = query.to_lowercase();
                    let mut first_match = None;
                    for (name, sc, cmd) in commands {
                        if q.is_empty() || name.to_lowercase().contains(&q) {
                            if first_match.is_none() {
                                first_match = Some(cmd);
                            }
                            if menu_row(ui, name, sc, pal) {
                                run_cmd = Some(cmd);
                                close = true;
                            }
                        }
                    }
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        if let Some(cmd) = first_match {
                            run_cmd = Some(cmd);
                        }
                        close = true;
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            if !close {
                self.command_palette = Some(query);
            }
            if let Some(cmd) = run_cmd {
                self.action(ctx, cmd);
            }
        }

        // Keyboard Shortcuts Help Modal (?)
        if self.help_open {
            let mut open = true;
            Window::new("Keyboard shortcuts")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    Grid::new("shortcuts-grid")
                        .num_columns(2)
                        .spacing([24.0, 5.0])
                        .show(ui, |ui| {
                            for (k, desc) in [
                                ("1–8 / V R D O A L P T", "Select, Rect, Diamond, Ellipse, Arrow, Line, Draw, Text"),
                                ("9 / 0 (E) / F / K / H", "Image, Eraser, Frame, Laser Pointer, Hand"),
                                ("Q", "Keep active tool locked"),
                                ("Double-click shape / Enter", "Add or edit bound text inside shape"),
                                ("Double-click canvas", "Create standalone text"),
                                ("Space + drag / Middle drag", "Pan canvas"),
                                ("Scroll / Ctrl+Scroll", "Zoom around cursor"),
                                ("Shift+1 / Ctrl+0", "Zoom to fit / Reset zoom 100%"),
                                ("Ctrl+B", "Toggle Projects sidebar"),
                                ("Ctrl+N / Ctrl+W / Ctrl+Tab", "New tab / Close tab / Next tab"),
                                ("Ctrl+Z / Ctrl+Shift+Z", "Undo / Redo"),
                                ("Ctrl+C / X / V / D", "Copy / Cut / Paste / Duplicate"),
                                ("Ctrl+Alt+C / Ctrl+Alt+V", "Copy / Paste element styles"),
                                ("Ctrl+G / Ctrl+Shift+G", "Group / Ungroup"),
                                ("Ctrl+[ / Ctrl+] (+Shift)", "Layer order backward / forward / back / front"),
                                ("Ctrl+' / Alt+Z / Ctrl+/", "Grid / Zen mode / Command palette"),
                            ] {
                                ui.label(RichText::new(k).monospace().size(11.5).color(pal.accent));
                                ui.label(RichText::new(desc).size(12.0));
                                ui.end_row();
                            }
                        });
                });
            if !open {
                self.help_open = false;
            }
        }

        // Error / info toast dialog
        if let Some(s) = self.message.clone() {
            Window::new("Logic Sketch")
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 80.0))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(s);
                    ui.add_space(6.0);
                    if ui.button("OK").clicked() {
                        self.message = None;
                    }
                });
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.editor.edit.is_some() {
                let active = self.active;
                self.editor.commit_text_edit(&mut self.tabs[active]);
            }
            let original = self.active;
            for i in 0..self.tabs.len() {
                if !self.confirm(i) {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    return;
                }
            }
            self.active = original;
            self.prefs();
        }

        self.shortcuts(ctx);
        let pal = Palette::for_mode(self.dark_mode);
        let enabled = self.editor.edit.is_none() && self.command_palette.is_none();

        self.render_top_tab_bar(ctx, pal, enabled);
        self.render_projects_sidebar(ctx, pal, enabled);

        if enabled && !self.zen_mode {
            match self.library.ui(ctx, &self.tabs[self.active], pal, self.dark_mode) {
                Ok(Some(data)) => self.clipboard(ctx, &Event::Paste(data)),
                Err(e) => self.message = Some(e),
                _ => {}
            }
        }

        CentralPanel::default()
            .frame(Frame::new().fill(pal.canvas))
            .show(ctx, |ui| {
                self.frame = ui.available_rect_before_wrap();
                if self.need_fit {
                    self.fit();
                    self.need_fit = false;
                }
                let canvas_interactive = enabled && !self.menu_open && !self.more_tools_open;
                let canvas_rect = self.editor.canvas(
                    ui,
                    &mut self.tabs[self.active],
                    canvas_interactive,
                    self.dark_mode,
                );
                // Dismiss open floating popups when clicking on the canvas outside them.
                if (self.menu_open || self.more_tools_open || self.editor.context_menu_pos.is_some())
                    && ui.input(|i| i.pointer.primary_pressed())
                {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if canvas_rect.contains(pos) && !ctx.is_pointer_over_area() {
                            self.menu_open = false;
                            self.more_tools_open = false;
                            self.editor.context_menu_pos = None;
                        }
                    }
                }
            });

        self.render_floating_islands(ctx, pal, enabled);
        self.render_context_menu(ctx, pal);
        self.render_dialogs(ctx, pal);

        let t = &self.tabs[self.active];
        let name = format!(
            "{}{} — Logic Sketch",
            t.label,
            if t.dirty { " *" } else { "" }
        );
        let changed = ctx.data_mut(|d| {
            let key = Id::new("window-title");
            if d.get_temp::<String>(key).as_ref() == Some(&name) {
                false
            } else {
                d.insert_temp(key, name.clone());
                true
            }
        });
        if changed {
            ctx.send_viewport_cmd(ViewportCommand::Title(name));
        }
    }
}

fn section_label(ui: &mut Ui, text: &str, pal: Palette) {
    ui.label(RichText::new(text).size(11.0).color(pal.text_muted));
    ui.add_space(2.0);
}

fn color_swatch(ui: &mut Ui, c: Color32, active: bool, pal: Palette, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let p = ui.painter();
    let inner = r.shrink(2.0);
    if c == Color32::TRANSPARENT {
        // Checkerboard for transparent background
        p.rect_filled(inner, 4.0, Color32::from_gray(if pal.dark { 52 } else { 225 }));
        let half = inner.size() * 0.5;
        p.rect_filled(
            Rect::from_min_size(inner.min, half),
            1.0,
            Color32::from_gray(if pal.dark { 78 } else { 195 }),
        );
        p.rect_filled(
            Rect::from_min_size(inner.min + half, half),
            1.0,
            Color32::from_gray(if pal.dark { 78 } else { 195 }),
        );
    } else {
        p.rect_filled(inner, 4.0, c);
    }
    p.rect_stroke(
        inner,
        4.0,
        Stroke::new(1.0, pal.island_border),
        StrokeKind::Inside,
    );
    if active {
        p.rect_stroke(r, 5.0, Stroke::new(1.6, pal.accent), StrokeKind::Inside);
    }
    resp.on_hover_text(tip)
}

fn pill_btn(ui: &mut Ui, label: &str, active: bool, pal: Palette) -> bool {
    let fill = if active {
        pal.active_bg
    } else if pal.dark {
        Color32::from_rgb(44, 44, 52)
    } else {
        Color32::from_rgb(242, 242, 247)
    };
    let fg = if active { pal.active_fg } else { pal.text };
    ui.add(
        Button::new(RichText::new(label).size(11.5).color(fg))
            .fill(fill)
            .corner_radius(5.0),
    )
    .clicked()
}

fn menu_row(ui: &mut Ui, label: &str, shortcut: &str, pal: Palette) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 5.0, pal.hover);
    }
    p.text(
        pos2(r.left() + 8.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        pal.text,
    );
    if !shortcut.is_empty() {
        p.text(
            pos2(r.right() - 8.0, r.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(11.0),
            pal.text_muted,
        );
    }
    resp.clicked()
}
