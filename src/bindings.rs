use crate::{paint::hit, scene::*};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn bindable(e: &Value) -> bool {
    if !visible(e) {
        return false;
    }
    if matches!(
        kind(e),
        "rectangle" | "diamond" | "ellipse" | "image" | "text"
    ) {
        return true;
    }
    kind(e) == "line" && crate::paint::is_closed_polyline(&points(e))
}

pub fn find_bind_target(t: &Tab, pos: Pos2, ignore: Option<usize>) -> Option<usize> {
    let margin = (14.0 / t.zoom).max(8.0);
    t.elems()
        .iter()
        .enumerate()
        .rfind(|(n, e)| {
            ignore != Some(*n)
                && bindable(e)
                && e["containerId"].is_null()
                && hit(e, pos, margin)
        })
        .map(|(n, _)| n)
}

pub fn anchor(shape: &Value, toward: Pos2, gap: f32) -> Pos2 {
    let r = box_of(shape);
    let a = num(shape, "angle", 0.0);
    let direction = rotate(toward, r.center(), -a) - r.center();
    let unit = if direction.length_sq() < 0.001 {
        Vec2::X
    } else {
        direction.normalized()
    };
    let half = r.size().max(Vec2::splat(1.0)) / 2.0;
    let n = unit / half;
    let scale = match kind(shape) {
        "ellipse" => 1.0 / n.length(),
        "diamond" => 1.0 / (n.x.abs() + n.y.abs()),
        _ => 1.0 / n.x.abs().max(n.y.abs()),
    };
    rotate(r.center() + unit * (scale + gap), r.center(), a)
}

pub fn bind_new(t: &mut Tab, i: usize) {
    let pts = points(&t.elems()[i]);
    if pts.len() < 2 {
        return;
    }
    let arrow_id = t.elems()[i]["id"].clone();
    let endpoints = [
        ("startBinding", pts[0]),
        ("endBinding", *pts.last().unwrap()),
    ];
    for (key, pos) in endpoints {
        let target = find_bind_target(t, pos, Some(i));
        if let Some(n) = target {
            let target_id = t.elems()[n]["id"].clone();
            t.elems_mut()[i][key] = json!({"elementId": target_id, "focus": 0.0, "gap": 6.0});
            let e = &mut t.elems_mut()[n];
            if !e["boundElements"].is_array() {
                e["boundElements"] = json!([]);
            }
            let refs = e["boundElements"].as_array_mut().unwrap();
            if !refs.iter().any(|r| r["id"] == arrow_id) {
                refs.push(json!({"type": "arrow", "id": arrow_id}));
            }
            touch(e);
        } else {
            t.elems_mut()[i][key] = Value::Null;
        }
    }
    refresh(t, &[i], true);
}

/// Updates bound arrows AND centers any bound text inside moved/resized container shapes.
pub fn refresh(t: &mut Tab, indices: &[usize], new_arrow: bool) {
    let changed: HashMap<String, ()> = indices
        .iter()
        .filter_map(|i| t.elems().get(*i))
        .filter_map(|e| Some((e["id"].as_str()?.to_owned(), ())))
        .collect();
    let lookup: HashMap<String, usize> = t
        .elems()
        .iter()
        .enumerate()
        .filter_map(|(i, e)| Some((e["id"].as_str()?.to_string(), i)))
        .collect();

    // 1. Update bound text positions to stay centered in their containers.
    let len = t.elems().len();
    for i in 0..len {
        let cid = match t.elems()[i]["containerId"].as_str() {
            Some(s) if visible(&t.elems()[i]) && kind(&t.elems()[i]) == "text" => s.to_owned(),
            _ => continue,
        };
        if !changed.contains_key(&cid) {
            continue;
        }
        if let Some(&c_idx) = lookup.get(&cid) {
            sync_bound_text_position(t, c_idx, i);
        }
    }

    // 2. Update bound arrows.
    for i in 0..len {
        let e = &t.elems()[i];
        if kind(e) != "arrow" || !visible(e) {
            continue;
        }
        let mut pts = points(e);
        if pts.len() < 2 {
            continue;
        }
        let start_id = e["startBinding"]["elementId"].as_str().map(String::from);
        let end_id = e["endBinding"]["elementId"].as_str().map(String::from);
        let start_gap = e["startBinding"]["gap"].as_f64().unwrap_or(6.0) as f32;
        let end_gap = e["endBinding"]["gap"].as_f64().unwrap_or(6.0) as f32;

        let mut updated = false;
        if let Some(ref target) = start_id {
            if changed.contains_key(target) || (new_arrow && indices.contains(&i)) {
                if let Some(&n) = lookup.get(target) {
                    let toward = if pts.len() == 2 {
                        if let Some(ref eid) = end_id {
                            lookup
                                .get(eid)
                                .map(|&en| box_of(&t.elems()[en]).center())
                                .unwrap_or(pts[1])
                        } else {
                            pts[1]
                        }
                    } else {
                        pts[1]
                    };
                    pts[0] = anchor(&t.elems()[n], toward, start_gap);
                    updated = true;
                }
            }
        }
        if let Some(ref target) = end_id {
            if changed.contains_key(target) || (new_arrow && indices.contains(&i)) {
                if let Some(&n) = lookup.get(target) {
                    let last = pts.len() - 1;
                    let toward = if pts.len() == 2 {
                        if let Some(ref sid) = start_id {
                            lookup
                                .get(sid)
                                .map(|&sn| box_of(&t.elems()[sn]).center())
                                .unwrap_or(pts[0])
                        } else {
                            pts[0]
                        }
                    } else {
                        pts[last - 1]
                    };
                    pts[last] = anchor(&t.elems()[n], toward, end_gap);
                    updated = true;
                }
            }
        }
        if updated {
            let e = &mut t.elems_mut()[i];
            set_points(e, &pts);
            touch(e);
            // Also re-center any label bound to this arrow.
            if let Some(txt_idx) = t.bound_text_of(i) {
                sync_bound_text_position(t, i, txt_idx);
            }
        }
    }
}

pub fn sync_bound_text_position(t: &mut Tab, container_idx: usize, text_idx: usize) {
    let container = &t.elems()[container_idx];
    let center = if kind(container) == "arrow" || kind(container) == "line" {
        let pts = points(container);
        if pts.len() >= 2 {
            let mid = pts.len() / 2;
            if pts.len() % 2 == 1 {
                pts[mid]
            } else {
                pts[mid - 1].lerp(pts[mid], 0.5)
            }
        } else {
            box_of(container).center()
        }
    } else {
        box_of(container).center()
    };
    let angle = num(container, "angle", 0.0);
    let w = num(&t.elems()[text_idx], "width", 40.0);
    let h = num(&t.elems()[text_idx], "height", 24.0);
    let txt = &mut t.elems_mut()[text_idx];
    txt["x"] = json!(center.x - w / 2.0);
    txt["y"] = json!(center.y - h / 2.0);
    txt["angle"] = json!(angle);
    touch(txt);
}

/// Ensures a container shape (rect, diamond, ellipse, or arrow) has a bound text element and returns its index.
pub fn ensure_bound_text(t: &mut Tab, container_idx: usize, font_family: i64, font_size: f32) -> usize {
    if let Some(existing) = t.bound_text_of(container_idx) {
        return existing;
    }
    let container = t.elems()[container_idx].clone();
    let cid = container["id"].as_str().unwrap_or("").to_owned();
    let stroke_color = container["strokeColor"]
        .as_str()
        .unwrap_or("#1e1e1e")
        .to_owned();
    let center = box_of(&container).center();
    let mut txt = element("text", center, &stroke_color, 1.0, "transparent");
    txt["fontFamily"] = json!(font_family);
    txt["fontSize"] = json!(font_size);
    txt["textAlign"] = json!("center");
    txt["verticalAlign"] = json!("middle");
    txt["containerId"] = json!(cid);
    txt["angle"] = container["angle"].clone();
    let tid = txt["id"].clone();
    let idx = t.elems().len();
    t.elems_mut().push(txt);
    {
        let c = &mut t.elems_mut()[container_idx];
        if !c["boundElements"].is_array() {
            c["boundElements"] = json!([]);
        }
        c["boundElements"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "text", "id": tid}));
        touch(c);
    }
    sync_bound_text_position(t, container_idx, idx);
    idx
}
