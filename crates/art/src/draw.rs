//! Drawing a panel into its own pixels (0x00RRGGBB, top row first): flat fills and frames in plain code, pictures
//! scaled as fit-screen's default "sharp" filter scales the game's picture (each source pixel a block, its edges
//! blended by coverage), text in the game's own bitmap fonts (art.rs) scaled the same way. Without the game's art,
//! text goes through GDI (Windows builds; host builds then draw no text and measure it roughly).
//!
//! Speed (s61: a flush of four placeholder panels took 13–16 ms, the text path making a DIB section and a font per
//! paint): the memory DC, its DIB section and the fonts are made once per thread and kept; text is drawn only into
//! the rectangle the lines cover (copied into the DIB and back), not the whole panel.

#![allow(dead_code)] // a small toolkit: not every helper is used by every panel

pub use crate::art::{Face, Img};

/// Pixels of a panel `w`×`h`.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// A piece of text in the box (x, y, w, h): `w` 0 = to the canvas's right edge less x, `h` 0 = one line
/// (1.5 × size). One line with an ellipsis when it does not fit, or word-wrapped (`wrap`) within the box.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    pub face: Option<Face>,
    pub shadow: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub size: i32,
    pub bold: bool,
    pub color: u32,
    pub align: Align,
    pub wrap: bool,
    pub s: &'a str,
}

impl<'a> Text<'a> {
    pub fn new(x: i32, y: i32, size: i32, color: u32, s: &'a str) -> Text<'a> {
        Text {
            face: None,
            shadow: false,
            x,
            y,
            w: 0,
            h: 0,
            size,
            bold: false,
            color,
            align: Align::Left,
            wrap: false,
            s,
        }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    /// The Quest Notes' handwriting (game fonts only).
    pub fn parch(mut self) -> Self {
        self.face = Some(Face::Parch);
        self
    }
    /// A shadow a pixel down and right, dark (light under dark text; game fonts only).
    pub fn shadow(mut self) -> Self {
        self.shadow = true;
        self
    }
    pub fn width(mut self, w: i32) -> Self {
        self.w = w;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    /// Word-wrapped inside a box `h` high (lines that don't fit are cut).
    pub fn wrap(mut self, h: i32) -> Self {
        self.wrap = true;
        self.h = h;
        self
    }

    /// The box the text is drawn in, clipped to a canvas `cw`×`ch`: (x, y, w, h).
    fn rect(&self, cw: i32, ch: i32) -> (i32, i32, i32, i32) {
        let w = if self.w > 0 { self.w } else { cw - self.x };
        let h = if self.h > 0 {
            self.h
        } else {
            self.size * 3 / 2
        };
        let (x0, y0) = (self.x.max(0), self.y.max(0));
        let (x1, y1) = ((self.x + w).min(cw), (self.y + h).min(ch));
        (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
}

impl Canvas {
    pub fn new(w: i32, h: i32, bg: u32) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![bg; (w.max(0) * h.max(0)) as usize],
        }
    }

    /// Fills the rectangle (clipped).
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        for yy in y0..y1 {
            let o = (yy * self.w) as usize;
            self.px[o + x0 as usize..o + x1.max(x0) as usize].fill(c);
        }
    }

    /// An outline `t` pixels thick around the rectangle (inside it).
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: u32) {
        self.fill(x, y, w, t, c);
        self.fill(x, y + h - t, w, t, c);
        self.fill(x, y, t, h, c);
        self.fill(x + w - t, y, t, h, c);
    }

    /// A frame `t` pixels thick along the edges.
    pub fn frame(&mut self, t: i32, c: u32) {
        let (w, h) = (self.w, self.h);
        self.rect(0, 0, w, h, t, c);
    }

    /// Copies `src` (`sw` wide, top row first) to (x, y), clipped.
    pub fn blit(&mut self, x: i32, y: i32, sw: i32, src: &[u32]) {
        if sw <= 0 {
            return;
        }
        let sh = src.len() as i32 / sw;
        for row in 0..sh {
            let yy = y + row;
            if yy < 0 || yy >= self.h {
                continue;
            }
            let (x0, x1) = (x.max(0), (x + sw).min(self.w));
            if x1 <= x0 {
                return;
            }
            let s = (row * sw + x0 - x) as usize;
            let d = (yy * self.w + x0) as usize;
            let n = (x1 - x0) as usize;
            self.px[d..d + n].copy_from_slice(&src[s..s + n]);
        }
    }

    /// Draws the texts (on the canvas's current pixels; the background shows through).
    pub fn text(&mut self, items: &[Text]) {
        if game_text() {
            for t in items {
                if game_font_has(t.s) {
                    gfont::text(self, t);
                } else {
                    gdi::text(self, std::slice::from_ref(t));
                }
            }
        } else {
            gdi::text(self, items);
        }
    }

    /// Copies `img` to (x, y), clipped.
    pub fn put(&mut self, img: &Img, x: i32, y: i32) {
        self.blit(x, y, img.w, &img.px);
    }

    /// Repeats `t` over the rectangle, the tile's origin at (ox, oy).
    #[allow(clippy::too_many_arguments)]
    pub fn tile(&mut self, t: &Img, x: i32, y: i32, w: i32, h: i32, ox: i32, oy: i32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        for yy in y0..y1 {
            let ty = (yy - oy).rem_euclid(t.h);
            let row = &t.px[(ty * t.w) as usize..((ty + 1) * t.w) as usize];
            let o = (yy * self.w) as usize;
            // Runs of the tile's row, copied whole (s100: per-pixel indexing was most of a bar's repaint).
            let mut xx = x0;
            let mut tx = (x0 - ox).rem_euclid(t.w);
            while xx < x1 {
                let n = (t.w - tx).min(x1 - xx);
                let d = o + xx as usize;
                self.px[d..d + n as usize].copy_from_slice(&row[tx as usize..(tx + n) as usize]);
                xx += n;
                tx = 0;
            }
        }
    }

    /// Blends `c` over the rectangle at `a`/256.
    pub fn tint(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        for yy in y0..y1 {
            let o = (yy * self.w) as usize;
            for p in &mut self.px[o + x0 as usize..o + x1.max(x0) as usize] {
                *p = mix(*p, c, a);
            }
        }
    }

    pub fn into_img(self) -> Img {
        Img {
            w: self.w,
            h: self.h,
            px: self.px,
        }
    }
}

/// `a` mixed towards `b` by `t`/256.
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let t = t.min(256);
    let mut out = 0;
    for sh in [0, 8, 16] {
        let (x, y) = ((a >> sh) & 0xFF, (b >> sh) & 0xFF);
        out |= ((x * (256 - t) + y * t) >> 8) << sh;
    }
    out
}

/// For each of `dn` destination pixels at scale `s` (destination pixel d covers source [(d + o) / s, (d + 1 + o) / s)),
/// the source pixels it covers and their weights (summing to 256). `wrap`: source indexes repeat (a tile); else
/// clamped to the edge.
fn weights(sn: i32, dn: i32, s: f64, o: f64, wrap: bool) -> Vec<Vec<(i32, u32)>> {
    (0..dn)
        .map(|d| {
            let (a, b) = ((f64::from(d) + o) / s, (f64::from(d) + 1.0 + o) / s);
            let mut v: Vec<(i32, f64)> = Vec::with_capacity(3);
            let mut i = a.floor();
            while i < b {
                let cov = (b.min(i + 1.0) - a.max(i)).max(0.0);
                if cov > 0.0 {
                    let k = i as i32;
                    let k = if wrap {
                        k.rem_euclid(sn)
                    } else {
                        k.clamp(0, sn - 1)
                    };
                    v.push((k, cov));
                }
                i += 1.0;
            }
            let tot: f64 = v.iter().map(|e| e.1).sum::<f64>().max(1e-9);
            let mut out: Vec<(i32, u32)> = v
                .iter()
                .map(|&(k, c)| (k, (c / tot * 256.0).round() as u32))
                .collect();
            // Exact sum, the rounding error on the largest share.
            let sum: u32 = out.iter().map(|e| e.1).sum();
            if let Some(m) = out.iter_mut().max_by_key(|e| e.1) {
                m.1 = (m.1 + 256).saturating_sub(sum);
            }
            out
        })
        .collect()
}

/// `src` scaled by `s` to a `dw`×`dh` picture, the destination's (0, 0) at source (ox, oy)·s. `wrap`: a tile (edges
/// continue from the other side).
pub fn scale(src: &Img, s: f64, ox: f64, oy: f64, dw: i32, dh: i32, wrap: bool) -> Img {
    let wx = weights(src.w, dw, s, ox * s, wrap);
    let wy = weights(src.h, dh, s, oy * s, wrap);
    // Rows first (only the source rows used), then columns.
    let mut rows: Vec<Option<Vec<[u32; 3]>>> = vec![None; src.h as usize];
    let mut out = vec![0u32; (dw.max(0) * dh.max(0)) as usize];
    for (y, wv) in wy.iter().enumerate() {
        for &(sy, _) in wv {
            if rows[sy as usize].is_none() {
                let line = &src.px[(sy * src.w) as usize..((sy + 1) * src.w) as usize];
                rows[sy as usize] = Some(
                    wx.iter()
                        .map(|wh| {
                            let mut acc = [0u32; 3];
                            for &(sx, k) in wh {
                                let p = line[sx as usize];
                                acc[0] += (p >> 16 & 0xFF) * k;
                                acc[1] += (p >> 8 & 0xFF) * k;
                                acc[2] += (p & 0xFF) * k;
                            }
                            acc
                        })
                        .collect(),
                );
            }
        }
        for x in 0..dw as usize {
            let mut acc = [0u32; 3];
            for &(sy, k) in wv {
                let r = rows[sy as usize].as_ref().expect("filled above")[x];
                for c in 0..3 {
                    acc[c] += r[c] * k;
                }
            }
            out[y * dw as usize + x] = (acc[0] >> 16).min(255) << 16
                | (acc[1] >> 16).min(255) << 8
                | (acc[2] >> 16).min(255);
        }
    }
    Img {
        w: dw,
        h: dh,
        px: out,
    }
}

/// A coverage mask (`w`×`h` bytes) scaled by `s` the same way: (mask, width, height).
pub(crate) fn scale_mask(m: &[u8], w: i32, h: i32, s: f64) -> (Vec<u8>, i32, i32) {
    let (dw, dh) = (
        (f64::from(w) * s).ceil() as i32,
        (f64::from(h) * s).ceil() as i32,
    );
    let wx = weights(w, dw, s, 0.0, false);
    let wy = weights(h, dh, s, 0.0, false);
    let mut out = vec![0u8; (dw * dh) as usize];
    for (y, wv) in wy.iter().enumerate() {
        for (x, wh) in wx.iter().enumerate() {
            let mut acc = 0u32;
            for &(sy, ky) in wv {
                for &(sx, kx) in wh {
                    acc += u32::from(m[(sy * w + sx) as usize]) * ky * kx;
                }
            }
            out[y * dw as usize + x] = (acc >> 16).min(255) as u8;
        }
    }
    (out, dw, dh)
}

/// Text goes through the game's fonts (the art is there and not switched off).
pub fn game_text() -> bool {
    GAME_TEXT.load(std::sync::atomic::Ordering::Relaxed) && crate::art::get().is_some()
}

/// Whether the game's fonts can draw `s` (ASCII, and the few signs `Font::ascii` spells out or `Font::index` maps). Other
/// text (a translation's letters, through `grim_runtime::text::decode`) goes through GDI.
pub fn game_font_has(s: &str) -> bool {
    use crate::art::Font;
    let q = Font::index('?');
    Font::ascii(s)
        .chars()
        .all(|c| c == '?' || Font::index(c) != q)
}

/// Off: GDI text even with the art (tests of the old path).
pub static GAME_TEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Width in pixels of `s` at `size` (one line).
pub fn text_width(size: i32, bold: bool, s: &str) -> i32 {
    text_width_in(None, size, bold, s)
}

pub fn text_width_in(face: Option<Face>, size: i32, bold: bool, s: &str) -> i32 {
    if game_text() && game_font_has(s) {
        gfont::width(gfont::face(face, bold), size, s)
    } else {
        gdi::width(size, bold, s)
    }
}

/// The height glyphs at `size` are drawn (one line, without the shadow): the game's fonts never go below their own
/// cell height.
pub fn glyph_h(size: i32, bold: bool) -> i32 {
    if game_text() {
        gfont::drawn(gfont::face(None, bold), size)
    } else {
        size
    }
}

/// A shadow's colour under text of colour `col`: dark under light text, light under dark text (black text, s65).
pub fn shadow_of(col: u32) -> u32 {
    let (r, g, b) = (col >> 16 & 0xFF, col >> 8 & 0xFF, col & 0xFF);
    if (r * 3 + g * 6 + b) / 10 < 96 {
        0xC8_BCA0
    } else {
        0
    }
}

/// Height in pixels `s` takes word-wrapped to `w` at `size`.
pub fn wrapped_height(size: i32, bold: bool, w: i32, s: &str) -> i32 {
    if game_text() && game_font_has(s) {
        wrap_lines(size, bold, w, s).len() as i32 * gfont::line_h(size)
    } else {
        gdi::wrapped_height(size, bold, w, s)
    }
}

/// Splits `s` into the lines it wraps to at width `w` (word breaks; a word wider than `w` stays whole).
pub fn wrap_lines(size: i32, bold: bool, w: i32, s: &str) -> Vec<String> {
    wrap_lines_in(None, size, bold, w, s)
}

pub fn wrap_lines_in(face: Option<Face>, size: i32, bold: bool, w: i32, s: &str) -> Vec<String> {
    let text_width = |size, bold, s: &str| text_width_in(face, size, bold, s);
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let cand = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && text_width(size, bold, &cand) > w {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}

/// The game's bitmap fonts at any size: a font's cell is `size` pixels high (scale = size / cell height), glyphs
/// scaled once per font and size and kept (per thread).
mod gfont {
    use super::{Align, Canvas, Text, mix, scale_mask};
    use crate::art::{self, Face, Font};
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// A font's glyphs at one size: (mask, width, height) each, the advance positions in 1/64 px.
    struct Sized {
        glyphs: Vec<(Vec<u8>, i32, i32)>,
        s: f64,
    }

    thread_local! {
        static CACHE: RefCell<HashMap<(Face, i32), std::rc::Rc<Sized>>> = RefCell::new(HashMap::new());
    }

    pub fn face(f: Option<Face>, bold: bool) -> Face {
        f.unwrap_or(if bold { Face::Text } else { Face::Data })
    }

    fn font(f: Face) -> &'static Font {
        art::get().expect("game_text() checked").font(f)
    }

    /// Never below the font's own size (smaller, the bitmap glyphs blur away).
    fn scale_of(f: Face, size: i32) -> f64 {
        let h = font(f).h;
        f64::from(size.max(h)) / f64::from(h)
    }

    fn sized(f: Face, size: i32) -> std::rc::Rc<Sized> {
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 24 {
                c.clear();
            }
            c.entry((f, size.max(font(f).h)))
                .or_insert_with(|| {
                    let fo = font(f);
                    let s = scale_of(f, size);
                    let glyphs = (0..96)
                        .map(|k| {
                            let (g, gw) = fo.glyph(k);
                            scale_mask(g, gw, fo.h, s)
                        })
                        .collect();
                    std::rc::Rc::new(Sized { glyphs, s })
                })
                .clone()
        })
    }

    /// Glyph positions of `s` (x of each glyph's left edge, rounded from the scaled advances) and the total width.
    fn layout(f: Face, size: i32, s: &str) -> (Vec<(usize, i32)>, i32) {
        let fo = font(f);
        let sc = scale_of(f, size);
        let mut x = 0f64;
        let mut out = Vec::with_capacity(s.len());
        for ch in Font::ascii(s).chars() {
            let k = Font::index(ch);
            out.push((k, x.round() as i32));
            x += f64::from(fo.adv[k]) * sc;
        }
        (out, x.round() as i32)
    }

    pub fn width(f: Face, size: i32, s: &str) -> i32 {
        layout(f, size, s).1
    }

    /// The cell height glyphs at `size` are drawn at.
    pub fn drawn(f: Face, size: i32) -> i32 {
        size.max(font(f).h)
    }

    pub fn line_h(size: i32) -> i32 {
        size * 6 / 5
    }

    /// `s` cut to fit `w`, with "..." when cut.
    fn fit(f: Face, size: i32, s: &str, w: i32) -> String {
        if width(f, size, s) <= w {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() {
            t.pop();
            let c = format!("{}...", t.trim_end());
            if width(f, size, &c) <= w {
                return c;
            }
        }
        String::new()
    }

    #[allow(clippy::too_many_arguments)]
    fn line(
        c: &mut Canvas,
        f: Face,
        size: i32,
        x: i32,
        y: i32,
        clip: (i32, i32, i32, i32),
        col: u32,
        shadow: bool,
        s: &str,
    ) {
        let z = sized(f, size);
        let fo = font(f);
        let (pos, _) = layout(f, size, s);
        let off = if shadow {
            (z.s.round() as i32).max(1)
        } else {
            0
        };
        let (cx0, cy0, cx1, cy1) = clip;
        for pass in [true, false] {
            if pass && !shadow {
                continue;
            }
            let (dx, colr) = if pass {
                (off, super::shadow_of(col))
            } else {
                (0, col)
            };
            for &(k, gx) in &pos {
                let (m, gw, gh) = &z.glyphs[k];
                let top = (f64::from(fo.top[k]) * z.s).round() as i32;
                let (ox, oy) = (x + gx + dx, y + top + dx);
                for r in 0..*gh {
                    let yy = oy + r;
                    if yy < cy0 || yy >= cy1 {
                        continue;
                    }
                    let row = &m[(r * gw) as usize..((r + 1) * gw) as usize];
                    let o = (yy * c.w) as usize;
                    for (i, &a) in row.iter().enumerate() {
                        let xx = ox + i as i32;
                        if a == 0 || xx < cx0 || xx >= cx1 {
                            continue;
                        }
                        let p = &mut c.px[o + xx as usize];
                        *p = mix(*p, colr, u32::from(a) + u32::from(a >> 7));
                    }
                }
            }
        }
    }

    pub fn text(c: &mut Canvas, t: &Text) {
        if t.s.is_empty() {
            return;
        }
        let f = face(t.face, t.bold);
        let (x, y, w, h) = t.rect(c.w, c.h);
        if w <= 0 || h <= 0 {
            return;
        }
        let bw = if t.w > 0 { t.w } else { c.w - t.x };
        // Clip: the box, but a single line may use its glyphs' full height.
        let gh = t.size;
        let clip = (x, y, x + w, (y + h.max(gh + gh / 4)).min(c.h));
        let place = |s: &str| match t.align {
            Align::Left => t.x,
            Align::Center => t.x + (bw - width(f, t.size, s)) / 2,
            Align::Right => t.x + bw - width(f, t.size, s),
        };
        if t.wrap {
            let lh = line_h(t.size);
            let mut yy = t.y;
            for l in super::wrap_lines_in(t.face, t.size, t.bold, bw, t.s) {
                if yy + t.size > t.y + h {
                    break;
                }
                line(
                    c,
                    f,
                    t.size,
                    place(&l),
                    yy,
                    (x, y, x + w, y + h),
                    t.color,
                    t.shadow,
                    &l,
                );
                yy += lh;
            }
        } else {
            let l = fit(f, t.size, t.s, bw);
            // The cell a little below the line box's top (the box is 1.5 sizes high).
            let yy = t.y + t.size / 8;
            line(c, f, t.size, place(&l), yy, clip, t.color, t.shadow, &l);
        }
    }
}

#[cfg(windows)]
mod gdi {
    use super::{Align, Canvas, Text};
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        xppm: i32,
        yppm: i32,
        clr_used: u32,
        clr_important: u32,
    }
    #[repr(C)]
    struct Rect {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }
    #[repr(C)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn CreateDIBSection(
            dc: isize,
            bmi: *const BitmapInfoHeader,
            usage: u32,
            bits: *mut *mut u8,
            section: isize,
            offset: u32,
        ) -> isize;
        fn SelectObject(dc: isize, obj: isize) -> isize;
        fn DeleteObject(obj: isize) -> i32;
        fn CreateFontW(
            h: i32,
            w: i32,
            esc: i32,
            orient: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            outprec: u32,
            clipprec: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> isize;
        fn SetTextColor(dc: isize, c: u32) -> u32;
        fn SetBkMode(dc: isize, mode: i32) -> i32;
        fn GdiFlush() -> i32;
        fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, size: *mut Size) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawTextW(dc: isize, s: *const u16, n: i32, r: *mut Rect, fmt: u32) -> i32;
    }

    const DT_CENTER: u32 = 0x1;
    const DT_RIGHT: u32 = 0x2;
    const DT_WORDBREAK: u32 = 0x10;
    const DT_SINGLELINE: u32 = 0x20;
    const DT_CALCRECT: u32 = 0x400;
    const DT_NOPREFIX: u32 = 0x800;
    const DT_END_ELLIPSIS: u32 = 0x8000;
    /// ANTIALIASED_QUALITY: no ClearType colour fringes.
    const QUALITY: u32 = 4;

    /// The thread's memory DC, its DIB section (grown as needed) and the fonts made so far. Kept for the
    /// process's life (a handful of GDI objects).
    struct Gdi {
        dc: isize,
        bmp: isize,
        bits: *mut u32,
        bw: i32,
        bh: i32,
        fonts: HashMap<(i32, bool), isize>,
    }

    thread_local! {
        static GDI: RefCell<Option<Gdi>> = const { RefCell::new(None) };
    }

    impl Gdi {
        fn new() -> Option<Gdi> {
            // SAFETY: a plain GDI call.
            let dc = unsafe { CreateCompatibleDC(0) };
            if dc == 0 {
                return None;
            }
            // SAFETY: our DC.
            unsafe { SetBkMode(dc, 1) };
            Some(Gdi {
                dc,
                bmp: 0,
                bits: std::ptr::null_mut(),
                bw: 0,
                bh: 0,
                fonts: HashMap::new(),
            })
        }

        /// A DIB at least `w`×`h`, selected into the DC.
        fn surface(&mut self, w: i32, h: i32) -> bool {
            if self.bmp != 0 && w <= self.bw && h <= self.bh {
                return true;
            }
            let (w, h) = (w.max(self.bw), h.max(self.bh));
            let bih = BitmapInfoHeader {
                size: 40,
                width: w,
                height: -h,
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                xppm: 0,
                yppm: 0,
                clr_used: 0,
                clr_important: 0,
            };
            let mut bits: *mut u8 = std::ptr::null_mut();
            // SAFETY: our DC; the old bitmap is deselected before it is deleted.
            unsafe {
                let bmp = CreateDIBSection(self.dc, &bih, 0, &mut bits, 0, 0);
                if bmp == 0 || bits.is_null() {
                    return false;
                }
                SelectObject(self.dc, bmp);
                if self.bmp != 0 {
                    DeleteObject(self.bmp);
                }
                self.bmp = bmp;
            }
            self.bits = bits as *mut u32;
            self.bw = w;
            self.bh = h;
            true
        }

        fn font(&mut self, size: i32, bold: bool) -> isize {
            *self.fonts.entry((size, bold)).or_insert_with(|| {
                let face: Vec<u16> = "Tahoma\0".encode_utf16().collect();
                // SAFETY: a plain GDI call; the face string lives for it.
                unsafe {
                    CreateFontW(
                        -size,
                        0,
                        0,
                        0,
                        if bold { 700 } else { 400 },
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        QUALITY,
                        0,
                        face.as_ptr(),
                    )
                }
            })
        }
    }

    fn with<R>(f: impl FnOnce(&mut Gdi) -> R) -> Option<R> {
        GDI.with(|g| {
            let mut g = g.borrow_mut();
            if g.is_none() {
                *g = Gdi::new();
            }
            g.as_mut().map(f)
        })
    }

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    pub fn text(c: &mut Canvas, items: &[Text]) {
        if items.is_empty() || c.w <= 0 || c.h <= 0 {
            return;
        }
        // The rectangle all the texts cover: only that goes through the DIB.
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, 0, 0);
        for t in items {
            let (x, y, w, h) = t.rect(c.w, c.h);
            if w > 0 && h > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + w);
                y1 = y1.max(y + h);
            }
        }
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (rw, rh) = (x1 - x0, y1 - y0);
        with(|g| {
            if !g.surface(rw, rh) {
                return;
            }
            let stride = g.bw as usize;
            // SAFETY: the DIB holds bw×bh ≥ rw×rh pixels; the canvas rows exist (the rectangle is clipped to it).
            unsafe {
                GdiFlush();
                for r in 0..rh {
                    let src = c.px.as_ptr().add(((y0 + r) * c.w + x0) as usize);
                    std::ptr::copy_nonoverlapping(
                        src,
                        g.bits.add(r as usize * stride),
                        rw as usize,
                    );
                }
                for t in items {
                    let (x, y, w, h) = t.rect(c.w, c.h);
                    // An empty string: nothing to draw, and Wine's DrawTextW (single line, end ellipsis) faults
                    // on it (s62: the fault inside the window procedure deadlocked the panels).
                    if w <= 0 || h <= 0 || t.s.is_empty() {
                        continue;
                    }
                    let font = g.font(t.size, t.bold);
                    let old = SelectObject(g.dc, font);
                    // COLORREF is 0x00BBGGRR.
                    let col = (t.color & 0xFF) << 16 | (t.color & 0xFF00) | (t.color >> 16 & 0xFF);
                    SetTextColor(g.dc, col);
                    let s = utf16(t.s);
                    // The box in DIB coordinates, unclipped at its top-left (DrawText clips to it).
                    let mut r = Rect {
                        l: t.x - x0,
                        t: t.y - y0,
                        r: x + w - x0,
                        b: y + h - y0,
                    };
                    let align = match t.align {
                        Align::Left => 0,
                        Align::Center => DT_CENTER,
                        Align::Right => DT_RIGHT,
                    };
                    let fmt = if t.wrap {
                        DT_WORDBREAK
                    } else {
                        DT_SINGLELINE | DT_END_ELLIPSIS
                    } | DT_NOPREFIX
                        | align;
                    DrawTextW(g.dc, s.as_ptr(), s.len() as i32, &mut r, fmt);
                    SelectObject(g.dc, old);
                }
                GdiFlush();
                for r in 0..rh {
                    let dst = c.px.as_mut_ptr().add(((y0 + r) * c.w + x0) as usize);
                    let src = g.bits.add(r as usize * stride);
                    for i in 0..rw as usize {
                        *dst.add(i) = *src.add(i) & 0xFF_FFFF;
                    }
                }
            }
        });
    }

    pub fn width(size: i32, bold: bool, s: &str) -> i32 {
        with(|g| {
            let font = g.font(size, bold);
            let s = utf16(s);
            let mut sz = Size { cx: 0, cy: 0 };
            // SAFETY: our DC and font; the string lives for the call.
            unsafe {
                let old = SelectObject(g.dc, font);
                GetTextExtentPoint32W(g.dc, s.as_ptr(), s.len() as i32, &mut sz);
                SelectObject(g.dc, old);
            }
            sz.cx
        })
        .unwrap_or(0)
    }

    pub fn wrapped_height(size: i32, bold: bool, w: i32, s: &str) -> i32 {
        with(|g| {
            let font = g.font(size, bold);
            let s = utf16(s);
            let mut r = Rect {
                l: 0,
                t: 0,
                r: w,
                b: 0,
            };
            // SAFETY: our DC and font; the string lives for the call.
            unsafe {
                let old = SelectObject(g.dc, font);
                DrawTextW(
                    g.dc,
                    s.as_ptr(),
                    s.len() as i32,
                    &mut r,
                    DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX,
                );
                SelectObject(g.dc, old);
            }
            r.b
        })
        .unwrap_or(0)
    }
}

#[cfg(not(windows))]
mod gdi {
    //! Host builds (tests): no text; widths are a rough 0.55 × size a character.
    use super::{Canvas, Text};
    pub fn text(_: &mut Canvas, _: &[Text]) {}
    pub fn width(size: i32, _: bool, s: &str) -> i32 {
        s.chars().count() as i32 * size * 55 / 100
    }
    pub fn wrapped_height(size: i32, bold: bool, w: i32, s: &str) -> i32 {
        super::wrap_lines(size, bold, w, s).len() as i32 * size * 6 / 5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_matches_per_pixel() {
        let t = Img {
            w: 5,
            h: 3,
            px: (0..15).collect(),
        };
        for (x, y, w, h, ox, oy) in [
            (0, 0, 13, 7, 0, 0),
            (-3, 2, 20, 4, 7, -2),
            (4, 1, 3, 9, -11, 5),
        ] {
            let mut c = Canvas::new(12, 8, 99);
            c.tile(&t, x, y, w, h, ox, oy);
            for yy in 0..8 {
                for xx in 0..12 {
                    let inside = xx >= x && xx < x + w && yy >= y && yy < y + h;
                    let want = if inside {
                        t.px[((yy - oy).rem_euclid(3) * 5 + (xx - ox).rem_euclid(5)) as usize]
                    } else {
                        99
                    };
                    assert_eq!(c.px[(yy * 12 + xx) as usize], want, "{xx},{yy}");
                }
            }
        }
    }

    #[test]
    fn fills_clip() {
        let mut c = Canvas::new(4, 3, 0);
        c.fill(-2, 1, 4, 5, 7);
        assert_eq!(c.px, vec![0, 0, 0, 0, 7, 7, 0, 0, 7, 7, 0, 0]);
        let mut c = Canvas::new(3, 3, 0);
        c.frame(1, 9);
        assert_eq!(c.px, vec![9, 9, 9, 9, 0, 9, 9, 9, 9]);
    }

    #[test]
    fn blit_clips() {
        let mut c = Canvas::new(3, 2, 0);
        c.blit(-1, 1, 2, &[1, 2, 3, 4]);
        assert_eq!(c.px, vec![0, 0, 0, 2, 0, 0]);
    }

    #[test]
    fn text_rect_clips() {
        let t = Text::new(10, 5, 20, 0, "x").width(100);
        assert_eq!(t.rect(50, 100), (10, 5, 40, 30));
        let t = Text::new(0, 90, 20, 0, "x").wrap(40);
        assert_eq!(t.rect(50, 100), (0, 90, 50, 10));
    }

    #[test]
    fn scales_like_sharp() {
        let src = Img {
            w: 2,
            h: 1,
            px: vec![0x00_0000, 0xFF_FFFF],
        };
        // Whole numbers: blocks.
        assert_eq!(
            scale(&src, 2.0, 0.0, 0.0, 4, 1, false).px,
            vec![0, 0, 0xFF_FFFF, 0xFF_FFFF]
        );
        // 1.5: the middle pixel straddles the edge and gets the blend.
        let p = scale(&src, 1.5, 0.0, 0.0, 3, 1, false).px;
        assert_eq!((p[0], p[2]), (0, 0xFF_FFFF));
        assert!((0x7F..=0x80).contains(&(p[1] & 0xFF)));
        // A tile wraps: one pixel to the left of the origin is the tile's last column.
        assert_eq!(scale(&src, 1.0, -1.0, 0.0, 1, 1, true).px, vec![0xFF_FFFF]);
        // Weights always sum to 256.
        for w in weights(64, 120, 1.875, 3.3, true) {
            assert_eq!(w.iter().map(|e| e.1).sum::<u32>(), 256);
        }
    }

    #[test]
    fn wraps_words() {
        // Host widths: 0.55 × 10 = 5.5 → 5 px a character (integer maths: n × 10 × 55 / 100).
        let l = wrap_lines(10, false, 30, "aa bb cc dddddddd");
        assert_eq!(l, vec!["aa bb", "cc", "dddddddd"]);
    }
}
