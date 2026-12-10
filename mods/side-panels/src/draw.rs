//! Drawing a panel into its own pixels (0x00RRGGBB, top row first): flat fills and frames in plain code, text with
//! GDI into a DIB section (Windows builds; host builds draw no text).

/// Pixels of a panel `w`×`h`.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// A line of text: left, top, height in pixels, bold, colour, text.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Text<'a> {
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub bold: bool,
    pub color: u32,
    pub s: &'a str,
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

    /// A frame `t` pixels thick along the edges.
    pub fn frame(&mut self, t: i32, c: u32) {
        let (w, h) = (self.w, self.h);
        self.fill(0, 0, w, t, c);
        self.fill(0, h - t, w, t, c);
        self.fill(0, 0, t, h, c);
        self.fill(w - t, 0, t, h, c);
    }

    pub fn text(&mut self, items: &[Text]) {
        gdi::text(self, items);
    }
}

#[cfg(windows)]
mod gdi {
    use super::{Canvas, Text};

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

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn DeleteDC(dc: isize) -> i32;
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
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawTextW(dc: isize, s: *const u16, n: i32, r: *mut Rect, fmt: u32) -> i32;
    }

    const DT_SINGLELINE: u32 = 0x20;
    const DT_NOPREFIX: u32 = 0x800;
    const DT_END_ELLIPSIS: u32 = 0x8000;
    /// ANTIALIASED_QUALITY: no ClearType colour fringes.
    const QUALITY: u32 = 4;

    pub fn text(c: &mut Canvas, items: &[Text]) {
        if items.is_empty() || c.w <= 0 || c.h <= 0 {
            return;
        }
        let n = (c.w * c.h) as usize;
        // SAFETY: plain GDI calls on objects we create and delete here; the DIB holds `n` pixels; buffers live for
        // the calls.
        unsafe {
            let dc = CreateCompatibleDC(0);
            if dc == 0 {
                return;
            }
            let bih = BitmapInfoHeader {
                size: 40,
                width: c.w,
                height: -c.h,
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
            let bmp = CreateDIBSection(dc, &bih, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                DeleteDC(dc);
                return;
            }
            let bits = bits as *mut u32;
            std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits, n);
            let oldb = SelectObject(dc, bmp);
            SetBkMode(dc, 1);
            let face: Vec<u16> = "Tahoma\0".encode_utf16().collect();
            for t in items {
                let font = CreateFontW(
                    -t.size,
                    0,
                    0,
                    0,
                    if t.bold { 700 } else { 400 },
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    QUALITY,
                    0,
                    face.as_ptr(),
                );
                let old = SelectObject(dc, font);
                // COLORREF is 0x00BBGGRR.
                let col = (t.color & 0xFF) << 16 | (t.color & 0xFF00) | (t.color >> 16 & 0xFF);
                SetTextColor(dc, col);
                let w: Vec<u16> = t.s.encode_utf16().collect();
                let mut r = Rect {
                    l: t.x,
                    t: t.y,
                    r: c.w - t.x.min(c.w / 2),
                    b: t.y + t.size * 3 / 2,
                };
                DrawTextW(
                    dc,
                    w.as_ptr(),
                    w.len() as i32,
                    &mut r,
                    DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
                SelectObject(dc, old);
                DeleteObject(font);
            }
            GdiFlush();
            std::ptr::copy_nonoverlapping(bits, c.px.as_mut_ptr(), n);
            for p in &mut c.px {
                *p &= 0xFF_FFFF;
            }
            SelectObject(dc, oldb);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
}

#[cfg(not(windows))]
mod gdi {
    use super::{Canvas, Text};
    pub fn text(_: &mut Canvas, _: &[Text]) {}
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
}
