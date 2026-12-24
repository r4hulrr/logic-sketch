use super::*;
use crate::projects::ProjectAction;
use crate::theme::{self, Palette};

impl App {
    fn render_top_tab_bar(&mut self, ctx: &Context, pal: Palette, enabled: bool) {
        if self.zen_mode {
            return;
        }
        TopBottomPanel::top("tabs-bar")
            .exact_height(42.0)
            .frame(Frame::new().fill(pal.tab_bar).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                let bar = ui.available_rect_before_wrap();
                let p = ui.painter();

                let mut switch = None;
                let mut close = None;
                let mut close_others = None;
                let mut save_tab = None;
                let mut add = false;

                let mut cursor_x = bar.left() + 10.0;

                // When Projects sidebar is collapsed, show bold brand mark (separated cleanly) + utility icons
                if !self.side {
                    let mark_r = Rect::from_min_size(pos2(cursor_x + 2.0, bar.top() + 7.0), vec2(24.0, 28.0));
                    icons::brand_logo(p, mark_r.center(), self.logo_style, pal.text, pal.tab_bar);
                    cursor_x = mark_r.right() + 14.0;

                    let srect = Rect::from_min_size(pos2(cursor_x, bar.top() + 7.0), vec2(28.0, 28.0));
                    let sresp = ui.interact(srect, Id::new("tab-reopen-sidebar"), Sense::click());
                    if sresp.hovered() {
                        p.rect_filled(srect, 6.0, pal.chrome_hover);
                    }
                    icons::icon(
                        p,
                        srect.center(),
                        "side",
                        if sresp.hovered() { pal.text } else { pal.text_secondary },
                    );
                    if sresp.on_hover_text("Show sidebar (Ctrl+B)").clicked() {
                        self.action(ctx, "side");
                    }
                    cursor_x = srect.right() + 4.0;

                    let qrect = Rect::from_min_size(pos2(cursor_x, bar.top() + 7.0), vec2(28.0, 28.0));
                    let qresp = ui.interact(qrect, Id::new("tab-quick-search"), Sense::click());
                    if qresp.hovered() || self.command_palette.is_some() {
                        p.rect_filled(qrect, 6.0, pal.chrome_hover);
                    }
                    draw_search_icon(
                        p,
                        qrect.center(),
                        if qresp.hovered() || self.command_palette.is_some() {
                            pal.text
                        } else {
                            pal.text_secondary
                        },
                    );
                    if qresp.on_hover_text("Search drawings, components & commands (Ctrl+/)").clicked() {
                        if self.command_palette.is_some() {
                            self.command_palette = None;
                        } else {
                            self.command_palette = Some(String::new());
                        }
                    }
                    cursor_x = qrect.right() + 14.0;
                }

                // Far-right sleek unified monochrome window controls (Windows & Linux — zero double titlebars!)
                let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                let btn_h = bar.height();

                // Close button (×)
                let close_r = Rect::from_min_size(pos2(bar.right() - 44.0, bar.top()), vec2(44.0, btn_h));
                let close_resp = ui.interact(close_r, Id::new("win-close"), Sense::click());
                if close_resp.hovered() {
                    p.rect_filled(close_r, 0.0, Color32::from_rgb(214, 54, 54));
                }
                let cc = close_r.center();
                let close_stroke = Stroke::new(
                    1.3,
                    if close_resp.hovered() { Color32::WHITE } else { pal.text_secondary },
                );
                p.line_segment([cc + vec2(-4.5, -4.5), cc + vec2(4.5, 4.5)], close_stroke);
                p.line_segment([cc + vec2(4.5, -4.5), cc + vec2(-4.5, 4.5)], close_stroke);
                if close_resp.on_hover_text("Close").clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }

                // Maximize / Restore button (□ / ❐)
                let max_r = Rect::from_min_size(pos2(close_r.left() - 40.0, bar.top()), vec2(40.0, btn_h));
                let max_resp = ui.interact(max_r, Id::new("win-max"), Sense::click());
                if max_resp.hovered() {
                    p.rect_filled(max_r, 0.0, pal.chrome_hover);
                }
                let mc = max_r.center();
                let max_stroke = Stroke::new(
                    1.2,
                    if max_resp.hovered() { pal.text } else { pal.text_secondary },
                );
                if is_maximized {
                    p.rect_stroke(
                        Rect::from_center_size(mc + vec2(-1.2, 1.2), vec2(8.0, 8.0)),
                        1.0,
                        max_stroke,
                        StrokeKind::Middle,
                    );
                    p.add(Shape::line(
                        vec![
                            mc + vec2(-2.0, -3.0),
                            mc + vec2(-2.0, -5.0),
                            mc + vec2(5.2, -5.0),
                            mc + vec2(5.2, 2.0),
                            mc + vec2(3.0, 2.0),
                        ],
                        max_stroke,
                    ));
                } else {
                    p.rect_stroke(
                        Rect::from_center_size(mc, vec2(9.0, 9.0)),
                        1.2,
                        max_stroke,
                        StrokeKind::Middle,
                    );
                }
                if max_resp
                    .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
                    .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                }

                // Minimize button (—)
                let min_r = Rect::from_min_size(pos2(max_r.left() - 40.0, bar.top()), vec2(40.0, btn_h));
                let min_resp = ui.interact(min_r, Id::new("win-min"), Sense::click());
                if min_resp.hovered() {
                    p.rect_filled(min_r, 0.0, pal.chrome_hover);
                }
                let nc = min_r.center();
                let min_stroke = Stroke::new(
                    1.3,
                    if min_resp.hovered() { pal.text } else { pal.text_secondary },
                );
                p.line_segment([nc + vec2(-5.0, 0.5), nc + vec2(5.0, 0.5)], min_stroke);
                if min_resp.on_hover_text("Minimize").clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }

                // Whisper-thin divider before Save status
                p.line_segment(
                    [
                        pos2(min_r.left() - 4.0, bar.top() + 12.0),
                        pos2(min_r.left() - 4.0, bar.bottom() - 12.0),
                    ],
                    Stroke::new(1.0, pal.chrome_border),
                );
                let controls_left = min_r.left() - 10.0;

                // Subtle monochrome Save pill / Saved indicator
                let right_edge = {
                    let t = &self.tabs[self.active];
                    if t.dirty {
                        let save_rect = Rect::from_min_size(
                            pos2(controls_left - 56.0, bar.center().y - 13.0),
                            vec2(52.0, 26.0),
                        );
                        let sresp = ui.interact(save_rect, Id::new("tab-save-btn"), Sense::click());
                        p.rect(
                            save_rect,
                            7.0,
                            if sresp.hovered() { pal.chrome_active } else { pal.chrome_surface },
                            Stroke::new(1.0, pal.chrome_border),
                            StrokeKind::Inside,
                        );
                        p.text(
                            save_rect.center(),
                            Align2::CENTER_CENTER,
                            "Save",
                            FontId::proportional(12.0),
                            pal.text,
                        );
                        if sresp.on_hover_text("Save (Ctrl+S)").clicked() {
                            save_tab = Some(self.active);
                        }
                        save_rect.left() - 10.0
                    } else if t.path.is_some() {
                        p.text(
                            pos2(controls_left - 6.0, bar.center().y),
                            Align2::RIGHT_CENTER,
                            "Saved",
                            FontId::proportional(11.5),
                            pal.text_muted,
                        );
                        controls_left - 50.0
                    } else {
                        controls_left - 6.0
                    }
                };

                // Antigravity-style borderless tabs: NO box & NO close cross at rest;
                // translucent soft pill + close (×) appear ONLY on hover!
                let tab_count = self.tabs.len().max(1);
                let avail_w = (right_edge - cursor_x - 36.0).max(90.0);
                let max_tab_w = (avail_w / tab_count as f32).clamp(84.0, 196.0);
                let tab_top = (bar.center().y - 13.0).round();
                let tab_bottom = tab_top + 26.0;
                let hover_pos = ui.input(|inp| inp.pointer.hover_pos());
                let hover_pill = if pal.dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 14)
                };
                let close_hover_pill = if pal.dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 28)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 22)
                };

                for (i, t) in self.tabs.iter().enumerate() {
                    if cursor_x + 48.0 > right_edge - 34.0 {
                        break;
                    }
                    let is_active = i == self.active;
                    let title_col_base = if is_active {
                        pal.text
                    } else {
                        pal.text_secondary
                    };
                    let galley = p.layout_no_wrap(
                        t.label.clone(),
                        FontId::proportional(13.0),
                        title_col_base,
                    );
                    // Tight natural width around the title (with room for hover ×)
                    let natural_w = (galley.size().x + 38.0).clamp(72.0, max_tab_w).ceil();
                    let w = natural_w.min((right_edge - 36.0 - cursor_x).max(48.0));
                    let rect = Rect::from_min_max(
                        pos2(cursor_x.round(), tab_top),
                        pos2((cursor_x + w).round(), tab_bottom),
                    );
                    let resp = ui.interact(rect, Id::new(("top-tab", i)), Sense::click());

                    let close_rect = Rect::from_center_size(
                        pos2(rect.right() - 13.0, rect.center().y),
                        vec2(18.0, 18.0),
                    );
                    let over_close = hover_pos.is_some_and(|hp| close_rect.contains(hp));

                    // Translucent soft hover pill ONLY when hovered — completely clean at rest!
                    if resp.hovered() {
                        p.rect_filled(rect, 7.0, hover_pill);
                    }

                    let title_col = if is_active || resp.hovered() {
                        pal.text
                    } else {
                        pal.text_secondary
                    };
                    let title_x = (rect.left() + 10.0).round();
                    let galley = p.layout_no_wrap(
                        t.label.clone(),
                        FontId::proportional(13.0),
                        title_col,
                    );
                    let clip_p = p.with_clip_rect(Rect::from_min_max(
                        pos2(title_x, rect.top()),
                        pos2(rect.right() - 24.0, rect.bottom()),
                    ));
                    clip_p.galley(
                        pos2(title_x, (rect.center().y - galley.size().y * 0.5).round()),
                        galley,
                        title_col,
                    );

                    // Close (×) ONLY appears while hovered! (Unsaved dot shows gently at rest if dirty)
                    if resp.hovered() {
                        if over_close {
                            p.rect_filled(close_rect, 4.0, close_hover_pill);
                        }
                        p.text(
                            close_rect.center(),
                            Align2::CENTER_CENTER,
                            "×",
                            FontId::proportional(13.0),
                            if over_close { pal.text } else { pal.text_secondary },
                        );
                    } else if t.dirty {
                        p.circle_filled(close_rect.center(), 2.5, pal.text_muted);
                    }

                    if resp.middle_clicked() {
                        close = Some(i);
                    } else if resp.clicked() {
                        if over_close && resp.hovered() {
                            close = Some(i);
                        } else {
                            switch = Some(i);
                        }
                    }

                    resp.context_menu(|ui| {
                        ui.set_min_width(150.0);
                        if ui.button("Save").clicked() {
                            save_tab = Some(i);
                            ui.close_menu();
                        }
                        if ui.button("Close tab").clicked() {
                            close = Some(i);
                            ui.close_menu();
                        }
                        if tab_count > 1 && ui.button("Close other tabs").clicked() {
                            close_others = Some(i);
                            ui.close_menu();
                        }
                    });

                    cursor_x += w + 4.0;
                }

                // Minimal '+' new-tab button right after the tabs
                let plus_rect = Rect::from_min_size(
                    pos2(cursor_x + 2.0, bar.center().y - 13.0),
                    vec2(26.0, 26.0),
                );
                let presp = ui.interact(plus_rect, Id::new("tab-new-btn"), Sense::click());
                if presp.hovered() {
                    p.rect_filled(plus_rect, 6.0, pal.chrome_hover);
                }
                p.text(
                    plus_rect.center(),
                    Align2::CENTER_CENTER,
                    "+",
                    FontId::proportional(15.5),
                    if presp.hovered() { pal.text } else { pal.text_muted },
                );
                if presp.on_hover_text("New drawing (Ctrl+N)").clicked() {
                    add = true;
                }

                // Empty titlebar space: drag to move window, double-click to maximize/restore!
                let empty_left = plus_rect.right() + 6.0;
                if right_edge > empty_left + 12.0 {
                    let empty_rect = Rect::from_min_max(
                        pos2(empty_left, bar.top()),
                        pos2(right_edge, bar.bottom()),
                    );
                    let eresp = ui.interact(
                        empty_rect,
                        Id::new("tab-empty-strip"),
                        Sense::click_and_drag(),
                    );
                    if eresp.drag_started_by(PointerButton::Primary) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    } else if eresp.double_clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                    }
                }

                if add {
                    self.action(ctx, "new");
                }
                if let Some(i) = switch {
                    self.switch(i);
                }
                if let Some(i) = save_tab {
                    self.switch(i);
                    self.action(ctx, "save");
                }
                if let Some(i) = close {
                    self.switch(i);
                    self.action(ctx, "close");
                }
                if let Some(keep) = close_others {
                    self.switch(keep);
                    let mut idx = 0;
                    while self.tabs.len() > 1 {
                        if idx == self.active {
                            idx += 1;
                            continue;
                        }
                        if !self.confirm(idx) {
                            break;
                        }
                        self.tabs.remove(idx);
                        if idx < self.active {
                            self.active -= 1;
                        }
                    }
                    self.prefs();
                }
            });
    }

    fn render_projects_sidebar(&mut self, ctx: &Context, pal: Palette, enabled: bool) {
        if !self.side || self.zen_mode {
            return;
        }
        SidePanel::left("projects-sidebar")
            .resizable(true)
            .default_width(244.0)
            .width_range(196.0..=380.0)
            .frame(
                Frame::new()
                    .fill(pal.sidebar)
                    .inner_margin(Margin {
                        left: 10,
                        right: 10,
                        top: 7,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                if !enabled && self.sidebar_rename.is_none() {
                    ui.disable();
                }

                // 1. Top Antigravity-style utility row (aligned with top tab bar; draggable to move window!)
                let top_h = 30.0;
                let (top_rect, top_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), top_h), Sense::click_and_drag());
                let p = ui.painter();

                // Bold solid brand mark on far left (clearly separated from utility buttons)
                let logo_r = Rect::from_min_size(pos2(top_rect.left() + 4.0, top_rect.top() + 1.0), vec2(24.0, 28.0));
                icons::brand_logo(p, logo_r.center(), self.logo_style, pal.text, pal.sidebar);

                // Sidebar collapse icon [◫]
                let side_r = Rect::from_min_size(pos2(logo_r.right() + 14.0, top_rect.top() + 1.0), vec2(28.0, 28.0));
                let side_resp = ui.interact(side_r, Id::new("side-collapse-btn"), Sense::click());
                if side_resp.hovered() {
                    p.rect_filled(side_r, 6.0, pal.chrome_hover);
                }
                icons::icon(
                    p,
                    side_r.center(),
                    "side",
                    if side_resp.hovered() { pal.text } else { pal.text_secondary },
                );
                if side_resp.on_hover_text("Hide sidebar (Ctrl+B)").clicked() {
                    self.action(ctx, "side");
                }

                // Quick search / command palette icon [🔍] (toggles cleanly)
                let search_r = Rect::from_min_size(pos2(side_r.right() + 4.0, top_rect.top() + 1.0), vec2(28.0, 28.0));
                let search_resp = ui.interact(search_r, Id::new("side-search-btn"), Sense::click());
                if search_resp.hovered() || self.command_palette.is_some() {
                    p.rect_filled(search_r, 6.0, pal.chrome_hover);
                }
                draw_search_icon(
                    p,
                    search_r.center(),
                    if search_resp.hovered() || self.command_palette.is_some() {
                        pal.text
                    } else {
                        pal.text_secondary
                    },
                );
                if search_resp
                    .on_hover_text("Search drawings, components & commands (Ctrl+/)")
                    .clicked()
                {
                    if self.command_palette.is_some() {
                        self.command_palette = None;
                    } else {
                        self.command_palette = Some(String::new());
                    }
                }

                if top_resp.drag_started_by(PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                ui.add_space(10.0);

                // 2. Primary Antigravity-style left-aligned "+ New Drawing" card button
                if sidebar_primary_button(ui, "New Drawing", pal).clicked() {
                    self.action(ctx, "new");
                }
                ui.add_space(4.0);

                // 3. Compact monochrome nav items (exact Antigravity rhythm)
                if sidebar_nav_row(ui, "folder", "Open Folder", false, pal).clicked() {
                    self.action(ctx, "folder");
                }
                if sidebar_nav_row(ui, "library", "Component Packs", self.library.open, pal).clicked() {
                    self.action(ctx, "library");
                }

                ui.add_space(16.0);

                // 4. Subtle muted "Projects" section header with monochrome quick icons
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Projects").size(11.5).color(pal.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (pr, presp) = ui.allocate_exact_size(vec2(22.0, 20.0), Sense::click());
                        if presp.hovered() {
                            ui.painter().rect_filled(pr, 5.0, pal.chrome_hover);
                        }
                        ui.painter().text(
                            pr.center(),
                            Align2::CENTER_CENTER,
                            "+",
                            FontId::proportional(14.0),
                            if presp.hovered() { pal.text } else { pal.text_muted },
                        );
                        if presp.on_hover_text("Add project folder (Ctrl+Shift+O)").clicked() {
                            self.action(ctx, "folder");
                        }

                        let (rr, rresp) = ui.allocate_exact_size(vec2(22.0, 20.0), Sense::click());
                        if rresp.hovered() {
                            ui.painter().rect_filled(rr, 5.0, pal.chrome_hover);
                        }
                        ui.painter().text(
                            rr.center(),
                            Align2::CENTER_CENTER,
                            "↻",
                            FontId::proportional(12.5),
                            if rresp.hovered() { pal.text } else { pal.text_muted },
                        );
                        if rresp.on_hover_text("Refresh folders").clicked() {
                            for p in &mut self.projects {
                                p.refresh();
                            }
                        }
                    });
                });
                ui.add_space(4.0);

                let active_path = self.tabs[self.active].path.clone();
                let mut actions: Vec<ProjectAction> = vec![];

                // Reserve 38px at bottom for pinned Settings row
                let scroll_h = (ui.available_height() - 40.0).max(80.0);
                ScrollArea::vertical()
                    .id_salt("projects-tree")
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if self.projects.is_empty() {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("No folders added yet.\nClick Open Folder to organize diagrams.")
                                        .size(12.0)
                                        .color(pal.text_muted),
                                );
                            });
                        } else {
                            for p in &mut self.projects {
                                actions.extend(p.ui(
                                    ui,
                                    active_path.as_deref(),
                                    pal,
                                    &mut self.open_dirs,
                                    &mut self.sidebar_rename,
                                ));
                            }
                        }

                        if self.tabs.len() > 1 {
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Open Drawings")
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            });
                            ui.add_space(4.0);
                            let mut pick_tab = None;
                            for (i, tab) in self.tabs.iter().enumerate() {
                                let is_cur = i == self.active;
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                let p = ui.painter();
                                if is_cur {
                                    p.rect_filled(rect, 7.0, pal.chrome_active);
                                } else if resp.hovered() {
                                    p.rect_filled(rect, 7.0, pal.chrome_hover);
                                }
                                let txt = format!(
                                    "{}{}",
                                    if tab.dirty { "• " } else { "" },
                                    tab.label
                                );
                                p.text(
                                    pos2(rect.left() + 10.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    txt,
                                    FontId::proportional(13.0),
                                    if is_cur || resp.hovered() {
                                        pal.text
                                    } else {
                                        pal.text_secondary
                                    },
                                );
                                if resp.clicked() {
                                    pick_tab = Some(i);
                                }
                            }
                            if let Some(i) = pick_tab {
                                self.switch(i);
                            }
                        }
                    });

                // 5. Bottom-pinned Antigravity-style "Settings" footer row
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    let sresp = sidebar_nav_row(ui, "settings", "Settings", self.settings_open, pal);
                    if sresp.clicked() {
                        self.settings_open = !self.settings_open;
                    }
                    if self.settings_open {
                        let pop_pos = pos2(sresp.rect.left(), sresp.rect.top() - 224.0);
                        Area::new(Id::new("sidebar-settings-popover"))
                            .fixed_pos(pop_pos)
                            .order(Order::Tooltip)
                            .show(ctx, |ui| {
                                Frame::new()
                                    .fill(pal.island)
                                    .stroke(Stroke::new(1.0, pal.chrome_border))
                                    .corner_radius(CornerRadius::same(10))
                                    .shadow(Shadow {
                                        offset: [0, 6],
                                        blur: 18,
                                        spread: 0,
                                        color: pal.shadow,
                                    })
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.set_width(214.0);
                                        if menu_row(
                                            ui,
                                            if self.dark_mode {
                                                "Switch to Light theme"
                                            } else {
                                                "Switch to Dark theme"
                                            },
                                            "",
                                            pal,
                                        ) {
                                            self.action(ctx, "theme");
                                            self.settings_open = false;
                                        }
                                        if menu_row(
                                            ui,
                                            if self.editor.grid { "✓  Show grid" } else { "Show grid" },
                                            "Ctrl+'",
                                            pal,
                                        ) {
                                            self.action(ctx, "grid");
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
                                            self.action(ctx, "snap");
                                        }
                                        if menu_row(ui, "Zen mode", "Alt+Z", pal) {
                                            self.action(ctx, "zen");
                                            self.settings_open = false;
                                        }
                                        ui.separator();
                                        ui.add_space(2.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("Logo")
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                for idx in (0u8..4).rev() {
                                                    let active = self.logo_style % 4 == idx;
                                                    let (lr, lresp) = ui.allocate_exact_size(
                                                        vec2(28.0, 26.0),
                                                        Sense::click(),
                                                    );
                                                    let bg = if active {
                                                        pal.chrome_active
                                                    } else if lresp.hovered() {
                                                        pal.chrome_hover
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    };
                                                    ui.painter().rect(
                                                        lr,
                                                        6.0,
                                                        bg,
                                                        if active {
                                                            Stroke::new(1.0, pal.chrome_border)
                                                        } else {
                                                            Stroke::NONE
                                                        },
                                                        StrokeKind::Inside,
                                                    );
                                                    icons::brand_logo(
                                                        ui.painter(),
                                                        lr.center(),
                                                        idx,
                                                        pal.text,
                                                        if bg == Color32::TRANSPARENT {
                                                            pal.island
                                                        } else {
                                                            bg
                                                        },
                                                    );
                                                    if lresp
                                                        .on_hover_text(match idx {
                                                            0 => "AND-Gate Pen",
                                                            1 => "NAND Mark",
                                                            2 => "Circuit L-Nib",
                                                            _ => "Node Nib",
                                                        })
                                                        .clicked()
                                                    {
                                                        self.logo_style = idx;
                                                        self.prefs();
                                                    }
                                                }
                                            });
                                        });
                                        ui.add_space(2.0);
                                        ui.separator();
                                        if menu_row(ui, "Keyboard shortcuts", "?", pal) {
                                            self.action(ctx, "help");
                                            self.settings_open = false;
                                        }
                                    });
                            });
                    }
                });

                for action in actions {
                    match action {
                        ProjectAction::Open(path) => self.open(path),
                        ProjectAction::NewDrawing(dir) => self.new_in_folder(dir),
                        ProjectAction::NewFolder(dir) => self.new_subfolder(dir),
                        ProjectAction::RenameProject(path, name) => self.rename_project_folder(path, name),
                        ProjectAction::RenameEntry(path, name) => self.rename_entry(path, name),
                        ProjectAction::Duplicate(path) => self.duplicate_drawing_file(path),
                        ProjectAction::Move(src, dir) => self.move_entry(src, dir),
                        ProjectAction::Trash(path) => self.trash_entry(path),
                        ProjectAction::Reveal(path) => self.reveal(path),
                        ProjectAction::Refresh(path) => {
                            if let Some(p) = self.projects.iter_mut().find(|p| p.path == path) {
                                p.refresh();
                            }
                        }
                        ProjectAction::Remove(path) => {
                            self.projects.retain(|p| p.path != path);
                            self.prefs();
                        }
                        ProjectAction::Toggled => self.prefs(),
                    }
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

        let show_props = !self.menu_open
            && (self.editor.edit.is_some()
                || !self.tabs[self.active].sel.is_empty()
                || !matches!(self.editor.tool, "select" | "hand" | "eraser" | "laser"));

        // Subtle Excalidraw helper hint centered right beneath toolbar
        let arrow_binding_hint = self.editor.tool == "arrow"
            || wiring::is_connector_tool(self.editor.tool)
            || matches!(self.editor.gesture, editor::Gesture::DragPoint { .. });
        if !self.more_tools_open
            && (arrow_binding_hint || !self.tabs[self.active].has_visible_elements())
        {
            let hint_text = if arrow_binding_hint {
                if self.editor.multi.is_some() {
                    "Click to add a corner · click a pin or shape to connect · Enter, Esc or double-click to finish · Backspace removes a corner"
                } else {
                    "Drag, or click to place corner by corner · Ctrl: don't connect · Alt: connect at this exact spot"
                }
            } else {
                "To move canvas, hold Scroll wheel or Space while dragging, or use the hand tool"
            };
            let hint_y = f.top() + 64.0;
            let painter = ctx.layer_painter(LayerId::new(Order::Middle, Id::new("canvas-hint")));
            let color = pal.text_muted.gamma_multiply(0.76);
            let galley = painter.layout_no_wrap(hint_text.to_owned(), FontId::proportional(12.0), color);
            // Slide aside for the properties panel; skip it when there is no room at all.
            let w = galley.size().x;
            let left = if show_props { f.left() + 252.0 } else { f.left() + 14.0 };
            let x = (f.center().x - w * 0.5).max(left);
            if x + w < f.right() - 8.0 {
                painter.galley(pos2(x.round(), hint_y), galley, color);
            }
        }

        // 3. TOP-RIGHT FLOATING LIBRARY BUTTON (drops below the toolbar in narrow windows)
        let crowded = toolbar_x + last_tb_w > f.right() - 112.0;
        let library_y = f.top() + if crowded { 66.0 } else { 14.0 };
        Area::new(Id::new("excali-library-btn"))
            .fixed_pos(pos2(f.right() - 104.0, library_y))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        let (r, resp) = ui.allocate_exact_size(vec2(76.0, 28.0), Sense::click());
                        if self.library.open || resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                6.0,
                                if self.library.open {
                                    pal.chrome_active
                                } else {
                                    pal.hover
                                },
                            );
                        }
                        let fg = if self.library.open || resp.hovered() {
                            pal.text
                        } else {
                            pal.text_secondary
                        };
                        icons::icon(
                            ui.painter(),
                            pos2(r.left() + 14.0, r.center().y),
                            "library",
                            fg,
                        );
                        let galley = ui.painter().layout_no_wrap(
                            "Library".to_owned(),
                            FontId::proportional(13.0),
                            fg,
                        );
                        ui.painter().galley(
                            pos2(
                                (r.left() + 28.0).round(),
                                (r.center().y - galley.size().y * 0.5).round(),
                            ),
                            galley,
                            fg,
                        );
                        if resp.clicked() {
                            self.action(ctx, "library");
                        }
                    });
            });

        // 4. LEFT FLOATING PROPERTIES INSPECTOR ISLAND (auto-shown when drawing, editing text, or element selected!)
        if show_props {
            Area::new(Id::new("excali-properties"))
                .fixed_pos(pos2(f.left() + 14.0, f.top() + 66.0))
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    // Keep Properties enabled while typing inline text so S/M/L/XL, font, and color work live!
                    if self.command_palette.is_some() {
                        ui.disable();
                    }
                    pal.island_frame()
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(202.0);
                            // An Area otherwise keeps last frame's height and hides new sections.
                            let max_h = (f.height() - 150.0).max(200.0);
                            ui.set_max_height(max_h);
                            ScrollArea::vertical()
                                .max_height(max_h)
                                .show(ui, |ui| {
                                    self.render_properties_panel(ui, ctx, pal);
                                });
                        });
                });
        }

        // 5. BOTTOM-LEFT FLOATING ZOOM + UNDO/REDO PILLS — EXACT MATCH & PIXEL-ALIGNED!
        let bottom_y = (f.bottom() - 50.0).round();
        Area::new(Id::new("excali-bottom-left"))
            .fixed_pos(pos2((f.left() + 14.0).round(), bottom_y))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Zoom pill: [ − ] [ 100% ] [ + ]  (outer height = 28 + 6 + 2 = 36px)
                    pal.island_frame()
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;

                                let (r_out, resp_out) =
                                    ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                                if resp_out.hovered() {
                                    ui.painter().rect_filled(r_out, 6.0, pal.hover);
                                }
                                let fg_out = if resp_out.hovered() { pal.text } else { pal.text_secondary };
                                ui.painter().line_segment(
                                    [
                                        r_out.center() + vec2(-4.5, 0.0),
                                        r_out.center() + vec2(4.5, 0.0),
                                    ],
                                    Stroke::new(1.4, fg_out),
                                );
                                if resp_out.on_hover_text("Zoom out (Ctrl+-)").clicked() {
                                    self.action(ctx, "zoom_out");
                                }

                                let zoom_pct = format!("{:.0}%", self.tabs[self.active].zoom * 100.0);
                                let (r_pct, resp_pct) =
                                    ui.allocate_exact_size(vec2(48.0, 28.0), Sense::click());
                                if resp_pct.hovered() {
                                    ui.painter().rect_filled(r_pct, 6.0, pal.hover);
                                }
                                let z_galley = ui.painter().layout_no_wrap(
                                    zoom_pct,
                                    FontId::proportional(12.5),
                                    pal.text,
                                );
                                ui.painter().galley(
                                    pos2(
                                        (r_pct.center().x - z_galley.size().x * 0.5).round(),
                                        (r_pct.center().y - z_galley.size().y * 0.5).round(),
                                    ),
                                    z_galley,
                                    pal.text,
                                );
                                let z_resp = resp_pct.on_hover_text(
                                    "Click to reset 100% · Double-click to Fit (Shift+1)",
                                );
                                if z_resp.double_clicked() {
                                    self.action(ctx, "fit");
                                } else if z_resp.clicked() {
                                    self.action(ctx, "zoom_reset");
                                }

                                let (r_in, resp_in) =
                                    ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                                if resp_in.hovered() {
                                    ui.painter().rect_filled(r_in, 6.0, pal.hover);
                                }
                                let fg_in = if resp_in.hovered() { pal.text } else { pal.text_secondary };
                                let c = r_in.center();
                                ui.painter().line_segment(
                                    [c + vec2(-4.5, 0.0), c + vec2(4.5, 0.0)],
                                    Stroke::new(1.4, fg_in),
                                );
                                ui.painter().line_segment(
                                    [c + vec2(0.0, -4.5), c + vec2(0.0, 4.5)],
                                    Stroke::new(1.4, fg_in),
                                );
                                if resp_in.on_hover_text("Zoom in (Ctrl++)").clicked() {
                                    self.action(ctx, "zoom_in");
                                }
                            });
                        });

                    // Undo / Redo pill: [ ↶ ] [ ↷ ]  (identical 36px outer height!)
                    pal.island_frame()
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let can_undo = !self.tabs[self.active].undo.is_empty();
                                let can_redo = !self.tabs[self.active].redo.is_empty();

                                let (ru, respu) = ui.allocate_exact_size(
                                    vec2(30.0, 28.0),
                                    if can_undo { Sense::click() } else { Sense::hover() },
                                );
                                if can_undo && respu.hovered() {
                                    ui.painter().rect_filled(ru, 6.0, pal.hover);
                                }
                                icons::icon(
                                    ui.painter(),
                                    ru.center(),
                                    "undo",
                                    if can_undo {
                                        if respu.hovered() { pal.text } else { pal.text_secondary }
                                    } else {
                                        pal.text_muted.gamma_multiply(0.45)
                                    },
                                );
                                if respu.on_hover_text("Undo (Ctrl+Z)").clicked() && can_undo {
                                    self.action(ctx, "undo");
                                }

                                let (rr, respr) = ui.allocate_exact_size(
                                    vec2(30.0, 28.0),
                                    if can_redo { Sense::click() } else { Sense::hover() },
                                );
                                if can_redo && respr.hovered() {
                                    ui.painter().rect_filled(rr, 6.0, pal.hover);
                                }
                                icons::icon(
                                    ui.painter(),
                                    rr.center(),
                                    "redo",
                                    if can_redo {
                                        if respr.hovered() { pal.text } else { pal.text_secondary }
                                    } else {
                                        pal.text_muted.gamma_multiply(0.45)
                                    },
                                );
                                if respr.on_hover_text("Redo (Ctrl+Shift+Z)").clicked() && can_redo {
                                    self.action(ctx, "redo");
                                }
                            });
                        });
                });
            });

        // 6. BOTTOM-RIGHT FLOATING HELP (?) BUTTON (identical 36px height & baseline!)
        Area::new(Id::new("excali-bottom-right"))
            .fixed_pos(pos2((f.right() - 50.0).round(), bottom_y))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable();
                }
                pal.island_frame()
                    .inner_margin(Margin::symmetric(4, 3))
                    .show(ui, |ui| {
                        let (rh, resph) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                        if self.help_open || resph.hovered() {
                            ui.painter().rect_filled(
                                rh,
                                6.0,
                                if self.help_open { pal.chrome_active } else { pal.hover },
                            );
                        }
                        icons::icon(
                            ui.painter(),
                            rh.center(),
                            "help",
                            if self.help_open || resph.hovered() {
                                pal.text
                            } else {
                                pal.text_secondary
                            },
                        );
                        if resph.on_hover_text("Keyboard shortcuts (?)").clicked() {
                            self.action(ctx, "help");
                        }
                    });
            });
    }

    fn render_properties_panel(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let t = &self.tabs[self.active];
        let sel_count = t.sel.len();
        let editing_text = self.editor.edit.is_some();
        // Only free-standing connectors; the stubs inside a component are not editable lines.
        let connector = t
            .sel
            .iter()
            .map(|&i| &t.elems()[i])
            .find(|e| connect::is_connector(e) && (kind(e) == "arrow" || e["groupIds"][0].is_null()))
            .cloned();
        let has_connector =
            !editing_text && (wiring::is_connector_tool(self.editor.tool) || connector.is_some());
        let has_text = editing_text
            || self.editor.tool == "text"
            || t.sel.iter().any(|&i| {
                kind(&t.elems()[i]) == "text" || t.bound_text_of(i).is_some()
            });
        let has_shape = !editing_text
            && (matches!(self.editor.tool, "rectangle" | "diamond" | "ellipse")
                || t.sel.iter().any(|&i| {
                    let e = &t.elems()[i];
                    is_container_shape(e) || (kind(e) == "line" && !connect::is_connector(e))
                }));
        let text_only = editing_text
            || (self.editor.tool == "text" && sel_count == 0)
            || (sel_count > 0 && t.sel.iter().all(|&i| kind(&t.elems()[i]) == "text"));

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

        // Shape/line-only stroke geometry controls (hidden when Text tool / pure text is active, exact Excalidraw!)
        if !text_only {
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

        // Edges (Sharp / Round) — connectors use the line type below instead.
        if has_shape {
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
        }
        }

        // Line type, direction and arrowheads
        if has_connector {
            let tool = self.editor.tool;
            let current = connector
                .as_ref()
                .map_or_else(|| self.editor.path_for_tool(tool), wiring::PathKind::of);
            let heads = connector.as_ref().map_or(
                match tool {
                    "arrow" => (
                        self.editor.start_arrowhead.map(String::from),
                        self.editor.end_arrowhead.map(String::from),
                    ),
                    _ => (None, None),
                },
                |e| {
                    let head = |k: &str| e[k].as_str().map(String::from);
                    (head("startArrowhead"), head("endArrowhead"))
                },
            );

            if connector.is_some() || tool != "wire" {
                ui.add_space(8.0);
                section_label(ui, "Line type", pal);
                ui.horizontal(|ui| {
                    for (icon, tip, k) in [
                        ("path-straight", "Straight", wiring::PathKind::Straight),
                        ("path-curved", "Curved", wiring::PathKind::Curved),
                        ("path-elbow", "Elbow: right angles, goes around shapes", wiring::PathKind::Elbow),
                    ] {
                        if icons::small_icon_button(ui, icon, tip, current == k, pal).clicked() {
                            self.set_path_kind(k);
                        }
                    }
                });
            }

            if connector.is_some() || tool == "arrow" {
                ui.add_space(8.0);
                section_label(ui, "Direction", pal);
                ui.horizontal(|ui| {
                    for (icon, tip, start, end) in [
                        ("dir-none", "Plain line", false, false),
                        ("dir-end", "Arrow at the end", false, true),
                        ("dir-start", "Arrow at the start", true, false),
                        ("dir-both", "Both ends (bi-directional)", true, true),
                    ] {
                        let active = heads.0.is_some() == start && heads.1.is_some() == end;
                        if icons::small_icon_button(ui, icon, tip, active, pal).clicked() {
                            self.set_direction(start, end);
                        }
                    }
                });

                const STYLES: [(&str, &str, &str); 4] = [
                    ("arrow", "tip-arrow", "Arrow"),
                    ("triangle", "tip-triangle", "Triangle"),
                    ("bar", "tip-bar", "Bar"),
                    ("dot", "tip-dot", "Dot"),
                ];
                for (label, key, head) in [
                    ("Start tip", "startArrowhead", &heads.0),
                    ("End tip", "endArrowhead", &heads.1),
                ] {
                    let Some(head) = head else { continue };
                    ui.horizontal(|ui| {
                        ui.add_sized([50.0, 18.0], Label::new(RichText::new(label).size(11.0).color(pal.text_muted)));
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (style, icon, tip) in STYLES {
                            if icons::small_icon_button(ui, icon, tip, head == style, pal).clicked() {
                                if connector.is_none() {
                                    if key == "startArrowhead" {
                                        self.editor.start_arrowhead = Some(style);
                                    } else {
                                        self.editor.end_arrowhead = Some(style);
                                    }
                                }
                                self.apply_prop(|e| {
                                    if kind(e) == "arrow" && e[key].is_string() {
                                        e[key] = json!(style);
                                    }
                                });
                            }
                        }
                    });
                }
            }

            if let Some(e) = &connector {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if pill_btn(ui, "Reverse", false, pal) {
                        self.action(ctx, "arrow_reverse");
                    }
                    let bent = connect::meta(e, "manual") == true
                        || (e["elbowed"] != true && e["points"].as_array().is_some_and(|p| p.len() > 2));
                    if bent && pill_btn(ui, "Reset path", false, pal) {
                        self.action(ctx, "arrow_reroute");
                    }
                });
            }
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
            ui.add_space(8.0);
            section_label(ui, "Font size", pal);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for (sz, lbl, tip) in [
                    (16.0, "S", "Small (16px)"),
                    (20.0, "M", "Medium (20px)"),
                    (28.0, "L", "Large (28px)"),
                    (36.0, "XL", "Extra large (36px)"),
                ] {
                    let active = (self.editor.font_size - sz).abs() < 1.5;
                    let fill = if active {
                        pal.active_bg
                    } else if pal.dark {
                        Color32::from_rgb(44, 44, 52)
                    } else {
                        Color32::from_rgb(242, 242, 247)
                    };
                    let fg = if active { pal.active_fg } else { pal.text };
                    if ui
                        .add_sized(
                            [38.0, 28.0],
                            Button::new(RichText::new(lbl).size(12.5).strong().color(fg))
                                .fill(fill)
                                .corner_radius(6.0),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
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
            ui.add_space(4.0);
            let mut fs = self.editor.font_size;
            if ui
                .add(
                    Slider::new(&mut fs, 8.0..=120.0)
                        .step_by(1.0)
                        .suffix("px")
                        .show_value(true),
                )
                .changed()
            {
                self.editor.font_size = fs;
                self.apply_prop(|e| {
                    if kind(e) == "text" {
                        e["fontSize"] = json!(fs);
                        let s = e["text"].as_str().unwrap_or("").to_owned();
                        set_text_metrics(e, &s);
                    }
                });
            }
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
                for (act, tip) in [
                    ("back", "Send to back"),
                    ("backward", "Send backward"),
                    ("forward", "Bring forward"),
                    ("front", "Bring to front"),
                ] {
                    if icons::small_icon_button(ui, act, tip, false, pal).clicked() {
                        self.action(ctx, act);
                    }
                }
            });

            if sel_count >= 2 {
                ui.add_space(8.0);
                section_label(ui, "Align", pal);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for (act, tip) in [
                        ("align_left", "Align left"),
                        ("align_center_h", "Align centers horizontally"),
                        ("align_right", "Align right"),
                        ("align_top", "Align top"),
                        ("align_center_v", "Align centers vertically"),
                        ("align_bottom", "Align bottom"),
                    ] {
                        if icons::small_icon_button(ui, act, tip, false, pal).clicked() {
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
                let t = &self.tabs[self.active];
                let grouped = t.sel.iter().any(|&i| {
                    t.elems()[i]["groupIds"].as_array().is_some_and(|g| !g.is_empty())
                });
                if grouped && pill_btn(ui, "Ungroup", false, pal) {
                    self.action(ctx, "ungroup");
                }
                if pill_btn(ui, "Lock", false, pal) {
                    self.action(ctx, "lock_toggle");
                }
                if pill_btn(ui, "Rotate 90°", false, pal) {
                    self.action(ctx, "rotate");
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
        let t = &self.tabs[self.active];
        let has_sel = !t.sel.is_empty();
        let has_connector = t.sel.iter().any(|&i| {
            let e = &t.elems()[i];
            connect::is_connector(e) && (kind(e) == "arrow" || e["groupIds"][0].is_null())
        });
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
                        if has_connector {
                            for (lbl, sc, cmd) in [
                                ("Straight", "", "arrow_straight"),
                                ("Curved", "", "arrow_curved"),
                                ("Elbow", "", "arrow_elbow"),
                                ("Arrows on both ends", "", "arrow_both"),
                                ("Reverse direction", "", "arrow_reverse"),
                                ("Reset path", "", "arrow_reroute"),
                            ] {
                                if menu_row(ui, lbl, sc, pal) {
                                    act = Some(cmd);
                                    close = true;
                                }
                            }
                            ui.separator();
                        }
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
                                ("Rotate 90°", "Ctrl+R", "rotate"),
                                ("Flip horizontal", "Shift+H", "flip_h"),
                                ("Flip vertical", "Shift+V", "flip_v"),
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
                .order(Order::Tooltip)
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

        // Unified Quick Search / Command Palette (Ctrl+/ or 🔍) — renders cleanly above ALL floating islands!
        if let Some(mut query) = self.command_palette.take() {
            let mut close = false;
            enum PaletteResult {
                Cmd(&'static str),
                OpenFile(PathBuf),
                SwitchTab(usize),
                InsertJson(String),
            }
            let mut picked: Option<PaletteResult> = None;

            // Backdrop scrim (blocks clicks to canvas & dismisses cleanly when clicking outside)
            let screen = ctx.screen_rect();
            Area::new(Id::new("palette-backdrop"))
                .fixed_pos(screen.min)
                .order(Order::Tooltip)
                .show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(115));
                    if resp.clicked() {
                        close = true;
                    }
                });

            let pal_w = 440.0_f32.min(screen.width() - 40.0);
            let pal_x = screen.center().x - pal_w * 0.5;
            let pal_y = (screen.top() + 86.0).min(screen.bottom() - 260.0);

            Area::new(Id::new("command-palette-card"))
                .fixed_pos(pos2(pal_x, pal_y))
                .order(Order::Tooltip)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(if pal.dark { Color32::from_rgb(24, 24, 28) } else { pal.island })
                        .stroke(Stroke::new(1.0, pal.chrome_border))
                        .corner_radius(CornerRadius::same(12))
                        .shadow(Shadow {
                            offset: [0, 12],
                            blur: 32,
                            spread: 0,
                            color: Color32::from_black_alpha(160),
                        })
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(pal_w - 20.0);
                            // Crisp search input bar with magnifying glass icon
                            Frame::new()
                                .fill(pal.chrome_surface)
                                .stroke(Stroke::new(1.0, pal.chrome_border))
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                                        draw_search_icon(ui.painter(), ir.center(), pal.text_muted);
                                        let resp = ui.add(
                                            TextEdit::singleline(&mut query)
                                                .frame(false)
                                                .hint_text("Search drawings, logic components, or commands...")
                                                .font(FontId::proportional(13.5))
                                                .desired_width(ui.available_width()),
                                        );
                                        resp.request_focus();
                                    });
                                });
                            ui.add_space(6.0);

                            let q = query.trim().to_lowercase();
                            let mut first_match: Option<PaletteResult> = None;

                            ScrollArea::vertical()
                                .id_salt("palette-results")
                                .max_height(340.0)
                                .show(ui, |ui| {
                                    // 1. Project Drawings (when searching or if projects exist)
                                    let mut matching_files = vec![];
                                    for proj in &self.projects {
                                        for entry in &proj.entries {
                                            let name = file_label(entry);
                                            if q.is_empty() || name.to_lowercase().contains(&q) {
                                                matching_files.push((name, proj.title(), entry.clone()));
                                            }
                                        }
                                    }
                                    if !matching_files.is_empty() {
                                        section_label(ui, "Drawings", pal);
                                        for (name, folder, path) in matching_files.into_iter().take(5) {
                                            if first_match.is_none() {
                                                first_match = Some(PaletteResult::OpenFile(path.clone()));
                                            }
                                            if menu_row(ui, &name, &folder, pal) {
                                                picked = Some(PaletteResult::OpenFile(path));
                                                close = true;
                                            }
                                        }
                                        ui.add_space(6.0);
                                    }

                                    // 2. Open Tabs (if >1 tab)
                                    if self.tabs.len() > 1 {
                                        let mut matching_tabs = vec![];
                                        for (i, tab) in self.tabs.iter().enumerate() {
                                            if q.is_empty() || tab.label.to_lowercase().contains(&q) {
                                                matching_tabs.push((i, tab.label.clone()));
                                            }
                                        }
                                        if !matching_tabs.is_empty() {
                                            section_label(ui, "Open tabs", pal);
                                            for (i, lbl) in matching_tabs.into_iter().take(5) {
                                                if first_match.is_none() {
                                                    first_match = Some(PaletteResult::SwitchTab(i));
                                                }
                                                if menu_row(ui, &lbl, "Tab", pal) {
                                                    picked = Some(PaletteResult::SwitchTab(i));
                                                    close = true;
                                                }
                                            }
                                            ui.add_space(6.0);
                                        }
                                    }

                                    // 3. Digital Logic Components (when user types a query like "mux", "and", "dff")
                                    if !q.is_empty() {
                                        let mut comp_hits = vec![];
                                        for pack in &self.library.packs {
                                            for cat in &pack.categories {
                                                for item in &cat.items {
                                                    if item.name.to_lowercase().contains(&q)
                                                        || item.keywords.contains(&q)
                                                    {
                                                        comp_hits.push((item.name, cat.name, item.elements.clone()));
                                                    }
                                                }
                                            }
                                        }
                                        if !comp_hits.is_empty() {
                                            section_label(ui, "Insert Digital Logic component", pal);
                                            for (name, cat, els) in comp_hits.into_iter().take(6) {
                                                let payload = json!({
                                                    "type": "excalidraw/clipboard",
                                                    "elements": els,
                                                    "files": {}
                                                })
                                                .to_string();
                                                if first_match.is_none() {
                                                    first_match = Some(PaletteResult::InsertJson(payload.clone()));
                                                }
                                                if menu_row(ui, name, cat, pal) {
                                                    picked = Some(PaletteResult::InsertJson(payload));
                                                    close = true;
                                                }
                                            }
                                            ui.add_space(6.0);
                                        }
                                    }

                                    // 4. Commands
                                    let commands = [
                                        ("New Drawing", "Ctrl+N", "new"),
                                        ("Open Drawing...", "Ctrl+O", "open"),
                                        ("Open Project Folder...", "Ctrl+Shift+O", "folder"),
                                        ("Save Drawing", "Ctrl+S", "save"),
                                        ("Export Image (PNG / SVG)...", "Ctrl+Shift+E", "export_dialog"),
                                        ("Toggle Component Packs / Library", "", "library"),
                                        ("Toggle Projects Sidebar", "Ctrl+B", "side"),
                                        ("Toggle Dark / Light Theme", "", "theme"),
                                        ("Toggle Grid", "Ctrl+'", "grid"),
                                        ("Toggle Snap to Objects", "", "snap"),
                                        ("Toggle Zen Mode", "Alt+Z", "zen"),
                                        ("Zoom to Fit", "Shift+1", "fit"),
                                        ("Reset Zoom (100%)", "Ctrl+0", "zoom_reset"),
                                        ("Clear Canvas", "", "clear"),
                                        ("Keyboard Shortcuts", "?", "help"),
                                    ];
                                    let matched_cmds: Vec<_> = commands
                                        .into_iter()
                                        .filter(|(name, _, _)| q.is_empty() || name.to_lowercase().contains(&q))
                                        .collect();
                                    if !matched_cmds.is_empty() {
                                        section_label(ui, "Commands", pal);
                                        for (name, sc, cmd) in matched_cmds {
                                            if first_match.is_none() {
                                                first_match = Some(PaletteResult::Cmd(cmd));
                                            }
                                            if menu_row(ui, name, sc, pal) {
                                                picked = Some(PaletteResult::Cmd(cmd));
                                                close = true;
                                            }
                                        }
                                    }
                                });

                            if ui.input(|i| i.key_pressed(Key::Enter)) {
                                if picked.is_none() {
                                    picked = first_match;
                                }
                                close = true;
                            }
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                close = true;
                            }
                        });
                });

            if !close {
                self.command_palette = Some(query);
            }
            if let Some(res) = picked {
                match res {
                    PaletteResult::Cmd(cmd) => self.action(ctx, cmd),
                    PaletteResult::OpenFile(path) => self.open(path),
                    PaletteResult::SwitchTab(idx) => self.switch(idx),
                    PaletteResult::InsertJson(data) => self.insert_component(ctx, data),
                }
            }
        }

        // Keyboard Shortcuts Help Modal (?)
        if self.help_open {
            let mut open = true;
            Window::new("Keyboard shortcuts")
                .order(Order::Tooltip)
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
                                ("W", "Wire: connect pins with right angles"),
                                ("Drag from a pin", "Start a wire without switching tools"),
                                ("A, A, A", "Arrow: straight / curved / elbow"),
                                ("Click, click, ... Enter", "Place arrow, line or wire corner by corner"),
                                ("Ctrl / Alt while drawing", "Don't connect / connect at this exact spot"),
                                ("Ctrl+R / Shift+H / Shift+V", "Rotate 90° / Flip horizontal / Flip vertical"),
                                ("Alt + drag", "Drag out a copy"),
                                ("9 / 0 (E) / F / K / H", "Image, Eraser, Frame, Laser Pointer, Hand"),
                                ("Q", "Keep active tool locked"),
                                ("Double-click shape / Enter", "Add or edit bound text inside shape"),
                                ("Double-click canvas", "Create standalone text"),
                                ("Space + drag / Middle drag", "Pan canvas"),
                                ("Scroll / Ctrl+Scroll", "Pan / Zoom around cursor"),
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
                .order(Order::Tooltip)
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
        let (inner, maximized) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().maximized));
        self.maximized = maximized.unwrap_or(false);
        if let (Some(r), false) = (inner, self.maximized) {
            self.window_size = Some([r.width(), r.height()]);
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            self.settle();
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
        self.handle_dropped_files(ctx);
        handle_frameless_window_resize(ctx);
        let pal = Palette::for_mode(self.dark_mode);
        let enabled = self.editor.edit.is_none()
            && self.command_palette.is_none()
            && self.sidebar_rename.is_none();

        self.render_projects_sidebar(ctx, pal, enabled);
        self.render_top_tab_bar(ctx, pal, enabled);

        if enabled && !self.zen_mode {
            match self.library.ui(ctx, &self.tabs[self.active], pal, self.dark_mode) {
                Ok(Some((data, false))) => self.insert_component(ctx, data),
                Ok(Some((data, true))) => {
                    if ctx.pointer_latest_pos().is_some_and(|p| self.frame.contains(p)) {
                        self.clipboard(ctx, &Event::Paste(data));
                    }
                }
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
                let canvas_interactive = self.command_palette.is_none()
                    && self.sidebar_rename.is_none()
                    && !self.menu_open
                    && !self.more_tools_open
                    && !self.settings_open;
                let platform_pinch = self.gestures.take_delta();
                let canvas_rect = self.editor.canvas(
                    ui,
                    &mut self.tabs[self.active],
                    canvas_interactive,
                    self.dark_mode,
                    platform_pinch,
                );
                // Antigravity-style subtle architectural top & left hairline separating shell from canvas
                if !self.zen_mode {
                    let p = ui.painter();
                    let stroke = Stroke::new(1.0, pal.sidebar_border);
                    p.line_segment(
                        [pos2(canvas_rect.left(), canvas_rect.top() + 0.5), pos2(canvas_rect.right(), canvas_rect.top() + 0.5)],
                        stroke,
                    );
                    if self.side {
                        p.line_segment(
                            [pos2(canvas_rect.left() + 0.5, canvas_rect.top()), pos2(canvas_rect.left() + 0.5, canvas_rect.bottom())],
                            stroke,
                        );
                    }
                }
                // Dismiss open floating popups when clicking on the canvas outside them.
                if (self.menu_open
                    || self.more_tools_open
                    || self.settings_open
                    || self.editor.context_menu_pos.is_some())
                    && ui.input(|i| i.pointer.primary_pressed())
                {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if canvas_rect.contains(pos) && !ctx.is_pointer_over_area() {
                            self.menu_open = false;
                            self.more_tools_open = false;
                            self.settings_open = false;
                            self.editor.context_menu_pos = None;
                        }
                    }
                }
            });

        // Subtle crisp 1px outer border around frameless window when not maximized
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let sr = ctx.screen_rect();
            ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("window-border")))
                .rect_stroke(sr, 0.0, Stroke::new(1.0, pal.chrome_border), StrokeKind::Inside);
        }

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
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, pal.chrome_hover);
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

/// Antigravity-style left-aligned subtle primary sidebar action button (e.g. "+ New Drawing").
fn sidebar_primary_button(ui: &mut Ui, label: &str, pal: Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let p = ui.painter();
    p.rect(
        rect,
        8.0,
        if resp.hovered() { pal.chrome_hover } else { pal.chrome_surface },
        Stroke::new(1.0, pal.chrome_border),
        StrokeKind::Inside,
    );
    let ic = pos2(rect.left() + 16.0, rect.center().y);
    let s = Stroke::new(1.3, pal.text_secondary);
    p.line_segment([ic + vec2(-4.5, 0.0), ic + vec2(4.5, 0.0)], s);
    p.line_segment([ic + vec2(0.0, -4.5), ic + vec2(0.0, 4.5)], s);
    p.text(
        pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        pal.text,
    );
    resp
}

/// Clean Antigravity-style borderless monochrome sidebar nav row.
fn sidebar_nav_row(ui: &mut Ui, icon_kind: &str, label: &str, active: bool, pal: Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect, 7.0, pal.chrome_active);
    } else if resp.hovered() {
        p.rect_filled(rect, 7.0, pal.chrome_hover);
    }
    let ic = pos2(rect.left() + 16.0, rect.center().y);
    let fg = if active || resp.hovered() {
        pal.text
    } else {
        pal.text_secondary
    };
    let s = Stroke::new(1.2, fg);
    match icon_kind {
        "folder" => {
            p.rect_stroke(
                Rect::from_center_size(ic + vec2(0.0, 0.8), vec2(12.0, 8.5)),
                1.8,
                s,
                StrokeKind::Middle,
            );
            p.line_segment([ic + vec2(-5.5, -3.8), ic + vec2(-1.0, -3.8)], Stroke::new(1.6, fg));
        }
        "library" => {
            icons::icon(p, ic, "library", fg);
        }
        "settings" => {
            p.circle_stroke(ic, 3.2, s);
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                let dir = vec2(a.cos(), a.sin());
                p.line_segment([ic + dir * 4.4, ic + dir * 6.2], Stroke::new(1.4, fg));
            }
        }
        _ => {}
    }
    p.text(
        pos2(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        fg,
    );
    resp
}

fn draw_search_icon(p: &Painter, c: Pos2, color: Color32) {
    let s = Stroke::new(1.35, color);
    p.circle_stroke(c + vec2(-1.2, -1.2), 4.8, s);
    p.line_segment([c + vec2(2.4, 2.4), c + vec2(5.8, 5.8)], s);
}

/// Provides native-feeling 6px edge and corner resize grips for our frameless desktop window.
fn handle_frameless_window_resize(ctx: &Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let edge = 6.0;
    let left = pos.x <= screen.left() + edge;
    let right = pos.x >= screen.right() - edge;
    let top = pos.y <= screen.top() + edge;
    let bottom = pos.y >= screen.bottom() - edge;
    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
        _ => None,
    };
    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}
