//! Window pieces drawn at any scale: sprites (pictures with clear pixels) scaled with the same coverage filter as
//! everything else, nine-slice frames and buttons cut from the game's own pictures, tiled textures and bevels.
//! Scaled pieces are kept per piece and scale (per thread), so a repaint only copies pixels.

use crate::art::{Img, Sprite};
use crate::draw::{self, Canvas, mix};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// `sp` scaled by `s` (picture and mask with the same filter).
pub fn scale_sprite(sp: &Sprite, s: f64) -> Sprite {
    let (dw, dh) = (
        (f64::from(sp.img.w) * s).round().max(1.0) as i32,
        (f64::from(sp.img.h) * s).round().max(1.0) as i32,
    );
    // Clear pixels carry palette entry 0 (black) into the blend at the edges: a faint dark rim, like the game's
    // own outlines.
    let img = draw::scale(&sp.img, s, 0.0, 0.0, dw, dh, false);
    let (m, mw, mh) = draw::scale_mask(&sp.mask, sp.img.w, sp.img.h, s);
    let mut mask = vec![0u8; (dw * dh) as usize];
    for y in 0..dh.min(mh) {
        for x in 0..dw.min(mw) {
            mask[(y * dw + x) as usize] = m[(y * mw + x) as usize];
        }
    }
    Sprite { img, mask }
}

thread_local! {
    static SCALED: RefCell<HashMap<(usize, i64), Rc<Sprite>>> = RefCell::new(HashMap::new());
    static TILES: RefCell<HashMap<(usize, i64), Rc<Img>>> = RefCell::new(HashMap::new());
}

fn key(s: f64) -> i64 {
    (s * 4096.0).round() as i64
}

/// `sp` at scale `s`, made once and kept (the piece is a `'static` of the kit, keyed by its address).
pub fn scaled(sp: &'static Sprite, s: f64) -> Rc<Sprite> {
    if (s - 1.0).abs() < 1e-9 {
        // Unscaled pieces are used as they are; still one Rc per call is cheap next to a copy.
        return SCALED.with(|c| {
            c.borrow_mut()
                .entry((sp as *const Sprite as usize, key(1.0)))
                .or_insert_with(|| Rc::new(sp.clone()))
                .clone()
        });
    }
    SCALED.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 64 {
            c.clear();
        }
        c.entry((sp as *const Sprite as usize, key(s)))
            .or_insert_with(|| Rc::new(scale_sprite(sp, s)))
            .clone()
    })
}

/// A texture at scale `s`, one whole tile (repeats seamlessly).
pub fn tile_at(t: &'static Img, s: f64) -> Rc<Img> {
    TILES.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 16 {
            c.clear();
        }
        c.entry((t as *const Img as usize, key(s)))
            .or_insert_with(|| {
                let (w, h) = (
                    (f64::from(t.w) * s).round().max(1.0) as i32,
                    (f64::from(t.h) * s).round().max(1.0) as i32,
                );
                // Exactly w/t.w so the scaled tile repeats without a seam.
                Rc::new(draw::scale(
                    t,
                    f64::from(w) / f64::from(t.w),
                    0.0,
                    0.0,
                    w,
                    h,
                    true,
                ))
            })
            .clone()
    })
}

/// Copies part (sx, sy, sw, sh) of `sp` to (dx, dy), blended by its mask, clipped to `clip` (x0, y0, x1, y1).
#[allow(clippy::too_many_arguments)]
pub fn blit_part(
    c: &mut Canvas,
    sp: &Sprite,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    dx: i32,
    dy: i32,
    clip: (i32, i32, i32, i32),
) {
    let (x0, y0) = (dx.max(clip.0).max(0), dy.max(clip.1).max(0));
    let (x1, y1) = (
        (dx + sw).min(clip.2).min(c.w),
        (dy + sh).min(clip.3).min(c.h),
    );
    for y in y0..y1 {
        let srow = ((sy + y - dy) * sp.img.w) as usize;
        let drow = (y * c.w) as usize;
        for x in x0..x1 {
            let si = srow + (sx + x - dx) as usize;
            let a = u32::from(sp.mask[si]);
            if a == 0 {
                continue;
            }
            let p = &mut c.px[drow + x as usize];
            *p = if a >= 255 {
                sp.img.px[si]
            } else {
                mix(*p, sp.img.px[si], a + (a >> 7))
            };
        }
    }
}

/// The whole of `sp` at (x, y).
pub fn blit(c: &mut Canvas, sp: &Sprite, x: i32, y: i32) {
    let all = (i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    blit_part(c, sp, 0, 0, sp.img.w, sp.img.h, x, y, all);
}

/// A nine-slice of `sp` (already at its drawing scale) over the rectangle: corners `b` pixels square copied,
/// the edges between them repeated, the middle repeated too when `middle` (else left as it is). `seg` > 0 repeats
/// only the first `seg` pixels of each edge after the corner (for pieces with an ornament mid-edge).
#[allow(clippy::too_many_arguments)]
pub fn nine(
    c: &mut Canvas,
    sp: &Sprite,
    b: i32,
    seg: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    middle: bool,
) {
    let (sw, sh) = (sp.img.w, sp.img.h);
    let b = b.min(sw / 2).min(sh / 2).min(w / 2).min(h / 2).max(0);
    let (mut mw, mut mh) = (sw - 2 * b, sh - 2 * b);
    if seg > 0 {
        (mw, mh) = (mw.min(seg), mh.min(seg));
    }
    if w <= 0 || h <= 0 || mw <= 0 || mh <= 0 {
        return;
    }
    // Repeats the source part (sx, sy, pw, ph) over the destination part (dx, dy, dw, dh).
    let fill =
        |c: &mut Canvas, sx: i32, sy: i32, pw: i32, ph: i32, dx: i32, dy: i32, dw: i32, dh: i32| {
            let clip = (dx, dy, dx + dw, dy + dh);
            let mut ty = dy;
            while ty < dy + dh {
                let mut tx = dx;
                while tx < dx + dw {
                    blit_part(c, sp, sx, sy, pw, ph, tx, ty, clip);
                    tx += pw;
                }
                ty += ph;
            }
        };
    let (ix, iy, iw, ih) = (x + b, y + b, w - 2 * b, h - 2 * b);
    // Corners.
    fill(c, 0, 0, b, b, x, y, b, b);
    fill(c, sw - b, 0, b, b, x + w - b, y, b, b);
    fill(c, 0, sh - b, b, b, x, y + h - b, b, b);
    fill(c, sw - b, sh - b, b, b, x + w - b, y + h - b, b, b);
    // Edges.
    fill(c, b, 0, mw, b, ix, y, iw, b);
    fill(c, b, sh - b, mw, b, ix, y + h - b, iw, b);
    fill(c, 0, b, b, mh, x, iy, b, ih);
    fill(c, sw - b, b, b, mh, x + w - b, iy, b, ih);
    if middle {
        fill(c, b, b, mw, mh, ix, iy, iw, ih);
    }
}

/// A raised (or, `sunk`, a sunk) bevel `t` pixels wide inside the rectangle: the lit side blended towards white
/// by `lit`/256, the shaded side towards black by `shade`/256.
#[allow(clippy::too_many_arguments)]
pub fn bevel(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    t: i32,
    sunk: bool,
    lit: u32,
    shade: u32,
) {
    let (top, bottom) = if sunk {
        ((0u32, shade), (0xFF_FFFFu32, lit))
    } else {
        ((0xFF_FFFFu32, lit), (0u32, shade))
    };
    for i in 0..t {
        c.tint(x + i, y + i, w - 2 * i, 1, top.0, top.1);
        c.tint(x + i, y + i + 1, 1, h - 2 * i - 1, top.0, top.1);
        c.tint(
            x + i + 1,
            y + h - 1 - i,
            w - 2 * i - 1,
            1,
            bottom.0,
            bottom.1,
        );
        c.tint(
            x + w - 1 - i,
            y + i + 1,
            1,
            h - 2 * i - 2,
            bottom.0,
            bottom.1,
        );
    }
}

/// The game's window border (docs/re/panel-art.md, 0x4E36F0) over the rectangle, its pieces at scale `s`: the
/// horizontal edge repeated along the top and bottom from the left end, the vertical edge down both sides from
/// the top, a corner piece over each corner and, when `top_gem`, one centred on the top edge. The inside is left
/// as it is (the game fills it with the set's earth first; callers draw their ground).
#[allow(clippy::too_many_arguments)]
pub fn chain_frame(
    c: &mut Canvas,
    ch: &'static crate::chain::Chain,
    s: f64,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    top_gem: bool,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let (he, ve, co) = (scaled(&ch.h, s), scaled(&ch.v, s), scaled(&ch.corner, s));
    let clip = (x, y, x + w, y + h);
    let (hw, hh) = (he.img.w.max(1), he.img.h);
    let (vw, vh) = (ve.img.w, ve.img.h.max(1));
    let mut tx = x;
    while tx < x + w {
        blit_part(c, &he, 0, 0, hw, hh, tx, y, clip);
        blit_part(c, &he, 0, 0, hw, hh, tx, y + h - hh, clip);
        tx += hw;
    }
    let mut ty = y;
    while ty < y + h {
        blit_part(c, &ve, 0, 0, vw, vh, x, ty, clip);
        blit_part(c, &ve, 0, 0, vw, vh, x + w - vw, ty, clip);
        ty += vh;
    }
    let (cw, chh) = (co.img.w, co.img.h);
    for (cx, cy) in [
        (x, y),
        (x + w - cw, y),
        (x, y + h - chh),
        (x + w - cw, y + h - chh),
    ] {
        blit_part(c, &co, 0, 0, cw, chh, cx, cy, clip);
    }
    if top_gem {
        blit_part(c, &co, 0, 0, cw, chh, x + w / 2 - cw / 2, y, clip);
    }
}

/// The view trim's dragons beside the rectangle's inner left and right edges, scaled together so they stand
/// `h` pixels tall (never stretched one way only), clipped to the rectangle.
pub fn dragons(c: &mut Canvas, ch: &'static crate::chain::Chain, x: i32, y: i32, w: i32, h: i32) {
    let Some((l, r)) = &ch.dragons else {
        return;
    };
    if h <= 0 || w <= 0 {
        return;
    }
    let k = f64::from(h) / f64::from(l.img.h);
    let (l, r) = (scaled(l, k), scaled(r, k));
    let clip = (x, y, x + w, y + h);
    blit_part(c, &l, 0, 0, l.img.w, l.img.h, x, y, clip);
    blit_part(c, &r, 0, 0, r.img.w, r.img.h, x + w - r.img.w, y, clip);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(w: i32, h: i32) -> Sprite {
        let px = (0..w * h).map(|i| i as u32).collect();
        let mut mask = vec![255u8; (w * h) as usize];
        mask[0] = 0;
        Sprite {
            img: Img { w, h, px },
            mask,
        }
    }

    #[test]
    fn nine_slice_keeps_corners_and_repeats_edges() {
        let s = sp(6, 6);
        let mut c = Canvas::new(10, 8, 0xABCDEF);
        nine(&mut c, &s, 2, 0, 0, 0, 10, 8, true);
        // (0, 0) is clear in the source: the background stays.
        assert_eq!(c.px[0], 0xABCDEF);
        // The other corners as in the source.
        assert_eq!(c.px[9], 5);
        assert_eq!(c.px[7 * 10], 30);
        assert_eq!(c.px[7 * 10 + 9], 35);
        // The top edge repeats source columns 2..4.
        assert_eq!(c.px[2], 2);
        assert_eq!(c.px[4], 2);
        assert_eq!(c.px[5], 3);
    }

    #[test]
    fn blit_blends_by_mask_and_clips() {
        let mut s = sp(2, 1);
        s.mask = vec![0, 128];
        s.img.px = vec![0xFFFFFF, 0xFFFFFF];
        let mut c = Canvas::new(3, 1, 0);
        blit(&mut c, &s, 2, 0);
        assert_eq!(c.px[2], 0);
        blit(&mut c, &s, 0, 0);
        assert_eq!(c.px[0], 0);
        assert!((0x7F..=0x81).contains(&(c.px[1] & 0xFF)));
    }

    #[test]
    fn scaled_sprite_sizes() {
        let s = scale_sprite(&sp(10, 4), 1.5);
        assert_eq!((s.img.w, s.img.h, s.mask.len()), (15, 6, 90));
    }
}
