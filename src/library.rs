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
    packs: Vec<LibraryPack>,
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
    ) -> Result<Option<String>, String> {
        if !self.open {
            return Ok(None);
        }
        let mut add = false;
        let mut insert_payload: Option<String> = None;
        let mut remove_personal = None;
        let mut save_pack_item: Option<(String, Vec<Value>)> = None;
        let mut import = false;
        let mut export = false;

        SidePanel::right("library-panel")
            .resizable(true)
            .default_width(292.0)
            .width_range(240.0..=420.0)
            .frame(
                Frame::new()
                    .fill(pal.island)
                    .stroke(Stroke::new(1.0, pal.island_border))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Library").strong().size(15.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new("×").frame(false))
                            .on_hover_text("Close library")
                            .clicked()
                        {
                            self.open = false;
                        }
                    });
                });
                ui.add_space(6.0);

                // Segmented tab switch: Packs | My Library
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 6.0) * 0.5;
                    for (tab_val, label) in [
                        (LibraryTab::Packs, "Component Packs"),
                        (LibraryTab::Personal, "My Library"),
                    ] {
                        let active = self.tab == tab_val;
                        let fill = if active {
                            pal.active_bg
                        } else if pal.dark {
                            Color32::from_rgb(44, 44, 52)
                        } else {
                            Color32::from_rgb(242, 242, 247)
                        };
                        let fg = if active { pal.active_fg } else { pal.text_muted };
                        if ui
                            .add_sized(
                                [half, 26.0],
                                Button::new(RichText::new(label).size(12.0).color(fg))
                                    .fill(fill)
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.tab = tab_val;
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                match self.tab {
                    LibraryTab::Packs => {
                        if let Some(pack_idx) = self.active_pack {
                            let pack = &self.packs[pack_idx];
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("← Packs").size(12.0).color(pal.accent),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.active_pack = None;
                                    self.search.clear();
                                    return;
                                }
                                ui.label(RichText::new(pack.name).strong().size(13.5));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} items", pack.total_items()))
                                            .small()
                                            .color(pal.text_muted),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui.add(
                                TextEdit::singleline(&mut self.search)
                                    .hint_text("Filter (e.g. MUX, AND, DFF, ALU)...")
                                    .desired_width(ui.available_width()),
                            );
                            ui.add_space(8.0);

                            let query = self.search.trim().to_lowercase();
                            ScrollArea::vertical()
                                .id_salt(pack.id)
                                .show(ui, |ui| {
                                    let cols = 2;
                                    let card_w =
                                        ((ui.available_width() - 8.0) / cols as f32).max(100.0);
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
                                            RichText::new(cat.name.to_uppercase())
                                                .size(10.5)
                                                .strong()
                                                .color(pal.text_muted),
                                        );
                                        ui.add_space(4.0);

                                        for row in (0..matching.len()).step_by(cols) {
                                            ui.horizontal(|ui| {
                                                for c in 0..cols {
                                                    let idx = row + c;
                                                    if idx >= matching.len() {
                                                        break;
                                                    }
                                                    let item = matching[idx];
                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        vec2(card_w, 86.0),
                                                        Sense::click(),
                                                    );
                                                    let p = ui.painter();
                                                    p.rect(
                                                        rect,
                                                        7.0,
                                                        if resp.hovered() {
                                                            pal.hover
                                                        } else {
                                                            pal.canvas
                                                        },
                                                        Stroke::new(
                                                            1.0,
                                                            if resp.hovered() {
                                                                pal.accent.gamma_multiply(0.65)
                                                            } else {
                                                                pal.island_border
                                                            },
                                                        ),
                                                        StrokeKind::Inside,
                                                    );
                                                    let preview_rect = Rect::from_min_max(
                                                        rect.min + vec2(8.0, 6.0),
                                                        pos2(rect.right() - 8.0, rect.bottom() - 20.0),
                                                    );
                                                    draw_mini_preview(
                                                        p,
                                                        preview_rect,
                                                        &item.elements,
                                                        dark,
                                                    );
                                                    p.text(
                                                        pos2(rect.center().x, rect.bottom() - 5.0),
                                                        Align2::CENTER_BOTTOM,
                                                        item.name,
                                                        FontId::proportional(11.0),
                                                        pal.text,
                                                    );

                                                    // Hover bookmark (+) badge to save into My Library
                                                    let pin_rect = Rect::from_min_size(
                                                        pos2(rect.right() - 20.0, rect.top() + 3.0),
                                                        vec2(16.0, 16.0),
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
                                                            FontId::proportional(12.0),
                                                            pal.text_muted,
                                                        );
                                                    }
                                                    if pin_clicked {
                                                        save_pack_item = Some((
                                                            item.name.to_owned(),
                                                            item.elements.clone(),
                                                        ));
                                                    } else if resp.clicked() {
                                                        insert_payload = Some(
                                                            json!({
                                                                "type": "excalidraw/clipboard",
                                                                "elements": item.elements,
                                                                "files": {}
                                                            })
                                                            .to_string(),
                                                        );
                                                    }
                                                    resp.on_hover_text(format!(
                                                        "Click to insert {} onto canvas",
                                                        item.name
                                                    ));
                                                }
                                            });
                                            ui.add_space(4.0);
                                        }
                                        ui.add_space(8.0);
                                    }
                                });
                        } else {
                            // Top-level Packs ("Crates") browser!
                            ui.label(
                                RichText::new("BUILT-IN CRATES")
                                    .size(10.5)
                                    .strong()
                                    .color(pal.text_muted),
                            );
                            ui.add_space(6.0);
                            ScrollArea::vertical()
                                .id_salt("packs-list-scroll")
                                .show(ui, |ui| {
                                    for (i, pack) in self.packs.iter().enumerate() {
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(ui.available_width(), 96.0),
                                            Sense::click(),
                                        );
                                        let p = ui.painter();
                                        p.rect(
                                            rect,
                                            8.0,
                                            if resp.hovered() {
                                                pal.hover
                                            } else {
                                                pal.canvas
                                            },
                                            Stroke::new(
                                                1.0,
                                                if resp.hovered() {
                                                    pal.accent
                                                } else {
                                                    pal.island_border
                                                },
                                            ),
                                            StrokeKind::Inside,
                                        );

                                        // Mini schematic preview badge on left of pack card
                                        let badge = Rect::from_min_size(
                                            rect.min + vec2(10.0, 14.0),
                                            vec2(64.0, 68.0),
                                        );
                                        p.rect(
                                            badge,
                                            6.0,
                                            pal.island,
                                            Stroke::new(1.0, pal.island_border),
                                            StrokeKind::Inside,
                                        );
                                        if let Some(sample) =
                                            pack.categories.first().and_then(|c| c.items.first())
                                        {
                                            draw_mini_preview(
                                                p,
                                                badge.shrink(7.0),
                                                &sample.elements,
                                                dark,
                                            );
                                        }

                                        let tx = badge.right() + 12.0;
                                        p.text(
                                            pos2(tx, rect.top() + 16.0),
                                            Align2::LEFT_TOP,
                                            pack.name,
                                            FontId::proportional(14.5),
                                            pal.text,
                                        );
                                        p.text(
                                            pos2(tx, rect.top() + 36.0),
                                            Align2::LEFT_TOP,
                                            format!("{} components", pack.total_items()),
                                            FontId::proportional(11.5),
                                            pal.accent,
                                        );
                                        // Wrap subtitle neatly inside remaining width
                                        let sub_galley = p.layout(
                                            pack.subtitle.to_owned(),
                                            FontId::proportional(11.0),
                                            pal.text_muted,
                                            (rect.right() - tx - 14.0).max(60.0),
                                        );
                                        p.galley(
                                            pos2(tx, rect.top() + 54.0),
                                            sub_galley,
                                            pal.text_muted,
                                        );

                                        if resp.clicked() {
                                            self.active_pack = Some(i);
                                        }
                                        ui.add_space(6.0);
                                    }
                                });
                        }
                    }
                    LibraryTab::Personal => {
                        ui.horizontal(|ui| {
                            add = ui
                                .add_enabled(!t.sel.is_empty(), Button::new("+ Add selection"))
                                .clicked();
                            import = ui.button("Import").clicked();
                            export = ui
                                .add_enabled(!self.items.is_empty(), Button::new("Export"))
                                .clicked();
                        });
                        ui.add_space(8.0);

                        if self.items.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(28.0);
                                ui.label(
                                    RichText::new("No personal items yet")
                                        .color(pal.text_muted)
                                        .size(13.0),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Select elements on the canvas and click \"+ Add selection\", or import an .excalidrawlib file.")
                                        .small()
                                        .color(pal.text_muted),
                                );
                            });
                        } else {
                            ScrollArea::vertical()
                                .id_salt("personal-lib-scroll")
                                .show(ui, |ui| {
                                    let cols = 2;
                                    let card_w =
                                        ((ui.available_width() - 8.0) / cols as f32).max(100.0);
                                    for row in (0..self.items.len()).step_by(cols) {
                                        ui.horizontal(|ui| {
                                            for c in 0..cols {
                                                let idx = row + c;
                                                if idx >= self.items.len() {
                                                    break;
                                                }
                                                let item = &self.items[idx];
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    vec2(card_w, 82.0),
                                                    Sense::click(),
                                                );
                                                let p = ui.painter();
                                                p.rect(
                                                    rect,
                                                    7.0,
                                                    if resp.hovered() {
                                                        pal.hover
                                                    } else {
                                                        pal.canvas
                                                    },
                                                    Stroke::new(1.0, pal.island_border),
                                                    StrokeKind::Inside,
                                                );
                                                if let Some(els) = item["elements"].as_array() {
                                                    let preview_rect = Rect::from_min_max(
                                                        rect.min + vec2(8.0, 6.0),
                                                        pos2(
                                                            rect.right() - 8.0,
                                                            rect.bottom() - 20.0,
                                                        ),
                                                    );
                                                    draw_mini_preview(p, preview_rect, els, dark);
                                                }
                                                let label =
                                                    item["name"].as_str().unwrap_or("Item");
                                                p.text(
                                                    pos2(rect.center().x, rect.bottom() - 5.0),
                                                    Align2::CENTER_BOTTOM,
                                                    label,
                                                    FontId::proportional(10.5),
                                                    pal.text_muted,
                                                );
                                                let del_rect = Rect::from_min_size(
                                                    pos2(rect.right() - 18.0, rect.top() + 2.0),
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
                                                        FontId::proportional(12.0),
                                                        pal.text_muted,
                                                    );
                                                }
                                                if del_clicked {
                                                    remove_personal = Some(idx);
                                                } else if resp.clicked() {
                                                    let v = &self.items[idx];
                                                    insert_payload = Some(
                                                        json!({
                                                            "type": "excalidraw/clipboard",
                                                            "elements": v["elements"],
                                                            "files": v["files"]
                                                        })
                                                        .to_string(),
                                                    );
                                                }
                                            }
                                        });
                                        ui.add_space(4.0);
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

fn draw_mini_preview(p: &Painter, target: Rect, els: &[Value], dark: bool) {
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
    let scale = (target.width() / bw).min(target.height() / bh).min(1.0);
    let offset = target.center() - bounds.center().to_vec2() * scale;

    for e in els.iter().filter(|e| visible(e)) {
        let color = theme::display_color(
            e["strokeColor"].as_str().unwrap_or("#1e1e1e"),
            dark,
        );
        if kind(e) == "text" {
            let txt = e["text"].as_str().unwrap_or("");
            if !txt.is_empty() {
                let sz = (num(e, "fontSize", 14.0) * scale).clamp(6.5, 13.0);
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
