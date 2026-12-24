# Logic Sketch

A fast, native Rust Excalidraw-compatible drawing workspace for Windows and Linux — built with `eframe` (`egui` + OpenGL) for instant startup, Excalidraw's dark-mode aesthetic (`#121212` canvas, `#232329` floating islands, bundled Excalifont handwriting, deterministic hand-drawn strokes), multi-tab editing, and a collapsible **Projects** sidebar.

## Install (Prebuilt Releases)

Download the latest release from the GitHub **Releases** page:

- **Windows 10/11 (x64):** Download `Logic-Sketch-Windows-x64.exe` (or `Logic Sketch.exe`) and run it directly — no installer or runtime needed.
- **Ubuntu / Debian (x86-64):**
  ```sh
  sudo apt install ./logic-sketch_0.4.0_amd64.deb
  logic-sketch
  ```

## Features

- **Exact Excalidraw Dark & Light Theme:** Pure `#121212` dark canvas, `#232329` floating toolbars & inspector islands, `#403e6a` / `#a8a5ff` accents, and Excalidraw's `invert(93%) hue-rotate(180deg)` dark-mode color filter.
- **Bundled Excalifont Handwriting:** Official open-source `Excalifont-Regular.ttf` (SIL OFL-1.1) embedded in the binary for live canvas text and PNG/SVG exports.
- **Core Excalidraw Tools:** Selection (`V`/`1`), Hand (`H`/Space), Rectangle (`R`/`2`), Diamond (`D`/`3`), Ellipse (`O`/`4`), Arrow (`A`/`5`), Line (`L`/`6`), Freedraw (`P`/`7`), Text (`T`/`8`), Image (`9`), Eraser (`E`/`0`), Frame (`F`), Laser Pointer (`K`), and Lock Tool (`Q`).
- **Inline On-Canvas Text & Bound Shape Labels:** Double-click any shape or arrow (or press `Enter`) to type centered inside it; double-click empty canvas to place standalone text.
- **Pin-to-Pin Wiring:** Every logic component has real pins. Drag from a pin with the selection tool, or use the Wire tool (`W`), and the wire snaps to pins, runs at right angles around components, and stays attached when anything moves. Drop a wire on another wire to join them with a junction dot. Wires that only cross get a small arc, so a crossing never looks like a connection. Components in drawings made with older versions get pins too.
- **Arrows Your Way:** Straight, curved, or elbow (press `A` again to cycle), pointing at the end, the start, or both ends. Drag to draw in one go, or click corner by corner and press `Enter`. Drag any midpoint handle to add a bend, or slide the segments of an elbow. Hold `Ctrl` to not connect, `Alt` to connect at an exact spot.
- **Components Move as One:** Select, copy, rotate (`Ctrl+R`), flip (`Shift+H` / `Shift+V`), align, and erase whole components; pins line up while dragging so wires come out straight.
- **Multi-Tab Editing + Collapsible Projects Sidebar:** Independent scene, viewport, selection, and undo/redo history per tab (`Ctrl+N`, `Ctrl+W`, `Ctrl+Tab`), plus a collapsible folder sidebar (`Ctrl+B`) that persists workspace state across restarts.
- **Subfolders:** Create, rename, and nest folders in the sidebar, drag drawings and folders between them, or right-click for duplicate, show in file manager, and move to trash.
- **Built-in Component Packs ("Crates"):** Open **Library → Component Packs** for 72 ready-to-drop components with live search. Click to insert, or drag onto the canvas.
  - **Digital Logic:** gates (including 3-input), muxes, decoders and encoders, flip-flops, latches, registers, counters, memories, adders, ALU, ports, constants, VDD and GND.
  - **FPGA & SoC:** LUT6, FDRE, DSP, BRAM, UltraRAM, I/O buffers, clocking, synchronizers and async FIFO, AXI blocks, processor, DDR, plus blank module, FSM and MAC/PE blocks. Double-click a label to rename it.
- **Excalidraw v2 Compatible:** Lossless `.excalidraw` open/save (atomic writes + external edit detection), `.excalidrawlib` symbol library with live previews, and 1x/2x/3x PNG & SVG export.

## Build from Source

Requires Rust 1.92+. On Ubuntu/Debian, install GTK/OpenGL dev headers first:

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libxkbcommon-dev libgl1-mesa-dev
```

Then build and test on Windows or Linux:

```sh
cargo test --locked --release
cargo build --locked --release
```

To build the Ubuntu `.deb` package:

```sh
sh packaging/deb.sh target/release/logic-sketch dist/logic-sketch_0.4.0_amd64.deb
```

To install for your user only, without `sudo` (adds the app-menu entry and opens `.excalidraw` files):

```sh
sh packaging/install-local.sh              # after cargo build --release
sh packaging/install-local.sh --uninstall
```

## Cutting a New GitHub Release

Pushing a version tag automatically runs tests, builds Windows & Linux installers in GitHub Actions, and publishes a GitHub Release:

```sh
git tag v0.4.0
git push origin v0.4.0
```

## License & Attribution

- Code: [MIT License](LICENSE)
- Bundled font & third-party crates: See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) and [assets/OFL.txt](assets/OFL.txt).
- *Logic Sketch is an independent native Rust app compatible with the Excalidraw file format and is not affiliated with Excalidraw.*
