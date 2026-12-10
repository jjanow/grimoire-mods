//! Drawing a panel into its own pixels (0x00RRGGBB, top row first): flat fills and frames in plain code, text with
//! GDI (Windows builds; host builds draw no text and measure it roughly).
//!
//! Speed (s61: a flush of four placeholder panels took 13–16 ms, the text path making a DIB section and a font per
//! paint): the memory DC, its DIB section and the fonts are made once per thread and kept; text is drawn only into
//! the rectangle the lines cover (copied into the DIB and back), not the whole panel.

#![allow(dead_code)] // a small toolkit: not every helper is used by every panel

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
        gdi::text(self, items);
    }
}

/// Width in pixels of `s` at `size` (one line).
pub fn text_width(size: i32, bold: bool, s: &str) -> i32 {
    gdi::width(size, bold, s)
}

/// Height in pixels `s` takes word-wrapped to `w` at `size`.
pub fn wrapped_height(size: i32, bold: bool, w: i32, s: &str) -> i32 {
    gdi::wrapped_height(size, bold, w, s)
}

/// Splits `s` into the lines it wraps to at width `w` (word breaks; a word wider than `w` stays whole).
pub fn wrap_lines(size: i32, bold: bool, w: i32, s: &str) -> Vec<String> {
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
    fn wraps_words() {
        // Host widths: 0.55 × 10 = 5.5 → 5 px a character (integer maths: n × 10 × 55 / 100).
        let l = wrap_lines(10, false, 30, "aa bb cc dddddddd");
        assert_eq!(l, vec!["aa bb", "cc", "dddddddd"]);
    }
}
