//! Operations on whole selections that treat groups (components) as single objects.

use crate::{connect::*, paint::outline, scene::*};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn outer_group(e: &Value) -> Option<&str> {
    e["groupIds"].as_array()?.last()?.as_str()
}

/// World-space bounding box, rotation included.
pub fn world_box(e: &Value) -> Rect {
    let r = Rect::from_points(&outline(e));
    if r.is_finite() { r } else { box_of(e) }
}

/// `idx` plus everything grouped with it.
pub fn with_group(t: &Tab, idx: usize) -> Vec<usize> {
    let Some(g) = outer_group(&t.elems()[idx]) else {
        return vec![idx];
    };
    (0..t.elems().len())
        .filter(|&i| visible(&t.elems()[i]) && (i == idx || outer_group(&t.elems()[i]) == Some(g)))
        .collect()
}

/// Splits elements into independent objects: each outermost group, or a single element.
pub fn units(t: &Tab, idxs: &[usize]) -> Vec<(Vec<usize>, Rect)> {
    let mut out: Vec<(Vec<usize>, Rect)> = vec![];
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for &i in idxs {
        let e = &t.elems()[i];
        let b = world_box(e);
        match outer_group(e) {
            Some(g) => {
                let k = *seen.entry(g).or_insert_with(|| {
                    out.push((vec![], b));
                    out.len() - 1
                });
                out[k].0.push(i);
                out[k].1 = out[k].1.union(b);
            }
            None => out.push((vec![i], b)),
        }
    }
    out
}

/// Selected elements plus the text bound inside them.
pub fn with_bound_text(t: &Tab, sel: &[usize]) -> Vec<usize> {
    let ids: HashSet<&str> = sel.iter().filter_map(|&i| t.elems()[i]["id"].as_str()).collect();
    let mut out = sel.to_vec();
    for (i, e) in t.elems().iter().enumerate() {
        if visible(e) && e["containerId"].as_str().is_some_and(|c| ids.contains(c)) && !sel.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// Gives copied elements fresh IDs. Links among the copies are kept and point at the copies;
/// links to anything outside the set are dropped.
pub fn fresh_copies(els: Vec<Value>) -> Vec<Value> {
    let mut map: HashMap<String, String> = HashMap::new();
    let mut groups: HashMap<String, String> = HashMap::new();
    for e in &els {
        if let Some(old) = e["id"].as_str() {
            map.insert(old.into(), id());
        }
        for g in e["groupIds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            groups.entry(g.into()).or_insert_with(id);
        }
    }
    els.into_iter()
        .map(|mut e| {
            if let Some(new) = e["id"].as_str().and_then(|s| map.get(s)) {
                e["id"] = json!(new);
            }
            if let Some(gs) = e["groupIds"].as_array_mut() {
                for g in gs {
                    if let Some(new) = g.as_str().and_then(|s| groups.get(s)) {
                        *g = json!(new);
                    }
                }
            }
            for k in ["containerId", "frameId"] {
                e[k] = e[k].as_str().and_then(|s| map.get(s)).map_or(Value::Null, |s| json!(s));
            }
            if let Some(refs) = e["boundElements"].as_array_mut() {
                refs.retain_mut(|r| match r["id"].as_str().and_then(|s| map.get(s)) {
                    Some(new) => {
                        r["id"] = json!(new);
                        true
                    }
                    None => false,
                });
            }
            for s in [true, false] {
                let k = binding_key(s);
                if e[k].is_object() {
                    match e[k]["elementId"].as_str().and_then(|s| map.get(s)) {
                        Some(new) => e[k]["elementId"] = json!(new),
                        None => e[k] = Value::Null,
                    }
                }
                let mut link = meta(&e, end_key(s)).clone();
                for part in ["pin", "wire"] {
                    if let Some(old) = link[part].as_str() {
                        link = match map.get(old) {
                            Some(new) => {
                                link[part] = json!(new);
                                link
                            }
                            None => Value::Null,
                        };
                        set_meta(&mut e, end_key(s), link.clone());
                    }
                }
            }
            e["seed"] = json!(random_seed());
            touch(&mut e);
            e
        })
        .collect()
}

pub fn shift(e: &mut Value, d: Vec2) {
    let p = xy(e) + d;
    e["x"] = json!(p.x);
    e["y"] = json!(p.y);
    for s in [true, false] {
        // A junction moves with its wire.
        let mut link = meta(e, end_key(s)).clone();
        if let (Some(x), Some(y)) = (link["at"][0].as_f64(), link["at"][1].as_f64()) {
            link["at"] = json!([x + d.x as f64, y + d.y as f64]);
            set_meta(e, end_key(s), link);
        }
    }
}

/// Appends copies shifted by `d` and returns the indices to select (bound text excluded).
pub fn append(t: &mut Tab, els: Vec<Value>, d: Vec2) -> Vec<usize> {
    let mut sel = vec![];
    for mut e in els {
        shift(&mut e, d);
        if !e["containerId"].is_string() {
            sel.push(t.elems().len());
        }
        t.elems_mut().push(e);
    }
    sel
}

/// Duplicates the selection in place (offset by `d`) and selects the copies.
pub fn duplicate(t: &mut Tab, d: Vec2) {
    let src: Vec<Value> = with_bound_text(t, &t.sel).iter().map(|&i| t.elems()[i].clone()).collect();
    t.sel = append(t, fresh_copies(src), d);
}

/// Maps one element through a rigid motion: `f` moves points, `turn` maps its angle.
fn map_element(orig: &Value, f: &dyn Fn(Pos2) -> Pos2, turn: &dyn Fn(f32) -> f32) -> Value {
    let mut e = orig.clone();
    let ang = num(orig, "angle", 0.0);
    if orig["points"].is_array() {
        let c = box_of(orig).center();
        let pts: Vec<Pos2> = points(orig).into_iter().map(|p| f(rotate(p, c, ang))).collect();
        set_points(&mut e, &pts);
        e["angle"] = json!(0.0);
        return e;
    }
    let r = box_of(orig);
    let c = f(r.center());
    e["x"] = json!(c.x - r.width() / 2.0);
    e["y"] = json!(c.y - r.height() / 2.0);
    e["angle"] = json!(turn(ang).rem_euclid(std::f32::consts::TAU));
    e
}

pub fn rotated(orig: &Value, center: Pos2, angle: f32) -> Value {
    map_element(orig, &|p| rotate(p, center, angle), &|a| a + angle)
}

/// Turns the selection by 90° clockwise. Labels stay upright, as on a schematic.
pub fn rotate_90(t: &mut Tab) {
    let Some(center) = units(t, &t.sel).into_iter().map(|u| u.1).reduce(|a, b| a.union(b)).map(|b| b.center())
    else {
        return;
    };
    let quarter = |p: Pos2| pos2(center.x - (p.y - center.y), center.y + (p.x - center.x));
    for i in with_bound_text(t, &t.sel) {
        let e = &mut t.elems_mut()[i];
        if e["locked"] == true {
            continue;
        }
        let ang = num(e, "angle", 0.0);
        *e = if kind(e) == "text" {
            map_element(e, &quarter, &|a| a)
        } else if is_container_shape(e) && ang.abs() < 1e-4 {
            // Swapping the sides keeps the shape unrotated, which keeps its anchors simple.
            let r = box_of(e);
            let c = quarter(r.center());
            let mut n = e.clone();
            n["x"] = json!(c.x - r.height() / 2.0);
            n["y"] = json!(c.y - r.width() / 2.0);
            n["width"] = json!(r.height());
            n["height"] = json!(r.width());
            n
        } else {
            map_element(e, &quarter, &|a| a + std::f32::consts::FRAC_PI_2)
        };
        touch(e);
    }
}

/// Mirrors the selection as one object. Labels stay readable.
pub fn flip(t: &mut Tab, horizontal: bool) {
    let Some(center) = units(t, &t.sel).into_iter().map(|u| u.1).reduce(|a, b| a.union(b)).map(|b| b.center())
    else {
        return;
    };
    let mirror = |p: Pos2| {
        if horizontal { pos2(2.0 * center.x - p.x, p.y) } else { pos2(p.x, 2.0 * center.y - p.y) }
    };
    for i in with_bound_text(t, &t.sel) {
        let e = &mut t.elems_mut()[i];
        if e["locked"] == true {
            continue;
        }
        let is_text = kind(e) == "text";
        *e = map_element(e, &mirror, &|a| if is_text { a } else { -a });
        if kind(e) == "image" {
            let axis = if horizontal { 0 } else { 1 };
            e["scale"][axis] = json!(-e["scale"][axis].as_i64().unwrap_or(1));
        }
        touch(e);
    }
}

/// Aligns or distributes the selected objects; every component moves as a whole.
pub fn align(t: &mut Tab, mode: &str) {
    // Connected lines follow the shapes they are attached to, so they are not aligned themselves.
    let sel: Vec<usize> = t
        .sel
        .iter()
        .copied()
        .filter(|&i| !(is_connector(&t.elems()[i]) && is_attached(&t.elems()[i])))
        .collect();
    let mut us = units(t, &sel);
    let Some(all) = us.iter().map(|u| u.1).reduce(|a, b| a.union(b)) else { return };
    let n = us.len();
    if n < 2 {
        return;
    }
    let horizontal = mode == "dist_h";
    if horizontal || mode == "dist_v" {
        let c = |r: &Rect| if horizontal { r.center().x } else { r.center().y };
        us.sort_by(|a, b| c(&a.1).total_cmp(&c(&b.1)));
        let (first, last) = (c(&us[0].1), c(&us[n - 1].1));
        for (k, (members, b)) in us.iter().enumerate() {
            let d = first + (last - first) * k as f32 / (n - 1) as f32 - c(b);
            let d = if horizontal { vec2(d, 0.0) } else { vec2(0.0, d) };
            for &i in members {
                shift(&mut t.elems_mut()[i], d);
                touch(&mut t.elems_mut()[i]);
            }
        }
        return;
    }
    for (members, b) in us {
        let d = match mode {
            "align_left" => vec2(all.left() - b.left(), 0.0),
            "align_center_h" => vec2(all.center().x - b.center().x, 0.0),
            "align_right" => vec2(all.right() - b.right(), 0.0),
            "align_top" => vec2(0.0, all.top() - b.top()),
            "align_center_v" => vec2(0.0, all.center().y - b.center().y),
            "align_bottom" => vec2(0.0, all.bottom() - b.bottom()),
            _ => Vec2::ZERO,
        };
        for i in members {
            shift(&mut t.elems_mut()[i], d);
            touch(&mut t.elems_mut()[i]);
        }
    }
}
