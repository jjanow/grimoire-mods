//! The panels' look, in the style of the game's exploring screen (s64, the user: "make them look more like part of
//! the game"): the stone wall behind everything, each panel a bevelled box filled with the cracked earth like the
//! character boxes, its title on a leather plaque like their name plates, and a body surface: the earth itself
//! (party), parchment (map, notes) or a black inset like the message pane (log).
//!
//! The frame is composed at the game's own pixel size (the picture's 1024×768) and scaled by the picture's scale
//! with the same coverage filter fit-screen's default "sharp" uses, so the bars' pixels match the picture's grain.
//! Without the game's art (art.rs) the same layout is drawn in flat colours.

use crate::art::{self, Img};
use crate::draw::{self, Canvas};

/// A panel's body surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Earth,
    Parchment,
    Black,
}

// Layout at the game's pixel size.
/// The bevel's width.
const BEVEL: i32 = 5;
/// The plaque: from the bevel's inside, this high.
const PLAQUE_H: i32 = 18;
/// The body's inset from the panel's sides and bottom; its top below the plaque.
const BODY_SIDE: i32 = 8;
const BODY_TOP: i32 = BEVEL + PLAQUE_H + 4;

/// The bevel's bands from the outside in: lit edge (top, left) and shaded edge (bottom, right). The lit colours
/// are the character boxes' (rig screenshot, s64); the shaded ones a darker take on them.
const LIT: [u32; 5] = [0xA2_969A, 0x8E_8E8E, 0x69_6969, 0x69_6969, 0x59_5959];
const SHADE: [u32; 5] = [0x28_201E, 0x34_2C28, 0x40_3A38, 0x4A_4646, 0x50_5050];
/// Hover: the lit bands warm to gold.
const LIT_HOVER: [u32; 5] = [0xF0_D070, 0xD8_B050, 0xB0_8C38, 0x90_7028, 0x70_5418];
/// The plaque's top highlight and bottom edge (the name plates').
const PLAQUE_TOP: u32 = 0x65_4520;
const PLAQUE_BOTTOM: u32 = 0x14_1400;
/// The inset's dark rim and its lit lower-right edge.
const INSET_RIM: u32 = 0x14_0E06;
const INSET_LIT: u32 = 0x78_6038;

/// Flat stand-ins without the art.
const FLAT_WALL: u32 = 0x3A_3020;
const FLAT_EARTH: u32 = 0x2E_2618;
const FLAT_LEATHER: u32 = 0x5A_1E0C;
const FLAT_PARCH: u32 = 0xD8_C4A0;

/// Title text: the name plates' colour.
pub const TITLE: u32 = 0xB6_CADB;

/// The picture's scale: client pixels per game pixel.
pub fn scale(dh: i32) -> f64 {
    f64::from(dh.max(1)) / 768.0
}

fn px(v: i32, s: f64) -> i32 {
    (f64::from(v) * s).round() as i32
}

/// The body's rectangle in a panel `w`×`h` (client pixels): (x, y, w, h).
pub fn body(w: i32, h: i32, s: f64) -> (i32, i32, i32, i32) {
    let (x0, y0) = (px(BODY_SIDE, s), px(BODY_TOP, s));
    let (x1, y1) = (w - px(BODY_SIDE, s), h - px(BODY_SIDE, s));
    (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

/// The plaque's text box (client pixels): (x, y, w, h).
pub fn plaque(w: i32, s: f64) -> (i32, i32, i32, i32) {
    let (x0, y0) = (px(BEVEL + 3, s), px(BEVEL, s));
    (x0, y0, w - 2 * x0, px(PLAQUE_H, s))
}

/// The bar's stone wall, `w`×`h` client pixels, for a bar whose right edge (`left`) or left edge touches the
/// picture: the wall continues the exploring screen's (its tile lies at game (0, -1), rig s64).
pub fn wall(w: i32, h: i32, s: f64, left: bool) -> Vec<u32> {
    let Some(a) = art::get() else {
        return vec![FLAT_WALL; (w.max(0) * h.max(0)) as usize];
    };
    // In game pixels, where the bar's left edge lies relative to the tile grid.
    let gx = if left { -f64::from(w) / s } else { 1024.0 };
    draw::scale(&a.wall, s, gx, 1.0, w, h, true).px
}

/// A panel's frame and surface, `w`×`h` client pixels (title text not included).
pub fn chrome(w: i32, h: i32, s: f64, hover: bool, surface: Surface) -> Img {
    let (w1, h1) = (
        (f64::from(w) / s).ceil() as i32,
        (f64::from(h) / s).ceil() as i32,
    );
    let art = art::get();
    let mut c = Canvas::new(w1, h1, FLAT_EARTH);
    if let Some(a) = art {
        c.tile(&a.earth, 0, 0, w1, h1, 0, 0);
    }
    // Bevel.
    let lit = if hover { LIT_HOVER } else { LIT };
    for i in 0..BEVEL {
        let (x0, y0, x1, y1) = (i, i, w1 - 1 - i, h1 - 1 - i);
        c.fill(x0, y0, x1 - x0 + 1, 1, lit[i as usize]);
        c.fill(x0, y0, 1, y1 - y0 + 1, lit[i as usize]);
        c.fill(x0 + 1, y1, x1 - x0, 1, SHADE[i as usize]);
        c.fill(x1, y0 + 1, 1, y1 - y0, SHADE[i as usize]);
    }
    // Plaque.
    let (px0, py0, pw) = (BEVEL, BEVEL, w1 - 2 * BEVEL);
    match art {
        Some(a) => c.tile(&a.leather, px0, py0, pw, PLAQUE_H, px0, py0),
        None => c.fill(px0, py0, pw, PLAQUE_H, FLAT_LEATHER),
    }
    c.fill(px0, py0, pw, 1, PLAQUE_TOP);
    c.fill(px0, py0 + PLAQUE_H - 1, pw, 1, PLAQUE_BOTTOM);
    // Surface.
    let (bx, by) = (BODY_SIDE - 2, BODY_TOP - 2);
    let (bw, bh) = (w1 - 2 * bx, h1 - BODY_SIDE + 2 - by);
    match surface {
        Surface::Earth => {}
        Surface::Parchment => {
            match art {
                // The parchment's middle (its edges are torn), centred; scaled up when the body is larger.
                Some(a) => {
                    let p = parchment(&a.parch, bw, bh);
                    c.tile(&p, bx, by, bw, bh, bx, by);
                }
                None => c.fill(bx, by, bw, bh, FLAT_PARCH),
            }
            inset(&mut c, bx, by, bw, bh);
        }
        Surface::Black => {
            c.fill(bx, by, bw, bh, 0);
            inset(&mut c, bx, by, bw, bh);
        }
    }
    draw::scale(&c.into_img(), s, 0.0, 0.0, w, h, false)
}

/// A stat bar like the character boxes': a black track, filled `fill` of `w` with the game's gradient for stat
/// `j` (0 hit points, 1 spirit, 2 vitality, 3 magic), grey when `alive` is false.
#[allow(clippy::too_many_arguments)]
pub fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, j: usize, fill: i32, alive: bool) {
    const FLAT: [u32; 4] = [0xC0_2010, 0xE0_7010, 0x10_B020, 0xC0_10C0];
    c.fill(x, y, w, h, 0);
    let inner = h - 2;
    let fw = fill.min(w - 2);
    if inner <= 0 || fw <= 0 {
        return;
    }
    for r in 0..inner {
        let col = match art::get() {
            // The band's six gradient rows (1..6) over the bar's height.
            Some(a) => a.bars.at(20, j as i32 * 8 + 1 + r * 6 / inner),
            None => FLAT[j & 3],
        };
        let col = if alive {
            col
        } else {
            let (r8, g8, b8) = (col >> 16 & 0xFF, col >> 8 & 0xFF, col & 0xFF);
            let l = (r8 * 3 + g8 * 6 + b8) / 10 / 2 + 20;
            l << 16 | l << 8 | l
        };
        c.fill(x + 1, y + 1 + r, fw, 1, col);
    }
}

/// Parchment for a body `w`×`h` (game pixels): the picture's middle, scaled up to cover a larger body, its stains
/// and creases calmed a third towards its mean colour so the map's cells and the text stand out.
fn parchment(src: &Img, w: i32, h: i32) -> Img {
    const MEAN: u32 = 0xDA_C8A1;
    // Only the sheet inside its torn, darkened edges (GUI072: about 52 px at the sides, 48 at top and bottom,
    // measured by brightness). A body close to the picture's shape (bars 448 px wide with `scale = "integer"` at
    // 1920x1080, s70 rig) otherwise showed the dark top edge, and the notes' first line sat on it unreadable.
    let (mx, my) = (52.min(src.w / 4), 48.min(src.h / 4));
    let (mw, mh) = (f64::from(src.w - 2 * mx), f64::from(src.h - 2 * my));
    let k = (f64::from(w) / mw).max(f64::from(h) / mh).max(1.0);
    let (ox, oy) = (
        f64::from(mx) + (mw * k - f64::from(w)) / 2.0 / k,
        f64::from(my) + (mh * k - f64::from(h)) / 2.0 / k,
    );
    let mut p = draw::scale(src, k, ox, oy, w.max(1), h.max(1), false);
    for c in &mut p.px {
        *c = draw::mix(*c, MEAN, 85);
    }
    p
}

/// A sunk rectangle's rim: dark all round, lit along the bottom and right inside it.
fn inset(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    c.rect(x, y, w, h, 1, INSET_RIM);
    c.fill(x + 1, y + h - 2, w - 2, 1, INSET_LIT);
    c.fill(x + w - 2, y + 1, 1, h - 2, INSET_LIT);
}

/// Text sizes when the game's fonts are used: (title, body). The title is INFOFONT (bold) at the picture's scale;
/// the body DATA (the name plates' font) at the picture's scale where a line of the body still holds about 30
/// characters, smaller in narrow bars (1920×1080 and 3840×2160: 170 game pixels), but never below 0.72 of the
/// picture's scale (the font's own size at 1920×1080) nor below the font's own size.
pub fn text_sizes(s: f64, body_w: i32) -> (i32, i32) {
    let fit = f64::from(body_w) / (30.0 * 8.0);
    let kb = s.min(fit.max(s * 0.72)).max(1.0);
    ((17.0 * s).round() as i32, (15.0 * kb).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        // 3440×1440: picture scale 1.875, body ~700 px wide: both at the picture's scale.
        assert_eq!(text_sizes(1.875, 700), (32, 28));
        // 1920×1080: 1.406, body ~205 px: the body at the font's own size.
        assert_eq!(text_sizes(1.40625, 205), (24, 15));
        // 3840×2160: 2.8125, body ~420 px.
        assert_eq!(text_sizes(2.8125, 420), (48, 30));
    }

    #[test]
    fn body_inside_the_panel() {
        let (x, y, w, h) = body(730, 697, 1.875);
        assert_eq!((x, y), (15, 51));
        assert_eq!((x + w, y + h), (715, 682));
        let (tx, ty, tw, th) = plaque(730, 1.875);
        assert!(ty + th <= y && tx + tw <= 730 && th == 34);
    }

    #[test]
    fn chrome_has_the_size_asked() {
        let c = chrome(240, 500, 1.40625, false, Surface::Black);
        assert_eq!((c.w, c.h, c.px.len()), (240, 500, 240 * 500));
        assert_eq!(wall(240, 100, 1.40625, true).len(), 24000);
    }
}
