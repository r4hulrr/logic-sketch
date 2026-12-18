# Third-Party Licenses & Notices

Logic Sketch is an independent, clean-room native Rust application compatible with the `.excalidraw` and `.excalidrawlib` v2 JSON formats. It is not affiliated with or endorsed by Excalidraw.

## Bundled Assets

- **Excalifont (`assets/Excalifont-Regular.ttf`)**
  - License: SIL Open Font License 1.1 (OFL-1.1)
  - Full license text: `assets/OFL.txt`
  - Source: Excalifont (Excalidraw open-source handwritten typeface)
- **Inter (`assets/Inter-Regular.ttf`)**
  - License: SIL Open Font License 1.1 (OFL-1.1)
  - Full license text: `assets/OFL-Inter.txt`
  - Source: Google Fonts / Rasmus Andersson (Inter UI typeface)

## Rust Crate Dependencies

All direct Rust dependencies are open-source crates listed in `Cargo.toml` and `Cargo.lock`:

- `eframe` / `egui` — MIT OR Apache-2.0
- `rfd` — MIT
- `serde` / `serde_json` — MIT OR Apache-2.0
- `dirs` — MIT OR Apache-2.0
- `uuid` — MIT OR Apache-2.0
- `tempfile` — MIT OR Apache-2.0
- `base64` — MIT OR Apache-2.0
- `image` — MIT OR Apache-2.0
- `resvg` — MPL-2.0 (used unmodified as a dependency; source available at https://github.com/linebender/resvg)
