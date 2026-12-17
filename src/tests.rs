use super::*;
use eframe::egui::pos2;

#[test]
fn round_trip_retains_extensions_and_detects_disk_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Drawing.excalidraw");
    let mut t = Tab::new(1);
    let mut e = element("rectangle", pos2(-12.0, 32.0), "#1e1e1e", 2.0, "transparent");
    e["customData"] = json!({"note": "keep this"});
    t.elems_mut().push(e);
    t.scene["files"]["future"] = json!({"custom": 5});
    t.scene["appState"]["futureSetting"] = json!(true);
    t.save(path.clone()).unwrap();
    let mut opened = Tab::open(path.clone()).unwrap();
    assert_eq!(opened.scene, t.scene);
    fs::write(&path, "external contents").unwrap();
    assert!(opened.save(path.clone()).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "external contents");
}

#[test]
fn history_keeps_tabs_independent() {
    let mut first = Tab::new(1);
    let second = Tab::new(2);
    first.checkpoint();
    first.elems_mut().push(element(
        "ellipse",
        pos2(0.0, 0.0),
        "#222222",
        2.0,
        "transparent",
    ));
    first.history(false);
    assert!(first.elems().is_empty());
    assert!(!first.dirty);
    first.history(true);
    assert_eq!(first.elems().len(), 1);
    assert!(second.elems().is_empty());
}

#[test]
fn dark_mode_filter_matches_excalidraw() {
    // Pure white canvas maps to #121212 (18, 18, 18).
    let bg = theme::canvas_bg("#ffffff", true);
    assert_eq!(bg, Color32::from_rgb(18, 18, 18));
    // Standard dark ink #1e1e1e maps to crisp off-white (~211, 211, 211).
    let ink = theme::display_color("#1e1e1e", true);
    assert!(ink.r() > 200 && ink.g() > 200 && ink.b() > 200);
}

#[test]
fn bound_text_and_connector_track_shape_and_export_with_excalifont() {
    let mut t = Tab::new(1);
    let mut rect = element("rectangle", pos2(0.0, 0.0), "#1e1e1e", 2.0, "transparent");
    rect["width"] = json!(140.0);
    rect["height"] = json!(70.0);
    t.elems_mut().push(rect);

    let ti = bindings::ensure_bound_text(&mut t, 0, 5, 20.0);
    set_text_metrics(&mut t.elems_mut()[ti], "Time Encoder\n1D Conv");
    bindings::sync_bound_text_position(&mut t, 0, ti);

    let mut arrow = element("arrow", pos2(139.0, 35.0), "#1e1e1e", 2.0, "transparent");
    set_points(&mut arrow, &[pos2(139.0, 35.0), pos2(260.0, 35.0)]);
    t.elems_mut().push(arrow);
    bindings::bind_new(&mut t, 2);
    assert_eq!(
        t.elems()[2]["startBinding"]["elementId"],
        t.elems()[0]["id"]
    );

    t.elems_mut()[0]["x"] = json!(40.0);
    bindings::refresh(&mut t, &[0], false);
    assert!((xy(&t.elems()[2]).x - 186.0).abs() < 1.0);
    // Bound text also shifted with the rectangle!
    assert!(box_of(&t.elems()[ti]).center().x > 100.0);

    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("drawing.png");
    export::write(&t, &png, true, export::ExportOptions::default()).unwrap();
    let img = image::open(png).unwrap();
    assert!(img.width() > 200 && img.height() > 100);
}

#[test]
fn rough_strokes_are_deterministic_and_double_pass() {
    let pts = vec![pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 60.0), pos2(0.0, 60.0)];
    let a = lines::rough_strokes(&pts, true, 1.0, 1.0, 42);
    let b = lines::rough_strokes(&pts, true, 1.0, 1.0, 42);
    assert_eq!(a.len(), 2);
    assert_eq!(a, b);
    let clean = lines::rough_strokes(&pts, true, 0.0, 1.0, 42);
    assert_eq!(clean.len(), 1);
}

#[test]
fn digital_logic_pack_components_are_valid_and_exportable() {
    let packs = library_packs::builtin_packs();
    let dl = packs.iter().find(|p| p.id == "digital-logic").unwrap();
    assert!(dl.total_items() >= 20);
    let mut t = Tab::new(1);
    for cat in &dl.categories {
        for item in &cat.items {
            assert!(!item.elements.is_empty(), "empty component {}", item.name);
            let group = item.elements[0]["groupIds"][0].as_str().unwrap();
            for e in &item.elements {
                assert_eq!(e["groupIds"][0].as_str(), Some(group));
                assert!(box_of(e).is_finite());
            }
        }
    }
    // Insert AND gate + 2:1 MUX and verify PNG export succeeds.
    for e in &dl.categories[0].items[0].elements {
        t.elems_mut().push(e.clone());
    }
    for e in &dl.categories[1].items[0].elements {
        let mut shifted = e.clone();
        shifted["x"] = json!(num(&shifted, "x", 0.0) + 180.0);
        t.elems_mut().push(shifted);
    }
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("logic_pack.png");
    export::write(&t, &png, true, export::ExportOptions::default()).unwrap();
    let img = image::open(png).unwrap();
    assert!(img.width() > 200 && img.height() > 100);
}

#[test]
fn selecting_text_or_gate_preserves_rounded_excalidraw_shapes() {
    let mut ed = Editor::default();
    assert!(ed.rounded);
    assert_eq!(ed.roughness, 1);
    assert!((ed.width - 2.0).abs() < 0.01);

    // Selecting a text element (roundness=null, strokeWidth=1) must NOT break rectangle defaults.
    let txt = element("text", pos2(0.0, 0.0), "#1e1e1e", 1.0, "transparent");
    ed.sync_from_element(&txt);
    assert!(ed.rounded);
    assert_eq!(ed.roughness, 1);
    assert!((ed.width - 2.0).abs() < 0.01);

    // Selecting a frame (roughness=0, roundness=null) must NOT break rectangle defaults.
    let frame = element("frame", pos2(0.0, 0.0), "#bbb", 1.0, "transparent");
    ed.sync_from_element(&frame);
    assert!(ed.rounded);
    assert_eq!(ed.roughness, 1);
    assert_eq!(ed.color, "#1e1e1e");
}
