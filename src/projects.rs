use crate::theme::Palette;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub folders: Vec<(PathBuf, bool)>,
    pub folder_names: HashMap<PathBuf, String>,
    /// Subfolders shown unfolded in the sidebar.
    pub open_dirs: HashSet<PathBuf>,
    pub files: Vec<PathBuf>,
    pub active: Option<PathBuf>,
    pub hide_sidebar: bool,
    pub dark_mode: bool,
    pub grid: bool,
    pub snap_to_objects: bool,
    pub logo_style: u8,
    pub arrow_path: String,
    pub window_size: Option<[f32; 2]>,
    pub maximized: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            folders: vec![],
            folder_names: HashMap::new(),
            open_dirs: HashSet::new(),
            files: vec![],
            active: None,
            hide_sidebar: false,
            dark_mode: true,
            grid: false,
            snap_to_objects: true,
            logo_style: 0,
            arrow_path: "curved".into(),
            window_size: None,
            maximized: false,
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
    /// A project root: only its name in the sidebar changes.
    Project(PathBuf),
    /// A file or subfolder on disk.
    Entry(PathBuf),
}

pub struct SidebarRename {
    pub target: RenameTarget,
    pub draft: String,
    pub just_opened: bool,
}

impl SidebarRename {
    pub fn new(target: RenameTarget, draft: String) -> Option<Self> {
        Some(Self { target, draft, just_opened: true })
    }
}

pub enum ProjectAction {
    Open(PathBuf),
    NewDrawing(PathBuf),
    NewFolder(PathBuf),
    RenameProject(PathBuf, String),
    RenameEntry(PathBuf, String),
    Duplicate(PathBuf),
    /// Moves a file or folder into another folder.
    Move(PathBuf, PathBuf),
    Trash(PathBuf),
    Reveal(PathBuf),
    Refresh(PathBuf),
    Remove(PathBuf),
    /// Folding changed, so the workspace should be saved.
    Toggled,
}

/// One folder with its subfolders and drawings, both in natural name order.
#[derive(Default)]
pub struct Folder {
    pub path: PathBuf,
    pub dirs: Vec<Folder>,
    pub files: Vec<PathBuf>,
}

impl Folder {
    /// Drawings in this folder and everything below it.
    pub fn count(&self) -> usize {
        self.files.len() + self.dirs.iter().map(Folder::count).sum::<usize>()
    }

    fn collect(&self, out: &mut Vec<PathBuf>) {
        for d in &self.dirs {
            d.collect(out);
        }
        out.extend(self.files.iter().cloned());
    }
}

/// Never scan more folders than this, so adding a huge directory cannot hang the app.
const MAX_DIRS: usize = 4000;
const MAX_DEPTH: usize = 16;
/// Build output and dependency folders that never hold drawings but can be enormous.
const SKIPPED: [&str; 4] = ["node_modules", "target", "__pycache__", "venv"];

fn scan(path: &Path, depth: usize, budget: &mut usize, error: &mut Option<String>) -> Folder {
    let mut folder = Folder { path: path.to_owned(), ..Default::default() };
    let read = match fs::read_dir(path) {
        Ok(r) => r,
        Err(e) => {
            // An unreadable subfolder is not worth an error; an unreadable project is.
            if depth == 0 {
                *error = Some(e.to_string());
            }
            return folder;
        }
    };
    for e in read.flatten() {
        let Ok(ty) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        if ty.is_dir() {
            if name.starts_with('.') || SKIPPED.contains(&name.as_str()) || depth >= MAX_DEPTH || *budget == 0 {
                continue;
            }
            *budget -= 1;
            folder.dirs.push(scan(&e.path(), depth + 1, budget, error));
        } else if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("excalidraw")) && e.path().is_file() {
            folder.files.push(e.path());
        }
    }
    folder.dirs.sort_by_cached_key(|d| natural_key(&d.path));
    folder.files.sort_by_cached_key(|p| natural_key(p));
    folder
}

/// Sorts "drawing-2" before "drawing-10", ignoring case.
fn natural_key(p: &Path) -> Vec<(u64, String)> {
    let name = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut out: Vec<(u64, String)> = vec![];
    let mut chars = name.chars().peekable();
    while chars.peek().is_some() {
        let mut text = String::new();
        while let Some(c) = chars.next_if(|c| !c.is_ascii_digit()) {
            text.push(c);
        }
        let mut digits = String::new();
        while let Some(c) = chars.next_if(|c| c.is_ascii_digit()) {
            digits.push(c);
        }
        // Text first, then the number that follows it.
        out.push((0, text));
        out.push((digits.parse().unwrap_or(0), String::new()));
    }
    out
}

pub fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()
}

pub struct Project {
    pub path: PathBuf,
    pub display_name: Option<String>,
    pub expanded: bool,
    pub root: Folder,
    /// Every drawing in the project, for search.
    pub entries: Vec<PathBuf>,
    pub error: Option<String>,
}

/// State shared by all rows while the tree is drawn.
struct Tree<'a> {
    active: Option<&'a Path>,
    pal: Palette,
    open: &'a mut HashSet<PathBuf>,
    rename: &'a mut Option<SidebarRename>,
    actions: &'a mut Vec<ProjectAction>,
}

enum RowIcon {
    Folder(bool),
    Drawing,
}

const INDENT: f32 = 14.0;
const ROW_H: f32 = 28.0;

impl Project {
    pub fn new(path: PathBuf, expanded: bool, display_name: Option<String>) -> Self {
        let mut p = Self {
            path,
            display_name,
            expanded,
            root: Folder::default(),
            entries: vec![],
            error: None,
        };
        p.refresh();
        p
    }

    pub fn title(&self) -> String {
        self.display_name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| file_name(&self.path))
    }

    pub fn refresh(&mut self) {
        self.error = None;
        self.root = scan(&self.path, 0, &mut MAX_DIRS.clone(), &mut self.error);
        self.entries.clear();
        self.root.collect(&mut self.entries);
    }

    /// Draws the project and returns what the user asked for.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        active: Option<&Path>,
        pal: Palette,
        open: &mut HashSet<PathBuf>,
        rename: &mut Option<SidebarRename>,
    ) -> Vec<ProjectAction> {
        let mut actions = vec![];
        let title = self.title();
        let mut tree = Tree { active, pal, open, rename, actions: &mut actions };
        let target = RenameTarget::Project(self.path.clone());

        if tree.renaming(&target) {
            if let Some(name) = tree.rename_row(ui, 0) {
                tree.actions.push(ProjectAction::RenameProject(self.path.clone(), name));
            }
        } else {
            let (resp, button) =
                tree.row(ui, 0, &title, RowIcon::Folder(self.expanded), false, &["×", "folder", "+"]);
            match button {
                Some("+") => tree.actions.push(ProjectAction::NewDrawing(self.path.clone())),
                Some("folder") => tree.actions.push(ProjectAction::NewFolder(self.path.clone())),
                Some(_) => tree.actions.push(ProjectAction::Remove(self.path.clone())),
                None if resp.clicked() => {
                    self.expanded = !self.expanded;
                    tree.actions.push(ProjectAction::Toggled);
                }
                None => {}
            }
            tree.accept_drop(ui, &resp, &self.path);
            resp.context_menu(|ui| {
                ui.set_min_width(180.0);
                tree.folder_menu(ui, &self.path);
                if ui.button("Rename in sidebar...").clicked() {
                    *tree.rename = SidebarRename::new(target.clone(), title.clone());
                    ui.close_menu();
                }
                if ui.button("Refresh").clicked() {
                    tree.actions.push(ProjectAction::Refresh(self.path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Remove from sidebar").clicked() {
                    tree.actions.push(ProjectAction::Remove(self.path.clone()));
                    ui.close_menu();
                }
            });
            resp.on_hover_text(self.path.display().to_string());
        }

        if self.expanded {
            if let Some(e) = &self.error {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new(e).small().color(pal.danger));
                });
            }
            tree.contents(ui, &self.root, 1);
            ui.add_space(4.0);
        }
        actions
    }
}

impl Tree<'_> {
    fn renaming(&self, target: &RenameTarget) -> bool {
        self.rename.as_ref().is_some_and(|r| r.target == *target)
    }

    fn contents(&mut self, ui: &mut Ui, folder: &Folder, depth: usize) {
        if folder.dirs.is_empty() && folder.files.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(8.0 + INDENT * depth as f32);
                ui.label(RichText::new("Empty").size(12.0).color(self.pal.text_muted));
            });
        }
        for d in &folder.dirs {
            self.folder(ui, d, depth);
        }
        for f in &folder.files {
            self.drawing(ui, f, depth);
        }
    }

    fn folder(&mut self, ui: &mut Ui, folder: &Folder, depth: usize) {
        let path = &folder.path;
        let target = RenameTarget::Entry(path.clone());
        let unfolded = self.open.contains(path);
        if self.renaming(&target) {
            if let Some(name) = self.rename_row(ui, depth) {
                self.actions.push(ProjectAction::RenameEntry(path.clone(), name));
            }
        } else {
            let name = file_name(path);
            let (resp, button) = self.row(ui, depth, &name, RowIcon::Folder(unfolded), false, &["folder", "+"]);
            match button {
                Some("+") => self.actions.push(ProjectAction::NewDrawing(path.clone())),
                Some(_) => self.actions.push(ProjectAction::NewFolder(path.clone())),
                None if resp.clicked() => {
                    if !self.open.remove(path) {
                        self.open.insert(path.clone());
                    }
                    self.actions.push(ProjectAction::Toggled);
                }
                None => {}
            }
            self.start_drag(ui, &resp, path);
            self.accept_drop(ui, &resp, path);
            resp.context_menu(|ui| {
                ui.set_min_width(180.0);
                self.folder_menu(ui, path);
                if ui.button("Rename...").clicked() {
                    *self.rename = SidebarRename::new(target.clone(), name.clone());
                    ui.close_menu();
                }
                ui.separator();
                self.trash_item(ui, path);
            });
            let n = folder.count();
            resp.on_hover_text(format!("{}\n{n} drawing{}", path.display(), if n == 1 { "" } else { "s" }));
        }
        if unfolded {
            self.contents(ui, folder, depth + 1);
        }
    }

    fn drawing(&mut self, ui: &mut Ui, path: &Path, depth: usize) {
        let target = RenameTarget::Entry(path.to_owned());
        if self.renaming(&target) {
            if let Some(name) = self.rename_row(ui, depth) {
                self.actions.push(ProjectAction::RenameEntry(path.to_owned(), name));
            }
            return;
        }
        let name = crate::scene::file_label(path);
        let (resp, _) = self.row(ui, depth, &name, RowIcon::Drawing, self.active == Some(path), &[]);
        if resp.clicked() {
            self.actions.push(ProjectAction::Open(path.to_owned()));
        }
        self.start_drag(ui, &resp, path);
        // Dropping onto a drawing means "into the same folder".
        if let Some(parent) = path.parent() {
            self.accept_drop(ui, &resp, parent);
        }
        resp.context_menu(|ui| {
            ui.set_min_width(180.0);
            if ui.button("Rename...").clicked() {
                *self.rename = SidebarRename::new(target.clone(), name.clone());
                ui.close_menu();
            }
            if ui.button("Duplicate").clicked() {
                self.actions.push(ProjectAction::Duplicate(path.to_owned()));
                ui.close_menu();
            }
            if ui.button("Show in file manager").clicked() {
                self.actions.push(ProjectAction::Reveal(path.to_owned()));
                ui.close_menu();
            }
            ui.separator();
            self.trash_item(ui, path);
        });
        resp.on_hover_text(format!("{}\nDrag onto a folder to move it", path.display()));
    }

    fn folder_menu(&mut self, ui: &mut Ui, path: &Path) {
        for (label, action) in [
            ("New drawing", ProjectAction::NewDrawing(path.to_owned())),
            ("New subfolder", ProjectAction::NewFolder(path.to_owned())),
            ("Show in file manager", ProjectAction::Reveal(path.to_owned())),
        ] {
            if ui.button(label).clicked() {
                self.actions.push(action);
                ui.close_menu();
            }
        }
    }

    fn trash_item(&mut self, ui: &mut Ui, path: &Path) {
        if ui.button(RichText::new("Move to trash").color(self.pal.danger)).clicked() {
            self.actions.push(ProjectAction::Trash(path.to_owned()));
            ui.close_menu();
        }
    }

    fn start_drag(&self, ui: &Ui, resp: &Response, path: &Path) {
        resp.dnd_set_drag_payload(path.to_owned());
        if !resp.dragged() {
            return;
        }
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::new("sidebar-drag")));
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let galley = p.layout_no_wrap(name, FontId::proportional(12.5), self.pal.text);
            let r = Rect::from_min_size(pos + vec2(12.0, 6.0), galley.size() + vec2(16.0, 8.0));
            p.rect(r, 6.0, self.pal.island, Stroke::new(1.0, self.pal.accent), StrokeKind::Inside);
            p.galley(r.min + vec2(8.0, 4.0), galley, self.pal.text);
        }
    }

    fn accept_drop(&mut self, ui: &Ui, resp: &Response, dir: &Path) {
        let fits = |src: &Path| src.parent() != Some(dir) && !dir.starts_with(src);
        if resp.dnd_hover_payload::<PathBuf>().is_some_and(|src| fits(&src)) {
            ui.painter().rect_stroke(resp.rect, 7.0, Stroke::new(1.5, self.pal.accent), StrokeKind::Inside);
        }
        if let Some(src) = resp.dnd_release_payload::<PathBuf>() {
            if fits(&src) {
                self.actions.push(ProjectAction::Move((*src).clone(), dir.to_owned()));
            }
        }
    }

    /// Inline name editor. Enter or clicking elsewhere confirms, Esc cancels.
    fn rename_row(&mut self, ui: &mut Ui, depth: usize) -> Option<String> {
        let state = self.rename.as_mut()?;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        let field = Rect::from_min_max(rect.min + vec2(18.0 + INDENT * depth as f32, 3.0), rect.max - vec2(4.0, 3.0));
        let out = ui
            .scope_builder(UiBuilder::new().max_rect(field), |ui| {
                TextEdit::singleline(&mut state.draft)
                    .desired_width(field.width())
                    .font(FontId::proportional(13.0))
                    .show(ui)
            })
            .inner;
        if state.just_opened {
            state.just_opened = false;
            out.response.request_focus();
            // Select everything, so typing replaces the old name.
            let mut st = out.state;
            let all = text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(state.draft.chars().count()));
            st.cursor.set_char_range(Some(all));
            st.store(ui.ctx(), out.response.id);
            out.response.scroll_to_me(None);
            return None;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            *self.rename = None;
            return None;
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) || out.response.lost_focus() {
            return self.rename.take().map(|s| s.draft);
        }
        None
    }

    /// One tree row. Returns its response and which hover button was clicked, if any.
    /// `buttons` are laid out from the right edge inwards.
    fn row(
        &mut self,
        ui: &mut Ui,
        depth: usize,
        label: &str,
        icon: RowIcon,
        active: bool,
        buttons: &[&'static str],
    ) -> (Response, Option<&'static str>) {
        let pal = self.pal;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
        let p = ui.painter();
        let hovered = resp.contains_pointer();
        if active {
            p.rect_filled(rect, 7.0, pal.chrome_active);
        } else if hovered {
            p.rect_filled(rect, 7.0, pal.chrome_hover);
        }
        // Faint guides show which folder a row belongs to.
        for d in 1..depth {
            let x = rect.left() + 10.0 + INDENT * d as f32;
            p.vline(x, rect.y_range(), Stroke::new(1.0, pal.chrome_border.gamma_multiply(0.8)));
        }

        let left = rect.left() + INDENT * depth as f32;
        let y = rect.center().y;
        let ink = if active || hovered { pal.text_secondary } else { pal.text_muted };
        match icon {
            RowIcon::Folder(open) => {
                let c = pos2(left + 10.0, y);
                let tip = if open {
                    [vec2(-3.0, -1.6), vec2(0.0, 1.8), vec2(3.0, -1.6)]
                } else {
                    [vec2(-1.6, -3.0), vec2(1.8, 0.0), vec2(-1.6, 3.0)]
                };
                p.add(Shape::line(tip.iter().map(|v| c + *v).collect(), Stroke::new(1.3, pal.text_muted)));
                folder_icon(p, pos2(left + 27.0, y), ink);
            }
            RowIcon::Drawing => {
                let c = pos2(left + 12.0, y);
                p.rect_stroke(Rect::from_center_size(c, vec2(9.5, 11.5)), 1.6, Stroke::new(1.1, ink), StrokeKind::Middle);
                p.line_segment([c + vec2(-2.2, -1.8), c + vec2(2.2, -1.8)], Stroke::new(1.0, ink));
                p.line_segment([c + vec2(-2.2, 1.4), c + vec2(1.2, 1.4)], Stroke::new(1.0, ink));
            }
        }

        let mut clicked = None;
        let mut text_right = rect.right() - 8.0;
        if hovered {
            let pointer = ui.input(|i| i.pointer.hover_pos());
            for (k, name) in buttons.iter().enumerate() {
                let c = pos2(rect.right() - 12.0 - 21.0 * k as f32, y);
                let r = Rect::from_center_size(c, vec2(20.0, 22.0));
                let over = pointer.is_some_and(|q| r.contains(q));
                let ink = if over { pal.text } else { pal.text_muted };
                if over {
                    p.rect_filled(r, 5.0, pal.chrome_active);
                    let tip = match *name {
                        "+" => "New drawing",
                        "folder" => "New subfolder",
                        _ => "Remove from sidebar",
                    };
                    show_tooltip_text(ui.ctx(), ui.layer_id(), resp.id.with(name), tip);
                    if resp.clicked() {
                        clicked = Some(*name);
                    }
                }
                match *name {
                    "folder" => {
                        folder_icon(p, c + vec2(-1.0, 0.5), ink);
                        p.line_segment([c + vec2(4.0, 3.5), c + vec2(9.0, 3.5)], Stroke::new(1.3, ink));
                        p.line_segment([c + vec2(6.5, 1.0), c + vec2(6.5, 6.0)], Stroke::new(1.3, ink));
                    }
                    sign => {
                        p.text(c, Align2::CENTER_CENTER, sign, FontId::proportional(14.0), ink);
                    }
                }
                text_right = r.left() - 2.0;
            }
        }

        let ink = if active || hovered { pal.text } else { pal.text_secondary };
        let x = left + if matches!(icon, RowIcon::Folder(_)) { 39.0 } else { 23.0 };
        let mut job = text::LayoutJob::simple_singleline(label.to_owned(), FontId::proportional(13.0), ink);
        job.wrap = text::TextWrapping::truncate_at_width((text_right - x).max(10.0));
        let galley = p.layout_job(job);
        p.galley(pos2(x, y - galley.size().y * 0.5), galley, ink);
        (resp, clicked)
    }
}

fn folder_icon(p: &Painter, c: Pos2, ink: Color32) {
    p.rect_stroke(
        Rect::from_center_size(c + vec2(0.0, 0.3), vec2(12.0, 8.5)),
        1.8,
        Stroke::new(1.2, ink),
        StrokeKind::Middle,
    );
    p.line_segment([c + vec2(-5.5, -4.5), c + vec2(-1.0, -4.5)], Stroke::new(1.6, ink));
}
