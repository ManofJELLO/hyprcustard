//! The title bar buttons' marks, drawn at the size they are shown.
//!
//! CustardBars draws a PNG on a button, tinted in the button's icon color,
//! and scales it to the button's icon size times the monitor's scale. A
//! mark drawn small and scaled up comes out in blocks, so each mark is drawn
//! here, solid, at exactly the height it will be shown: straight edges land
//! on whole pixels, and only the diagonals and the drop's curves are
//! smoothed.
//!
//! - close: the hash of the bar's notification mark, as `bar/AlertMark.qml`
//!   draws it lit: four bars, the same proportions, the same rounding;
//! - maximize: a diamond parted across the middle, growing up and down;
//!   whole while the window is maximized;
//! - float: Hyprland's drop, a thick ring round a drop-shaped hole, split
//!   at its point.
//!
//! Each is as high as the others, and the hash and diamond as wide as high.

use std::path::Path;

use crate::error::{Error, Result};

/// The marks by file name, close first.
pub const NAMES: [&str; 4] = ["close.png", "maximize.png", "maximize-whole.png", "float.png"];

/// Samples a pixel is split into along each side, to find how much of it a
/// diagonal or a curve covers.
const SAMPLES: u32 = 16;

/// One mark: its coverage of each pixel, row by row, 0 to 255.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Each pixel's ink, row by row.
    pub alpha: Vec<u8>,
}

impl Mark {
    /// The mark as a white PNG whose alpha is the ink, for the plugin to
    /// tint.
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut rgba = Vec::with_capacity(self.alpha.len() * 4);
        for a in &self.alpha {
            rgba.extend_from_slice(&[255, 255, 255, *a]);
        }
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .and_then(|mut w| w.write_image_data(&rgba))
            .map_err(|e| Error::other(format!("could not draw a mark: {e}")))?;
        Ok(out)
    }

    /// How much of pixel (x, y) is ink, 0 to 255.
    pub fn at(&self, x: u32, y: u32) -> u8 {
        self.alpha[(y * self.width + x) as usize]
    }
}

/// The mark in file `name`, `height` pixels high.
pub fn draw(name: &str, height: u32) -> Option<Mark> {
    let h = f64::from(height.max(8));
    Some(match name {
        "close.png" => paint(height.max(8), height.max(8), hash(h)),
        "maximize.png" => paint(height.max(8), height.max(8), diamond(h, true)),
        "maximize-whole.png" => paint(height.max(8), height.max(8), diamond(h, false)),
        "float.png" => {
            let (width, inside) = drop(h);
            paint(width, height.max(8), inside)
        }
        _ => return None,
    })
}

/// Write every mark into `dir` at `height` pixels, leaving alone the files
/// that already hold them. A stamp of what they hold, which changes when
/// any of them is drawn differently.
pub fn write_all(dir: &Path, height: u32) -> Result<u64> {
    // FNV-1a over every file, in order.
    let mut stamp: u64 = 0xcbf2_9ce4_8422_2325;
    for name in NAMES {
        let Some(mark) = draw(name, height) else { continue };
        let bytes = mark.png()?;
        for b in &bytes {
            stamp = (stamp ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        let path = dir.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            crate::paths::write_atomic_bytes(&path, &bytes)?;
        }
    }
    Ok(stamp)
}

/// How high the bar draws its notification mark's hash with its font at
/// `font_size`: AlertMark is 1.3 times the font, the hash two pixels less.
pub fn bar_hash_height(font_size: u32) -> u32 {
    ((f64::from(font_size) * 1.3).round() as u32).saturating_sub(2).max(8)
}

/// Each pixel's coverage by the shape `inside` holds, from a grid of
/// samples across it.
fn paint(width: u32, height: u32, inside: impl Fn(f64, f64) -> bool) -> Mark {
    let mut alpha = Vec::with_capacity((width * height) as usize);
    let step = 1.0 / f64::from(SAMPLES);
    for y in 0..height {
        for x in 0..width {
            let mut hits = 0u32;
            for j in 0..SAMPLES {
                for i in 0..SAMPLES {
                    let sx = f64::from(x) + (f64::from(i) + 0.5) * step;
                    let sy = f64::from(y) + (f64::from(j) + 0.5) * step;
                    if inside(sx, sy) {
                        hits += 1;
                    }
                }
            }
            alpha.push((f64::from(hits) * 255.0 / f64::from(SAMPLES * SAMPLES)).round() as u8);
        }
    }
    Mark { width, height, alpha }
}

/// The hash, `side` pixels square: AlertMark's, its bars a quarter of the
/// side thick, each reaching a sixth of the side past the bars across it.
fn hash(side: f64) -> impl Fn(f64, f64) -> bool {
    let bar = (side * 0.26).round().max(3.0);
    let reach = (side * 0.17).round().max(2.0);
    // Where the bars run, along either axis.
    let bars = [(reach, reach + bar), (side - reach - bar, side - reach)];
    let on = move |v: f64| bars.iter().any(|(a, b)| v >= *a && v < *b);
    move |x, y| (on(x) && (0.0..side).contains(&y)) || (on(y) && (0.0..side).contains(&x))
}

/// The diamond, `side` pixels square; `parted`, with a band taken out
/// across the middle, its edges on whole pixels.
fn diamond(side: f64, parted: bool) -> impl Fn(f64, f64) -> bool {
    let c = side / 2.0;
    let mut gap = (side * 0.14).round().max(2.0);
    // The same parity as the side, so the band's edges land on pixels.
    if (side - gap) % 2.0 != 0.0 {
        gap += 1.0;
    }
    move |x, y| (x - c).abs() + (y - c).abs() <= c && !(parted && (y - c).abs() < gap / 2.0)
}

/// Hyprland's drop, `height` pixels high: a round bottom drawn up to a
/// point, with a hole of the same shape in it, and split from the point
/// down into the hole. Its width, and the shape.
fn drop(height: f64) -> (u32, impl Fn(f64, f64) -> bool) {
    let r = (height * 0.4).round();
    let width = (2.0 * r) as u32;
    let cx = r;
    let cy = height - r;
    let outer = drop_shape(cx, cy, r, 0.0);
    // The hole: the drop again, smaller, its bowl about the same middle.
    let k = 0.5;
    let inner = drop_shape(cx, cy - r * 0.1, r * k, cy - r * 0.1 - (cy - r * 0.1) * k);
    let slit = (height * 0.1).round().max(1.0);
    let inside = move |x: f64, y: f64| {
        let split = (x - cx).abs() < slit / 2.0 && y < cy;
        outer(x, y) && !inner(x, y) && !split
    };
    (width, inside)
}

/// A drop whose bowl is the circle at (cx, cy) of radius `r`, drawn up to a
/// point at (cx, top).
fn drop_shape(cx: f64, cy: f64, r: f64, top: f64) -> impl Fn(f64, f64) -> bool {
    // From the point, the lines that touch the bowl.
    let d = cy - top;
    let run = (d * d - r * r).max(0.0).sqrt();
    let slope = r / run.max(1e-9);
    let meet = top + run * run / d.max(1e-9);
    move |x, y| {
        let bowl = (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
        let cone = y >= top && y <= meet && (x - cx).abs() <= (y - top) * slope;
        bowl || cone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_bars_own_and_lands_on_whole_pixels() {
        // At the bar's 16-pixel hash: bars 4 thick, reaching 3 past.
        let m = draw("close.png", 16).unwrap();
        assert_eq!((m.width, m.height), (16, 16));
        assert!(m.alpha.iter().all(|a| *a == 0 || *a == 255), "no part pixels");
        let row: Vec<bool> = (0..16).map(|x| m.at(x, 1) == 255).collect();
        let want: Vec<bool> =
            (0..16).map(|x| (3..7).contains(&x) || (9..13).contains(&x)).collect();
        assert_eq!(row, want, "the bars' tops");
        assert_eq!(m.at(0, 4), 255, "a bar across reaches the edge");
        assert_eq!(m.at(7, 7), 0, "the middle is open");
    }

    #[test]
    fn the_marks_are_solid_and_all_as_high() {
        for name in NAMES {
            let m = draw(name, 26).unwrap();
            assert_eq!(m.height, 26, "{name}");
            let full = m.alpha.iter().filter(|a| **a == 255).count();
            assert!(full * 5 > m.alpha.len(), "{name} is solid, not an outline: {full}");
            assert!((m.width as f64) > 26.0 * 0.7, "{name} is about as wide as high");
        }
    }

    #[test]
    fn the_diamond_is_parted_only_until_maximized() {
        let parted = draw("maximize.png", 26).unwrap();
        let whole = draw("maximize-whole.png", 26).unwrap();
        assert_eq!(parted.at(13, 13), 0);
        assert_eq!(whole.at(13, 13), 255);
        // The band's edges are whole rows.
        assert!((0..26).all(|x| matches!(parted.at(x, 11), 0) && matches!(parted.at(x, 14), 0)));
    }

    #[test]
    fn the_drop_has_a_hole_and_is_split_at_its_point() {
        let m = draw("float.png", 26).unwrap();
        let c = m.width / 2;
        assert_eq!(m.at(c, 3), 0, "split at the top");
        assert_eq!(m.at(c, 15), 0, "a hole in the middle");
        assert_eq!(m.at(c, 24), 255, "the ring under it");
        assert_eq!(m.at(0, 0), 0);
    }

    #[test]
    fn the_marks_are_as_high_as_the_bars_hash() {
        // Font 12: AlertMark at 16, its hash at 14.
        assert_eq!(bar_hash_height(12), 14);
        assert_eq!(bar_hash_height(11), 12);
    }

    #[test]
    fn a_mark_is_a_png_the_plugin_can_read() {
        let bytes = draw("close.png", 20).unwrap().png().unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), 20);
    }
}
