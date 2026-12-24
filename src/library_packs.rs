use crate::scene::{id, random_seed, set_text_metrics};
use eframe::egui::{pos2, Pos2};
use serde_json::{json, Value};

pub struct PackItem {
    pub name: &'static str,
    pub keywords: &'static str,
    pub elements: Vec<Value>,
}

pub struct PackCategory {
    pub name: &'static str,
    pub items: Vec<PackItem>,
}

pub struct LibraryPack {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub categories: Vec<PackCategory>,
}

impl LibraryPack {
    pub fn total_items(&self) -> usize {
        self.categories.iter().map(|c| c.items.len()).sum()
    }
}

/// Registry of built-in component packs ("crates") available in the Library panel.
pub fn builtin_packs() -> Vec<LibraryPack> {
    vec![digital_logic_pack(), fpga_pack()]
}

// ---------- Vector Element Builders (100% standard Excalidraw v2 JSON) ----------

fn base_elem(kind: &str, x: f32, y: f32, w: f32, h: f32, group: &str) -> Value {
    json!({
        "id": id(),
        "type": kind,
        "x": x,
        "y": y,
        "width": w,
        "height": h,
        "angle": 0.0,
        "strokeColor": "#1e1e1e",
        "backgroundColor": "transparent",
        "fillStyle": "hachure",
        "strokeWidth": 2.0,
        "strokeStyle": "solid",
        "roughness": 1,
        "opacity": 100,
        "groupIds": [group],
        "frameId": null,
        "index": null,
        "roundness": null,
        "seed": random_seed(),
        "version": 1,
        "versionNonce": random_seed(),
        "isDeleted": false,
        "boundElements": [],
        "updated": 1,
        "link": null,
        "locked": false
    })
}

fn poly_line(pts: &[Pos2], group: &str, stroke_w: f32) -> Value {
    let origin = pts[0];
    let mut min_x = origin.x;
    let mut max_x = origin.x;
    let mut min_y = origin.y;
    let mut max_y = origin.y;
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let mut e = base_elem(
        "line",
        origin.x,
        origin.y,
        (max_x - min_x).max(0.01),
        (max_y - min_y).max(0.01),
        group,
    );
    e["strokeWidth"] = json!(stroke_w);
    e["points"] = json!(pts
        .iter()
        .map(|p| [p.x - origin.x, p.y - origin.y])
        .collect::<Vec<_>>());
    e["startBinding"] = Value::Null;
    e["endBinding"] = Value::Null;
    e["startArrowhead"] = Value::Null;
    e["endArrowhead"] = Value::Null;
    e["elbowed"] = json!(false);
    e
}

fn seg(x0: f32, y0: f32, x1: f32, y1: f32, group: &str) -> Value {
    poly_line(&[pos2(x0, y0), pos2(x1, y1)], group, 2.0)
}

/// A connection stub from the body at (x0, y0) out to the pin tip at (x1, y1).
fn pin(name: &str, x0: f32, y0: f32, x1: f32, y1: f32, group: &str) -> Value {
    let mut e = seg(x0, y0, x1, y1, group);
    e["customData"] = json!({"logicSketch": {"pin": {"name": name, "end": 1}}});
    e
}

fn rect_el(x: f32, y: f32, w: f32, h: f32, rounded: bool, group: &str) -> Value {
    let mut e = base_elem("rectangle", x, y, w, h, group);
    if rounded {
        e["roundness"] = json!({"type": 3});
    }
    e
}

fn circle_el(cx: f32, cy: f32, r: f32, group: &str) -> Value {
    base_elem("ellipse", cx - r, cy - r, r * 2.0, r * 2.0, group)
}

fn label_el(cx: f32, cy: f32, text: &str, font_size: f32, group: &str) -> Value {
    let mut e = base_elem("text", cx, cy, 10.0, 10.0, group);
    e["fontSize"] = json!(font_size);
    e["fontFamily"] = json!(5); // Excalifont
    e["textAlign"] = json!("center");
    e["verticalAlign"] = json!("middle");
    e["containerId"] = Value::Null;
    e["lineHeight"] = json!(1.2);
    e["autoResize"] = json!(true);
    set_text_metrics(&mut e, text);
    let w = e["width"].as_f64().unwrap_or(10.0) as f32;
    let h = e["height"].as_f64().unwrap_or(10.0) as f32;
    e["x"] = json!(cx - w * 0.5);
    e["y"] = json!(cy - h * 0.5);
    e
}

fn quad_bezier(p0: Pos2, p1: Pos2, p2: Pos2, steps: usize, out: &mut Vec<Pos2>, include_first: bool) {
    let start = if include_first { 0 } else { 1 };
    for i in start..=steps {
        let t = i as f32 / steps as f32;
        let inv = 1.0 - t;
        let v = p0.to_vec2() * (inv * inv)
            + p1.to_vec2() * (2.0 * inv * t)
            + p2.to_vec2() * (t * t);
        out.push(v.to_pos2());
    }
}

// ---------- Digital Logic Pack ("Crate") ----------

fn digital_logic_pack() -> LibraryPack {
    LibraryPack {
        id: "digital-logic",
        name: "Digital Logic",
        subtitle: "Logic gates, muxes, flip-flops, latches, counters, memory, arithmetic & ports",
        categories: vec![
            PackCategory {
                name: "Logic Gates",
                items: vec![
                    PackItem {
                        name: "AND Gate",
                        keywords: "and gate logic 2-input",
                        elements: build_and(false),
                    },
                    PackItem {
                        name: "NAND Gate",
                        keywords: "nand gate logic bubble",
                        elements: build_and(true),
                    },
                    PackItem {
                        name: "OR Gate",
                        keywords: "or gate logic 2-input",
                        elements: build_or(false, false),
                    },
                    PackItem {
                        name: "NOR Gate",
                        keywords: "nor gate logic bubble",
                        elements: build_or(false, true),
                    },
                    PackItem {
                        name: "XOR Gate",
                        keywords: "xor exclusive or gate logic",
                        elements: build_or(true, false),
                    },
                    PackItem {
                        name: "XNOR Gate",
                        keywords: "xnor exclusive nor gate logic",
                        elements: build_or(true, true),
                    },
                    PackItem {
                        name: "NOT (Inverter)",
                        keywords: "not inverter neg gate logic",
                        elements: build_buffer(true, false),
                    },
                    PackItem {
                        name: "Buffer",
                        keywords: "buf buffer driver gate logic",
                        elements: build_buffer(false, false),
                    },
                    PackItem {
                        name: "Tri-State Buf",
                        keywords: "tristate tri-state buffer enable oe",
                        elements: build_buffer(false, true),
                    },
                    item("AND Gate (3-in)", "and3 gate logic 3-input", third_input(build_and(false), 0.0)),
                    item("OR Gate (3-in)", "or3 gate logic 3-input", third_input(build_or(false, false), 9.0)),
                ],
            },
            PackCategory {
                name: "Multiplexers & Routing",
                items: vec![
                    PackItem {
                        name: "2:1 MUX",
                        keywords: "mux multiplexer 2:1 2-to-1 selector",
                        elements: build_mux(2),
                    },
                    PackItem {
                        name: "4:1 MUX",
                        keywords: "mux multiplexer 4:1 4-to-1 selector",
                        elements: build_mux(4),
                    },
                    PackItem {
                        name: "8:1 MUX",
                        keywords: "mux multiplexer 8:1 8-to-1 selector",
                        elements: build_mux(8),
                    },
                    PackItem {
                        name: "1:2 DEMUX",
                        keywords: "demux demultiplexer 1:2 1-to-2",
                        elements: build_demux(2),
                    },
                    PackItem {
                        name: "1:4 DEMUX",
                        keywords: "demux demultiplexer 1:4 1-to-4",
                        elements: build_demux(4),
                    },
                    PackItem {
                        name: "2:4 Decoder",
                        keywords: "decoder dec 2:4 2-to-4",
                        elements: build_decoder(),
                    },
                    item("Priority Encoder", "encoder enc priority 4:2", block("ENC\n4:2", &["D0", "D1", "D2", "D3"], &["A0", "A1", "V"], &[])),
                ],
            },
            PackCategory {
                name: "Sequential & Memory",
                items: vec![
                    PackItem {
                        name: "D Flip-Flop",
                        keywords: "dff flip flop register sequential clk",
                        elements: build_dff(false),
                    },
                    PackItem {
                        name: "DFF + EN/RST",
                        keywords: "dff flip flop enable reset clk",
                        elements: build_dff(true),
                    },
                    item("T Flip-Flop", "tff toggle flip flop clk", block("TFF", &["T", ">CLK"], &["Q", "~Q'"], &[])),
                    item("JK Flip-Flop", "jk jkff flip flop clk", block("JK", &["J", ">CLK", "K"], &["Q", "", "~Q'"], &[])),
                    item("D Latch", "latch transparent gate dlatch", block("LATCH", &["D", "G"], &["Q", "~Q'"], &[])),
                    item("SR Latch", "latch set reset sr", block("SR", &["S", "R"], &["Q", "~Q'"], &[])),
                    PackItem {
                        name: "N-Bit Register",
                        keywords: "reg register pipeline stage bus clk",
                        elements: build_register(),
                    },
                    item("Shift Register", "shift register serial parallel sipo", block("SHIFT REG", &["SIN", "EN", ">CLK"], &["SOUT", "Q"], &[])),
                    item("Counter", "counter count up load terminal", block("COUNTER", &["D", "LOAD", "EN", ">CLK"], &["Q", "TC"], &["RST"])),
                    PackItem {
                        name: "FIFO Queue",
                        keywords: "fifo queue buffer memory stream",
                        elements: build_fifo(),
                    },
                    PackItem {
                        name: "RAM / BRAM",
                        keywords: "ram bram sram memory addr",
                        elements: build_ram(),
                    },
                    item("ROM", "rom memory lookup table addr", block("ROM", &["ADDR", ">CLK"], &["DOUT"], &[])),
                ],
            },
            PackCategory {
                name: "Arithmetic & Blocks",
                items: vec![
                    PackItem {
                        name: "Adder (+)",
                        keywords: "adder add sum plus arithmetic",
                        elements: build_op_circle("+", true),
                    },
                    item("Subtractor (−)", "subtractor sub minus arithmetic", build_op_circle("−", false)),
                    item("Half Adder", "half adder ha sum carry", block("HA", &["A", "B"], &["S", "C"], &[])),
                    item("Full Adder", "full adder fa sum carry", block("FA", &["A", "B", "CIN"], &["S", "COUT"], &[])),
                    PackItem {
                        name: "Multiplier (×)",
                        keywords: "multiplier mul mult dsp arithmetic",
                        elements: build_op_circle("×", false),
                    },
                    PackItem {
                        name: "Comparator",
                        keywords: "cmp comparator equal less greater",
                        elements: build_comparator(),
                    },
                    item("Barrel Shifter", "shift shifter barrel left right", block("SHIFT", &["D", "AMT"], &["Y"], &[])),
                    item("Sign Extend", "sign zero extend width", block("SIGN EXT", &["IN"], &["OUT"], &[])),
                    PackItem {
                        name: "ALU",
                        keywords: "alu arithmetic logic unit cpu",
                        elements: build_alu(),
                    },
                    PackItem {
                        name: "Clock Source",
                        keywords: "clk clock oscillator square wave",
                        elements: build_clock(),
                    },
                ],
            },
            PackCategory {
                name: "Ports & Power",
                items: vec![
                    item("Input Port", "input port in pin io", build_port("IN", false, true)),
                    item("Output Port", "output port out pin io", build_port("OUT", true, false)),
                    item("Bidir Port", "inout bidirectional port io pin", build_port("IO", true, true)),
                    item("Constant 1", "constant one high tie logic", build_const("1")),
                    item("Constant 0", "constant zero low tie logic", build_const("0")),
                    item("VDD", "vdd vcc power supply", build_vdd()),
                    item("GND", "gnd ground vss", build_gnd()),
                ],
            },
        ],
    }
}

fn build_and(inverted: bool) -> Vec<Value> {
    let g = id();
    let mut pts = vec![pos2(0.0, 0.0), pos2(34.0, 0.0)];
    let steps = 16;
    for i in 0..=steps {
        let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / steps as f32) * std::f32::consts::PI;
        pts.push(pos2(34.0 + a.cos() * 30.0, 30.0 + a.sin() * 30.0));
    }
    pts.push(pos2(0.0, 60.0));
    pts.push(pos2(0.0, 0.0));

    let mut els = vec![
        poly_line(&pts, &g, 2.0),
        pin("A", 0.0, 16.0, -22.0, 16.0, &g),
        pin("B", 0.0, 44.0, -22.0, 44.0, &g),
    ];
    if inverted {
        els.push(circle_el(70.0, 30.0, 6.0, &g));
        els.push(pin("Y", 76.0, 30.0, 96.0, 30.0, &g));
    } else {
        els.push(pin("Y", 64.0, 30.0, 86.0, 30.0, &g));
    }
    els
}

fn build_or(xor: bool, inverted: bool) -> Vec<Value> {
    let g = id();
    let ox = if xor { 10.0 } else { 0.0 };
    let mut pts = Vec::new();
    quad_bezier(pos2(ox, 0.0), pos2(ox + 44.0, 0.0), pos2(ox + 70.0, 30.0), 12, &mut pts, true);
    quad_bezier(pos2(ox + 70.0, 30.0), pos2(ox + 44.0, 60.0), pos2(ox, 60.0), 12, &mut pts, false);
    quad_bezier(pos2(ox, 60.0), pos2(ox + 18.0, 30.0), pos2(ox, 0.0), 10, &mut pts, false);

    let mut els = vec![poly_line(&pts, &g, 2.0)];
    if xor {
        let mut back = Vec::new();
        quad_bezier(pos2(0.0, 60.0), pos2(18.0, 30.0), pos2(0.0, 0.0), 10, &mut back, true);
        els.push(poly_line(&back, &g, 2.0));
    }
    // Input leads meet the curved back cleanly.
    let lead_end = if xor { 14.0 } else { 7.5 };
    els.push(pin("A", lead_end, 16.0, -22.0, 16.0, &g));
    els.push(pin("B", lead_end, 44.0, -22.0, 44.0, &g));

    let tip_x = ox + 70.0;
    if inverted {
        els.push(circle_el(tip_x + 6.0, 30.0, 6.0, &g));
        els.push(pin("Y", tip_x + 12.0, 30.0, tip_x + 32.0, 30.0, &g));
    } else {
        els.push(pin("Y", tip_x, 30.0, tip_x + 22.0, 30.0, &g));
    }
    els
}

fn build_buffer(inverted: bool, tristate: bool) -> Vec<Value> {
    let g = id();
    let tri = vec![pos2(0.0, 0.0), pos2(52.0, 26.0), pos2(0.0, 52.0), pos2(0.0, 0.0)];
    let mut els = vec![
        poly_line(&tri, &g, 2.0),
        pin("A", 0.0, 26.0, -20.0, 26.0, &g),
    ];
    if inverted {
        els.push(circle_el(58.0, 26.0, 6.0, &g));
        els.push(pin("Y", 64.0, 26.0, 84.0, 26.0, &g));
    } else {
        els.push(pin("Y", 52.0, 26.0, 74.0, 26.0, &g));
    }
    if tristate {
        els.push(pin("EN", 26.0, 13.0, 26.0, -12.0, &g));
        els.push(label_el(26.0, -22.0, "EN", 12.0, &g));
    }
    els
}

fn build_mux(inputs: usize) -> Vec<Value> {
    let g = id();
    let (w, h, inset, sel_label) = match inputs {
        2 => (56.0, 100.0, 18.0, "S"),
        4 => (64.0, 156.0, 22.0, "S[1:0]"),
        _ => (72.0, 236.0, 24.0, "S[2:0]"),
    };
    let body = vec![
        pos2(0.0, 0.0),
        pos2(w, inset),
        pos2(w, h - inset),
        pos2(0.0, h),
        pos2(0.0, 0.0),
    ];
    let mut els = vec![poly_line(&body, &g, 2.0)];

    // Input stubs + tiny index labels inside left edge
    let pad = 20.0;
    let span = h - 2.0 * pad;
    for i in 0..inputs {
        let y = pad + span * (i as f32 / (inputs - 1) as f32);
        els.push(pin(&i.to_string(), 0.0, y, -24.0, y, &g));
        els.push(label_el(12.0, y, &i.to_string(), 12.0, &g));
    }

    // Output stub
    els.push(pin("Y", w, h * 0.5, w + 24.0, h * 0.5, &g));

    // Select line at bottom center of sloped edge
    let sel_y_top = h - inset * 0.5;
    els.push(pin(sel_label, w * 0.5, sel_y_top, w * 0.5, h + 18.0, &g));
    els.push(label_el(w * 0.5, h + 30.0, sel_label, 12.0, &g));

    // Center title
    let title = if inputs == 8 { "8:1\nMUX" } else { "MUX" };
    els.push(label_el(w * 0.54, h * 0.5, title, 14.0, &g));
    els
}

fn build_demux(outputs: usize) -> Vec<Value> {
    let g = id();
    let (w, h, inset, sel_label) = if outputs == 2 {
        (56.0, 100.0, 18.0, "S")
    } else {
        (64.0, 156.0, 22.0, "S[1:0]")
    };
    let body = vec![
        pos2(0.0, inset),
        pos2(w, 0.0),
        pos2(w, h),
        pos2(0.0, h - inset),
        pos2(0.0, inset),
    ];
    let mut els = vec![poly_line(&body, &g, 2.0)];

    // Single input stub on left
    els.push(pin("IN", 0.0, h * 0.5, -24.0, h * 0.5, &g));

    // Output stubs on right
    let pad = 20.0;
    let span = h - 2.0 * pad;
    for i in 0..outputs {
        let y = pad + span * (i as f32 / (outputs - 1) as f32);
        els.push(pin(&i.to_string(), w, y, w + 24.0, y, &g));
        els.push(label_el(w - 12.0, y, &i.to_string(), 12.0, &g));
    }

    // Select stub at bottom
    let sel_y_top = h - inset * 0.5;
    els.push(pin(sel_label, w * 0.5, sel_y_top, w * 0.5, h + 18.0, &g));
    els.push(label_el(w * 0.5, h + 30.0, sel_label, 12.0, &g));
    els.push(label_el(w * 0.45, h * 0.5, "DMUX", 13.0, &g));
    els
}

fn build_decoder() -> Vec<Value> {
    let g = id();
    let (w, h) = (86.0, 128.0);
    let mut els = vec![
        rect_el(0.0, 0.0, w, h, true, &g),
        label_el(w * 0.5, h * 0.5, "DEC\n2:4", 15.0, &g),
        pin("A0", 0.0, 42.0, -22.0, 42.0, &g),
        pin("A1", 0.0, 86.0, -22.0, 86.0, &g),
        label_el(15.0, 42.0, "A0", 11.0, &g),
        label_el(15.0, 86.0, "A1", 11.0, &g),
    ];
    for i in 0..4 {
        let y = 20.0 + i as f32 * 29.0;
        els.push(pin(&format!("Y{i}"), w, y, w + 22.0, y, &g));
        els.push(label_el(w - 14.0, y, &format!("Y{i}"), 11.0, &g));
    }
    els
}

fn build_dff(with_ctrl: bool) -> Vec<Value> {
    let g = id();
    let (w, h) = if with_ctrl { (88.0, 118.0) } else { (78.0, 104.0) };
    let clk_y = h - 22.0;
    let mut els = vec![
        rect_el(0.0, 0.0, w, h, false, &g),
        // Classic IEEE clock chevron on bottom-left edge
        poly_line(
            &[pos2(0.0, clk_y - 8.0), pos2(13.0, clk_y), pos2(0.0, clk_y + 8.0)],
            &g,
            1.8,
        ),
        // D input & Q output
        pin("D", 0.0, 26.0, -22.0, 26.0, &g),
        label_el(14.0, 26.0, "D", 14.0, &g),
        pin("Q", w, 26.0, w + 22.0, 26.0, &g),
        label_el(w - 14.0, 26.0, "Q", 14.0, &g),
        // CLK stub
        pin("CLK", 0.0, clk_y, -22.0, clk_y, &g),
        label_el(w * 0.5, 16.0, "DFF", 12.0, &g),
    ];
    if with_ctrl {
        els.push(pin("EN", 0.0, 58.0, -22.0, 58.0, &g));
        els.push(label_el(17.0, 58.0, "EN", 12.0, &g));
        els.push(pin("RST", w * 0.5, h, w * 0.5, h + 20.0, &g));
        els.push(label_el(w * 0.5, h - 12.0, "RST", 11.0, &g));
    } else {
        els.push(circle_el(w + 5.0, h - 26.0, 5.0, &g));
        els.push(pin("Q'", w + 10.0, h - 26.0, w + 24.0, h - 26.0, &g));
        els.push(label_el(w - 15.0, h - 26.0, "Q'", 13.0, &g));
    }
    els
}

fn build_register() -> Vec<Value> {
    let g = id();
    let (w, h) = (56.0, 114.0);
    vec![
        rect_el(0.0, 0.0, w, h, true, &g),
        label_el(w * 0.5, h * 0.44, "REG", 15.0, &g),
        // Clock triangle at bottom center
        poly_line(
            &[
                pos2(w * 0.5 - 8.0, h),
                pos2(w * 0.5, h - 12.0),
                pos2(w * 0.5 + 8.0, h),
            ],
            &g,
            1.8,
        ),
        pin("CLK", w * 0.5, h, w * 0.5, h + 18.0, &g),
        // Input bus stub with diagonal slash
        pin("D", 0.0, h * 0.44, -26.0, h * 0.44, &g),
        seg(-16.0, h * 0.44 + 7.0, -8.0, h * 0.44 - 7.0, &g),
        // Output bus stub with diagonal slash
        pin("Q", w, h * 0.44, w + 26.0, h * 0.44, &g),
        seg(w + 8.0, h * 0.44 + 7.0, w + 16.0, h * 0.44 - 7.0, &g),
    ]
}

fn build_fifo() -> Vec<Value> {
    let g = id();
    let (w, h) = (132.0, 74.0);
    let mut els = vec![
        rect_el(0.0, 0.0, w, h, true, &g),
        label_el(w * 0.5, -14.0, "FIFO", 14.0, &g),
        pin("IN", 0.0, h * 0.5, -24.0, h * 0.5, &g),
        pin("OUT", w, h * 0.5, w + 24.0, h * 0.5, &g),
    ];
    for i in 1..4 {
        let x = w * (i as f32 / 4.0);
        els.push(seg(x, 0.0, x, h, &g));
    }
    els
}

fn build_ram() -> Vec<Value> {
    let g = id();
    let (w, h) = (118.0, 126.0);
    vec![
        rect_el(0.0, 0.0, w, h, false, &g),
        label_el(w * 0.5, 18.0, "RAM", 15.0, &g),
        pin("ADDR", 0.0, 42.0, -22.0, 42.0, &g),
        label_el(22.0, 42.0, "ADDR", 11.0, &g),
        pin("DIN", 0.0, 70.0, -22.0, 70.0, &g),
        label_el(18.0, 70.0, "DIN", 11.0, &g),
        pin("WE", 0.0, 96.0, -22.0, 96.0, &g),
        label_el(16.0, 96.0, "WE", 11.0, &g),
        // Clock chevron
        poly_line(&[pos2(0.0, 108.0), pos2(11.0, 114.0), pos2(0.0, 120.0)], &g, 1.8),
        pin("CLK", 0.0, 114.0, -22.0, 114.0, &g),
        // DOUT
        pin("DOUT", w, 64.0, w + 22.0, 64.0, &g),
        label_el(w - 22.0, 64.0, "DOUT", 11.0, &g),
    ]
}

fn build_op_circle(sym: &str, with_carry: bool) -> Vec<Value> {
    let g = id();
    let r = 28.0;
    let mut els = vec![
        circle_el(0.0, 0.0, r, &g),
        label_el(0.0, 0.0, sym, 26.0, &g),
        pin("A", -r + 3.0, -12.0, -r - 20.0, -12.0, &g),
        pin("B", -r + 3.0, 12.0, -r - 20.0, 12.0, &g),
        pin("Y", r, 0.0, r + 22.0, 0.0, &g),
    ];
    if with_carry {
        els.push(pin("CIN", 0.0, -r, 0.0, -r - 18.0, &g));
        els.push(pin("COUT", 0.0, r, 0.0, r + 18.0, &g));
    }
    els
}

fn build_comparator() -> Vec<Value> {
    let g = id();
    let (w, h) = (88.0, 92.0);
    vec![
        rect_el(0.0, 0.0, w, h, true, &g),
        label_el(w * 0.44, h * 0.5, "CMP", 15.0, &g),
        pin("A", 0.0, 28.0, -22.0, 28.0, &g),
        label_el(12.0, 28.0, "A", 12.0, &g),
        pin("B", 0.0, 64.0, -22.0, 64.0, &g),
        label_el(12.0, 64.0, "B", 12.0, &g),
        pin(">", w, 20.0, w + 22.0, 20.0, &g),
        label_el(w - 12.0, 20.0, ">", 12.0, &g),
        pin("=", w, 46.0, w + 22.0, 46.0, &g),
        label_el(w - 12.0, 46.0, "=", 12.0, &g),
        pin("<", w, 72.0, w + 22.0, 72.0, &g),
        label_el(w - 12.0, 72.0, "<", 12.0, &g),
    ]
}

fn build_alu() -> Vec<Value> {
    let g = id();
    let body = vec![
        pos2(0.0, 0.0),
        pos2(76.0, 30.0),
        pos2(76.0, 110.0),
        pos2(0.0, 140.0),
        pos2(0.0, 86.0),
        pos2(20.0, 70.0),
        pos2(0.0, 54.0),
        pos2(0.0, 0.0),
    ];
    vec![
        poly_line(&body, &g, 2.0),
        label_el(46.0, 70.0, "ALU", 16.0, &g),
        pin("A", 0.0, 28.0, -24.0, 28.0, &g),
        label_el(12.0, 28.0, "A", 13.0, &g),
        pin("B", 0.0, 112.0, -24.0, 112.0, &g),
        label_el(12.0, 112.0, "B", 13.0, &g),
        pin("Y", 76.0, 70.0, 102.0, 70.0, &g),
        pin("OP", 38.0, 125.0, 38.0, 150.0, &g),
        label_el(38.0, 162.0, "OP", 12.0, &g),
    ]
}

fn build_clock() -> Vec<Value> {
    let g = id();
    let (w, h) = (56.0, 42.0);
    let wave = vec![
        pos2(9.0, 28.0),
        pos2(16.0, 28.0),
        pos2(16.0, 14.0),
        pos2(28.0, 14.0),
        pos2(28.0, 28.0),
        pos2(40.0, 28.0),
        pos2(40.0, 14.0),
        pos2(47.0, 14.0),
    ];
    vec![
        rect_el(0.0, 0.0, w, h, true, &g),
        poly_line(&wave, &g, 1.8),
        pin("CLK", w, h * 0.5, w + 22.0, h * 0.5, &g),
        label_el(w * 0.5, h + 13.0, "CLK", 12.0, &g),
    ]
}

// ---------- Pin-list blocks ----------

fn item(name: &'static str, keywords: &'static str, elements: Vec<Value>) -> PackItem {
    PackItem { name, keywords, elements }
}

/// A labelled box sized to fit its pins. In a pin list `""` leaves a gap, a leading `>` marks a
/// clock (drawn with a chevron) and a leading `~` an inverted pin (drawn with a bubble).
fn block(title: &str, left: &[&str], right: &[&str], bottom: &[&str]) -> Vec<Value> {
    const ROW: f32 = 28.0;
    const STUB: f32 = 22.0;
    const TEXT: f32 = 11.0;
    let g = id();
    let name = |p: &str| p.trim_start_matches(['>', '~']).to_owned();
    let width = |s: &str, size: f32| {
        label_el(0.0, 0.0, s, size, "")["width"].as_f64().unwrap_or(10.0) as f32
    };
    let column = |pins: &[&str]| {
        pins.iter()
            .map(|p| width(&name(p), TEXT) + if p.starts_with('>') { 16.0 } else { 8.0 })
            .fold(0.0, f32::max)
    };

    let title_h = title.lines().count() as f32 * 18.0;
    let first = 10.0 + title_h + 18.0;
    let rows = left.len().max(right.len()).max(1) as f32;
    let foot = if bottom.is_empty() { 20.0 } else { 36.0 };
    let h = first + (rows - 1.0) * ROW + foot;
    let w = (column(left) + column(right) + 24.0)
        .max(width(title, 15.0) + 24.0)
        .max(bottom.len() as f32 * 44.0)
        .max(72.0);
    let w = (w / 4.0).ceil() * 4.0;

    let mut els = vec![
        rect_el(0.0, 0.0, w, h, false, &g),
        label_el(w * 0.5, 10.0 + title_h * 0.5, title, 15.0, &g),
    ];
    // `side` is the edge's x and `out` the direction away from the body.
    for (pins, side, out) in [(left, 0.0, -1.0), (right, w, 1.0)] {
        for (i, p) in pins.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            let y = first + i as f32 * ROW;
            let text = name(p);
            let mut inset = 8.0;
            let mut from = side;
            if p.starts_with('>') {
                inset = 16.0;
                let tip = pos2(side - out * 11.0, y);
                els.push(poly_line(&[pos2(side, y - 7.0), tip, pos2(side, y + 7.0)], &g, 1.8));
            } else if p.starts_with('~') {
                els.push(circle_el(side + out * 5.0, y, 5.0, &g));
                from = side + out * 10.0;
            }
            els.push(pin(&text, from, y, side + out * STUB, y, &g));
            let x = side - out * (inset + width(&text, TEXT) * 0.5);
            els.push(label_el(x, y, &text, TEXT, &g));
        }
    }
    for (i, p) in bottom.iter().enumerate() {
        let x = w * (i as f32 + 1.0) / (bottom.len() as f32 + 1.0);
        els.push(pin(p, x, h, x, h + STUB, &g));
        els.push(label_el(x, h - 11.0, p, TEXT, &g));
    }
    els
}

/// Adds a middle input to a two-input gate whose back edge is at `x` there.
fn third_input(mut gate: Vec<Value>, x: f32) -> Vec<Value> {
    let g = gate[0]["groupIds"][0].as_str().unwrap_or("").to_owned();
    gate.push(pin("C", x, 30.0, -22.0, 30.0, &g));
    gate
}

fn build_port(name: &str, pin_left: bool, pin_right: bool) -> Vec<Value> {
    let g = id();
    let (w, h, tip) = (62.0, 28.0, 14.0);
    let mid = h * 0.5;
    let mut body = vec![pos2(0.0, 0.0), pos2(w - tip, 0.0), pos2(w, mid), pos2(w - tip, h), pos2(0.0, h)];
    if pin_left && pin_right {
        body[0].x = tip;
        body[4].x = tip;
        body.push(pos2(0.0, mid));
    }
    body.push(body[0]);
    let mut els = vec![poly_line(&body, &g, 2.0)];
    let shift = if pin_left && pin_right { 0.0 } else { -4.0 };
    els.push(label_el(w * 0.5 + shift, mid, name, 13.0, &g));
    if pin_left {
        els.push(pin(name, 0.0, mid, -22.0, mid, &g));
    }
    if pin_right {
        els.push(pin(name, w, mid, w + 22.0, mid, &g));
    }
    els
}

fn build_const(value: &str) -> Vec<Value> {
    let g = id();
    vec![
        rect_el(0.0, 0.0, 30.0, 28.0, false, &g),
        label_el(15.0, 14.0, value, 15.0, &g),
        pin(value, 30.0, 14.0, 52.0, 14.0, &g),
    ]
}

fn build_vdd() -> Vec<Value> {
    let g = id();
    vec![
        seg(-14.0, 0.0, 14.0, 0.0, &g),
        label_el(0.0, -12.0, "VDD", 13.0, &g),
        pin("VDD", 0.0, 0.0, 0.0, 22.0, &g),
    ]
}

fn build_gnd() -> Vec<Value> {
    let g = id();
    vec![
        seg(-14.0, 0.0, 14.0, 0.0, &g),
        seg(-9.0, 6.0, 9.0, 6.0, &g),
        seg(-4.0, 12.0, 4.0, 12.0, &g),
        pin("GND", 0.0, 0.0, 0.0, -22.0, &g),
    ]
}

// ---------- FPGA Pack ----------

fn fpga_pack() -> LibraryPack {
    LibraryPack {
        id: "fpga",
        name: "FPGA & SoC",
        subtitle: "LUTs, DSP & BRAM, clocking, clock-domain crossing, AXI & accelerator blocks",
        categories: vec![
            PackCategory {
                name: "Design Blocks",
                items: vec![
                    item("Module (Blank)", "module generic block entity rtl custom", block("MODULE", &["IN0", "IN1", ">CLK"], &["OUT0", "OUT1"], &["RST"])),
                    item("FSM / Controller", "fsm state machine controller control", block("FSM", &["START", "IN", ">CLK"], &["CTRL", "BUSY", "DONE"], &["RST"])),
                    item("MAC / PE", "mac pe processing element systolic multiply accumulate mlp", block("PE", &["A_IN", "W_IN", "PSUM_IN", ">CLK"], &["A_OUT", "", "PSUM_OUT"], &[])),
                    item("Arbiter", "arbiter round robin grant request", block("ARBITER", &["REQ0", "REQ1", "REQ2", ">CLK"], &["GNT0", "GNT1", "GNT2"], &[])),
                ],
            },
            PackCategory {
                name: "Fabric",
                items: vec![
                    item("LUT6", "lut lut6 look-up table slice clb", block("LUT6", &["I0", "I1", "I2", "I3", "I4", "I5"], &["O6", "O5"], &[])),
                    item("FDRE", "fdre flip flop register clock enable", block("FDRE", &["D", "CE", ">C", "R"], &["Q"], &[])),
                    item("DSP Slice", "dsp dsp48 dsp58 multiplier mac", block("DSP", &["A", "B", "C", "D", ">CLK"], &["P", "PCOUT"], &[])),
                    item("BRAM Dual-Port", "bram block ram true dual port tdp memory", block("BRAM", &["ADDRA", "DINA", "WEA", "DOUTA", ">CLKA"], &["ADDRB", "DINB", "WEB", "DOUTB", ">CLKB"], &[])),
                    item("UltraRAM", "uram ultraram memory", block("URAM", &["ADDR", "DIN", "WE", ">CLK"], &["DOUT"], &[])),
                    item("IOBUF", "iobuf io buffer pad tristate inout", block("IOBUF", &["I", "T"], &["IO", "O"], &[])),
                    item("IBUFDS", "ibufds differential input buffer lvds", block("IBUFDS", &["I", "IB"], &["O"], &[])),
                ],
            },
            PackCategory {
                name: "Clocking & CDC",
                items: vec![
                    item("BUFG", "bufg global clock buffer", block("BUFG", &["I"], &["O"], &[])),
                    item("MMCM / PLL", "mmcm pll clock wizard clocking", block("MMCM", &[">CLKIN", "RST"], &["CLKOUT0", "CLKOUT1", "LOCKED"], &[])),
                    item("2-FF Sync", "synchronizer 2ff cdc clock domain crossing metastability", block("2-FF\nSYNC", &["D", ">CLK"], &["Q"], &[])),
                    item("Reset Sync", "reset synchronizer cdc async", block("RESET\nSYNC", &["ARST", ">CLK"], &["RST"], &[])),
                    item("Async FIFO", "async fifo cdc clock domain crossing", block("ASYNC FIFO", &["WDATA", "WEN", "FULL", ">WCLK"], &["RDATA", "REN", "EMPTY", ">RCLK"], &[])),
                ],
            },
            PackCategory {
                name: "AXI & System",
                items: vec![
                    item("Processor (PS)", "ps processing system zynq versal cips arm cpu", block("PS", &["IRQ", "S_AXI"], &["M_AXI", "PL_CLK", "PL_RSTN"], &[])),
                    item("AXI Interconnect", "axi interconnect smartconnect crossbar", block("AXI\nINTERCONNECT", &["S00_AXI", "S01_AXI", ">ACLK"], &["M00_AXI", "M01_AXI", "M02_AXI"], &[])),
                    item("AXI NoC", "noc network on chip versal axi", block("AXI NoC", &["S00_AXI", "S01_AXI"], &["M00_AXI", "MC"], &[])),
                    item("AXI DMA", "axi dma stream memory mm2s s2mm", block("AXI DMA", &["S_AXI_LITE", "S_AXIS", ">ACLK"], &["M_AXI", "M_AXIS", "IRQ"], &[])),
                    item("AXI-Lite Regs", "axi lite slave registers csr control status", block("AXI-LITE\nREGS", &["S_AXI", ">ACLK", "RSTN"], &["CTRL", "STATUS"], &[])),
                    item("AXIS Reg Slice", "axi stream axis register slice skid buffer handshake", block("SKID BUF", &["S_TDATA", "S_TVALID", "S_TREADY", ">ACLK"], &["M_TDATA", "M_TVALID", "M_TREADY"], &[])),
                    item("DDR Controller", "ddr memory controller mig dram", block("DDR MC", &["S_AXI", ">SYS_CLK"], &["DDR"], &[])),
                    item("UART", "uart serial rx tx", block("UART", &["S_AXI", ">CLK"], &["TX", "RX"], &[])),
                    item("ILA", "ila integrated logic analyzer debug probe", block("ILA", &["PROBE0", "PROBE1", ">CLK"], &[], &[])),
                ],
            },
        ],
    }
}
