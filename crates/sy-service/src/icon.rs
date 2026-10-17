//! The tray icon, drawn here: a dot in the status color with a white glyph, so each level has its
//! own shape as well as its color (D84). The colors are Unicron's status hues (`--g-hue-*`) at a
//! lightness that holds 3:1 against both light and dark menu bars.

use crate::status::Level;

/// Pixels per side. Menu bars scale it down.
pub const SIZE: u32 = 32;

/// sRGB for each level: oklch(0.64 0.17 25), (0.64 0.15 55), (0.61 0.15 150), (0.64 0.02 260).
fn color(level: Level) -> [u8; 3] {
    match level {
        Level::Critical => [225, 89, 85],
        Level::Warnings => [207, 111, 25],
        Level::Good => [42, 155, 79],
        Level::Locked | Level::Unreachable => [133, 141, 153],
    }
}

/// The icon as RGBA bytes, `SIZE` × `SIZE`.
pub fn rgba(level: Level) -> Vec<u8> {
    let [r, g, b] = color(level);
    let c = (SIZE as f32 - 1.0) / 2.0;
    let radius = SIZE as f32 / 2.0 - 1.0;
    let mut out = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32, y as f32);
            let d = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
            // Antialiased disc edge.
            let cover = (radius + 0.5 - d).clamp(0.0, 1.0);
            let ring = level == Level::Unreachable;
            let inside = if ring {
                // An outline only: the service can't reach the workspace.
                cover * (d - (radius - 3.0)).clamp(0.0, 1.0)
            } else {
                cover
            };
            let glyph = !ring && glyph(level, fx - c, fy - c);
            let px = if glyph { [255, 255, 255] } else { [r, g, b] };
            out.extend_from_slice(&[px[0], px[1], px[2], (inside * 255.0).round() as u8]);
        }
    }
    out
}

/// White marks inside the dot: a tick (good), a bar (warnings), "!" (critical), a square (locked).
fn glyph(level: Level, x: f32, y: f32) -> bool {
    match level {
        Level::Good => {
            // A tick: two strokes.
            let a = (y - (x * 0.9 + 2.0)).abs() < 1.6 && (-6.0..=0.5).contains(&x);
            let b = (y - (-x * 1.4 + 2.5)).abs() < 1.8 && (0.0..=7.0).contains(&x);
            a || b
        }
        Level::Warnings => x.abs() <= 7.0 && y.abs() <= 1.6,
        Level::Critical => {
            x.abs() <= 1.8 && ((-8.0..=2.5).contains(&y) || (5.0..=8.0).contains(&y))
        }
        Level::Locked => {
            x.abs() <= 5.0 && (-1.0..=7.0).contains(&y)
                || ((x.abs() - 3.5).abs() <= 1.2 && (-6.0..=-1.0).contains(&y))
                || (x.abs() <= 3.5 && (-7.0..=-5.5).contains(&y))
        }
        Level::Unreachable => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_has_its_own_shape() {
        let levels = [
            Level::Good,
            Level::Warnings,
            Level::Critical,
            Level::Locked,
            Level::Unreachable,
        ];
        // The alpha and white-glyph pattern, without color, differs for every level.
        let shapes: Vec<Vec<(u8, bool)>> = levels
            .iter()
            .map(|l| {
                rgba(*l)
                    .chunks(4)
                    .map(|p| (p[3], p[0] == 255 && p[1] == 255))
                    .collect()
            })
            .collect();
        for i in 0..shapes.len() {
            for j in i + 1..shapes.len() {
                assert_ne!(shapes[i], shapes[j], "{:?} and {:?}", levels[i], levels[j]);
            }
        }
        assert_eq!(rgba(Level::Good).len(), (SIZE * SIZE * 4) as usize);
    }
}
