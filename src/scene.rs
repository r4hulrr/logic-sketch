use eframe::egui::*;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use uuid::Uuid;

pub type Scene = Value;

pub fn id() -> String {
    Uuid::new_v4().to_string()
}

pub fn random_seed() -> u32 {
    (Uuid::new_v4().as_u128() as u32) & 0x7fff_ffff
}

pub fn num(e: &Value, k: &str, default: f32) -> f32 {
    e[k].as_f64()
        .map(|n| n as f32)
        .filter(|n| n.is_finite())
        .unwrap_or(default)
}

pub fn kind(e: &Value) -> &str {
    e["type"].as_str().unwrap_or("")
}

pub fn xy(e: &Value) -> Pos2 {
    pos2(num(e, "x", 0.0), num(e, "y", 0.0))
}

pub fn bounds(e: &Value) -> Rect {
    Rect::from_two_pos(
        xy(e),
        xy(e) + vec2(num(e, "width", 0.0), num(e, "height", 0.0)),
    )
}

pub fn points(e: &Value) -> Vec<Pos2> {
    let origin = xy(e);
    e["points"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some(origin + vec2(p[0].as_f64()? as f32, p[1].as_f64()? as f32)))
        .collect()
}

pub fn set_points(e: &mut Value, pts: &[Pos2]) {
    if pts.is_empty() {
        return;
    }
    let mut r = Rect::from_points(pts);
    r.max = r.max.max(r.min + vec2(0.01, 0.01));
    // Linear elements use the first point as their local origin (Excalidraw spec).
    e["x"] = json!(pts[0].x);
    e["y"] = json!(pts[0].y);
    e["width"] = json!(r.width());
    e["height"] = json!(r.height());
    e["points"] = json!(pts
        .iter()
        .map(|p| [p.x - pts[0].x, p.y - pts[0].y])
        .collect::<Vec<_>>());
}

pub fn box_of(e: &Value) -> Rect {
    if e["points"].is_array() {
        let p = points(e);
        if !p.is_empty() {
            return Rect::from_points(&p);
        }
    }
    bounds(e)
}

pub fn rotate(p: Pos2, center: Pos2, angle: f32) -> Pos2 {
    if angle.abs() < 1e-6 {
        return p;
    }
    center + emath::Rot2::from_angle(angle) * (p - center)
}

pub fn visible(e: &Value) -> bool {
    e["isDeleted"] != true
}

pub fn is_rounded(e: &Value) -> bool {
    !e["roundness"].is_null()
}

pub fn is_container_shape(e: &Value) -> bool {
    matches!(kind(e), "rectangle" | "diamond" | "ellipse")
}

pub fn empty() -> Scene {
    json!({
        "type": "excalidraw",
        "version": 2,
        "source": "Logic Sketch",
        "elements": [],
        "appState": {
            "viewBackgroundColor": "#ffffff",
            "gridSize": 20
        },
        "files": {}
    })
}

pub fn element(tool: &str, p: Pos2, color: &str, width: f32, fill: &str) -> Value {
    let roundness = match tool {
        "rectangle" => json!({"type": 3}),
        "diamond" | "arrow" | "line" => json!({"type": 2}),
        _ => Value::Null,
    };
    let mut e = json!({
        "id": id(),
        "type": tool,
        "x": p.x,
        "y": p.y,
        "width": 1.0,
        "height": 1.0,
        "angle": 0.0,
        "strokeColor": color,
        "backgroundColor": fill,
        "fillStyle": "hachure",
        "strokeWidth": width,
        "strokeStyle": "solid",
        "roughness": 1,
        "opacity": 100,
        "groupIds": [],
        "frameId": null,
        "index": null,
        "roundness": roundness,
        "seed": random_seed(),
        "version": 1,
        "versionNonce": random_seed(),
        "isDeleted": false,
        "boundElements": [],
        "updated": 1,
        "link": null,
        "locked": false
    });
    match tool {
        "arrow" | "line" => {
            e["points"] = json!([[0.0, 0.0], [0.0, 0.0]]);
            e["startBinding"] = Value::Null;
            e["endBinding"] = Value::Null;
            e["startArrowhead"] = Value::Null;
            e["endArrowhead"] = if tool == "arrow" {
                json!("arrow")
            } else {
                Value::Null
            };
            e["elbowed"] = json!(false);
        }
        "freedraw" => {
            e["points"] = json!([[0.0, 0.0]]);
            e["pressures"] = json!([]);
            e["simulatePressure"] = json!(true);
        }
        "text" => {
            e["fontSize"] = json!(20.0);
            e["fontFamily"] = json!(5); // Excalifont
            e["text"] = json!("");
            e["originalText"] = json!("");
            e["textAlign"] = json!("left");
            e["verticalAlign"] = json!("top");
            e["containerId"] = Value::Null;
            e["lineHeight"] = json!(1.25);
            e["autoResize"] = json!(true);
        }
        "frame" => {
            e["name"] = json!("Frame");
            e["strokeColor"] = json!("#bbb");
            e["backgroundColor"] = json!("transparent");
            e["roughness"] = json!(0);
            e["roundness"] = Value::Null;
        }
        _ => {}
    }
    e
}

pub fn touch(e: &mut Value) {
    e["version"] = json!(e["version"].as_u64().unwrap_or(0) + 1);
    e["versionNonce"] = json!(random_seed());
}

pub fn set_text_metrics(e: &mut Value, s: &str) {
    let f = num(e, "fontSize", 20.0);
    let lh = num(e, "lineHeight", 1.25);
    e["text"] = json!(s);
    e["originalText"] = json!(s);
    let max_chars = s
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1)
        .max(1);
    let lines = s.split('\n').count().max(1);
    let char_factor = match e["fontFamily"].as_i64().unwrap_or(5) {
        3 => 0.60,
        2 | 6 => 0.56,
        _ => 0.58,
    };
    e["width"] = json!((max_chars as f32 * f * char_factor).max(f * 0.6));
    e["height"] = json!(lines as f32 * f * lh);
}

pub fn atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    if let Ok(m) = fs::metadata(path) {
        f.as_file()
            .set_permissions(m.permissions())
            .map_err(|e| e.to_string())?
    }
    f.write_all(bytes)
        .and_then(|_| f.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    f.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Absolute path with links resolved. On Windows the `\\\\?\\` prefix that the system adds is
/// removed again, so the result compares equal to paths from dialogs and folder listings.
pub fn canon(p: &Path) -> PathBuf {
    let full = p.canonicalize().unwrap_or_else(|_| p.to_owned());
    #[cfg(windows)]
    if let Some(rest) = full.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        if rest.as_bytes().get(1) == Some(&b':') {
            return PathBuf::from(rest);
        }
    }
    full
}

pub struct Tab {
    pub scene: Scene,
    pub path: Option<PathBuf>,
    pub saved: Arc<Scene>,
    pub disk: Option<Vec<u8>>,
    pub label: String,
    pub undo: Vec<Scene>,
    pub redo: Vec<Scene>,
    pub sel: Vec<usize>,
    pub pan: Vec2,
    pub zoom: f32,
    pub target_pan: Option<Vec2>,
    pub target_zoom: Option<f32>,
    pub dirty: bool,
}

impl Tab {
    pub fn new(n: usize) -> Self {
        let scene = empty();
        Self {
            saved: Arc::new(scene.clone()),
            scene,
            path: None,
            disk: None,
            label: format!("Untitled {n}"),
            undo: vec![],
            redo: vec![],
            sel: vec![],
            pan: Vec2::ZERO,
            zoom: 1.0,
            target_pan: None,
            target_zoom: None,
            dirty: false,
        }
    }

    pub fn cancel_camera_anim(&mut self) {
        self.target_pan = None;
        self.target_zoom = None;
    }

    pub fn animate_camera(&mut self, dt: f32) -> bool {
        let (Some(tp), Some(tz)) = (self.target_pan, self.target_zoom) else {
            return false;
        };
        let alpha = (1.0 - (-20.0 * dt.clamp(0.001, 0.05)).exp()).clamp(0.08, 1.0);
        self.pan += (tp - self.pan) * alpha;
        self.zoom += (tz - self.zoom) * alpha;
        if (self.pan - tp).length() < 0.35 && (self.zoom - tz).abs() < 0.0015 {
            self.pan = tp;
            self.zoom = tz;
            self.target_pan = None;
            self.target_zoom = None;
            false
        } else {
            true
        }
    }

    pub fn open(path: PathBuf) -> Result<Self, String> {
        let raw = fs::read(&path).map_err(|e| e.to_string())?;
        let mut scene: Scene = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        if scene["type"] != "excalidraw" || !scene["elements"].is_array() {
            return Err("Choose an Excalidraw scene file.".into());
        }
        if !scene["appState"].is_object() {
            scene["appState"] = json!({"viewBackgroundColor": "#ffffff", "gridSize": 20});
        }
        if !scene["files"].is_object() {
            scene["files"] = json!({});
        }
        let mut t = Self::new(1);
        t.label = file_label(&path);
        t.path = Some(path);
        t.disk = Some(raw);
        t.saved = Arc::new(scene.clone());
        t.scene = scene;
        Ok(t)
    }

    pub fn elems(&self) -> &Vec<Value> {
        self.scene["elements"].as_array().unwrap()
    }

    pub fn elems_mut(&mut self) -> &mut Vec<Value> {
        self.scene["elements"].as_array_mut().unwrap()
    }

    pub fn has_visible_elements(&self) -> bool {
        self.elems().iter().any(visible)
    }

    pub fn checkpoint(&mut self) {
        self.undo.push(self.scene["elements"].clone());
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    /// Reverts to the last checkpoint without leaving a redo step.
    pub fn cancel_checkpoint(&mut self) {
        if let Some(v) = self.undo.pop() {
            self.scene["elements"] = v;
            self.dirty = self.scene != *self.saved;
        }
    }

    pub fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(v) = from.pop() {
            to.push(std::mem::replace(&mut self.scene["elements"], v));
            self.sel.clear();
            self.dirty = self.scene != *self.saved;
        }
    }

    pub fn save(&mut self, path: PathBuf) -> Result<(), String> {
        if self.path.as_ref() == Some(&path)
            && self.disk.as_deref()
                != Some(
                    fs::read(&path)
                        .map_err(|e| format!("{e}. Use Save as to keep your changes."))?
                        .as_slice(),
                )
        {
            return Err("The drawing changed on disk. Use Save as to keep both versions.".into());
        }
        let data = serde_json::to_vec_pretty(&self.scene).map_err(|e| e.to_string())?;
        atomic(&path, &data)?;
        self.disk = Some(data);
        self.saved = Arc::new(self.scene.clone());
        self.label = file_label(&path);
        self.path = Some(canon(&path));
        self.dirty = false;
        Ok(())
    }

    pub fn delete(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        self.checkpoint();
        let mut to_delete = std::mem::take(&mut self.sel);
        // Also delete any bound text whose container is being deleted.
        let container_ids: Vec<String> = to_delete
            .iter()
            .filter_map(|&i| self.elems().get(i)?.get("id")?.as_str().map(String::from))
            .collect();
        for (idx, el) in self.elems().iter().enumerate() {
            if visible(el) {
                if let Some(cid) = el["containerId"].as_str() {
                    if container_ids.iter().any(|c| c == cid) && !to_delete.contains(&idx) {
                        to_delete.push(idx);
                    }
                }
            }
        }
        for i in to_delete {
            if let Some(e) = self.elems_mut().get_mut(i) {
                if e["locked"] != true {
                    e["isDeleted"] = json!(true);
                    touch(e);
                }
            }
        }
    }

    /// Find the bound text element belonging to container `container_idx`, if any.
    pub fn bound_text_of(&self, container_idx: usize) -> Option<usize> {
        let cid = self.elems().get(container_idx)?["id"].as_str()?;
        self.elems().iter().position(|e| {
            visible(e) && kind(e) == "text" && e["containerId"].as_str() == Some(cid)
        })
    }
}

pub fn file_label(p: &Path) -> String {
    p.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
