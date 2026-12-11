//! The guide page's pixels: GDI draws the text (anti-aliased, white on black) into a private bitmap while a
//! colour buffer records which ink and background each pixel belongs to; the result is mapped onto the game's
//! 256-colour palette and laid over a copy of the game's frame (lib.rs), as the notebook's page is.

use std::collections::HashMap;

use crate::layout::{Band, Measure, Style};
use crate::reader::{self, Reader};

/// The page in game pixels (the picture is 1024×768).
pub const X: i32 = 56;
pub const Y: i32 = 36;
pub const W: usize = 912;
pub const H: usize = 696;
const PAD: i32 = 16;
const HEAD: i32 = 34;
const FOOT: i32 = 24;
const BAR: i32 = 8;

/// The body: (x, y, w, h) inside the page.
pub fn body() -> (i32, i32, i32, i32) {
    let x = PAD;
    let y = HEAD + PAD / 2;
    (
        x,
        y,
        W as i32 - 2 * PAD - BAR - 6,
        H as i32 - y - FOOT - PAD / 2,
    )
}

/// A game pixel (the picture's 1024×768, as mouse messages carry it once fit-screen mapped them) to the body's
/// pixels; None outside the body.
pub fn body_point(gx: i32, gy: i32) -> Option<(i32, i32)> {
    let (bx, by, bw, bh) = body();
    let (x, y) = (gx - X - bx, gy - Y - by);
    (x >= 0 && y >= 0 && x < bw && y < bh).then_some((x, y))
}

type Rgb = [u8; 3];
const BG: Rgb = [24, 19, 12];
const HEAD_BG: Rgb = [44, 33, 18];
const HINT_BG: Rgb = [22, 36, 24];
const SPOIL_BG: Rgb = [42, 24, 22];
const FOCUS_BG: Rgb = [58, 76, 104];
const BORDER: Rgb = [214, 168, 52];
const RULE: Rgb = [96, 78, 40];
const TEXT: Rgb = [236, 226, 196];
const TITLE: Rgb = [255, 214, 74];
const H2: Rgb = [255, 204, 90];
const H3: Rgb = [232, 190, 120];
const LINK: Rgb = [140, 200, 255];
const DIM: Rgb = [168, 156, 132];
const HINT: Rgb = [150, 220, 150];
const FOLD: Rgb = [240, 150, 120];
const CODE: Rgb = [210, 210, 170];
const BOLD: Rgb = [255, 240, 205];
const LEVELS: u32 = 8;

fn ink(s: Style) -> Rgb {
    match s {
        Style::H2 => H2,
        Style::H3 => H3,
        Style::Body => TEXT,
        Style::Bold => BOLD,
        Style::Link => LINK,
        Style::Dim => DIM,
        Style::Hint => HINT,
        Style::Fold => FOLD,
        Style::Code => CODE,
    }
}

fn nearest(pal: &[Rgb], c: Rgb) -> u8 {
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

fn blend(a: Rgb, b: Rgb, t: u32) -> Rgb {
    let m = |x: u8, y: u8| ((u32::from(x) * (LEVELS - t) + u32::from(y) * t) / LEVELS) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// One piece of text to draw: page pixels, style, ink, text.
pub struct Piece<'a> {
    pub x: i32,
    pub y: i32,
    pub style: Style,
    pub ink: Rgb,
    pub s: &'a str,
    /// Body text: clipped to the body's rows.
    pub clip: bool,
}

/// Background rectangles and text of one frame of the page, in page pixels.
#[derive(Default)]
struct Scene<'a> {
    fills: Vec<(i32, i32, i32, i32, Rgb)>,
    text: Vec<Piece<'a>>,
}

/// Renders the reader: `W * H` palette indices, top row first.
pub fn render(r: &mut Reader, g: &gdi::Gdi, pal: &[Rgb]) -> Vec<u8> {
    let (bx, by, bw, bh) = body();
    r.resize(bw, bh);
    r.settle(g);
    let title = match r.doc.slug.as_str() {
        reader::SEARCH => format!("Search: {}", r.query),
        _ => r.doc.title.clone(),
    };
    let right = if r.searching() {
        "Esc: back to the page".to_string()
    } else {
        match r.here() {
            Some(a) => format!("F1 contents   F2 {}", a.name),
            None => "F1 contents".to_string(),
        }
    };
    let help = "Type to search   Click, or Tab and Enter: links, spoilers   Right click, Backspace: back   Ctrl+T contents   Ctrl+H your area   Esc: close";
    let rw = g.width(&right, Style::Dim);
    // A long title is cut to leave room for the keys on the right.
    let room = W as i32 - 3 * PAD - rw;
    let mut title = title;
    if g.width(&title, Style::H2) > room {
        while !title.is_empty() && g.width(&format!("{title}..."), Style::H2) > room {
            title.pop();
        }
        title = format!("{}...", title.trim_end());
    }
    let scroll = r.scroll;
    let focus = r.focus;
    let lay = r.layout(g);
    let mut sc = Scene::default();
    sc.fills.push((0, 0, W as i32, HEAD, HEAD_BG));
    // Body lines in view: bands, the focus, the runs.
    let mut lines: Vec<String> = Vec::new();
    let mut runs: Vec<(i32, i32, Style, Rgb, usize)> = Vec::new();
    for l in &lay.lines {
        let y = by + l.y - scroll;
        // Whole lines only (a line cut at the body's edge reads badly).
        if y < by || y + l.h > by + bh {
            continue;
        }
        match l.band {
            Band::Hint => sc.fills.push((bx - 6, y, bw + 12, l.h, HINT_BG)),
            Band::Spoiler => sc.fills.push((bx - 6, y, bw + 12, l.h, SPOIL_BG)),
            Band::None => {}
        }
        for run in &l.runs {
            if run.text.is_empty() {
                continue;
            }
            if run.target.is_some() && run.target == focus {
                sc.fills.push((bx + run.x - 2, y, run.w + 4, l.h, FOCUS_BG));
            }
            lines.push(run.text.clone());
            runs.push((bx + run.x, y, run.style, ink(run.style), lines.len() - 1));
        }
    }
    // Scroll bar.
    let total = lay.height.max(1);
    if total > bh {
        let tx = W as i32 - PAD - BAR;
        sc.fills.push((tx, by, BAR, bh, HEAD_BG));
        let th = (bh * bh / total).max(20);
        let ty = by + (bh - th) * scroll.clamp(0, total - bh) / (total - bh).max(1);
        sc.fills.push((tx + 1, ty, BAR - 2, th, RULE));
    }
    sc.fills
        .push((PAD, H as i32 - FOOT - 4, W as i32 - 2 * PAD, 1, RULE));
    for &(x, y, style, col, i) in &runs {
        sc.text.push(Piece {
            x,
            y,
            style,
            ink: col,
            s: &lines[i],
            clip: true,
        });
    }
    sc.text.push(Piece {
        x: PAD,
        y: 6,
        style: Style::H2,
        ink: TITLE,
        s: &title,
        clip: false,
    });
    sc.text.push(Piece {
        x: W as i32 - PAD - rw,
        y: 10,
        style: Style::Dim,
        ink: DIM,
        s: &right,
        clip: false,
    });
    sc.text.push(Piece {
        x: PAD,
        y: H as i32 - FOOT + 2,
        style: Style::Dim,
        ink: DIM,
        s: help,
        clip: false,
    });
    compose(&sc, g, pal, by, bh)
}

/// Colours and blends the scene onto the palette.
fn compose(sc: &Scene, g: &gdi::Gdi, pal: &[Rgb], by: i32, bh: i32) -> Vec<u8> {
    let (w, h) = (W as i32, H as i32);
    let mut bg = vec![BG; W * H];
    for &(x, y, fw, fh, c) in &sc.fills {
        for yy in y.max(0)..(y + fh).min(h) {
            for xx in x.max(0)..(x + fw).min(w) {
                bg[(yy * w + xx) as usize] = c;
            }
        }
    }
    // Text: coverage from GDI, ink by piece. Body text is clipped to the body's rows.
    let (cov, owner) = g.draw(&sc.text, by, by + bh);
    let mut lut: HashMap<(Rgb, Rgb, u32), u8> = HashMap::new();
    let mut px = vec![0u8; W * H];
    for i in 0..W * H {
        let a = u32::from(cov[i]);
        let t = (a * LEVELS + 127) / 255;
        let base = bg[i];
        let c = if t > 0 {
            let fg = sc.text[owner[i] as usize].ink;
            (base, fg, t.min(LEVELS))
        } else {
            (base, base, 0)
        };
        px[i] = *lut
            .entry(c)
            .or_insert_with(|| nearest(pal, blend(c.0, c.1, c.2)));
    }
    // Border: dark outer edge, gold frame.
    let dark = nearest(pal, [0, 0, 0]);
    let gold = nearest(pal, BORDER);
    for y in 0..H {
        for x in 0..W {
            let e = x == 0 || y == 0 || x == W - 1 || y == H - 1;
            let e2 = (1..=2).contains(&x)
                || (1..=2).contains(&y)
                || (W - 3..=W - 2).contains(&x)
                || (H - 3..=H - 2).contains(&y);
            if e {
                px[y * W + x] = dark;
            } else if e2 {
                px[y * W + x] = gold;
            }
        }
    }
    px
}

#[cfg(windows)]
pub mod gdi {
    use super::*;
    use std::cell::RefCell;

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
        fn ExtTextOutW(
            dc: isize,
            x: i32,
            y: i32,
            opt: u32,
            rect: *const Rect,
            s: *const u16,
            n: u32,
            dx: *const i32,
        ) -> i32;
        fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, size: *mut Size) -> i32;
        fn GdiFlush() -> i32;
    }

    const ANTIALIASED_QUALITY: u32 = 4;
    const ETO_CLIPPED: u32 = 4;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// The page's DC, bitmap and fonts, made when the page opens and freed when it closes.
    pub struct Gdi {
        dc: isize,
        bmp: isize,
        bits: *mut u8,
        old_bmp: isize,
        old_font: isize,
        fonts: [isize; 6],
        widths: RefCell<HashMap<(Style, String), i32>>,
        heights: [i32; 6],
    }

    fn slot(s: Style) -> usize {
        match s {
            Style::H2 => 0,
            Style::H3 | Style::Bold => 1,
            Style::Link => 2,
            Style::Code => 3,
            Style::Dim | Style::Fold | Style::Hint => 5,
            Style::Body => 4,
        }
    }

    impl Gdi {
        pub fn new() -> Option<Gdi> {
            // SAFETY: plain GDI calls; everything made here is freed in `drop`.
            unsafe {
                let dc = CreateCompatibleDC(0);
                if dc == 0 {
                    return None;
                }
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
                let bmp = CreateDIBSection(dc, &bih, 0, &mut bits, 0, 0);
                if bmp == 0 || bits.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                let old_bmp = SelectObject(dc, bmp);
                let tahoma = wide("Tahoma\0");
                let courier = wide("Courier New\0");
                let font = |h: i32, weight: i32, underline: u32, face: &[u16]| {
                    CreateFontW(
                        -h,
                        0,
                        0,
                        0,
                        weight,
                        0,
                        underline,
                        0,
                        1,
                        0,
                        0,
                        ANTIALIASED_QUALITY,
                        0,
                        face.as_ptr(),
                    )
                };
                let fonts = [
                    font(20, 700, 0, &tahoma),
                    font(16, 700, 0, &tahoma),
                    font(16, 400, 1, &tahoma),
                    font(15, 400, 0, &courier),
                    font(16, 400, 0, &tahoma),
                    font(14, 400, 0, &tahoma),
                ];
                let old_font = SelectObject(dc, fonts[4]);
                SetBkMode(dc, 1);
                SetTextColor(dc, 0x00FF_FFFF);
                let mut g = Gdi {
                    dc,
                    bmp,
                    bits,
                    old_bmp,
                    old_font,
                    fonts,
                    widths: RefCell::new(HashMap::new()),
                    heights: [0; 6],
                };
                for (i, f) in fonts.iter().enumerate() {
                    SelectObject(dc, *f);
                    let mut sz = Size::default();
                    let s = wide("Mg");
                    GetTextExtentPoint32W(dc, s.as_ptr(), 2, &mut sz);
                    g.heights[i] = sz.cy.max(8);
                }
                Some(g)
            }
        }

        /// Draws the pieces white on black: per pixel the coverage (0..255) and the piece it belongs to. Pieces
        /// marked `clip` (the body's) are clipped to rows `clip_top..clip_bottom`.
        pub fn draw(
            &self,
            pieces: &[Piece],
            clip_top: i32,
            clip_bottom: i32,
        ) -> (Vec<u8>, Vec<u16>) {
            let n = W * H;
            let mut owner = vec![0u16; n];
            // SAFETY: our own DIB section (W*H*4 bytes) and DC; buffers live for the calls.
            unsafe {
                std::ptr::write_bytes(self.bits, 0, n * 4);
                for (k, p) in pieces.iter().enumerate() {
                    let s = wide(p.s);
                    if s.is_empty() {
                        continue;
                    }
                    let i = slot(p.style);
                    SelectObject(self.dc, self.fonts[i]);
                    let w = self.width(p.s, p.style);
                    let lh = self.heights[i] + 2;
                    let (top, bottom) = if p.clip {
                        (clip_top, clip_bottom)
                    } else {
                        (0, H as i32)
                    };
                    let r = Rect {
                        l: p.x.max(0),
                        t: p.y.max(top),
                        r: (p.x + w + 2).min(W as i32),
                        b: (p.y + lh).min(bottom),
                    };
                    if r.l >= r.r || r.t >= r.b {
                        continue;
                    }
                    for yy in r.t..r.b {
                        for xx in r.l..r.r {
                            owner[(yy as usize) * W + xx as usize] = k as u16;
                        }
                    }
                    ExtTextOutW(
                        self.dc,
                        p.x,
                        p.y,
                        ETO_CLIPPED,
                        &r,
                        s.as_ptr(),
                        s.len() as u32,
                        std::ptr::null(),
                    );
                }
                GdiFlush();
                let mut cov = vec![0u8; n];
                for (i, c) in cov.iter_mut().enumerate() {
                    let p = self.bits.add(i * 4);
                    *c = (*p).max(*p.add(1)).max(*p.add(2));
                }
                (cov, owner)
            }
        }
    }

    impl Measure for Gdi {
        fn width(&self, s: &str, style: Style) -> i32 {
            if s.is_empty() {
                return 0;
            }
            let key = (style, s.to_string());
            if let Some(&w) = self.widths.borrow().get(&key) {
                return w;
            }
            let w16 = wide(s);
            let mut sz = Size::default();
            // SAFETY: our DC; the buffer outlives the call.
            unsafe {
                SelectObject(self.dc, self.fonts[slot(style)]);
                GetTextExtentPoint32W(self.dc, w16.as_ptr(), w16.len() as i32, &mut sz);
            }
            let mut m = self.widths.borrow_mut();
            if m.len() > 200_000 {
                m.clear();
            }
            m.insert(key, sz.cx);
            sz.cx
        }

        fn line_h(&self, style: Style) -> i32 {
            self.heights[slot(style)] + 3
        }
    }

    impl Drop for Gdi {
        fn drop(&mut self) {
            // SAFETY: objects made in `new`.
            unsafe {
                SelectObject(self.dc, self.old_font);
                SelectObject(self.dc, self.old_bmp);
                for f in self.fonts {
                    DeleteObject(f);
                }
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
            }
        }
    }

    // Used only on the game's thread.
    unsafe impl Send for Gdi {}
}

#[cfg(not(windows))]
pub mod gdi {
    //! Host builds (tests): no text drawn, a fixed-width measure.
    use super::*;

    pub struct Gdi;

    impl Gdi {
        pub fn new() -> Option<Gdi> {
            Some(Gdi)
        }
        pub fn draw(&self, _: &[Piece], _: i32, _: i32) -> (Vec<u8>, Vec<u16>) {
            (vec![0; W * H], vec![0; W * H])
        }
    }

    impl Measure for Gdi {
        fn width(&self, s: &str, _: Style) -> i32 {
            s.chars().count() as i32 * 8
        }
        fn line_h(&self, _: Style) -> i32 {
            19
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fits_picture() {
        assert!(X >= 0 && X as usize + W <= 1024);
        assert!(Y >= 0 && Y as usize + H <= 768);
        let (_, _, bw, bh) = body();
        assert!(bw > 700 && bh > 500);
    }

    #[test]
    fn game_pixels_to_body() {
        let (bx, by, bw, bh) = body();
        assert_eq!(body_point(X + bx, Y + by), Some((0, 0)));
        assert_eq!(
            body_point(X + bx + bw - 1, Y + by + bh - 1),
            Some((bw - 1, bh - 1))
        );
        assert_eq!(body_point(X + bx - 1, Y + by), None);
        assert_eq!(body_point(X + bx, Y + by + bh), None);
        // The title bar and the picture's margins are outside the body; fit-screen's parked pointer too.
        assert_eq!(body_point(X + 20, Y + 5), None);
        assert_eq!(body_point(10, 10), None);
        assert_eq!(body_point(2048, 2048), None);
    }

    #[test]
    fn renders_on_a_grey_palette() {
        let pal: Vec<Rgb> = (0..=255u8).map(|i| [i, i, i]).collect();
        let g = gdi::Gdi::new().unwrap();
        let mut r = Reader::new(crate::pack::area(1));
        let px = render(&mut r, &g, &pal);
        assert_eq!(px.len(), W * H);
        assert_eq!(px[0], 0);
    }
}
