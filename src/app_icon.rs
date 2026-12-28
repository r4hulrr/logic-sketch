//! The application icon, drawn from the SVGs in `packaging/`.
//!
//! `logic-sketch.svg` is the full drawing (Linux launchers, large Windows sizes) and
//! `logic-sketch-small.svg` a bolder one without hatching for the sizes a taskbar or title bar uses.
//! `logic-sketch.ico` is generated from both; after editing either one, refresh it with
//! `cargo test write_windows_icon -- --ignored`.
use eframe::egui::IconData;
use resvg::{tiny_skia, usvg};

const SMALL: &str = include_str!("../packaging/logic-sketch-small.svg");

fn render(svg: &str, size: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pixels = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
    Some(pixels)
}

/// The running window's icon (title bar, taskbar, Alt+Tab).
pub fn window_icon() -> IconData {
    let Some(pixels) = render(SMALL, 256) else {
        return IconData::default();
    };
    let rgba = pixels
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    IconData { rgba, width: 256, height: 256 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGE: &str = include_str!("../packaging/logic-sketch.svg");
    const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

    /// An .ico file: a directory of 16-byte entries followed by one PNG per size.
    fn windows_icon() -> Vec<u8> {
        let images = SIZES.map(|size| {
            let svg = if size <= 40 { SMALL } else { LARGE };
            render(svg, size).unwrap().encode_png().unwrap()
        });
        let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
        let mut offset = 6 + 16 * SIZES.len();
        for (size, png) in SIZES.iter().zip(&images) {
            // 256 is stored as 0.
            ico.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend((offset as u32).to_le_bytes());
            offset += png.len();
        }
        images.iter().for_each(|png| ico.extend(png));
        ico
    }

    #[test]
    #[ignore = "writes packaging/logic-sketch.ico"]
    fn write_windows_icon() {
        std::fs::write("packaging/logic-sketch.ico", windows_icon()).unwrap();
    }

    #[test]
    fn icons_are_up_to_date() {
        let saved = include_bytes!("../packaging/logic-sketch.ico");
        let fresh = windows_icon();
        for (i, size) in SIZES.iter().enumerate() {
            let decode = |ico: &[u8]| {
                let word = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
                let (len, start) = (word(6 + 16 * i + 8), word(6 + 16 * i + 12));
                image::load_from_memory(&ico[start..start + len]).unwrap().to_rgba8()
            };
            let (saved, fresh) = (decode(saved), decode(&fresh));
            assert_eq!(saved.dimensions(), (*size, *size));
            // Antialiasing may round differently from one CPU to another.
            let same = saved.iter().zip(fresh.iter()).all(|(a, b)| a.abs_diff(*b) <= 4);
            assert!(same, "run: cargo test write_windows_icon -- --ignored");
        }

        let icon = window_icon();
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert_eq!(icon.rgba[3], 0, "corners are transparent");
        assert_eq!(icon.rgba[(128 * 256 + 128) * 4 + 3], 255);
    }
}
