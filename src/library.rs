use super::*;
use crate::theme::Palette;

pub struct Library {
    items: Vec<Value>,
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
        Self { items, open: false }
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
        // Also include any bound text inside selected shapes.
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
        let mut insert = None;
        let mut remove = None;
        let mut import = false;
        let mut export = false;

        SidePanel::right("library-panel")
            .resizable(true)
            .default_width(270.0)
            .width_range(220.0..=380.0)
            .frame(
                Frame::new()
                    .fill(pal.island)
                    .stroke(Stroke::new(1.0, pal.island_border))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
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
                ui.separator();
                ui.add_space(6.0);

                if self.items.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new("No library items yet")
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
                    ScrollArea::vertical().show(ui, |ui| {
                        let cols = 2;
                        let card_w = ((ui.available_width() - 8.0) / cols as f32).max(90.0);
                        for row in (0..self.items.len()).step_by(cols) {
                            ui.horizontal(|ui| {
                                for c in 0..cols {
                                    let idx = row + c;
                                    if idx >= self.items.len() {
                                        break;
                                    }
                                    let item = &self.items[idx];
                                    let (rect, resp) = ui.allocate_exact_size(
                                        vec2(card_w, 78.0),
                                        Sense::click(),
                                    );
                                    let p = ui.painter();
                                    let fill = if resp.hovered() {
                                        pal.hover
                                    } else {
                                        pal.canvas
                                    };
                                    p.rect(
                                        rect,
                                        6.0,
                                        fill,
                                        Stroke::new(1.0, pal.island_border),
                                        StrokeKind::Inside,
                                    );
                                    // Mini vector preview of the library item!
                                    if let Some(els) = item["elements"].as_array() {
                                        draw_mini_preview(p, rect.shrink(10.0), els, dark);
                                    }
                                    // Name caption at bottom
                                    let label = item["name"].as_str().unwrap_or("Item");
                                    p.text(
                                        pos2(rect.left() + 6.0, rect.bottom() - 4.0),
                                        Align2::LEFT_BOTTOM,
                                        label,
                                        FontId::proportional(10.0),
                                        pal.text_muted,
                                    );
                                    // Small remove badge on top-right when hovered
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
                                        remove = Some(idx);
                                    } else if resp.clicked() {
                                        insert = Some(idx);
                                    }
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
                }
            });

        if add {
            self.add_selection(t)?;
        }
        if let Some(i) = remove {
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
        if let Some(i) = insert {
            let v = &self.items[i];
            return Ok(Some(
                json!({
                    "type": "excalidraw/clipboard",
                    "elements": v["elements"],
                    "files": v["files"]
                })
                .to_string(),
            ));
        }
        Ok(None)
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
    let scale = (target.width() / bw).min((target.height() - 10.0) / bh).min(1.0);
    let offset = target.center() - vec2(0.0, 4.0) - bounds.center().to_vec2() * scale;

    for e in els.iter().filter(|e| visible(e)) {
        let color = theme::display_color(
            e["strokeColor"].as_str().unwrap_or("#1e1e1e"),
            dark,
        );
        let pts: Vec<Pos2> = paint::outline(e)
            .into_iter()
            .map(|pt| offset + pt.to_vec2() * scale)
            .collect();
        if pts.len() >= 2 {
            let mut line = pts;
            if !matches!(kind(e), "arrow" | "line" | "freedraw") {
                line.push(line[0]);
            }
            p.add(Shape::line(line, Stroke::new(1.2, color)));
        }
    }
}
