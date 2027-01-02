//! The tray icon, drawn here (tray design, approved 2026-11-28, board Icon). A plain mark in the
//! menu bar's own color: a rounded square with a node inside. A dot only when something waits for
//! you, in the worst item's color; never a count. Locked swaps the node for a small lock; stopped
//! is the hollow mark. Each state has its own shape as well as its color (D84).
//!
//! With no dot the icon is a template image ([`template`]): the system draws it in the menu bar's
//! color, light or dark. A template can't carry color, so with a dot the mark is drawn in a gray
//! that holds on both kinds of menu bar, and the dot keeps its color.

use crate::status::Level;

/// Pixels per side. Menu bars scale it down.
pub const SIZE: u32 = 32;

/// The mark when the system can't tint it: a gray readable on light and dark menu bars.
const MARK: [u8; 3] = [142, 142, 147];
/// Template images are black with alpha; the system tints them.
const TEMPLATE: [u8; 3] = [0, 0, 0];
/// Unicron's status colors for the dot: urgent red, "needs you" purple (`needs-you-fill`, the same
/// on light and dark).
const URGENT: [u8; 3] = [229, 72, 77];
const REVIEW: [u8; 3] = [142, 78, 198];

/// The dot's color, if this level has one.
fn dot(level: Level) -> Option<[u8; 3]> {
    match level {
        Level::Critical => Some(URGENT),
        Level::Warnings => Some(REVIEW),
        Level::Good | Level::Locked | Level::Unreachable => None,
    }
}

/// Whether the icon is a template (drawn by the system in the menu bar's color): only without a dot.
pub fn template(level: Level) -> bool {
    dot(level).is_none()
}

/// Signed distance to a rounded square of half-size `b` and corner radius `r`, centred at 0.
fn rounded(x: f32, y: f32, b: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - b + r, y.abs() - b + r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// How much of the mark covers the pixel at (x, y), from the centre, 0 to 1.
fn mark(level: Level, x: f32, y: f32) -> f32 {
    // The square's outline: 26 px across, 6 px corners, a 3 px line.
    let edge = (1.5 + 0.5 - rounded(x, y, 13.0, 6.0).abs()).clamp(0.0, 1.0);
    let inner = match level {
        // Stopped: the hollow mark.
        Level::Unreachable => 0.0,
        Level::Locked => {
            let body = x.abs() <= 5.0 && (-1.0..=5.5).contains(&y);
            let shackle = ((x.abs() - 3.0).abs() <= 1.1 && (-5.5..=-1.0).contains(&y))
                || (x.abs() <= 3.0 && (-6.5..=-5.0).contains(&y));
            if body || shackle { 1.0 } else { 0.0 }
        }
        // The node.
        _ => (4.5 + 0.5 - (x * x + y * y).sqrt()).clamp(0.0, 1.0),
    };
    edge.max(inner)
}

/// The icon as RGBA bytes, `SIZE` × `SIZE`.
pub fn rgba(level: Level) -> Vec<u8> {
    let c = (SIZE as f32 - 1.0) / 2.0;
    let color = dot(level);
    let ink = if color.is_some() { MARK } else { TEMPLATE };
    // The dot sits on the top-right corner, with a clear ring so it reads against the mark.
    let (dx, dy, dr, gap) = (24.5_f32, 7.5_f32, 6.0_f32, 2.0_f32);
    let mut out = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32, y as f32);
            let mut px = ink;
            let mut alpha = mark(level, fx - c, fy - c);
            if let Some(dc) = color {
                let d = ((fx - dx).powi(2) + (fy - dy).powi(2)).sqrt();
                let cover = (dr + 0.5 - d).clamp(0.0, 1.0);
                // Clear the ring around the dot, then lay the dot on top.
                alpha *= (d - (dr + gap) + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    px = dc;
                    alpha = alpha.max(cover);
                }
            }
            out.extend_from_slice(&[px[0], px[1], px[2], (alpha * 255.0).round() as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: [Level; 5] = [
        Level::Good,
        Level::Warnings,
        Level::Critical,
        Level::Locked,
        Level::Unreachable,
    ];

    #[test]
    fn each_level_has_its_own_look() {
        let looks: Vec<Vec<u8>> = LEVELS.iter().map(|l| rgba(*l)).collect();
        for i in 0..looks.len() {
            for j in i + 1..looks.len() {
                assert_ne!(looks[i], looks[j], "{:?} and {:?}", LEVELS[i], LEVELS[j]);
            }
        }
        assert_eq!(rgba(Level::Good).len(), (SIZE * SIZE * 4) as usize);
    }

    #[test]
    fn a_dot_only_when_something_waits_and_never_on_a_template() {
        let colored = |l: Level| {
            rgba(l)
                .chunks(4)
                .any(|p| p[3] > 0 && (p[0] != p[1] || p[1] != p[2]))
        };
        for l in LEVELS {
            assert_eq!(colored(l), !template(l), "{l:?}");
        }
        // A template is black with alpha only, so the system can tint it.
        assert!(rgba(Level::Good).chunks(4).all(|p| p[..3] == [0, 0, 0]));
    }

    #[test]
    fn stopped_is_the_hollow_mark() {
        let at = |l: Level| rgba(l)[((SIZE / 2 * SIZE + SIZE / 2) * 4 + 3) as usize];
        assert_eq!(at(Level::Unreachable), 0);
        assert!(at(Level::Good) > 0);
    }
}
