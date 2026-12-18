#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod bindings;
mod editor;
mod export;
mod icons;
mod library;
mod library_packs;
mod lines;
mod paint;
mod platform_gestures;
mod projects;
mod scene;
mod theme;
mod window;

#[cfg(test)]
mod tests;

use base64::{engine::general_purpose::STANDARD, Engine};
use editor::Editor;
use eframe::egui::*;
use projects::{Prefs, Project};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use scene::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const MAIN_TOOLS: [(&str, &str, &str); 11] = [
    ("hand", "Hand (panning tool) — H", ""),
    ("select", "Selection — V or 1", "V"),
    ("rectangle", "Rectangle — R or 2", "R"),
    ("diamond", "Diamond — D or 3", "D"),
    ("ellipse", "Ellipse — O or 4", "O"),
    ("arrow", "Arrow — A or 5", "A"),
    ("line", "Line — L or 6", "L"),
    ("freedraw", "Draw — P or 7", "P"),
    ("text", "Text — T or 8", "T"),
    ("image", "Insert image — 9", "9"),
    ("eraser", "Eraser — E or 0", "E"),
];

pub struct App {
    pub library: library::Library,
    pub gestures: platform_gestures::PlatformGestures,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub count: usize,
    pub editor: Editor,
    pub projects: Vec<Project>,
    pub sidebar_rename: Option<projects::SidebarRename>,
    pub side: bool,
    pub dark_mode: bool,
    pub logo_style: u8,
    pub zen_mode: bool,
    pub menu_open: bool,
    pub more_tools_open: bool,
    pub settings_open: bool,
    pub help_open: bool,
    pub export_dialog: bool,
    pub export_opts: export::ExportOptions,
    pub command_palette: Option<String>,
    pub message: Option<String>,
    pub frame: Rect,
    pub need_fit: bool,
    pub custom_stroke_hex: String,
    pub custom_fill_hex: String,
}

fn picker() -> FileDialog {
    FileDialog::new().add_filter("Excalidraw drawing", &["excalidraw"])
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = &cc.egui_ctx;
        theme::install_fonts(ctx);

        let pref = Prefs::load();
        theme::apply_visuals(ctx, pref.dark_mode);

        let folder_names = pref.folder_names;
        let projects = pref
            .folders
            .into_iter()
            .map(|(p, x)| {
                let name = folder_names.get(&p).cloned();
                Project::new(p, x, name)
            })
            .collect();
        let mut tabs: Vec<_> = pref
            .files
            .into_iter()
            .filter_map(|p| Tab::open(p).ok())
            .collect();
        if tabs.is_empty() {
            tabs.push(Tab::new(1));
        }
        let active = tabs
            .iter()
            .position(|t| t.path.is_some() && t.path == pref.active)
            .unwrap_or(0);
        let count = tabs.len();

        let mut editor = Editor::default();
        editor.grid = pref.grid;
        editor.snap_to_objects = pref.snap_to_objects;

        let mut app = Self {
            library: library::Library::load(),
            gestures: platform_gestures::PlatformGestures::new(cc),
            tabs,
            active,
            count,
            editor,
            projects,
            sidebar_rename: None,
            side: !pref.hide_sidebar,
            dark_mode: pref.dark_mode,
            logo_style: pref.logo_style,
            zen_mode: false,
            menu_open: false,
            more_tools_open: false,
            settings_open: false,
            help_open: false,
            export_dialog: false,
            export_opts: export::ExportOptions {
                dark_mode: pref.dark_mode,
                with_background: true,
                scale: 2.0,
            },
            command_palette: None,
            message: None,
            frame: Rect::NOTHING,
            need_fit: true,
            custom_stroke_hex: "#1e1e1e".into(),
            custom_fill_hex: "#a5d8ff".into(),
        };
        for arg in std::env::args_os().skip(1) {
            app.open(PathBuf::from(arg));
        }
        app
    }

    pub fn prefs(&self) {
        let folder_names = self
            .projects
            .iter()
            .filter_map(|p| {
                p.display_name
                    .as_ref()
                    .filter(|n| !n.trim().is_empty())
                    .map(|n| (p.path.clone(), n.clone()))
            })
            .collect();
        Prefs {
            folders: self
                .projects
                .iter()
                .map(|p| (p.path.clone(), p.expanded))
                .collect(),
            folder_names,
            files: self.tabs.iter().filter_map(|t| t.path.clone()).collect(),
            active: self.tabs[self.active].path.clone(),
            hide_sidebar: !self.side,
            dark_mode: self.dark_mode,
            grid: self.editor.grid,
            snap_to_objects: self.editor.snap_to_objects,
            logo_style: self.logo_style,
        }
        .save();
    }

    pub fn switch(&mut self, i: usize) {
        if self.editor.edit.is_some() {
            let active = self.active;
            self.editor.commit_text_edit(&mut self.tabs[active]);
        }
        self.active = i.min(self.tabs.len().saturating_sub(1));
        self.editor.gesture = Default::default();
        self.editor.context_menu_pos = None;
        self.prefs();
    }

    pub fn open(&mut self, p: PathBuf) {
        let p = p.canonicalize().unwrap_or(p);
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&p)) {
            self.switch(i);
            return;
        }
        match Tab::open(p) {
            Ok(t) => {
                let replace =
                    self.tabs.len() == 1 && self.tabs[0].path.is_none() && !self.tabs[0].dirty;
                if replace {
                    self.tabs[0] = t;
                } else {
                    self.tabs.push(t);
                }
                self.switch(self.tabs.len() - 1);
                self.need_fit = true;
            }
            Err(e) => self.message = Some(e),
        }
    }

    pub fn new_in_folder(&mut self, dir: PathBuf) {
        let mut n = 1usize;
        let path = loop {
            let candidate = dir.join(format!("drawing-{n}.excalidraw"));
            if !candidate.exists() {
                break candidate;
            }
            n += 1;
        };
        let mut t = Tab::new(n);
        if let Err(e) = t.save(path.clone()) {
            self.message = Some(e);
            return;
        }
        for p in &mut self.projects {
            p.refresh();
        }
        self.tabs.push(t);
        self.switch(self.tabs.len() - 1);
    }

    pub fn rename_project_folder(&mut self, path: PathBuf, new_name: String) {
        let trimmed = new_name.trim().to_owned();
        if let Some(p) = self.projects.iter_mut().find(|p| p.path == path) {
            p.display_name = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            };
            self.prefs();
        }
    }

    pub fn rename_drawing_file(&mut self, old_path: PathBuf, new_stem: String) {
        let clean = new_stem
            .trim()
            .trim_end_matches(".excalidraw")
            .trim()
            .to_owned();
        if clean.is_empty()
            || clean.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        {
            self.message = Some("Choose a valid filename without path characters.".into());
            return;
        }
        let Some(parent) = old_path.parent() else {
            return;
        };
        let new_path = parent.join(format!("{clean}.excalidraw"));
        if new_path == old_path {
            return;
        }
        if new_path.exists() {
            self.message = Some(format!("{clean}.excalidraw already exists in this folder."));
            return;
        }
        let old_canon = old_path.canonicalize().unwrap_or_else(|_| old_path.clone());
        if let Err(e) = fs::rename(&old_path, &new_path) {
            self.message = Some(format!("Could not rename drawing: {e}"));
            return;
        }
        let new_canon = new_path.canonicalize().unwrap_or(new_path);
        for tab in &mut self.tabs {
            if tab.path.as_ref() == Some(&old_canon) || tab.path.as_ref() == Some(&old_path) {
                tab.path = Some(new_canon.clone());
                tab.label = file_label(&new_canon);
            }
        }
        for p in &mut self.projects {
            p.refresh();
        }
        self.prefs();
    }

    pub fn duplicate_drawing_file(&mut self, src_path: PathBuf) {
        let Some(parent) = src_path.parent() else {
            return;
        };
        let stem = file_label(&src_path);
        let mut n = 1usize;
        let dst = loop {
            let suffix = if n == 1 {
                "copy".to_owned()
            } else {
                format!("copy-{n}")
            };
            let cand = parent.join(format!("{stem}-{suffix}.excalidraw"));
            if !cand.exists() {
                break cand;
            }
            n += 1;
        };
        if let Err(e) = fs::copy(&src_path, &dst) {
            self.message = Some(format!("Could not duplicate drawing: {e}"));
            return;
        }
        for p in &mut self.projects {
            p.refresh();
        }
        self.open(dst);
    }

    pub fn delete_drawing_file(&mut self, path: PathBuf) {
        let label = file_label(&path);
        if MessageDialog::new()
            .set_title("Delete drawing")
            .set_description(format!("Permanently delete \"{label}.excalidraw\" from disk?"))
            .set_buttons(MessageButtons::YesNo)
            .show()
            != MessageDialogResult::Yes
        {
            return;
        }
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if let Err(e) = fs::remove_file(&path) {
            self.message = Some(format!("Could not delete drawing: {e}"));
            return;
        }
        if let Some(i) = self
            .tabs
            .iter()
            .position(|t| t.path.as_ref() == Some(&canon) || t.path.as_ref() == Some(&path))
        {
            self.tabs.remove(i);
            if self.tabs.is_empty() {
                self.count += 1;
                self.tabs.push(Tab::new(self.count));
            }
            self.active = self.active.min(self.tabs.len() - 1);
        }
        for p in &mut self.projects {
            p.refresh();
        }
        self.prefs();
    }

    pub fn fit(&mut self) {
        self.fit_animated(false);
    }

    pub fn fit_animated(&mut self, animate: bool) {
        let t = &mut self.tabs[self.active];
        let b = t
            .elems()
            .iter()
            .filter(|e| visible(e))
            .map(box_of)
            .reduce(|a, b| a.union(b));
        if let Some(b) = b {
            if self.frame.width() > 60.0 && self.frame.height() > 60.0 {
                let tz = ((self.frame.width() - 120.0) / b.width().max(1.0))
                    .min((self.frame.height() - 120.0) / b.height().max(1.0))
                    .clamp(0.1, 1.5);
                let tp = self.frame.size() / 2.0 - b.center().to_vec2() * tz;
                if animate {
                    t.target_zoom = Some(tz);
                    t.target_pan = Some(tp);
                } else {
                    t.zoom = tz;
                    t.pan = tp;
                    t.cancel_camera_anim();
                }
            }
        }
    }

    pub fn save(&mut self, as_copy: bool) -> bool {
        if self.editor.edit.is_some() {
            let active = self.active;
            self.editor.commit_text_edit(&mut self.tabs[active]);
        }
        let t = &self.tabs[self.active];
        let mut p = if as_copy { None } else { t.path.clone() };
        if p.is_none() {
            let mut dialog = picker().set_file_name(format!("{}.excalidraw", t.label));
            if let Some(dir) = t.path.as_deref().and_then(Path::parent).or_else(|| {
                self.projects
                    .iter()
                    .find(|p| p.expanded)
                    .map(|p| p.path.as_path())
            }) {
                dialog = dialog.set_directory(dir);
            }
            let Some(mut path) = dialog.save_file() else {
                return false;
            };
            if !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("excalidraw"))
            {
                path.as_mut_os_string().push(".excalidraw");
                if path.exists() {
                    self.message = Some(
                        "Select the existing filename including .excalidraw to replace it.".into(),
                    );
                    return false;
                }
            }
            p = Some(path);
        }
        let path = p.unwrap();
        let path = path.canonicalize().unwrap_or(path);
        if self
            .tabs
            .iter()
            .enumerate()
            .any(|(i, t)| i != self.active && t.path.as_ref() == Some(&path))
        {
            self.message = Some("That drawing is open in another tab.".into());
            return false;
        }
        match self.tabs[self.active].save(path) {
            Ok(()) => {
                for p in &mut self.projects {
                    p.refresh();
                }
                self.prefs();
                true
            }
            Err(e) => {
                self.message = Some(e);
                false
            }
        }
    }

    pub fn confirm(&mut self, i: usize) -> bool {
        let t = &self.tabs[i];
        if !t.dirty || t.scene == *t.saved {
            return true;
        }
        self.active = i;
        match MessageDialog::new()
            .set_title("Logic Sketch")
            .set_description(format!("Save changes to {}?", self.tabs[i].label))
            .set_buttons(MessageButtons::YesNoCancel)
            .show()
        {
            MessageDialogResult::Yes => self.save(false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    pub fn image(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
            .pick_file()
        else {
            return;
        };
        let result = (|| -> Result<(), String> {
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
            let t = &mut self.tabs[self.active];
            let w = paint::screen_to_world(self.frame.center(), self.frame, t);
            let scale = (460.0 / img.width().max(img.height()) as f32).min(1.0);
            let size = vec2(img.width() as f32, img.height() as f32) * scale;
            let mut e = element("image", w - size / 2.0, "#1e1e1e", 1.0, "transparent");
            let file = id();
            let mime = match image::guess_format(&bytes).ok() {
                Some(image::ImageFormat::Jpeg) => "image/jpeg",
                Some(image::ImageFormat::Gif) => "image/gif",
                Some(image::ImageFormat::WebP) => "image/webp",
                _ => "image/png",
            };
            e["fileId"] = json!(file);
            e["width"] = json!(size.x);
            e["height"] = json!(size.y);
            e["scale"] = json!([1, 1]);
            e["status"] = json!("saved");
            e["crop"] = Value::Null;
            t.checkpoint();
            t.scene["files"][&file] = json!({
                "id": file,
                "mimeType": mime,
                "dataURL": format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
                "created": 1
            });
            t.sel = vec![t.elems().len()];
            t.elems_mut().push(e);
            self.editor.tool = "select";
            Ok(())
        })();
        if let Err(e) = result {
            self.message = Some(e);
        }
    }

    pub fn export_file(&mut self, png: bool) {
        let ext = if png { "png" } else { "svg" };
        let t = &self.tabs[self.active];
        if let Some(mut path) = FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!("{}.{ext}", t.label))
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension(ext);
                if path.exists() {
                    self.message =
                        Some("Select the full filename to replace an existing export.".into());
                    return;
                }
            }
            if let Err(e) = export::write(t, &path, png, self.export_opts) {
                self.message = Some(e);
            }
        }
    }

    pub fn action(&mut self, ctx: &Context, a: &str) {
        match a {
            "new" => {
                self.count += 1;
                self.tabs.push(Tab::new(self.count));
                self.switch(self.tabs.len() - 1);
            }
            "open" => {
                if let Some(paths) = picker().pick_files() {
                    for p in paths {
                        self.open(p);
                    }
                }
            }
            "folder" => {
                if let Some(path) = FileDialog::new().pick_folder() {
                    if let Some(p) = self.projects.iter_mut().find(|p| p.path == path) {
                        p.expanded = true;
                        p.refresh();
                    } else {
                        self.projects.push(Project::new(path, true, None));
                    }
                    self.side = true;
                    self.prefs();
                }
            }
            "export_dialog" => {
                self.export_opts.dark_mode = self.dark_mode;
                self.export_dialog = true;
            }
            "png" => self.export_file(true),
            "svg" => self.export_file(false),
            "save" => {
                self.save(false);
            }
            "as" => {
                self.save(true);
            }
            "clear" => {
                let t = &mut self.tabs[self.active];
                if t.has_visible_elements() {
                    t.checkpoint();
                    for e in t.elems_mut() {
                        e["isDeleted"] = json!(true);
                        touch(e);
                    }
                    t.sel.clear();
                }
            }
            "close" => {
                if self.confirm(self.active) {
                    self.tabs.remove(self.active);
                    if self.tabs.is_empty() {
                        self.count += 1;
                        self.tabs.push(Tab::new(self.count));
                    }
                    self.switch(self.active.min(self.tabs.len() - 1));
                }
            }
            "undo" | "redo" => self.tabs[self.active].history(a == "redo"),
            "delete" => self.tabs[self.active].delete(),
            "fit" => {
                self.fit_animated(true);
                ctx.request_repaint();
            }
            "zoom_reset" => {
                let t = &mut self.tabs[self.active];
                let mid = self.frame.size() / 2.0;
                let base_z = t.target_zoom.unwrap_or(t.zoom);
                let base_p = t.target_pan.unwrap_or(t.pan);
                let tz = 1.0;
                t.target_zoom = Some(tz);
                t.target_pan = Some(mid - (mid - base_p) * tz / base_z);
                ctx.request_repaint();
            }
            "zoom_in" | "zoom_out" => {
                let t = &mut self.tabs[self.active];
                let base_z = t.target_zoom.unwrap_or(t.zoom);
                let base_p = t.target_pan.unwrap_or(t.pan);
                let tz = if a == "zoom_in" {
                    (base_z * 1.25).min(20.0)
                } else {
                    (base_z / 1.25).max(0.08)
                };
                let mid = self.frame.size() / 2.0;
                t.target_zoom = Some(tz);
                t.target_pan = Some(mid - (mid - base_p) * tz / base_z);
                ctx.request_repaint();
            }
            "side" => {
                self.side = !self.side;
                self.prefs();
            }
            "theme" => {
                self.dark_mode = !self.dark_mode;
                self.export_opts.dark_mode = self.dark_mode;
                theme::apply_visuals(ctx, self.dark_mode);
                self.prefs();
            }
            "grid" => {
                self.editor.grid = !self.editor.grid;
                self.prefs();
            }
            "snap" => {
                self.editor.snap_to_objects = !self.editor.snap_to_objects;
                self.prefs();
            }
            "zen" => {
                self.zen_mode = !self.zen_mode;
            }
            "library" => {
                self.library.open = !self.library.open;
            }
            "help" => {
                self.help_open = !self.help_open;
            }
            "image" => self.image(),
            "copy_style" => self.editor.copy_style(&self.tabs[self.active]),
            "paste_style" => self.editor.paste_style(&mut self.tabs[self.active]),
            "lock_toggle" => {
                let t = &mut self.tabs[self.active];
                if !t.sel.is_empty() {
                    t.checkpoint();
                    let any_unlocked = t.sel.iter().any(|&i| t.elems()[i]["locked"] != true);
                    for i in t.sel.clone() {
                        t.elems_mut()[i]["locked"] = json!(any_unlocked);
                        touch(&mut t.elems_mut()[i]);
                    }
                }
            }
            "flip_h" | "flip_v" => {
                let t = &mut self.tabs[self.active];
                if !t.sel.is_empty() {
                    t.checkpoint();
                    let horiz = a == "flip_h";
                    let sel = t.sel.clone();
                    for &i in &sel {
                        let e = &mut t.elems_mut()[i];
                        if e["points"].is_array() {
                            let b = box_of(e);
                            let c = b.center();
                            let pts: Vec<Pos2> = points(e)
                                .into_iter()
                                .map(|pt| {
                                    if horiz {
                                        pos2(2.0 * c.x - pt.x, pt.y)
                                    } else {
                                        pos2(pt.x, 2.0 * c.y - pt.y)
                                    }
                                })
                                .collect();
                            set_points(e, &pts);
                        } else if kind(e) == "image" {
                            let idx = if horiz { 0 } else { 1 };
                            let cur = e["scale"][idx].as_i64().unwrap_or(1);
                            e["scale"][idx] = json!(-cur);
                        } else {
                            let ang = num(e, "angle", 0.0);
                            e["angle"] = json!(-ang);
                        }
                        touch(e);
                    }
                    bindings::refresh(t, &sel, false);
                }
            }
            "all" => {
                let t = &mut self.tabs[self.active];
                t.sel = t
                    .elems()
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        visible(e) && e["locked"] != true && e["containerId"].is_null()
                    })
                    .map(|(i, _)| i)
                    .collect();
            }
            "group" | "ungroup" => {
                let t = &mut self.tabs[self.active];
                if !t.sel.is_empty() {
                    t.checkpoint();
                    let g = id();
                    for i in t.sel.clone() {
                        let e = &mut t.elems_mut()[i];
                        if !e["groupIds"].is_array() {
                            e["groupIds"] = json!([]);
                        }
                        let v = e["groupIds"].as_array_mut().unwrap();
                        if a == "group" {
                            v.push(json!(g));
                        } else {
                            v.pop();
                        }
                        touch(e);
                    }
                }
            }
            "front" | "back" | "forward" | "backward" => {
                self.reorder_layers(a);
            }
            "align_left" | "align_center_h" | "align_right" | "align_top" | "align_center_v"
            | "align_bottom" | "dist_h" | "dist_v" => {
                self.align_selection(a);
            }
            "duplicate" => {
                let t = &mut self.tabs[self.active];
                if !t.sel.is_empty() {
                    // Gather selected elements plus their bound text.
                    let mut source_indices = t.sel.clone();
                    let sel_ids: Vec<String> = source_indices
                        .iter()
                        .filter_map(|&i| t.elems()[i]["id"].as_str().map(String::from))
                        .collect();
                    for (idx, e) in t.elems().iter().enumerate() {
                        if visible(e) {
                            if let Some(cid) = e["containerId"].as_str() {
                                if sel_ids.iter().any(|s| s == cid)
                                    && !source_indices.contains(&idx)
                                {
                                    source_indices.push(idx);
                                }
                            }
                        }
                    }
                    let elements: Vec<_> =
                        source_indices.iter().map(|i| t.elems()[*i].clone()).collect();
                    let mut remap = std::collections::HashMap::new();
                    for e in &elements {
                        if let Some(old) = e["id"].as_str() {
                            remap.insert(old.to_owned(), id());
                        }
                    }
                    t.checkpoint();
                    t.sel.clear();
                    for mut e in elements {
                        let is_bound_text = e["containerId"].is_string();
                        if let Some(old) = e["id"].as_str().map(String::from) {
                            if let Some(new_id) = remap.get(&old) {
                                e["id"] = json!(new_id);
                            }
                        }
                        let p = xy(&e) + vec2(20.0, 20.0);
                        e["x"] = json!(p.x);
                        e["y"] = json!(p.y);
                        e["groupIds"] = json!([]);
                        e["boundElements"] = json!([]);
                        if let Some(old_cid) = e["containerId"].as_str().map(String::from) {
                            e["containerId"] = remap
                                .get(&old_cid)
                                .map(|v| json!(v))
                                .unwrap_or(Value::Null);
                        }
                        for k in ["startBinding", "endBinding", "frameId"] {
                            e[k] = Value::Null;
                        }
                        touch(&mut e);
                        let i = t.elems().len();
                        if !is_bound_text {
                            t.sel.push(i);
                        }
                        t.elems_mut().push(e);
                    }
                }
            }
            "next" | "prev" => {
                let n = self.tabs.len();
                if n > 1 {
                    self.switch((self.active + if a == "next" { 1 } else { n - 1 }) % n);
                }
            }
            _ => {}
        }
    }

    fn reorder_layers(&mut self, mode: &str) {
        let t = &mut self.tabs[self.active];
        if t.sel.is_empty() {
            return;
        }
        t.checkpoint();
        match mode {
            "front" | "back" => {
                let ids = t.sel.clone();
                let old = std::mem::take(t.elems_mut());
                let (mut selected, mut rest): (Vec<_>, Vec<_>) = old
                    .into_iter()
                    .enumerate()
                    .partition(|(i, _)| ids.contains(i));
                let start = if mode == "front" { rest.len() } else { 0 };
                let len = selected.len();
                if mode == "front" {
                    rest.append(&mut selected);
                } else {
                    selected.append(&mut rest);
                    rest = selected;
                }
                *t.elems_mut() = rest
                    .into_iter()
                    .map(|(_, mut e)| {
                        if let Some(obj) = e.as_object_mut() {
                            obj.remove("index");
                        }
                        e
                    })
                    .collect();
                t.sel = (start..start + len).collect();
            }
            "forward" => {
                let mut sel = t.sel.clone();
                sel.sort_unstable();
                let len = t.elems().len();
                for i in sel.into_iter().rev() {
                    if i + 1 < len && !t.sel.contains(&(i + 1)) {
                        t.elems_mut().swap(i, i + 1);
                        for s in &mut t.sel {
                            if *s == i {
                                *s = i + 1;
                            }
                        }
                    }
                }
            }
            "backward" => {
                let mut sel = t.sel.clone();
                sel.sort_unstable();
                for i in sel {
                    if i > 0 && !t.sel.contains(&(i - 1)) {
                        t.elems_mut().swap(i, i - 1);
                        for s in &mut t.sel {
                            if *s == i {
                                *s = i - 1;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn align_selection(&mut self, mode: &str) {
        let t = &mut self.tabs[self.active];
        if t.sel.len() < 2 {
            return;
        }
        let boxes: Vec<(usize, Rect)> = t
            .sel
            .iter()
            .map(|&i| (i, box_of(&t.elems()[i])))
            .collect();
        let union = boxes
            .iter()
            .map(|(_, b)| *b)
            .reduce(|a, b| a.union(b))
            .unwrap();
        t.checkpoint();
        let sel = t.sel.clone();

        match mode {
            "dist_h" if boxes.len() >= 3 => {
                let mut sorted = boxes;
                sorted.sort_by(|a, b| a.1.center().x.total_cmp(&b.1.center().x));
                let first_c = sorted.first().unwrap().1.center().x;
                let last_c = sorted.last().unwrap().1.center().x;
                let step = (last_c - first_c) / (sorted.len() - 1) as f32;
                for (k, (idx, b)) in sorted.iter().enumerate() {
                    let dx = (first_c + step * k as f32) - b.center().x;
                    let p = xy(&t.elems()[*idx]) + vec2(dx, 0.0);
                    t.elems_mut()[*idx]["x"] = json!(p.x);
                    touch(&mut t.elems_mut()[*idx]);
                }
            }
            "dist_v" if boxes.len() >= 3 => {
                let mut sorted = boxes;
                sorted.sort_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y));
                let first_c = sorted.first().unwrap().1.center().y;
                let last_c = sorted.last().unwrap().1.center().y;
                let step = (last_c - first_c) / (sorted.len() - 1) as f32;
                for (k, (idx, b)) in sorted.iter().enumerate() {
                    let dy = (first_c + step * k as f32) - b.center().y;
                    let p = xy(&t.elems()[*idx]) + vec2(0.0, dy);
                    t.elems_mut()[*idx]["y"] = json!(p.y);
                    touch(&mut t.elems_mut()[*idx]);
                }
            }
            _ => {
                for (idx, b) in boxes {
                    let delta = match mode {
                        "align_left" => vec2(union.left() - b.left(), 0.0),
                        "align_center_h" => vec2(union.center().x - b.center().x, 0.0),
                        "align_right" => vec2(union.right() - b.right(), 0.0),
                        "align_top" => vec2(0.0, union.top() - b.top()),
                        "align_center_v" => vec2(0.0, union.center().y - b.center().y),
                        "align_bottom" => vec2(0.0, union.bottom() - b.bottom()),
                        _ => Vec2::ZERO,
                    };
                    let p = xy(&t.elems()[idx]) + delta;
                    t.elems_mut()[idx]["x"] = json!(p.x);
                    t.elems_mut()[idx]["y"] = json!(p.y);
                    touch(&mut t.elems_mut()[idx]);
                }
            }
        }
        bindings::refresh(t, &sel, false);
    }

    pub fn clipboard(&mut self, ctx: &Context, ev: &Event) {
        let t = &mut self.tabs[self.active];
        match ev {
            Event::Copy | Event::Cut => {
                if t.sel.is_empty() {
                    return;
                }
                let mut elements: Vec<Value> = t.sel.iter().map(|i| t.elems()[*i].clone()).collect();
                let sel_ids: Vec<String> = elements
                    .iter()
                    .filter_map(|e| e["id"].as_str().map(String::from))
                    .collect();
                for e in t.elems() {
                    if visible(e) {
                        if let Some(cid) = e["containerId"].as_str() {
                            if sel_ids.iter().any(|s| s == cid)
                                && !elements.iter().any(|x| x["id"] == e["id"])
                            {
                                elements.push(e.clone());
                            }
                        }
                    }
                }
                let mut files = json!({});
                for e in &elements {
                    if let Some(k) = e["fileId"].as_str() {
                        files[k] = t.scene["files"][k].clone();
                    }
                }
                ctx.copy_text(
                    json!({
                        "type": "excalidraw/clipboard",
                        "elements": elements,
                        "files": files
                    })
                    .to_string(),
                );
                if matches!(ev, Event::Cut) {
                    t.delete();
                }
            }
            Event::Paste(s) => {
                let data = serde_json::from_str::<Value>(s).ok();
                let mut els: Vec<Value> = data
                    .as_ref()
                    .and_then(|v| v["elements"].as_array())
                    .cloned()
                    .unwrap_or_default();
                if els.is_empty() {
                    if s.trim().is_empty() {
                        return;
                    }
                    let mut e =
                        element("text", pos2(0.0, 0.0), &self.editor.color, 1.0, "transparent");
                    e["fontFamily"] = json!(self.editor.font_family);
                    e["fontSize"] = json!(self.editor.font_size);
                    set_text_metrics(&mut e, s);
                    els.push(e);
                }
                let b = els.iter().map(box_of).reduce(|a, b| a.union(b)).unwrap();
                let target = paint::screen_to_world(
                    ctx.pointer_hover_pos()
                        .filter(|p| self.frame.contains(*p))
                        .unwrap_or(self.frame.center()),
                    self.frame,
                    t,
                );
                let offset = target - b.center();
                t.checkpoint();
                t.sel.clear();
                if let Some(files) = data.as_ref().and_then(|v| v["files"].as_object()) {
                    for (k, v) in files {
                        t.scene["files"][k] = v.clone();
                    }
                }
                let mut remap = std::collections::HashMap::new();
                for e in &els {
                    if let Some(old) = e["id"].as_str() {
                        remap.insert(old.to_owned(), id());
                    }
                    if let Some(gs) = e["groupIds"].as_array() {
                        for g in gs.iter().filter_map(|v| v.as_str()) {
                            remap.entry(g.into()).or_insert_with(id);
                        }
                    }
                }
                fn replace_ids(v: &mut Value, m: &std::collections::HashMap<String, String>) {
                    match v {
                        Value::String(s) => {
                            if let Some(n) = m.get(s) {
                                *s = n.clone();
                            }
                        }
                        Value::Array(v) => {
                            for x in v {
                                replace_ids(x, m);
                            }
                        }
                        Value::Object(v) => {
                            for x in v.values_mut() {
                                replace_ids(x, m);
                            }
                        }
                        _ => {}
                    }
                }
                for mut e in els {
                    if !visible(&e) {
                        continue;
                    }
                    let is_bound = e["containerId"].is_string();
                    for k in [
                        "id",
                        "groupIds",
                        "containerId",
                        "frameId",
                        "boundElements",
                        "startBinding",
                        "endBinding",
                    ] {
                        if let Some(v) = e.get_mut(k) {
                            replace_ids(v, &remap);
                        }
                    }
                    let p = xy(&e) + offset;
                    e["x"] = json!(p.x);
                    e["y"] = json!(p.y);
                    e["seed"] = json!(random_seed());
                    let i = t.elems().len();
                    if !is_bound {
                        t.sel.push(i);
                    }
                    t.elems_mut().push(e);
                }
                self.editor.tool = "select";
            }
            _ => {}
        }
    }

    pub fn shortcuts(&mut self, ctx: &Context) {
        if self.editor.edit.is_some()
            || self.command_palette.is_some()
            || self.sidebar_rename.is_some()
        {
            return;
        }
        for ev in ctx.input(|i| i.events.clone()) {
            self.clipboard(ctx, &ev);
            let Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } = ev
            else {
                continue;
            };
            if m.command && m.alt {
                match key {
                    Key::C => self.action(ctx, "copy_style"),
                    Key::V => self.action(ctx, "paste_style"),
                    _ => {}
                }
                continue;
            }
            if m.alt && !m.command {
                if key == Key::Z {
                    self.action(ctx, "zen");
                }
                continue;
            }
            if m.command {
                let a = match (key, m.shift) {
                    (Key::S, true) => "as",
                    (Key::S, false) => "save",
                    (Key::O, true) => "folder",
                    (Key::O, false) => "open",
                    (Key::E, true) => "export_dialog",
                    (Key::N | Key::T, _) => "new",
                    (Key::W, _) => "close",
                    (Key::B, _) => "side",
                    (Key::Quote, _) => "grid",
                    (Key::Slash, _) => {
                        self.command_palette = Some(String::new());
                        ""
                    }
                    (Key::Tab, true) => "prev",
                    (Key::Tab, false) => "next",
                    (Key::Z, true) | (Key::Y, _) => "redo",
                    (Key::Z, false) => "undo",
                    (Key::A, _) => "all",
                    (Key::D, _) => "duplicate",
                    (Key::G, true) => "ungroup",
                    (Key::G, false) => "group",
                    (Key::L, true) => "lock_toggle",
                    (Key::CloseBracket, true) => "front",
                    (Key::CloseBracket, false) => "forward",
                    (Key::OpenBracket, true) => "back",
                    (Key::OpenBracket, false) => "backward",
                    (Key::Num0, _) => "zoom_reset",
                    (Key::Plus | Key::Equals, _) => "zoom_in",
                    (Key::Minus, _) => "zoom_out",
                    _ => "",
                };
                if !a.is_empty() {
                    self.action(ctx, a);
                }
            } else {
                match key {
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                        let t = &mut self.tabs[self.active];
                        if !t.sel.is_empty() {
                            let step = if m.shift { 10.0 } else { 1.0 };
                            let delta = match key {
                                Key::ArrowLeft => vec2(-step, 0.0),
                                Key::ArrowRight => vec2(step, 0.0),
                                Key::ArrowUp => vec2(0.0, -step),
                                _ => vec2(0.0, step),
                            };
                            t.checkpoint();
                            let sel = t.sel.clone();
                            for &i in &sel {
                                let e = &mut t.elems_mut()[i];
                                if e["locked"] == true {
                                    continue;
                                }
                                let pos = xy(e) + delta;
                                e["x"] = json!(pos.x);
                                e["y"] = json!(pos.y);
                                touch(e);
                            }
                            bindings::refresh(t, &sel, false);
                        }
                    }
                    Key::Enter => {
                        let t = &mut self.tabs[self.active];
                        if t.sel.len() == 1 {
                            let i = t.sel[0];
                            let k = kind(&t.elems()[i]).to_owned();
                            if k == "text" {
                                t.checkpoint();
                                self.editor.begin_text_edit(t, i, None, false);
                            } else if matches!(k.as_str(), "rectangle" | "diamond" | "ellipse" | "arrow") {
                                t.checkpoint();
                                let had = t.bound_text_of(i).is_some();
                                let ti = bindings::ensure_bound_text(
                                    t,
                                    i,
                                    self.editor.font_family,
                                    self.editor.font_size,
                                );
                                self.editor.begin_text_edit(t, ti, Some(i), !had);
                            }
                        }
                    }
                    Key::Delete | Key::Backspace => self.action(ctx, "delete"),
                    Key::Escape => {
                        self.menu_open = false;
                        self.more_tools_open = false;
                        self.settings_open = false;
                        self.help_open = false;
                        self.export_dialog = false;
                        self.editor.context_menu_pos = None;
                        self.editor.tool = "select";
                        self.tabs[self.active].sel.clear();
                    }
                    Key::Num1 if m.shift => self.action(ctx, "fit"),
                    Key::Questionmark => self.action(ctx, "help"),
                    Key::Slash if m.shift => self.action(ctx, "help"),
                    Key::Q => self.editor.sticky = !self.editor.sticky,
                    Key::H => self.editor.tool = "hand",
                    Key::V | Key::Num1 => self.editor.tool = "select",
                    Key::R | Key::Num2 => self.editor.tool = "rectangle",
                    Key::D | Key::Num3 => self.editor.tool = "diamond",
                    Key::O | Key::Num4 => self.editor.tool = "ellipse",
                    Key::A | Key::Num5 => self.editor.tool = "arrow",
                    Key::L | Key::Num6 => self.editor.tool = "line",
                    Key::P | Key::Num7 => self.editor.tool = "freedraw",
                    Key::T | Key::Num8 => self.editor.tool = "text",
                    Key::Num9 => self.image(),
                    Key::E | Key::Num0 => self.editor.tool = "eraser",
                    Key::F => self.editor.tool = "frame",
                    Key::K => self.editor.tool = "laser",
                    _ => {}
                }
            }
        }
    }

    pub fn apply_prop<F: FnMut(&mut Value)>(&mut self, mut f: F) {
        let t = &mut self.tabs[self.active];
        // If actively editing inline text, apply property live to the text being edited!
        if let Some(edit_state) = &self.editor.edit {
            let ti = edit_state.index;
            if let Some(e) = t.elems_mut().get_mut(ti) {
                f(e);
                let s = e["text"].as_str().unwrap_or("").to_owned();
                set_text_metrics(e, &s);
                touch(e);
            }
            if let Some(ci) = edit_state.container {
                bindings::sync_bound_text_position(t, ci, ti);
            }
            return;
        }
        if t.sel.is_empty() {
            return;
        }
        t.checkpoint();
        let sel = t.sel.clone();
        for &i in &sel {
            if t.elems()[i]["locked"] == true {
                continue;
            }
            f(&mut t.elems_mut()[i]);
            touch(&mut t.elems_mut()[i]);
            // Propagate stroke color / text properties to bound text inside containers!
            if let Some(ti) = t.bound_text_of(i) {
                f(&mut t.elems_mut()[ti]);
                if kind(&t.elems()[ti]) == "text" {
                    let s = t.elems()[ti]["text"].as_str().unwrap_or("").to_owned();
                    set_text_metrics(&mut t.elems_mut()[ti], &s);
                }
                touch(&mut t.elems_mut()[ti]);
                bindings::sync_bound_text_position(t, i, ti);
            }
        }
    }
}

fn main() -> eframe::Result {
    let mut rgba = vec![0; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let dx = (x as f32 - 31.5).abs();
            let dy = (y as f32 - 31.5).abs();
            let rounded = dx < 28.0 && dy < 28.0 && (dx - 20.0).max(0.0).hypot((dy - 20.0).max(0.0)) < 8.0;
            let diamond = |cy: f32| (dx / 18.0 + (y as f32 - cy).abs() / 11.0 - 1.0).abs() < 0.14;
            let mark = diamond(25.0) || (y > 32 && diamond(35.0));
            let color = if !rounded {
                [0, 0, 0, 0]
            } else if mark {
                [224, 223, 255, 255]
            } else {
                [35, 35, 41, 255]
            };
            let i = (y * 64 + x) * 4;
            rgba[i..i + 4].copy_from_slice(&color);
        }
    }
    let viewport = ViewportBuilder::default()
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([720.0, 460.0])
        .with_decorations(false)
        .with_icon(IconData {
            rgba,
            width: 64,
            height: 64,
        });
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Logic Sketch",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
