//! The notebook page: rendered with GDI (anti-aliased text) into a private bitmap, mapped onto the game's
//! 256-colour palette, and laid over a copy of the game's frame on its way to the window (as `info`'s panel).

use crate::editor::Editor;

/// The page in game pixels (the picture is 1024×768): over the middle of the screen.
pub const X: i32 = 152;
pub const Y: i32 = 64;
pub const W: usize = 720;
pub const H: usize = 640;
const PAD: usize = 16;
/// Title band and footer band heights.
const HEAD: usize = 30;
const FOOT: usize = 26;

const BG: [u8; 3] = [24, 19, 12];
const BORDER: [u8; 3] = [214, 168, 52];
const TITLE: [u8; 3] = [255, 214, 74];
const TEXT: [u8; 3] = [236, 226, 196];
const NOTE: [u8; 3] = [160, 150, 128];
const CURSOR: [u8; 3] = [130, 220, 255];
const LEVELS: usize = 8;

/// Per pixel (kind, coverage), and the cursor's x in pixels.
type Drawn = (Vec<(u8, u8)>, Option<usize>);

/// Text metrics of the page font (measured once).
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub char_w: usize,
    pub line_h: usize,
}

impl Metrics {
    pub fn cols(&self) -> usize {
        (W - 2 * PAD) / self.char_w.max(1)
    }
    pub fn rows(&self) -> usize {
        (H - HEAD - FOOT - 2 * PAD) / self.line_h.max(1)
    }
}

/// What the page shows besides the text.
pub struct Chrome<'a> {
    pub title: &'a str,
    pub status: &'a str,
    pub help: &'a str,
}

fn nearest(pal: &[[u8; 3]], c: [u8; 3]) -> u8 {
    let mut best = (u32::MAX, 0u8);
    for (i, p) in pal.iter().enumerate() {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2) as u32;
        let dist = 2 * d(p[0], c[0]) + 4 * d(p[1], c[1]) + 3 * d(p[2], c[2]);
        if dist < best.0 {
            best = (dist, i as u8);
        }
    }
    best.1
}

fn blend(a: [u8; 3], b: [u8; 3], t: usize) -> [u8; 3] {
    let m = |x: u8, y: u8| ((usize::from(x) * (LEVELS - t) + usize::from(y) * t) / LEVELS) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// Renders the page: `W * H` palette indices, top row first.
pub fn render(ed: &Editor, m: Metrics, chrome: &Chrome, pal: &[[u8; 3]]) -> Option<Vec<u8>> {
    let rows = ed.visible();
    let cursor_row = ed.cursor_row().checked_sub(ed.top);
    let (cov, cursor_px) = gdi::draw(&rows, chrome, m, cursor_row.map(|r| (r, ed.cursor_x())))?;
    let cols = [TITLE, TEXT, NOTE];
    let mut lut = [[0u8; LEVELS + 1]; 3];
    for (k, c) in cols.iter().enumerate() {
        for (t, slot) in lut[k].iter_mut().enumerate() {
            *slot = nearest(pal, blend(BG, *c, t));
        }
    }
    let bg = nearest(pal, BG);
    let border = nearest(pal, BORDER);
    let dark = nearest(pal, [0, 0, 0]);
    let cur = nearest(pal, CURSOR);
    let rule = nearest(pal, blend(BG, BORDER, 3));
    let mut px = vec![bg; W * H];
    for y in 0..H {
        for x in 0..W {
            let i = y * W + x;
            let edge = x == 0 || y == 0 || x == W - 1 || y == H - 1;
            let edge2 = (1..=2).contains(&x)
                || (1..=2).contains(&y)
                || (W - 3..=W - 2).contains(&x)
                || (H - 3..=H - 2).contains(&y);
            if edge {
                px[i] = dark;
            } else if edge2 {
                px[i] = border;
            } else if (y == HEAD + PAD / 2 || y == H - FOOT - PAD / 2)
                && (PAD..W - PAD).contains(&x)
            {
                px[i] = rule;
            } else {
                let (k, a) = cov[i];
                if a > 0 {
                    let t = (usize::from(a) * LEVELS + 127) / 255;
                    if t > 0 {
                        px[i] = lut[k as usize][t.min(LEVELS)];
                    }
                }
            }
        }
    }
    if let (Some(r), Some(cx)) = (cursor_row, cursor_px) {
        let y0 = text_top() + r * m.line_h;
        let x0 = PAD + cx;
        for y in y0..(y0 + m.line_h).min(H - FOOT - PAD) {
            for x in x0.saturating_sub(1)..(x0 + 1).min(W - PAD + 2) {
                px[y * W + x] = cur;
            }
        }
    }
    Some(px)
}

fn text_top() -> usize {
    HEAD + PAD
}

/// The page font's metrics.
pub fn metrics() -> Option<Metrics> {
    gdi::metrics()
}

#[cfg(windows)]
mod gdi {
    use super::*;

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
    #[derive(Default)]
    struct Size {
        cx: i32,
        cy: i32,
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
        fn TextOutW(dc: isize, x: i32, y: i32, s: *const u16, n: i32) -> i32;
        fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, size: *mut Size) -> i32;
        fn GdiFlush() -> i32;
    }

    const ANTIALIASED_QUALITY: u32 = 4;
    const FIXED_PITCH_MODERN: u32 = 0x01 | 0x30;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    struct Fonts {
        dc: isize,
        mono: isize,
        bold: isize,
        small: isize,
        old: isize,
    }

    impl Fonts {
        fn new() -> Option<Fonts> {
            // SAFETY: plain GDI calls; the objects are deleted in `drop`.
            unsafe {
                let dc = CreateCompatibleDC(0);
                if dc == 0 {
                    return None;
                }
                let courier = wide("Courier New\0");
                let tahoma = wide("Tahoma\0");
                let mono = CreateFontW(
                    -16,
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    FIXED_PITCH_MODERN,
                    courier.as_ptr(),
                );
                let bold = CreateFontW(
                    -18,
                    0,
                    0,
                    0,
                    700,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    tahoma.as_ptr(),
                );
                let small = CreateFontW(
                    -13,
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    tahoma.as_ptr(),
                );
                let old = SelectObject(dc, mono);
                Some(Fonts {
                    dc,
                    mono,
                    bold,
                    small,
                    old,
                })
            }
        }

        fn extent(&self, s: &[u16]) -> Size {
            let mut sz = Size::default();
            if !s.is_empty() {
                // SAFETY: the buffer outlives the call.
                unsafe { GetTextExtentPoint32W(self.dc, s.as_ptr(), s.len() as i32, &mut sz) };
            }
            sz
        }
    }

    impl Drop for Fonts {
        fn drop(&mut self) {
            // SAFETY: objects created in `new`.
            unsafe {
                SelectObject(self.dc, self.old);
                DeleteObject(self.mono);
                DeleteObject(self.bold);
                DeleteObject(self.small);
                DeleteDC(self.dc);
            }
        }
    }

    pub fn metrics() -> Option<Metrics> {
        let f = Fonts::new()?;
        let sz = f.extent(&wide("MMMMMMMMMM"));
        if sz.cx <= 0 || sz.cy <= 0 {
            return None;
        }
        Some(Metrics {
            char_w: (sz.cx as usize).div_ceil(10),
            line_h: sz.cy as usize + 1,
        })
    }

    /// Draws the page's text: per pixel (kind 0 title / 1 text / 2 note, coverage), and the cursor's x in pixels
    /// from the text's left edge (measured on the row's own text, so a fallback font that isn't fixed-pitch still
    /// puts it in the right place).
    pub fn draw(
        rows: &[String],
        chrome: &Chrome,
        m: Metrics,
        cursor: Option<(usize, usize)>,
    ) -> Option<Drawn> {
        let f = Fonts::new()?;
        // SAFETY: GDI calls on our own DC and bitmap; buffers live for the calls.
        unsafe {
            let bih = BitmapInfoHeader {
                size: 40,
                width: W as i32,
                height: -(H as i32),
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
            let bmp = CreateDIBSection(f.dc, &bih, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                return None;
            }
            let oldb = SelectObject(f.dc, bmp);
            SetBkMode(f.dc, 1);
            let text = |font: isize, colour: u32, x: usize, y: usize, s: &str| {
                let w = wide(s);
                if w.is_empty() {
                    return;
                }
                SelectObject(f.dc, font);
                SetTextColor(f.dc, colour);
                TextOutW(f.dc, x as i32, y as i32, w.as_ptr(), w.len() as i32);
            };
            // Kinds by colour channel (COLORREF is 0x00BBGGRR): red = title, green = text, blue = note.
            text(f.bold, 0x0000_00FF, PAD, PAD - 4, chrome.title);
            let sw = {
                SelectObject(f.dc, f.small);
                f.extent(&wide(chrome.status)).cx.max(0) as usize
            };
            text(f.small, 0x00FF_0000, W - PAD - sw, PAD, chrome.status);
            for (i, r) in rows.iter().enumerate() {
                text(f.mono, 0x0000_FF00, PAD, text_top() + i * m.line_h, r);
            }
            text(f.small, 0x00FF_0000, PAD, H - FOOT, chrome.help);
            GdiFlush();
            let mut out = vec![(0u8, 0u8); W * H];
            for (i, o) in out.iter_mut().enumerate() {
                let p = bits.add(i * 4);
                let (b, g, r) = (*p, *p.add(1), *p.add(2));
                let (k, a) = if r >= g && r >= b {
                    (0, r)
                } else if g >= b {
                    (1, g)
                } else {
                    (2, b)
                };
                if a > 0 {
                    *o = (k, a);
                }
            }
            let cx = cursor.map(|(row, x)| {
                let s: Vec<u16> = rows
                    .get(row)
                    .map(|r| r.chars().take(x).collect::<String>())
                    .map(|p| wide(&p))
                    .unwrap_or_default();
                SelectObject(f.dc, f.mono);
                f.extent(&s).cx.max(0) as usize
            });
            SelectObject(f.dc, oldb);
            DeleteObject(bmp);
            Some((out, cx))
        }
    }
}

#[cfg(not(windows))]
mod gdi {
    use super::*;
    /// Host builds (tests): no text, fixed metrics.
    pub fn metrics() -> Option<Metrics> {
        Some(Metrics {
            char_w: 10,
            line_h: 18,
        })
    }
    pub fn draw(
        _: &[String],
        _: &Chrome,
        m: Metrics,
        cursor: Option<(usize, usize)>,
    ) -> Option<Drawn> {
        Some((vec![(0, 0); W * H], cursor.map(|(_, x)| x * m.char_w)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fits_picture() {
        assert!(X >= 0 && X as usize + W <= 1024);
        assert!(Y >= 0 && Y as usize + H <= 768);
        let m = metrics().unwrap();
        assert!(m.cols() >= 60 && m.rows() >= 25);
    }

    #[test]
    fn renders_on_a_grey_palette() {
        let pal: Vec<[u8; 3]> = (0..=255u8).map(|i| [i, i, i]).collect();
        let m = metrics().unwrap();
        let ed = Editor::new("hello", m.cols(), m.rows());
        let c = Chrome {
            title: "NOTEBOOK",
            status: "",
            help: "",
        };
        let px = render(&ed, m, &c, &pal).unwrap();
        assert_eq!(px.len(), W * H);
        assert_eq!(px[0], 0); // the dark outer edge
    }
}
