use crate::theme::Palette;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub folders: Vec<(PathBuf, bool)>,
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

pub enum ProjectAction {
    None,
    Open(PathBuf),
    NewInFolder(PathBuf),
    Remove,
}

pub struct Project {
    pub path: PathBuf,
    pub expanded: bool,
    pub entries: Vec<PathBuf>,
    pub error: Option<String>,
}

impl Project {
    pub fn new(path: PathBuf, expanded: bool) -> Self {
        let mut p = Self {
            path,
            expanded,
            entries: vec![],
            error: None,
        };
        p.refresh();
        p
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
    ) -> (ProjectAction, bool) {
        let mut action = ProjectAction::None;
        let mut toggled = false;

        ui.horizontal(|ui| {
            let label = self
                .path
                .file_name()
                .unwrap_or(self.path.as_os_str())
                .to_string_lossy();
            let arrow = if self.expanded { "▾" } else { "▸" };
            let btn = ui
                .add(
                    Button::new(
                        RichText::new(format!("{arrow}  {label}"))
                            .strong()
                            .size(13.0)
                            .color(pal.text),
                    )
                    .frame(false),
                )
                .on_hover_text(self.path.display().to_string());
            if btn.clicked() {
                self.expanded = !self.expanded;
                toggled = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        Button::new(RichText::new("×").size(13.0).color(pal.text_muted))
                            .frame(false),
                    )
                    .on_hover_text("Remove folder from sidebar")
                    .clicked()
                {
                    action = ProjectAction::Remove;
                }
                if ui
                    .add(
                        Button::new(RichText::new("+").size(13.0).color(pal.text_muted))
                            .frame(false),
                    )
                    .on_hover_text("New drawing in this folder")
                    .clicked()
                {
                    action = ProjectAction::NewInFolder(self.path.clone());
                }
            });
        });

        if self.expanded {
            ui.indent(&self.path, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).small().color(pal.danger));
                }
                if self.entries.is_empty() {
                    ui.label(RichText::new("No .excalidraw files").small().color(pal.text_muted));
                }
                for path in &self.entries {
                    let rel = path
                        .strip_prefix(&self.path)
                        .unwrap_or(path)
                        .with_extension("");
                    let is_active = active == Some(path.as_path());
                    let text = RichText::new(rel.display().to_string())
                        .size(12.5)
                        .color(if is_active { pal.active_fg } else { pal.text });
                    let fill = if is_active {
                        pal.active_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    let resp = ui
                        .add_sized(
                            [ui.available_width(), 24.0],
                            Button::new(text).fill(fill).corner_radius(5.0),
                        )
                        .on_hover_text(path.display().to_string());
                    if resp.clicked() {
                        action = ProjectAction::Open(path.clone());
                    }
                }
            });
        }
        (action, toggled)
    }
}
