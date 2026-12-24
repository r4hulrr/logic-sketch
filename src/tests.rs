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

#[test]
fn arrow_binding_orbits_smoothly_across_all_shapes() {
    // 1. Rounded rectangle corner anchor sits closer to center than sharp rectangle corner!
    let mut rounded = element("rectangle", pos2(0.0, 0.0), "#1e1e1e", 2.0, "transparent");
    rounded["width"] = json!(100.0);
    rounded["height"] = json!(100.0);
    let mut sharp = rounded.clone();
    sharp["roundness"] = Value::Null;
    let diag = pos2(200.0, 200.0);
    let a_round = bindings::anchor(&rounded, diag, 0.0);
    let a_sharp = bindings::anchor(&sharp, diag, 0.0);
    assert!(a_round.distance(pos2(50.0, 50.0)) < a_sharp.distance(pos2(50.0, 50.0)) - 3.0);

    // 2. Diamond, Ellipse, and closed logic-gate polygon all bind & live-orbit accurately!
    let mut t = Tab::new(1);
    let mut ell = element("ellipse", pos2(0.0, 0.0), "#1e1e1e", 2.0, "transparent");
    ell["width"] = json!(120.0);
    ell["height"] = json!(80.0);
    let mut dia = element("diamond", pos2(260.0, 0.0), "#1e1e1e", 2.0, "transparent");
    dia["width"] = json!(100.0);
    dia["height"] = json!(100.0);
    t.elems_mut().push(ell);
    t.elems_mut().push(dia);

    let mut arrow = element("arrow", pos2(115.0, 40.0), "#1e1e1e", 2.0, "transparent");
    set_points(&mut arrow, &[pos2(115.0, 40.0), pos2(265.0, 50.0)]);
    t.elems_mut().push(arrow);
    bindings::bind_new(&mut t, 2);
    assert_eq!(t.elems()[2]["startBinding"]["elementId"], t.elems()[0]["id"]);
    assert_eq!(t.elems()[2]["endBinding"]["elementId"], t.elems()[1]["id"]);

    // Unbind start and move it above the diamond: diamond's bound end MUST live-orbit to top!
    bindings::set_endpoint_binding(&mut t, 2, true, None, pos2(310.0, -140.0), pos2(310.0, 50.0), false);
    set_points(&mut t.elems_mut()[2], &[pos2(310.0, -140.0), pos2(265.0, 50.0)]);
    bindings::update_arrow_geometry(&mut t, 2);
    let pts = points(&t.elems()[2]);
    // Top apex of diamond is (310, 0); with 6px gap above it -> y ≈ -6, x ≈ 310!
    assert!((pts[1].x - 310.0).abs() < 3.0);
    assert!(pts[1].y < 2.0);
}

#[test]
fn elbow_arrow_routes_orthogonally_and_switches_cleanly() {
    let mut t = Tab::new(1);
    let mut top_box = element("rectangle", pos2(0.0, 0.0), "#1e1e1e", 2.0, "transparent");
    top_box["width"] = json!(120.0);
    top_box["height"] = json!(60.0);
    let mut bot_box = element("rectangle", pos2(80.0, 160.0), "#1e1e1e", 2.0, "transparent");
    bot_box["width"] = json!(120.0);
    bot_box["height"] = json!(60.0);
    t.elems_mut().push(top_box);
    t.elems_mut().push(bot_box);

    let mut arrow = element("arrow", pos2(60.0, 62.0), "#1e1e1e", 2.0, "transparent");
    set_points(&mut arrow, &[pos2(60.0, 62.0), pos2(140.0, 158.0)]);
    t.elems_mut().push(arrow);
    bindings::bind_new(&mut t, 2);

    // Switch to Elbow -> must route 4 strictly orthogonal points (vertical Z-bend)!
    bindings::apply_arrow_type(&mut t, 2, true, false);
    let elbow_pts = points(&t.elems()[2]);
    assert_eq!(elbow_pts.len(), 4);
    for seg in elbow_pts.windows(2) {
        let horiz = (seg[0].y - seg[1].y).abs() < 0.5;
        let vert = (seg[0].x - seg[1].x).abs() < 0.5;
        assert!(horiz || vert, "elbow segment not orthogonal: {:?}", seg);
    }
    // Rounded outline has extra smooth corner samples!
    let rendered = paint::outline(&t.elems()[2]);
    assert!(rendered.len() > elbow_pts.len());

    // Switch back to Curved -> cleanly collapses back to 2 endpoints while keeping bindings!
    bindings::apply_arrow_type(&mut t, 2, false, true);
    assert_eq!(points(&t.elems()[2]).len(), 2);
    assert!(t.elems()[2]["startBinding"]["elementId"].is_string());
    assert!(t.elems()[2]["endBinding"]["elementId"].is_string());
}

// ---------- Pins, wires and routing ----------

fn component(t: &mut Tab, name: &str, at: Vec2) -> Vec<usize> {
    let item = library_packs::builtin_packs()
        .into_iter()
        .flat_map(|p| p.categories)
        .flat_map(|c| c.items)
        .find(|i| i.name == name)
        .unwrap();
    transform::append(t, transform::fresh_copies(item.elements), at)
}

fn shape(t: &mut Tab, k: &str, r: Rect) -> usize {
    let mut e = element(k, r.min, "#1e1e1e", 2.0, "transparent");
    e["width"] = json!(r.width());
    e["height"] = json!(r.height());
    t.elems_mut().push(e);
    t.elems().len() - 1
}

fn pin(t: &Tab, comp: &[usize], name: &str) -> Pos2 {
    connect::component_pins(t, comp[0])
        .into_iter()
        .find(|p| p.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no pin {name}"))
        .pos
}

/// Draws a connector the way the editor does: press at `a`, release at `b`.
fn connect_with(t: &mut Tab, tool: &'static str, a: Pos2, b: Pos2) -> usize {
    let mut ed = Editor { arrow_path: wiring::PathKind::Straight, ..Default::default() };
    let from = connect::find_target(t, a, usize::MAX, None, false);
    let i = ed.start_connector(t, tool, a, from);
    ed.track_connector(t, i, a, b, false, false);
    i
}

fn ends(t: &Tab, i: usize) -> (Pos2, Pos2) {
    let p = points(&t.elems()[i]);
    (p[0], *p.last().unwrap())
}

fn assert_orthogonal(pts: &[Pos2]) {
    for s in pts.windows(2) {
        let d = s[1] - s[0];
        assert!(d.x.abs() < 0.8 || d.y.abs() < 0.8, "slanted segment {s:?}");
    }
}

fn crosses(pts: &[Pos2], r: Rect) -> bool {
    pts.windows(2).any(|s| Rect::from_two_pos(s[0], s[1]).intersects(r.shrink(1.0)))
}

#[test]
fn every_component_has_named_pins_and_untagged_copies_still_find_them() {
    for item in library_packs::builtin_packs().into_iter().flat_map(|p| p.categories).flat_map(|c| c.items) {
        let mut t = Tab::new(1);
        let comp = transform::append(&mut t, item.elements, Vec2::ZERO);
        let tagged = connect::component_pins(&t, comp[0]);
        assert!(!tagged.is_empty() && tagged.iter().all(|p| p.name.is_some()), "{}", item.name);
        // Components placed before pins existed carry no tags.
        for e in t.elems_mut() {
            e.as_object_mut().unwrap().remove("customData");
        }
        let found = connect::component_pins(&t, comp[0]);
        assert_eq!(found.len(), tagged.len(), "{}", item.name);
        for (a, b) in tagged.iter().zip(&found) {
            assert!(a.pos.distance(b.pos) < 0.01, "{}: {a:?} vs {b:?}", item.name);
        }
    }
}

#[test]
fn wires_connect_pin_to_pin_and_follow_the_components() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", vec2(0.0, 0.0));
    let b = component(&mut t, "D Flip-Flop", vec2(300.0, 120.0));
    let (q, d) = (pin(&t, &a, "Q"), pin(&t, &b, "D"));
    // Slightly off on purpose: the ends must snap exactly onto the pins.
    let w = connect_with(&mut t, "wire", q + vec2(4.0, -3.0), d + vec2(-5.0, 4.0));
    let (s, e) = ends(&t, w);
    assert!(s.distance(q) < 0.01 && e.distance(d) < 0.01, "{s:?} {q:?} / {e:?} {d:?}");
    assert_orthogonal(&points(&t.elems()[w]));
    assert!(t.elems()[w]["endArrowhead"].is_null());

    let mut moving = b.clone();
    bindings::prepare_move(&mut t, &mut moving);
    for &i in &moving {
        transform::shift(&mut t.elems_mut()[i], vec2(60.0, -200.0));
    }
    bindings::refresh(&mut t, &moving, false);
    let (s, e) = ends(&t, w);
    assert!(s.distance(q) < 0.01 && e.distance(pin(&t, &b, "D")) < 0.01);
    assert_orthogonal(&points(&t.elems()[w]));
}

#[test]
fn dropping_on_a_component_body_uses_the_nearest_pin_not_its_label() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
    let d = pin(&t, &a, "D");
    // Right on the letter "D", which used to swallow the arrow.
    let i = connect_with(&mut t, "arrow", pos2(-200.0, 200.0), pos2(14.0, 26.0));
    assert!(ends(&t, i).1.distance(d) < 0.01);
    assert!(t.elems()[i]["endBinding"].is_null());
}

#[test]
fn elbow_goes_around_a_block_in_the_way() {
    let mut t = Tab::new(1);
    shape(&mut t, "rectangle", Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0)));
    shape(&mut t, "rectangle", Rect::from_min_size(pos2(400.0, 0.0), vec2(100.0, 60.0)));
    let wall = Rect::from_min_size(pos2(200.0, -80.0), vec2(80.0, 200.0));
    shape(&mut t, "rectangle", wall);
    let w = connect_with(&mut t, "wire", pos2(100.0, 30.0), pos2(400.0, 30.0));
    let pts = points(&t.elems()[w]);
    assert_orthogonal(&pts);
    assert!(!crosses(&pts, wall), "{pts:?}");

    // A block dropped onto an existing wire pushes the wire aside, too.
    let clear = Rect::from_min_size(pos2(200.0, -400.0), vec2(80.0, 200.0));
    editor::set_box(&mut t.elems_mut()[2], clear);
    bindings::reset_path(&mut t, w);
    assert_eq!(points(&t.elems()[w]).len(), 2);
    editor::set_box(&mut t.elems_mut()[2], wall);
    bindings::reroute_around(&mut t, &[2]);
    assert!(!crosses(&points(&t.elems()[w]), wall));
}

#[test]
fn wires_never_cut_through_components_at_any_offset() {
    for dx in (-400..=400).step_by(80) {
        for dy in (-400..=400).step_by(80) {
            if (dx as f32).abs() < 200.0 && (dy as f32).abs() < 200.0 {
                continue; // overlapping components have no clean route
            }
            let mut t = Tab::new(1);
            let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
            let b = component(&mut t, "AND Gate", vec2(dx as f32, dy as f32));
            let (from, to) = (pin(&t, &a, "Q"), pin(&t, &b, "B"));
            let w = connect_with(&mut t, "wire", from, to);
            let pts = points(&t.elems()[w]);
            assert_orthogonal(&pts);
            assert_eq!((pts[0], *pts.last().unwrap()), (from, to));
            for body in [a[0], b[0]] {
                assert!(!crosses(&pts, box_of(&t.elems()[body])), "({dx},{dy}) {pts:?}");
            }
        }
    }
}

#[test]
fn separate_nets_do_not_run_on_top_of_each_other() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
    let b = component(&mut t, "D Flip-Flop", vec2(400.0, 200.0));
    let (q, qn, d, clk) = (pin(&t, &a, "Q"), pin(&t, &a, "Q'"), pin(&t, &b, "D"), pin(&t, &b, "CLK"));
    let (w1, w2) = (connect_with(&mut t, "wire", q, d), connect_with(&mut t, "wire", qn, clk));
    let check = |t: &Tab| {
        let (p1, p2) = (points(&t.elems()[w1]), points(&t.elems()[w2]));
        for s in p1.windows(2) {
            for o in p2.windows(2) {
                let (s, o) = (Rect::from_two_pos(s[0], s[1]), Rect::from_two_pos(o[0], o[1]));
                let shared = s.expand(4.0).intersect(o.expand(4.0));
                let apart = shared.width() < 0.0 || shared.height() < 0.0;
                assert!(apart || shared.width().max(shared.height()) < 9.0, "{p1:?} overlaps {p2:?}");
            }
        }
    };
    check(&t);
    for step in 0..12 {
        for &i in &b {
            transform::shift(&mut t.elems_mut()[i], vec2(-40.0, if step < 6 { -60.0 } else { 90.0 }));
        }
        bindings::refresh(&mut t, &b, false);
        check(&t);
    }
}

#[test]
fn hand_bent_wire_keeps_its_bend_when_a_component_moves() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
    let b = component(&mut t, "D Flip-Flop", vec2(400.0, 150.0));
    let (from, to) = (pin(&t, &a, "Q"), pin(&t, &b, "D"));
    let w = connect_with(&mut t, "wire", from, to);
    // Slide the vertical middle segment.
    let pts = points(&t.elems()[w]);
    let seg = (0..pts.len() - 1).find(|&i| (pts[i].x - pts[i + 1].x).abs() < 0.5).unwrap();
    let seg = bindings::begin_segment_drag(&mut t, w, seg);
    bindings::drag_elbow_segment(&mut t, w, seg, pos2(300.0, 0.0), 0.0);
    bindings::end_segment_drag(&mut t, w);
    assert!(points(&t.elems()[w]).iter().any(|p| p.x == 300.0));

    for &i in &b {
        transform::shift(&mut t.elems_mut()[i], vec2(0.0, 70.0));
    }
    bindings::refresh(&mut t, &b, false);
    let pts = points(&t.elems()[w]);
    assert_orthogonal(&pts);
    assert!(pts.iter().any(|p| p.x == 300.0), "bend was lost: {pts:?}");
    assert!(ends(&t, w).1.distance(pin(&t, &b, "D")) < 0.01);
}

#[test]
fn straight_elbow_can_be_bent_from_its_only_segment() {
    let mut t = Tab::new(1);
    let w = connect_with(&mut t, "wire", pos2(0.0, 0.0), pos2(200.0, 0.0));
    assert_eq!(points(&t.elems()[w]).len(), 2);
    let seg = bindings::begin_segment_drag(&mut t, w, 0);
    bindings::drag_elbow_segment(&mut t, w, seg, pos2(100.0, 60.0), 0.0);
    bindings::end_segment_drag(&mut t, w);
    let pts = points(&t.elems()[w]);
    assert_orthogonal(&pts);
    assert_eq!(ends(&t, w), (pos2(0.0, 0.0), pos2(200.0, 0.0)));
    assert!(pts.iter().any(|p| p.y == 60.0), "{pts:?}");
}

#[test]
fn a_wire_can_join_another_wire_and_stays_joined() {
    let mut t = Tab::new(1);
    let clk = component(&mut t, "Clock Source", Vec2::ZERO);
    let a = component(&mut t, "D Flip-Flop", vec2(300.0, -20.0));
    let b = component(&mut t, "D Flip-Flop", vec2(300.0, 220.0));
    let (src, d1, d2) = (pin(&t, &clk, "CLK"), pin(&t, &a, "CLK"), pin(&t, &b, "CLK"));
    let main = connect_with(&mut t, "wire", src, d1);
    let mid = bindings::path_midpoint(&points(&t.elems()[main]));
    let tap = connect_with(&mut t, "wire", d2, mid);
    assert_eq!(connect::attached_id(&t.elems()[tap], false), t.elems()[main]["id"].as_str());
    assert_eq!(connect::junctions(&t.elems()[tap]).len(), 1);

    for &i in &a {
        transform::shift(&mut t.elems_mut()[i], vec2(40.0, -90.0));
    }
    bindings::refresh(&mut t, &a, false);
    let (_, gap) = connect::closest_on_path(&paint::outline(&t.elems()[main]), ends(&t, tap).1);
    assert!(gap < 0.01, "junction left its wire by {gap}");
}

#[test]
fn lines_attach_to_boxes_like_arrows_do() {
    let mut t = Tab::new(1);
    let a = shape(&mut t, "rectangle", Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0)));
    let b = shape(&mut t, "ellipse", Rect::from_min_size(pos2(300.0, 0.0), vec2(100.0, 60.0)));
    let i = connect_with(&mut t, "line", pos2(95.0, 40.0), pos2(305.0, 40.0));
    assert_eq!(kind(&t.elems()[i]), "line");
    for (s, target) in [(true, a), (false, b)] {
        assert_eq!(connect::attached_id(&t.elems()[i], s), t.elems()[target]["id"].as_str());
    }
    transform::shift(&mut t.elems_mut()[b], vec2(0.0, 300.0));
    bindings::refresh(&mut t, &[b], false);
    assert!(ends(&t, i).1.y > 250.0);
}

#[test]
fn clicking_corner_by_corner_builds_a_path() {
    // Straight arrow through three clicks, finished without the loose tail.
    let mut t = Tab::new(1);
    let mut ed = Editor { tool: "arrow", arrow_path: wiring::PathKind::Straight, ..Default::default() };
    let i = ed.start_connector(&mut t, "arrow", pos2(0.0, 0.0), None);
    ed.begin_multi(&mut t, i, pos2(0.0, 0.0));
    ed.click_multi(&mut t, pos2(100.0, 0.0), false, false, false);
    ed.click_multi(&mut t, pos2(100.0, 80.0), false, false, false);
    ed.track_multi(&mut t, pos2(500.0, 500.0), false, false);
    ed.finish_multi(&mut t, false);
    assert_eq!(points(&t.elems()[i]), [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 80.0)]);
    assert_eq!(ed.tool, "select");

    // A wire with a chosen corner, ending on a pin.
    let mut t = Tab::new(1);
    let b = component(&mut t, "AND Gate", vec2(400.0, 0.0));
    let to = pin(&t, &b, "A");
    ed.tool = "wire";
    let i = ed.start_connector(&mut t, "wire", pos2(0.0, 0.0), None);
    ed.begin_multi(&mut t, i, pos2(0.0, 0.0));
    ed.click_multi(&mut t, pos2(120.0, -150.0), false, false, false);
    ed.click_multi(&mut t, to, false, false, false);
    assert!(ed.multi.is_none(), "clicking a pin finishes the wire");
    let pts = points(&t.elems()[i]);
    assert_orthogonal(&pts);
    assert!(pts.iter().any(|p| p.y == -150.0), "{pts:?}");
    assert_eq!(*pts.last().unwrap(), to);

    // A single stray click leaves nothing behind, not even an undo step.
    let mut t = Tab::new(1);
    let i = ed.start_connector(&mut t, "arrow", pos2(0.0, 0.0), None);
    ed.begin_multi(&mut t, i, pos2(0.0, 0.0));
    ed.finish_multi(&mut t, false);
    assert!(t.elems().is_empty() && t.undo.is_empty() && !t.dirty);
}

#[test]
fn copies_of_a_circuit_stay_grouped_and_wired_among_themselves() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
    let b = component(&mut t, "D Flip-Flop", vec2(300.0, 0.0));
    let (from, to) = (pin(&t, &a, "Q"), pin(&t, &b, "D"));
    let w = connect_with(&mut t, "wire", from, to);
    let before = t.elems().len();
    t.sel = [a.clone(), b, vec![w]].concat();
    transform::duplicate(&mut t, vec2(0.0, 500.0));
    assert_eq!(t.elems().len(), before * 2);
    let old: Vec<String> =
        t.elems()[..before].iter().map(|e| e["id"].as_str().unwrap().to_owned()).collect();
    let copy = &t.elems()[before + w];
    for s in [true, false] {
        let id = connect::attached_id(copy, s).expect("the copied wire is still attached");
        assert!(!old.iter().any(|o| o == id), "the copy is attached to the original");
    }
    let copied = before + a[0];
    assert_eq!(connect::component_pins(&t, copied).len(), 4);
    assert_ne!(t.elems()[copied]["groupIds"], t.elems()[a[0]]["groupIds"]);

    // Copying the wire alone must not leave it attached to the original.
    t.sel = vec![w];
    transform::duplicate(&mut t, Vec2::ZERO);
    assert!(!connect::is_attached(t.elems().last().unwrap()));
}

#[test]
fn rotating_flipping_and_aligning_keep_components_whole() {
    let mut t = Tab::new(1);
    let a = component(&mut t, "D Flip-Flop", Vec2::ZERO);
    let b = component(&mut t, "AND Gate", vec2(300.0, 77.0));
    let spread = |t: &Tab, c: &[usize]| pin(t, c, "Q") - pin(t, c, "D");
    let base = spread(&t, &a);
    t.sel = a.clone();
    transform::flip(&mut t, true);
    assert!((spread(&t, &a) + base).length() < 0.1, "flipping swaps left and right");
    transform::flip(&mut t, true);
    for _ in 0..4 {
        transform::rotate_90(&mut t);
    }
    assert!((spread(&t, &a) - base).length() < 0.1, "four quarter turns are a full turn");
    transform::rotate_90(&mut t);
    assert!((spread(&t, &a) - vec2(-base.y, base.x)).length() < 0.1);
    transform::rotate_90(&mut t);
    transform::rotate_90(&mut t);
    transform::rotate_90(&mut t);

    t.sel = [a.clone(), b.clone()].concat();
    transform::align(&mut t, "align_top");
    assert!((spread(&t, &a) - base).length() < 0.1);
    let top = |c: &[usize]| transform::units(&t, c)[0].1.top();
    assert!((top(&a) - top(&b)).abs() < 0.1);
}

#[test]
fn arrow_types_directions_and_reverse() {
    let mut t = Tab::new(1);
    let a = shape(&mut t, "rectangle", Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0)));
    let b = shape(&mut t, "rectangle", Rect::from_min_size(pos2(300.0, 200.0), vec2(100.0, 60.0)));
    let i = connect_with(&mut t, "arrow", pos2(50.0, 30.0), pos2(350.0, 230.0));
    for (elbow, curved) in [(true, false), (false, true), (false, false)] {
        bindings::apply_arrow_type(&mut t, i, elbow, curved);
        let e = &t.elems()[i];
        assert_eq!(connect::attached_id(e, true), t.elems()[a]["id"].as_str());
        assert_eq!(connect::attached_id(e, false), t.elems()[b]["id"].as_str());
        if elbow {
            assert_orthogonal(&points(e));
        }
    }
    t.elems_mut()[i]["endArrowhead"] = json!("triangle");
    let (s, e) = ends(&t, i);
    bindings::reverse(&mut t, i);
    assert_eq!(ends(&t, i), (e, s));
    assert_eq!(connect::attached_id(&t.elems()[i], true), t.elems()[b]["id"].as_str());
    assert_eq!(t.elems()[i]["startArrowhead"], "triangle");
}

#[test]
fn curves_pass_through_their_bend_points() {
    let ctrl = [pos2(0.0, 0.0), pos2(100.0, 80.0), pos2(130.0, -20.0), pos2(300.0, 0.0)];
    let curve = lines::curve_through(&ctrl);
    for c in ctrl {
        assert!(curve.iter().any(|p| p.distance(c) < 0.01), "misses {c:?}");
    }
}

// ---------- Line hops ----------

fn wire(t: &mut Tab, pts: &[(f32, f32)]) -> usize {
    let mut e = element("arrow", pos2(pts[0].0, pts[0].1), "#1e1e1e", 2.0, "transparent");
    e["elbowed"] = json!(true);
    e["endArrowhead"] = Value::Null;
    set_points(&mut e, &pts.iter().map(|(x, y)| pos2(*x, *y)).collect::<Vec<_>>());
    t.elems_mut().push(e);
    t.elems().len() - 1
}

#[test]
fn crossing_wires_hop_and_joined_wires_do_not() {
    let mut t = Tab::new(1);
    let level = wire(&mut t, &[(0.0, 100.0), (400.0, 100.0)]);
    let upright = wire(&mut t, &[(200.0, 0.0), (200.0, 300.0)]);
    let hops = hops::find(&t);
    // Only the level wire hops, whichever was drawn first.
    assert_eq!(hops.keys().copied().collect::<Vec<_>>(), [level]);
    assert!(hops[&level][0].at.distance(pos2(200.0, 100.0)) < 0.1);
    let path = hops::apply(paint::outline(&t.elems()[level]), &hops[&level]);
    let top = path.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    assert!((top - 93.0).abs() < 0.2, "the arc rises over the other wire: {top}");
    assert_eq!((path[0], *path.last().unwrap()), (pos2(0.0, 100.0), pos2(400.0, 100.0)));
    // Drawing hops must not change the wire itself.
    assert_eq!(points(&t.elems()[level]).len(), 2);

    // A second upright wire close by gets its own, non-overlapping arc.
    wire(&mut t, &[(210.0, 0.0), (210.0, 300.0)]);
    let two = &hops::find(&t)[&level];
    assert_eq!(two.len(), 2);
    assert!(two[0].radius + two[1].radius <= 10.01);

    // Ending on a wire is a joint (it gets a dot), not a crossing.
    t.elems_mut().truncate(1);
    wire(&mut t, &[(200.0, 100.0), (200.0, 300.0)]);
    assert!(hops::find(&t).is_empty());

    // Plain crossed lines are a drawing, not wiring.
    let mut t = Tab::new(1);
    connect_with(&mut t, "line", pos2(0.0, 0.0), pos2(100.0, 100.0));
    connect_with(&mut t, "line", pos2(0.0, 100.0), pos2(100.0, 0.0));
    assert!(hops::find(&t).is_empty());
    let _ = upright;
}

#[test]
fn a_crossing_next_to_a_corner_hops_on_the_other_wire() {
    let mut t = Tab::new(1);
    // The level wire turns right after the crossing, so there is no room for an arc on it.
    wire(&mut t, &[(0.0, 100.0), (212.0, 100.0), (212.0, 300.0)]);
    let upright = wire(&mut t, &[(200.0, 0.0), (200.0, 300.0)]);
    let hops = hops::find(&t);
    assert_eq!(hops.keys().copied().collect::<Vec<_>>(), [upright]);
}

#[test]
fn tapped_register_chain_has_one_hop_and_exports_it() {
    let mut t = Tab::new(1);
    let ffs = [0.0, 200.0, 400.0].map(|x| component(&mut t, "D Flip-Flop", vec2(x, 0.0)));
    let gate = component(&mut t, "AND Gate", vec2(400.0, 240.0));
    for (i, input) in [(0, "A"), (1, "B")] {
        let (q, d) = (pin(&t, &ffs[i], "Q"), pin(&t, &ffs[i + 1], "D"));
        connect_with(&mut t, "wire", q, d);
        let to = pin(&t, &gate, input);
        connect_with(&mut t, "wire", q.lerp(d, 0.5), to);
    }
    let all: Vec<hops::Hop> = hops::find(&t).into_values().flatten().collect();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(t.elems().iter().map(|e| connect::junctions(e).len()).sum::<usize>(), 2);
    let dir = tempfile::tempdir().unwrap();
    export::write(&t, &dir.path().join("a.png"), true, export::ExportOptions::default()).unwrap();
}

#[test]
fn pack_components_have_distinct_pins_and_names() {
    let mut names = std::collections::HashSet::new();
    for item in library_packs::builtin_packs().into_iter().flat_map(|p| p.categories).flat_map(|c| c.items) {
        assert!(names.insert(item.name), "duplicate {}", item.name);
        let mut t = Tab::new(1);
        let comp = transform::append(&mut t, item.elements, Vec2::ZERO);
        let pins = connect::component_pins(&t, comp[0]);
        for (i, a) in pins.iter().enumerate() {
            for b in &pins[i + 1..] {
                assert!(a.pos.distance(b.pos) > 8.0, "{}: pins too close", item.name);
            }
        }
    }
}

// ---------- Project folders ----------

#[test]
fn project_tree_lists_nested_folders_in_natural_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for d in ["cpu/alu", "cpu/empty", "node_modules/x", ".git"] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    for f in ["top-10", "top-2", "cpu/pipeline", "cpu/alu/adder", "node_modules/x/no", ".git/no"] {
        fs::write(root.join(format!("{f}.excalidraw")), "{}").unwrap();
    }
    fs::write(root.join("notes.txt"), "").unwrap();
    let p = Project::new(root.to_owned(), true, None);
    let names = |v: &[PathBuf]| v.iter().map(|p| file_label(p)).collect::<Vec<_>>();
    assert_eq!(names(&p.root.files), ["top-2", "top-10"]);
    assert_eq!(p.root.dirs.len(), 1);
    let cpu = &p.root.dirs[0];
    assert_eq!(cpu.dirs.iter().map(|d| projects::file_name(&d.path)).collect::<Vec<_>>(), ["alu", "empty"]);
    assert_eq!(cpu.count(), 2);
    assert_eq!(p.entries.len(), 4);
}

#[test]
fn old_workspace_files_still_load() {
    let old = r#"{"folders":[["/x",true]],"folder_names":{},"files":[],"active":null,"hide_sidebar":false,
        "dark_mode":true,"grid":false,"snap_to_objects":true,"logo_style":0}"#;
    let p: Prefs = serde_json::from_str(old).unwrap();
    assert_eq!(p.folders.len(), 1);
    assert!(p.open_dirs.is_empty() && p.window_size.is_none());
}
