use super::*;
use crate::library_packs::{builtin_packs, LibraryPack};
use crate::theme::Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LibraryTab {
    Packs,
    Personal,
}

pub struct Library {
    items: Vec<Value>,
    pub packs: Vec<LibraryPack>,
    tab: LibraryTab,
    active_pack: Option<usize>,
    search: String,
    pub open: bool,
}

impl Library {
    fn path() -> Option<PathBuf> {
        Some(
            dirs::config_dir()?
                .join("Logic Sketch")
                .join("symbols.excalidrawlib"),
        )
    }

    pub fn load() -> Self {
        let items = Self::path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v["libraryItems"].as_array().cloned())
            .unwrap_or_default();
        Self {
            items,
            packs: builtin_packs(),
            tab: LibraryTab::Packs,
            active_pack: None,
            search: String::new(),
            open: false,
        }
    }

    fn write(&self, path: &Path) -> Result<(), String> {
        let data = json!({
            "type": "excalidrawlib",
            "version": 2,
            "source": "Logic Sketch",
            "libraryItems": self.items
        });
        atomic(
            path,
            &serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
        )
    }

    fn persist(&self) -> Result<(), String> {
        let path = Self::path().ok_or("Missing local configuration directory")?;
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        self.write(&path)
    }

    pub fn add_selection(&mut self, t: &Tab) -> Result<(), String> {
        if t.sel.is_empty() {
            return Ok(());
        }
        let mut els: Vec<Value> = t.sel.iter().map(|i| t.elems()[*i].clone()).collect();
        let cids: Vec<String> = els
            .iter()
            .filter_map(|e| e["id"].as_str().map(String::from))
            .collect();
        for e in t.elems() {
            if visible(e) {
                if let Some(cid) = e["containerId"].as_str() {
                    if cids.iter().any(|c| c == cid)
                        && !els.iter().any(|x| x["id"] == e["id"])
                    {
                        els.push(e.clone());
                    }
                }
            }
        }
        let name = els
            .iter()
            .find_map(|e| e["text"].as_str().filter(|s| !s.trim().is_empty()))
            .unwrap_or_else(|| kind(&els[0]));
        let mut files = json!({});
        for e in &els {
            if let Some(k) = e["fileId"].as_str() {
                files[k] = t.scene["files"][k].clone();
            }
        }
        self.items.push(json!({
            "id": id(),
            "name": format!("{} · {}", name.lines().next().unwrap_or("Item"), self.items.len() + 1),
            "status": "unpublished",
            "created": 1,
            "elements": els,
            "files": files
        }));
        self.tab = LibraryTab::Personal;
        self.persist()
    }

    pub fn ui(
        &mut self,
        ctx: &Context,
        t: &Tab,
        pal: Palette,
        dark: bool,
    ) -> Result<Option<(String, bool)>, String> {
        if !self.open {
            return Ok(None);
        }
        let mut add = false;
        let mut insert_payload: Option<(String, bool)> = None;
        let mut remove_personal = None;
        let mut save_pack_item: Option<(String, Vec<Value>)> = None;
        let mut import = false;
        let mut export = false;

        SidePanel::right("library-panel")
            .resizable(true)
            .default_width(304.0)
            .width_range(260.0..=440.0)
            .frame(
                Frame::new()
                    .fill(pal.sidebar)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 12,
                        bottom: 12,
                    }),
            )
            .show(ctx, |ui| {
                // Crisp 1px obsidian divider on the left edge (matches left sidebar hairline)
                let panel_rect = ui.max_rect().expand2(vec2(14.0, 12.0));
                ui.painter().line_segment(
                    [panel_rect.left_top(), panel_rect.left_bottom()],
                    Stroke::new(1.0, pal.sidebar_border),
                );

                let hover_border = if pal.dark {
                    Color32::from_rgb(56, 56, 66)
                } else {
                    Color32::from_rgb(196, 196, 208)
                };

                // Header
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Library")
                            .size(14.0)
                            .color(pal.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (cr, cresp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                        if cresp.hovered() {
                            ui.painter().rect_filled(cr, 6.0, pal.chrome_hover);
                        }
                        let cc = cr.center();
                        let col = if cresp.hovered() {
                            pal.text
                        } else {
                            pal.text_secondary
                        };
                        let stroke = Stroke::new(1.3, col);
                        ui.painter().line_segment(
                            [cc + vec2(-4.0, -4.0), cc + vec2(4.0, 4.0)],
                            stroke,
                        );
                        ui.painter().line_segment(
                            [cc + vec2(4.0, -4.0), cc + vec2(-4.0, 4.0)],
                            stroke,
                        );
                        if cresp.on_hover_text("Close library").clicked() {
                            self.open = false;
                        }
                    });
                });
                ui.add_space(10.0);

                // Unified monochrome segmented tab switch: Component Packs | My Library
                Frame::new()
                    .fill(pal.chrome_surface)
                    .stroke(Stroke::new(1.0, pal.chrome_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let half = ((ui.available_width() - 3.0) * 0.5).max(80.0);
                            for (tab_val, label) in [
                                (LibraryTab::Packs, "Component Packs"),
                                (LibraryTab::Personal, "My Library"),
                            ] {
                                let active = self.tab == tab_val;
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(half, 26.0), Sense::click());
                                let bg = if active {
                                    pal.chrome_active
                                } else if resp.hovered() {
                                    pal.chrome_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                if bg != Color32::TRANSPARENT {
                                    ui.painter().rect_filled(rect, 6.0, bg);
                                }
                                let fg = if active || resp.hovered() {
                                    pal.text
                                } else {
                                    pal.text_secondary
                                };
                                let galley = ui.painter().layout_no_wrap(
                                    label.to_owned(),
                                    FontId::proportional(12.5),
                                    fg,
                                );
                                ui.painter().galley(
                                    pos2(
                                        (rect.center().x - galley.size().x * 0.5).round(),
                                        (rect.center().y - galley.size().y * 0.5).round(),
                                    ),
                                    galley,
                                    fg,
                                );
                                if resp.clicked() {
                                    self.tab = tab_val;
                                }
                            }
                        });
                    });

                ui.add_space(14.0);

                match self.tab {
                    LibraryTab::Packs => {
                        if let Some(pack_idx) = self.active_pack {
                            let pack = &self.packs[pack_idx];
                            ui.horizontal(|ui| {
                                // Monochrome back pill
                                let back_galley = ui.painter().layout_no_wrap(
                                    "← Packs".to_owned(),
                                    FontId::proportional(12.5),
                                    pal.text_secondary,
                                );
                                let (br, bresp) = ui.allocate_exact_size(
                                    vec2(back_galley.size().x + 12.0, 24.0),
                                    Sense::click(),
                                );
                                if bresp.hovered() {
                                    ui.painter().rect_filled(br, 6.0, pal.chrome_hover);
                                }
                                let bfg = if bresp.hovered() {
                                    pal.text
                                } else {
                                    pal.text_secondary
                                };
                                let back_galley = ui.painter().layout_no_wrap(
                                    "← Packs".to_owned(),
                                    FontId::proportional(12.5),
                                    bfg,
                                );
                                ui.painter().galley(
                                    pos2(
                                        (br.left() + 6.0).round(),
                                        (br.center().y - back_galley.size().y * 0.5).round(),
                                    ),
                                    back_galley,
                                    bfg,
                                );
                                if bresp.clicked() {
                                    self.active_pack = None;
                                    self.search.clear();
                                    return;
                                }
                                ui.add_space(4.0);
                                ui.label(RichText::new(pack.name).size(13.0).color(pal.text));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} items", pack.total_items()))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    );
                                });
                            });
                            ui.add_space(8.0);

                            // Clean monochrome filter box
                            Frame::new()
                                .fill(pal.chrome_surface)
                                .stroke(Stroke::new(1.0, pal.chrome_border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(9, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(
                                            vec2(14.0, 16.0),
                                            Sense::hover(),
                                        );
                                        let ic = ir.center();
                                        let s = Stroke::new(1.25, pal.text_muted);
                                        ui.painter().circle_stroke(
                                            ic + vec2(-1.5, -1.5),
                                            4.0,
                                            s,
                                        );
                                        ui.painter().line_segment(
                                            [ic + vec2(1.4, 1.4), ic + vec2(4.6, 4.6)],
                                            s,
                                        );
                                        ui.add(
                                            TextEdit::singleline(&mut self.search)
                                                .frame(false)
                                                .font(FontId::proportional(12.5))
                                                .hint_text("Filter components...")
                                                .desired_width(ui.available_width()),
                                        );
                                    });
                                });
                            ui.add_space(10.0);

                            let query = self.search.trim().to_lowercase();
                            ScrollArea::vertical()
                                .id_salt(pack.id)
                                .show(ui, |ui| {
                                    let cols = 2;
                                    let gap = 8.0;
                                    let card_w =
                                        ((ui.available_width() - gap) / cols as f32).max(100.0);
                                    for cat in &pack.categories {
                                        let matching: Vec<_> = cat
                                            .items
                                            .iter()
                                            .filter(|it| {
                                                query.is_empty()
                                                    || it.name.to_lowercase().contains(&query)
                                                    || it.keywords.contains(&query)
                                            })
                                            .collect();
                                        if matching.is_empty() {
                                            continue;
                                        }
                                        ui.label(
                                            RichText::new(cat.name)
                                                .size(12.0)
                                                .color(pal.text_muted),
                                        );
                                        ui.add_space(6.0);

                                        for row in (0..matching.len()).step_by(cols) {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = gap;
                                                for c in 0..cols {
                                                    let idx = row + c;
                                                    if idx >= matching.len() {
                                                        break;
                                                    }
                                                    let item = matching[idx];
                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        vec2(card_w, 90.0),
                                                        Sense::click_and_drag(),
                                                    );
                                                    let p = ui.painter();
                                                    p.rect(
                                                        rect,
                                                        8.0,
                                                        if resp.hovered() {
                                                            pal.chrome_hover
                                                        } else {
                                                            pal.chrome_surface
                                                        },
                                                        Stroke::new(
                                                            1.0,
                                                            if resp.hovered() {
                                                                hover_border
                                                            } else {
                                                                pal.chrome_border
                                                            },
                                                        ),
                                                        StrokeKind::Inside,
                                                    );
                                                    let preview_rect = Rect::from_min_max(
                                                        rect.min + vec2(10.0, 8.0),
                                                        pos2(rect.right() - 10.0, rect.bottom() - 24.0),
                                                    );
                                                    draw_mini_preview(
                                                        p,
                                                        preview_rect,
                                                        &item.elements,
                                                        dark,
                                                    );
                                                    let lbl_col = if resp.hovered() {
                                                        pal.text
                                                    } else {
                                                        pal.text_secondary
                                                    };
                                                    let lbl_galley = p.layout_no_wrap(
                                                        item.name.to_owned(),
                                                        FontId::proportional(12.0),
                                                        lbl_col,
                                                    );
                                                    p.galley(
                                                        pos2(
                                                            (rect.center().x - lbl_galley.size().x * 0.5).round(),
                                                            (rect.bottom() - lbl_galley.size().y - 6.0).round(),
                                                        ),
                                                        lbl_galley,
                                                        lbl_col,
                                                    );

                                                    // Hover bookmark (+) badge to save into My Library
                                                    let pin_rect = Rect::from_min_size(
                                                        pos2(rect.right() - 22.0, rect.top() + 4.0),
                                                        vec2(18.0, 18.0),
                                                    );
                                                    let pin_clicked = resp.clicked()
                                                        && ui
                                                            .input(|i| i.pointer.interact_pos())
                                                            .is_some_and(|pos| {
                                                                pin_rect.contains(pos)
                                                            });
                                                    if resp.hovered() {
                                                        p.text(
                                                            pin_rect.center(),
                                                            Align2::CENTER_CENTER,
                                                            "+",
                                                            FontId::proportional(13.0),
                                                            pal.text_muted,
                                                        );
                                                    }
                                                    let dropped = drag_out(&resp, &item.elements, t.zoom, dark);
                                                    if pin_clicked {
                                                        save_pack_item = Some((
                                                            item.name.to_owned(),
                                                            item.elements.clone(),
                                                        ));
                                                    } else if resp.clicked() || dropped {
                                                        insert_payload = Some((
                                                            json!({
                                                                "type": "excalidraw/clipboard",
                                                                "elements": item.elements,
                                                                "files": {}
                                                            })
                                                            .to_string(),
                                                            dropped,
                                                        ));
                                                    }
                                                    resp.on_hover_text(format!(
                                                        "Click to insert {}, or drag it onto the canvas",
                                                        item.name
                                                    ));
                                                }
                                            });
                                            ui.add_space(6.0);
                                        }
                                        ui.add_space(8.0);
                                    }
                                });
                        } else {
                            // Top-level Packs browser
                            ui.label(
                                RichText::new("Built-in packs")
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                            ui.add_space(8.0);
                            ScrollArea::vertical()
                                .id_salt("packs-list-scroll")
                                .show(ui, |ui| {
                                    for (i, pack) in self.packs.iter().enumerate() {
                                        let card_w = ui.available_width();
                                        let badge_sz = 56.0;
                                        let pad_x = 12.0;
                                        let pad_y = 14.0;
                                        let text_x_off = pad_x + badge_sz + 12.0;
                                        let text_w = (card_w - text_x_off - 14.0).max(80.0);

                                        // Pre-measure wrapped subtitle so card height adapts with generous padding
                                        let title_galley = ui.painter().layout_no_wrap(
                                            pack.name.to_owned(),
                                            FontId::proportional(13.0),
                                            pal.text,
                                        );
                                        let count_galley = ui.painter().layout_no_wrap(
                                            format!("{} components", pack.total_items()),
                                            FontId::proportional(11.5),
                                            pal.text_muted,
                                        );
                                        let sub_galley = ui.painter().layout(
                                            pack.subtitle.to_owned(),
                                            FontId::proportional(12.0),
                                            pal.text_secondary,
                                            text_w,
                                        );
                                        let text_block_h = title_galley.size().y
                                            + 3.0
                                            + count_galley.size().y
                                            + 7.0
                                            + sub_galley.size().y;
                                        let card_h = (pad_y * 2.0 + text_block_h.max(badge_sz)).ceil();

                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(card_w, card_h),
                                            Sense::click(),
                                        );
                                        let p = ui.painter();
                                        p.rect(
                                            rect,
                                            10.0,
                                            if resp.hovered() {
                                                pal.chrome_hover
                                            } else {
                                                pal.chrome_surface
                                            },
                                            Stroke::new(
                                                1.0,
                                                if resp.hovered() {
                                                    hover_border
                                                } else {
                                                    pal.chrome_border
                                                },
                                            ),
                                            StrokeKind::Inside,
                                        );

                                        // Mini schematic preview tile vertically centered on left
                                        let badge = Rect::from_min_size(
                                            pos2(
                                                (rect.left() + pad_x).round(),
                                                (rect.center().y - badge_sz * 0.5).round(),
                                            ),
                                            vec2(badge_sz, badge_sz),
                                        );
                                        p.rect(
                                            badge,
                                            8.0,
                                            pal.sidebar,
                                            Stroke::new(1.0, pal.sidebar_border),
                                            StrokeKind::Inside,
                                        );
                                        if let Some(sample) =
                                            pack.categories.first().and_then(|c| c.items.first())
                                        {
                                            draw_mini_preview(
                                                p,
                                                badge.shrink(8.0),
                                                &sample.elements,
                                                dark,
                                            );
                                        }

                                        let tx = (rect.left() + text_x_off).round();
                                        let mut ty = (rect.top() + pad_y).round();

                                        // Subtle right chevron aligned with title
                                        let chev_c = pos2(
                                            rect.right() - 14.0,
                                            ty + title_galley.size().y * 0.5,
                                        );
                                        let chev_col = if resp.hovered() {
                                            pal.text
                                        } else {
                                            pal.text_muted
                                        };
                                        p.add(Shape::line(
                                            vec![
                                                chev_c + vec2(-2.0, -3.5),
                                                chev_c + vec2(2.0, 0.0),
                                                chev_c + vec2(-2.0, 3.5),
                                            ],
                                            Stroke::new(1.25, chev_col),
                                        ));

                                        let title_h = title_galley.size().y;
                                        p.galley(pos2(tx, ty), title_galley, pal.text);
                                        ty = (ty + title_h + 3.0).round();

                                        let count_h = count_galley.size().y;
                                        p.galley(pos2(tx, ty), count_galley, pal.text_muted);
                                        ty = (ty + count_h + 7.0).round();

                                        p.galley(pos2(tx, ty), sub_galley, pal.text_secondary);

                                        if resp.clicked() {
                                            self.active_pack = Some(i);
                                        }
                                        ui.add_space(8.0);
                                    }
                                });
                        }
                    }
                    LibraryTab::Personal => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if lib_action_button(ui, "+ Add selection", !t.sel.is_empty(), pal, hover_border) {
                                add = true;
                            }
                            if lib_action_button(ui, "Import", true, pal, hover_border) {
                                import = true;
                            }
                            if lib_action_button(ui, "Export", !self.items.is_empty(), pal, hover_border) {
                                export = true;
                            }
                        });
                        ui.add_space(12.0);

                        if self.items.is_empty() {
                            Frame::new()
                                .fill(pal.chrome_surface)
                                .stroke(Stroke::new(1.0, pal.chrome_border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(14, 18))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new("No personal items yet")
                                                .color(pal.text)
                                                .size(13.0),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new("Select elements on the canvas and click \"+ Add selection\", or import an .excalidrawlib file.")
                                                .size(12.0)
                                                .color(pal.text_secondary),
                                        );
                                    });
                                });
                        } else {
                            ScrollArea::vertical()
                                .id_salt("personal-lib-scroll")
                                .show(ui, |ui| {
                                    let cols = 2;
                                    let gap = 8.0;
                                    let card_w =
                                        ((ui.available_width() - gap) / cols as f32).max(100.0);
                                    for row in (0..self.items.len()).step_by(cols) {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            for c in 0..cols {
                                                let idx = row + c;
                                                if idx >= self.items.len() {
                                                    break;
                                                }
                                                let item = &self.items[idx];
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    vec2(card_w, 88.0),
                                                    Sense::click_and_drag(),
                                                );
                                                let p = ui.painter();
                                                p.rect(
                                                    rect,
                                                    8.0,
                                                    if resp.hovered() {
                                                        pal.chrome_hover
                                                    } else {
                                                        pal.chrome_surface
                                                    },
                                                    Stroke::new(
                                                        1.0,
                                                        if resp.hovered() {
                                                            hover_border
                                                        } else {
                                                            pal.chrome_border
                                                        },
                                                    ),
                                                    StrokeKind::Inside,
                                                );
                                                if let Some(els) = item["elements"].as_array() {
                                                    let preview_rect = Rect::from_min_max(
                                                        rect.min + vec2(10.0, 8.0),
                                                        pos2(
                                                            rect.right() - 10.0,
                                                            rect.bottom() - 24.0,
                                                        ),
                                                    );
                                                    draw_mini_preview(p, preview_rect, els, dark);
                                                }
                                                let label =
                                                    item["name"].as_str().unwrap_or("Item");
                                                let lbl_col = if resp.hovered() {
                                                    pal.text
                                                } else {
                                                    pal.text_secondary
                                                };
                                                let lbl_galley = p.layout_no_wrap(
                                                    label.to_owned(),
                                                    FontId::proportional(11.5),
                                                    lbl_col,
                                                );
                                                let clip_p = p.with_clip_rect(rect.shrink2(vec2(6.0, 0.0)));
                                                clip_p.galley(
                                                    pos2(
                                                        (rect.center().x - lbl_galley.size().x * 0.5).round(),
                                                        (rect.bottom() - lbl_galley.size().y - 6.0).round(),
                                                    ),
                                                    lbl_galley,
                                                    lbl_col,
                                                );
                                                let del_rect = Rect::from_min_size(
                                                    pos2(rect.right() - 20.0, rect.top() + 4.0),
                                                    vec2(16.0, 16.0),
                                                );
                                                let del_clicked = resp.clicked()
                                                    && ui
                                                        .input(|i| i.pointer.interact_pos())
                                                        .is_some_and(|pos| del_rect.contains(pos));
                                                if resp.hovered() {
                                                    p.text(
                                                        del_rect.center(),
                                                        Align2::CENTER_CENTER,
                                                        "×",
                                                        FontId::proportional(12.5),
                                                        pal.text_muted,
                                                    );
                                                }
                                                let dropped = item["elements"]
                                                    .as_array()
                                                    .is_some_and(|els| drag_out(&resp, els, t.zoom, dark));
                                                if del_clicked {
                                                    remove_personal = Some(idx);
                                                } else if resp.clicked() || dropped {
                                                    let v = &self.items[idx];
                                                    insert_payload = Some((
                                                        json!({
                                                            "type": "excalidraw/clipboard",
                                                            "elements": v["elements"],
                                                            "files": v["files"]
                                                        })
                                                        .to_string(),
                                                        dropped,
                                                    ));
                                                }
                                            }
                                        });
                                        ui.add_space(6.0);
                                    }
                                });
                        }
                    }
                }
            });

        if add {
            self.add_selection(t)?;
        }
        if let Some((name, els)) = save_pack_item {
            self.items.push(json!({
                "id": id(),
                "name": name,
                "status": "unpublished",
                "created": 1,
                "elements": els,
                "files": {}
            }));
            self.persist()?;
        }
        if let Some(i) = remove_personal {
            self.items.remove(i);
            self.persist()?;
        }
        if import {
            if let Some(path) = FileDialog::new()
                .add_filter("Excalidraw library", &["excalidrawlib"])
                .pick_file()
            {
                let v: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
                let items = v["libraryItems"]
                    .as_array()
                    .ok_or("Choose an Excalidraw v2 library")?;
                for item in items {
                    if item["elements"].is_array()
                        && !self.items.iter().any(|i| i["id"] == item["id"])
                    {
                        self.items.push(item.clone());
                    }
                }
                self.persist()?;
            }
        }
        if export {
            if let Some(path) = FileDialog::new()
                .add_filter("Excalidraw library", &["excalidrawlib"])
                .set_file_name("Symbols.excalidrawlib")
                .save_file()
            {
                self.write(&path)?;
            }
        }
        Ok(insert_payload)
    }
}

fn lib_action_button(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    pal: Palette,
    hover_border: Color32,
) -> bool {
    let fg = if enabled {
        pal.text
    } else {
        pal.text_muted.gamma_multiply(0.55)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.0), fg);
    let w = (galley.size().x + 18.0).ceil();
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 28.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && resp.hovered();
    ui.painter().rect(
        rect,
        7.0,
        if hovered {
            pal.chrome_hover
        } else {
            pal.chrome_surface
        },
        Stroke::new(
            1.0,
            if hovered {
                hover_border
            } else {
                pal.chrome_border
            },
        ),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        pos2(
            (rect.center().x - galley.size().x * 0.5).round(),
            (rect.center().y - galley.size().y * 0.5).round(),
        ),
        galley,
        fg,
    );
    enabled && resp.clicked()
}

/// Shows the item under the pointer at its real size while its card is dragged. Returns true once
/// it is let go.
fn drag_out(card: &Response, els: &[Value], zoom: f32, dark: bool) -> bool {
    if card.dragged() {
        let size = els.iter().filter(|e| visible(e)).map(box_of).reduce(|a, b| a.union(b));
        if let (Some(at), Some(b)) = (card.ctx.pointer_latest_pos(), size) {
            let layer = LayerId::new(Order::Tooltip, Id::new("library-drag"));
            let ghost = Rect::from_center_size(at, b.size() * zoom);
            draw_preview(&card.ctx.layer_painter(layer), ghost, els, dark, zoom, f32::INFINITY);
            card.ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }
    card.drag_stopped()
}

fn draw_mini_preview(p: &Painter, target: Rect, els: &[Value], dark: bool) {
    draw_preview(p, target, els, dark, 1.0, 13.0);
}

fn draw_preview(
    p: &Painter,
    target: Rect,
    els: &[Value],
    dark: bool,
    max_scale: f32,
    max_text: f32,
) {
    let Some(bounds) = els
        .iter()
        .filter(|e| visible(e))
        .map(box_of)
        .reduce(|a, b| a.union(b))
    else {
        return;
    };
    let bw = bounds.width().max(1.0);
    let bh = bounds.height().max(1.0);
    let scale = (target.width() / bw).min(target.height() / bh).min(max_scale);
    let offset = target.center() - bounds.center().to_vec2() * scale;

    for e in els.iter().filter(|e| visible(e)) {
        let color = theme::display_color(
            e["strokeColor"].as_str().unwrap_or("#1e1e1e"),
            dark,
        );
        if kind(e) == "text" {
            let txt = e["text"].as_str().unwrap_or("");
            if !txt.is_empty() {
                let sz = (num(e, "fontSize", 14.0) * scale).min(max_text);
                if sz < 4.5 {
                    continue; // Unreadable smudges on thumbnails.
                }
                let center = offset + box_of(e).center().to_vec2() * scale;
                let family = theme::element_font_family(e["fontFamily"].as_i64().unwrap_or(5));
                p.text(center, Align2::CENTER_CENTER, txt, FontId::new(sz, family), color);
            }
            continue;
        }
        let pts: Vec<Pos2> = paint::outline(e)
            .into_iter()
            .map(|pt| offset + pt.to_vec2() * scale)
            .collect();
        if pts.len() >= 2 {
            let mut line = pts;
            if !matches!(kind(e), "arrow" | "line" | "freedraw") {
                line.push(line[0]);
            }
            p.add(Shape::line(line, Stroke::new(1.25, color)));
        }
    }
}
