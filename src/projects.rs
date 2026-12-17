use crate::theme::Palette;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub folders: Vec<(PathBuf, bool)>,
    pub folder_names: HashMap<PathBuf, String>,
    pub files: Vec<PathBuf>,
    pub active: Option<PathBuf>,
    pub hide_sidebar: bool,
    pub dark_mode: bool,
    pub grid: bool,
    pub snap_to_objects: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            folders: vec![],
            folder_names: HashMap::new(),
            files: vec![],
            active: None,
            hide_sidebar: false,
            dark_mode: true,
            grid: false,
            snap_to_objects: true,
        }
    }
}

impl Prefs {
    fn path() -> Option<PathBuf> {
        Some(
            dirs::config_dir()?
                .join("Logic Sketch")
                .join("workspace.json"),
        )
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::path() {
            if fs::create_dir_all(path.parent().unwrap()).is_ok() {
                if let Ok(data) = serde_json::to_vec_pretty(self) {
                    let _ = crate::scene::atomic(&path, &data);
                }
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum RenameTarget {
    Folder(PathBuf),
    File(PathBuf),
}

pub struct SidebarRename {
    pub target: RenameTarget,
    pub draft: String,
    pub just_opened: bool,
}

pub enum ProjectAction {
    None,
    Open(PathBuf),
    NewInFolder(PathBuf),
    RenameFile(PathBuf, String),
    DuplicateFile(PathBuf),
    DeleteFile(PathBuf),
    RenameFolder(PathBuf, String),
    Refresh,
    Remove,
}

pub struct Project {
    pub path: PathBuf,
    pub display_name: Option<String>,
    pub expanded: bool,
    pub entries: Vec<PathBuf>,
    pub error: Option<String>,
}

impl Project {
    pub fn new(path: PathBuf, expanded: bool, display_name: Option<String>) -> Self {
        let mut p = Self {
            path,
            display_name,
            expanded,
            entries: vec![],
            error: None,
        };
        p.refresh();
        p
    }

    pub fn title(&self) -> String {
        if let Some(name) = &self.display_name {
            if !name.trim().is_empty() {
                return name.clone();
            }
        }
        self.path
            .file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        self.error = None;
        let mut dirs = vec![self.path.clone()];
        while let Some(d) = dirs.pop() {
            let read = match fs::read_dir(&d) {
                Ok(v) => v,
                Err(e) => {
                    self.error = Some(e.to_string());
                    continue;
                }
            };
            for e in read.flatten() {
                let Ok(ty) = e.file_type() else { continue };
                if ty.is_dir() && !e.file_name().to_string_lossy().starts_with('.') {
                    dirs.push(e.path());
                } else if ty.is_file()
                    && e.path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("excalidraw"))
                {
                    self.entries.push(e.path());
                }
            }
        }
        self.entries.sort();
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        active: Option<&Path>,
        pal: Palette,
        rename: &mut Option<SidebarRename>,
    ) -> (ProjectAction, bool) {
        let mut action = ProjectAction::None;
        let mut toggled = false;

        // --- Project Folder Header Row (Antigravity-style comfortable 34px hit target) ---
        let renaming_folder = rename
            .as_ref()
            .is_some_and(|r| r.target == RenameTarget::Folder(self.path.clone()));

        if renaming_folder {
            let mut commit = false;
            let mut cancel = false;
            if let Some(state) = rename.as_mut() {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        TextEdit::singleline(&mut state.draft)
                            .desired_width(ui.available_width())
                            .font(FontId::proportional(13.5)),
                    );
                    if state.just_opened {
                        resp.request_focus();
                        state.just_opened = false;
                    }
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        commit = true;
                    } else if ui.input(|i| i.key_pressed(Key::Escape)) || resp.lost_focus() {
                        cancel = true;
                    }
                });
            }
            if commit {
                if let Some(state) = rename.take() {
                    action = ProjectAction::RenameFolder(self.path.clone(), state.draft);
                }
            } else if cancel {
                *rename = None;
            }
        } else {
            let row_w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 34.0), Sense::click());
            let p = ui.painter();

            if resp.hovered() {
                p.rect_filled(rect, 8.0, pal.hover);
            }

            // Crisp vector chevron
            let chev_c = pos2(rect.left() + 13.0, rect.center().y);
            let chev_s = Stroke::new(1.5, pal.text_muted);
            if self.expanded {
                p.add(Shape::line(
                    vec![
                        chev_c + vec2(-3.5, -2.0),
                        chev_c + vec2(0.0, 2.2),
                        chev_c + vec2(3.5, -2.0),
                    ],
                    chev_s,
                ));
            } else {
                p.add(Shape::line(
                    vec![
                        chev_c + vec2(-2.0, -3.5),
                        chev_c + vec2(2.2, 0.0),
                        chev_c + vec2(-2.0, 3.5),
                    ],
                    chev_s,
                ));
            }

            // Crisp vector folder icon
            let fx = rect.left() + 26.0;
            let fy = rect.center().y;
            let folder_color = if self.expanded { pal.accent } else { pal.text_muted };
            p.rect_stroke(
                Rect::from_min_size(pos2(fx, fy - 4.5), vec2(13.0, 9.5)),
                2.0,
                Stroke::new(1.3, folder_color),
                StrokeKind::Middle,
            );
            p.line_segment(
                [pos2(fx, fy - 4.5), pos2(fx + 5.5, fy - 4.5)],
                Stroke::new(2.0, folder_color),
            );

            // Folder name
            let title = self.title();
            let title_x = fx + 20.0;
            let max_title_w = (rect.right() - title_x - 48.0).max(40.0);
            let galley = p.layout(
                title.clone(),
                FontId::proportional(13.5),
                pal.text,
                max_title_w,
            );
            p.galley(
                pos2(title_x, rect.center().y - galley.size().y * 0.5),
                galley,
                pal.text,
            );

            // Hover quick-action buttons (+ New drawing, × Remove)
            let plus_rect = Rect::from_min_size(
                pos2(rect.right() - 48.0, rect.top() + 5.0),
                vec2(22.0, 24.0),
            );
            let close_rect = Rect::from_min_size(
                pos2(rect.right() - 24.0, rect.top() + 5.0),
                vec2(22.0, 24.0),
            );
            let hover_pos = ui.input(|i| i.pointer.hover_pos());
            let over_plus = hover_pos.is_some_and(|hp| plus_rect.contains(hp));
            let over_close = hover_pos.is_some_and(|hp| close_rect.contains(hp));

            if resp.hovered() {
                if over_plus {
                    p.rect_filled(plus_rect, 5.0, pal.active_bg);
                }
                p.text(
                    plus_rect.center(),
                    Align2::CENTER_CENTER,
                    "+",
                    FontId::proportional(15.0),
                    if over_plus { pal.active_fg } else { pal.text_muted },
                );
                if over_close {
                    p.rect_filled(close_rect, 5.0, pal.active_bg);
                }
                p.text(
                    close_rect.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::proportional(14.0),
                    if over_close { pal.active_fg } else { pal.text_muted },
                );
            }

            if resp.clicked() {
                if over_plus {
                    action = ProjectAction::NewInFolder(self.path.clone());
                } else if over_close {
                    action = ProjectAction::Remove;
                } else {
                    self.expanded = !self.expanded;
                    toggled = true;
                }
            }

            // Right-click context menu on Project Folder!
            resp.context_menu(|ui| {
                ui.set_min_width(170.0);
                if ui.button("Rename project...").clicked() {
                    *rename = Some(SidebarRename {
                        target: RenameTarget::Folder(self.path.clone()),
                        draft: title.clone(),
                        just_opened: true,
                    });
                    ui.close_menu();
                }
                if ui.button("New drawing").clicked() {
                    action = ProjectAction::NewInFolder(self.path.clone());
                    ui.close_menu();
                }
                if ui.button("Refresh").clicked() {
                    action = ProjectAction::Refresh;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Remove from sidebar").clicked() {
                    action = ProjectAction::Remove;
                    ui.close_menu();
                }
            });

            resp.on_hover_text(format!("{}\nRight-click to rename or add drawing", self.path.display()));
        }

        // --- Drawing Entries Inside Project Folder ---
        if self.expanded {
            ui.add_space(2.0);
            ui.indent(&self.path, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).small().color(pal.danger));
                }
                if self.entries.is_empty() {
                    ui.label(
                        RichText::new("No drawings yet — click + to create")
                            .size(12.0)
                            .color(pal.text_muted),
                    );
                }
                let entries = self.entries.clone();
                for path in entries {
                    let is_renaming = rename
                        .as_ref()
                        .is_some_and(|r| r.target == RenameTarget::File(path.clone()));

                    if is_renaming {
                        let mut commit = false;
                        let mut cancel = false;
                        if let Some(state) = rename.as_mut() {
                            let resp = ui.add(
                                TextEdit::singleline(&mut state.draft)
                                    .desired_width(ui.available_width())
                                    .font(FontId::proportional(13.0)),
                            );
                            if state.just_opened {
                                resp.request_focus();
                                state.just_opened = false;
                            }
                            if ui.input(|i| i.key_pressed(Key::Enter)) {
                                commit = true;
                            } else if ui.input(|i| i.key_pressed(Key::Escape)) || resp.lost_focus() {
                                cancel = true;
                            }
                        }
                        if commit {
                            if let Some(state) = rename.take() {
                                action = ProjectAction::RenameFile(path.clone(), state.draft);
                            }
                        } else if cancel {
                            *rename = None;
                        }
                        continue;
                    }

                    let rel = path
                        .strip_prefix(&self.path)
                        .unwrap_or(&path)
                        .with_extension("");
                    let stem = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let is_active = active == Some(path.as_path());
                    let row_w = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 32.0), Sense::click());
                    let p = ui.painter();

                    if is_active {
                        p.rect_filled(rect, 7.0, pal.active_bg);
                        // Subtle Antigravity-style left accent pill
                        p.rect_filled(
                            Rect::from_min_size(
                                pos2(rect.left() + 2.0, rect.top() + 7.0),
                                vec2(3.0, rect.height() - 14.0),
                            ),
                            2.0,
                            pal.accent,
                        );
                    } else if resp.hovered() {
                        p.rect_filled(rect, 7.0, pal.hover);
                    }

                    // Crisp small sketch page icon
                    let ic = pos2(rect.left() + 17.0, rect.center().y);
                    let icon_col = if is_active { pal.active_fg } else { pal.text_muted };
                    p.rect_stroke(
                        Rect::from_center_size(ic, vec2(10.0, 12.0)),
                        1.8,
                        Stroke::new(1.2, icon_col),
                        StrokeKind::Middle,
                    );
                    p.line_segment(
                        [ic + vec2(-2.5, -2.0), ic + vec2(2.5, -2.0)],
                        Stroke::new(1.0, icon_col),
                    );
                    p.line_segment(
                        [ic + vec2(-2.5, 1.5), ic + vec2(1.5, 1.5)],
                        Stroke::new(1.0, icon_col),
                    );

                    // Drawing label
                    let tx = rect.left() + 30.0;
                    let text_col = if is_active { pal.active_fg } else { pal.text };
                    let galley = p.layout_no_wrap(
                        rel.display().to_string(),
                        FontId::proportional(13.0),
                        text_col,
                    );
                    let clip_painter = p.with_clip_rect(Rect::from_min_max(
                        pos2(tx, rect.top()),
                        pos2(rect.right() - 8.0, rect.bottom()),
                    ));
                    clip_painter.galley(
                        pos2(tx, rect.center().y - galley.size().y * 0.5),
                        galley,
                        text_col,
                    );

                    if resp.clicked() {
                        action = ProjectAction::Open(path.clone());
                    }

                    // Right-click context menu on Drawing File!
                    resp.context_menu(|ui| {
                        ui.set_min_width(160.0);
                        if ui.button("Rename...").clicked() {
                            *rename = Some(SidebarRename {
                                target: RenameTarget::File(path.clone()),
                                draft: stem.clone(),
                                just_opened: true,
                            });
                            ui.close_menu();
                        }
                        if ui.button("Duplicate").clicked() {
                            action = ProjectAction::DuplicateFile(path.clone());
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(RichText::new("Delete").color(pal.danger))
                            .clicked()
                        {
                            action = ProjectAction::DeleteFile(path.clone());
                            ui.close_menu();
                        }
                    });

                    resp.on_hover_text(format!("{}\nRight-click to rename, duplicate, or delete", path.display()));
                }
            });
            ui.add_space(4.0);
        }

        (action, toggled)
    }
}
