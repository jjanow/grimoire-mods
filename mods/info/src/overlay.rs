//! The info panel: drawn onto a copy of each frame as the game sends it to the window (gdi32
//! `SetDIBitsToDevice`), never into the game's own screen memory. So the panel costs the game nothing, needs no
//! redraw of what it covers, and is gone the first frame after it is hidden.
//!
//! The text is laid out and rendered with GDI (word wrap, anti-aliased font) into a private 32-bit bitmap once per
//! change, then mapped onto the game's 256-colour palette (nearest colour for each blend level) and copied into
//! the frame copy each frame.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

use grim_runtime::guard;

use crate::ID;

/// What to show: where (game pixels) and the text. `title` is drawn bold; each line of `body` is a paragraph,
/// word-wrapped; a paragraph starting with `!` is drawn in the accent colour (numbers worth seeing first), one
/// starting with `-` as a dimmer note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub title: String,
    pub body: String,
    /// The pointer the panel belongs to; the panel is placed beside it, never under it.
    pub near: (i32, i32),
}

struct Shown {
    panel: Panel,
    /// Valid until this time unless renewed (the screen that asked for it renews it every frame).
    until: Instant,
}

struct Rendered {
    key: (Panel, u64),
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    px: Vec<u8>,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static CACHE: Mutex<Option<Rendered>> = Mutex::new(None);
/// Our copy of the frame (kept, so its address stays the same for the mods that run after us).
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
pub static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// Panel width in game pixels.
pub static WIDTH: AtomicUsize = AtomicUsize::new(320);

/// The game's last whole-screen blit (its arguments), sent again by us when the panel appears, changes or goes
/// away: the game sends a frame only when something on it changed, so a still pointer would otherwise never see
/// the panel. The device context is the game's own window DC, kept for the whole run.
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);
static REDRAW: AtomicBool = AtomicBool::new(false);
/// Bumped each time the shown panel changes or goes away (for [`shown`]; side-panels mirrors the text).
static CHANGES: AtomicU32 = AtomicU32::new(1);

/// For another mod showing the same text (side-panels' "info" panel): a number that changes whenever the shown
/// panel changes, or 0 when none is shown (hidden or expired). Cheap: no allocation, one lock.
pub fn shown_id() -> u32 {
    match SHOWN.lock() {
        Ok(s) => match s.as_ref() {
            Some(sh) if sh.until > Instant::now() => CHANGES.load(Ordering::Relaxed),
            _ => 0,
        },
        Err(_) => 0,
    }
}

/// The panel shown now (title, body, as [`paragraphs`] splits it), None when hidden or expired. Doesn't change
/// what this mod draws.
pub fn shown() -> Option<Panel> {
    let s = SHOWN.lock().ok()?;
    s.as_ref()
        .filter(|sh| sh.until > Instant::now())
        .map(|sh| sh.panel.clone())
}

/// While this lies ahead, [`show`] and [`hide`] do nothing: something drawn over the game's own controls (a badge on
/// a portrait) has the pointer and shows its text through [`show_over`].
static HELD: Mutex<Option<Instant>> = Mutex::new(None);

fn held() -> bool {
    HELD.lock()
        .is_ok_and(|h| h.is_some_and(|t| t > Instant::now()))
}

/// [`show`] for a thing that lies over the game's own controls: the text of what is under it stays away.
pub fn show_over(p: Panel, ms: u64) {
    if let Ok(mut h) = HELD.lock() {
        *h = Some(Instant::now() + std::time::Duration::from_millis(ms));
    }
    put(p, ms);
}

/// Ends [`show_over`].
pub fn hide_over() {
    if let Ok(mut h) = HELD.lock()
        && h.take().is_some()
    {
        take();
    }
}

/// Show `p` for the next `ms` milliseconds (the caller renews it each frame while it applies).
pub fn show(p: Panel, ms: u64) {
    if !held() {
        put(p, ms);
    }
}

fn put(p: Panel, ms: u64) {
    let until = Instant::now() + std::time::Duration::from_millis(ms);
    if let Ok(mut s) = SHOWN.lock() {
        if s.as_ref().map(|x| &x.panel) != Some(&p) {
            REDRAW.store(true, Ordering::Relaxed);
            CHANGES.fetch_add(1, Ordering::Relaxed);
        }
        *s = Some(Shown { panel: p, until });
    }
}

pub fn hide() {
    if !held() {
        take();
    }
}

fn take() {
    if let Ok(mut s) = SHOWN.lock()
        && s.take().is_some()
    {
        REDRAW.store(true, Ordering::Relaxed);
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Sends the screen again if the panel changed since the last frame (called on the game's thread).
pub fn flush() {
    if !REDRAW.swap(false, Ordering::Relaxed) {
        return;
    }
    let last = LAST_FULL.lock().ok().and_then(|l| *l);
    if let Some(a) = last {
        set_dib_detour(
            a[0] as isize,
            a[1] as i32,
            a[2] as i32,
            a[3] as u32,
            a[4] as u32,
            a[5] as i32,
            a[6] as i32,
            a[7] as u32,
            a[8] as u32,
            a[9],
            a[10],
            a[11] as u32,
        );
    }
}

pub type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;

#[allow(clippy::too_many_arguments)]
pub extern "system" fn set_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> i32 {
    // SAFETY: the original `SetDIBitsToDevice`, stored before the import slot was swapped; same signature.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    if w >= 1024
        && h >= 768
        && let Ok(mut l) = LAST_FULL.lock()
    {
        *l = Some([
            dc as usize,
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            sx as usize,
            sy as usize,
            start as usize,
            lines as usize,
            bits,
            bmi,
            usage as usize,
        ]);
    }
    // The quick-equip marks (drawn further down the chain, on our copy) leave the panel bright (PLAN 2.83).
    grim_mod_quick_equip::marks::keep_bright(None);
    let ours = guard::call_or(
        ID,
        || compose(x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
        || None,
    );
    match ours {
        Some(p) => orig(dc, x, y, w, h, sx, sy, start, lines, p, bmi, usage),
        None => orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
    }
}

/// The game's frame: an 8-bit bottom-up DIB with a colour table, sent from scan line 0.
struct Dib {
    width: usize,
    height: usize,
    stride: usize,
    palette: Vec<[u8; 3]>,
}

fn read_dib(bmi: usize, usage: u32) -> Option<Dib> {
    if bmi == 0 || usage != 0 {
        return None;
    }
    // SAFETY: the game passes a valid BITMAPINFO for the call's duration; we read its header and colour table.
    unsafe {
        let p = bmi as *const u8;
        let size = (p as *const u32).read_unaligned() as usize;
        let width = (p.add(4) as *const i32).read_unaligned();
        let height = (p.add(8) as *const i32).read_unaligned();
        let bpp = (p.add(14) as *const u16).read_unaligned();
        let comp = (p.add(16) as *const u32).read_unaligned();
        let used = (p.add(32) as *const u32).read_unaligned() as usize;
        if !(40..=124).contains(&size) || bpp != 8 || comp != 0 || width <= 0 || height <= 0 {
            return None;
        }
        let n = if used == 0 { 256 } else { used.min(256) };
        let t = p.add(size);
        let palette = (0..n)
            .map(|i| [*t.add(i * 4 + 2), *t.add(i * 4 + 1), *t.add(i * 4)])
            .collect();
        let width = width as usize;
        Some(Dib {
            width,
            height: height as usize,
            stride: (width + 3) & !3,
            palette,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn compose(
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> Option<usize> {
    let panel = {
        let mut s = SHOWN.lock().ok()?;
        match s.as_ref() {
            Some(sh) if sh.until > Instant::now() => sh.panel.clone(),
            Some(_) => {
                *s = None;
                return None;
            }
            None => return None,
        }
    };
    crate::note_once(1, "panel asked for at a frame");
    let Some(dib) = read_dib(bmi, usage) else {
        crate::note_once(2, "frame not an 8-bit bottom-up DIB");
        return None;
    };
    if start != 0 || lines as usize != dib.height || bits == 0 {
        crate::note_once(
            5,
            &format!(
                "frame call not whole: start {start} lines {lines} height {}",
                dib.height
            ),
        );
        return None;
    }
    let pal_hash = dib.palette.iter().fold(0xcbf29ce484222325u64, |a, c| {
        (a ^ (u64::from(c[0]) | u64::from(c[1]) << 8 | u64::from(c[2]) << 16))
            .wrapping_mul(0x100000001b3)
    });
    let mut cache = CACHE.lock().ok()?;
    let key = (panel.clone(), pal_hash);
    if cache.as_ref().map(|c| &c.key) != Some(&key) {
        let Some(r) = fit(&panel, &dib.palette, WIDTH.load(Ordering::Relaxed)) else {
            crate::note_once(4, "text rendering failed");
            return None;
        };
        let (px, py) = place(panel.near, r.0, r.1);
        *cache = Some(Rendered {
            key,
            x: px,
            y: py,
            w: r.0,
            h: r.1,
            px: r.2,
        });
    }
    let r = cache.as_ref()?;
    grim_mod_quick_equip::marks::keep_bright(Some([r.x, r.y, r.w as i32, r.h as i32]));
    crate::note_once(
        3,
        &format!("panel drawn {}x{} at {},{}", r.w, r.h, r.x, r.y),
    );
    let total = dib.stride * dib.height;
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != total {
        frame.resize(total, 0);
    }
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    unsafe { std::ptr::copy_nonoverlapping(bits as *const u8, frame.as_mut_ptr(), total) };
    // Game pixel (gx, gy) is window (gx, gy): memory row = sy + (h - 1) - (gy - y), column = sx + (gx - x).
    for row in 0..r.h {
        let gy = r.y + row as i32;
        let mr = sy + (h as i32 - 1) - (gy - y);
        if mr < 0 || mr as usize >= dib.height || gy < y || gy >= y + h as i32 {
            continue;
        }
        for col in 0..r.w {
            let gx = r.x + col as i32;
            let mc = sx + (gx - x);
            if mc < 0 || mc as usize >= dib.width || gx < x || gx >= x + w as i32 {
                continue;
            }
            frame[mr as usize * dib.stride + mc as usize] = r.px[row * r.w + col];
        }
    }
    Some(frame.as_ptr() as usize)
}

/// The panel's top-left corner: right of and below the pointer, or flipped to the other side when it would
/// leave the 1024×768 picture.
pub fn place(near: (i32, i32), w: usize, h: usize) -> (i32, i32) {
    let (w, h) = (w as i32, h as i32);
    let (mx, my) = near;
    let mut x = mx + 18;
    if x + w > 1020 {
        x = mx - 18 - w;
    }
    let mut y = my + 12;
    if y + h > 764 {
        y = (my - 12 - h).max(4);
        if y + h > my - 4 && x <= mx && mx <= x + w {
            y = 764 - h;
        }
    }
    (x.max(4), y.max(4))
}

// ---- colours ----

const BG: [u8; 3] = [18, 14, 8];
const BORDER: [u8; 3] = [214, 168, 52];
const TITLE: [u8; 3] = [255, 214, 74];
const TEXT: [u8; 3] = [236, 226, 196];
const ACCENT: [u8; 3] = [130, 220, 255];
const NOTE: [u8; 3] = [170, 160, 140];
const LEVELS: usize = 8;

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

/// Paragraph kinds, drawn into separate colour channels of the GDI bitmap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Title,
    Text,
    Accent,
    Note,
}

pub fn paragraphs(p: &Panel) -> Vec<(Kind, String)> {
    let mut v = vec![(Kind::Title, p.title.clone())];
    for line in p.body.lines() {
        if let Some(r) = line.strip_prefix('!') {
            v.push((Kind::Accent, r.to_string()));
        } else if let Some(r) = line.strip_prefix('-') {
            v.push((Kind::Note, r.trim_start().to_string()));
        } else {
            v.push((Kind::Text, line.to_string()));
        }
    }
    v
}

/// The tallest panel that fits the 768-line picture with a margin.
const MAX_H: usize = 760;

/// Renders the panel at the set width, or wider (up to 700 px) when it would be taller than the picture; a panel
/// still too tall keeps its top `MAX_H` lines.
fn fit(p: &Panel, pal: &[[u8; 3]], width: usize) -> Option<(usize, usize, Vec<u8>)> {
    let mut r = render(p, pal, width)?;
    for w in [width * 3 / 2, 700] {
        if r.1 <= MAX_H || w <= r.0 {
            break;
        }
        r = render(p, pal, w.min(700))?;
    }
    if r.1 > MAX_H {
        r.2.truncate(r.0 * MAX_H);
        r.1 = MAX_H;
    }
    Some(r)
}

/// Renders the panel: (width, height, palette indices).
fn render(p: &Panel, pal: &[[u8; 3]], width: usize) -> Option<(usize, usize, Vec<u8>)> {
    let paras = paragraphs(p);
    let pad = 7usize;
    let inner = width.saturating_sub(2 * pad).max(60);
    let (h_text, cov) = gdi::draw(&paras, inner)?;
    let h = h_text + 2 * pad;
    let w = width;
    let cols = [TITLE, TEXT, ACCENT, NOTE];
    let mut lut = [[0u8; LEVELS + 1]; 4];
    for (k, c) in cols.iter().enumerate() {
        for (t, slot) in lut[k].iter_mut().enumerate() {
            *slot = nearest(pal, blend(BG, *c, t));
        }
    }
    let bg = nearest(pal, BG);
    let border = nearest(pal, BORDER);
    let dark = nearest(pal, [0, 0, 0]);
    let mut px = vec![bg; w * h];
    for yy in 0..h {
        for xx in 0..w {
            let edge = xx == 0 || yy == 0 || xx == w - 1 || yy == h - 1;
            let edge2 = xx == 1 || yy == 1 || xx == w - 2 || yy == h - 2;
            if edge {
                px[yy * w + xx] = dark;
            } else if edge2 {
                px[yy * w + xx] = border;
            } else if xx >= pad && yy >= pad && xx < pad + inner && yy < pad + h_text {
                let (k, a) = cov[(yy - pad) * inner + (xx - pad)];
                if a > 0 {
                    let t = (usize::from(a) * LEVELS + 127) / 255;
                    if t > 0 {
                        px[yy * w + xx] = lut[k as usize][t.min(LEVELS)];
                    }
                }
            }
        }
    }
    Some((w, h, px))
}

#[cfg(windows)]
mod gdi {
    use super::Kind;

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

    const DT_WORDBREAK: u32 = 0x10;
    const DT_NOPREFIX: u32 = 0x800;
    const DT_CALCRECT: u32 = 0x400;
    const DT_EXPANDTABS: u32 = 0x40;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// Lays out and draws the paragraphs `inner` pixels wide: (height, per pixel (kind, coverage 0..255)).
    pub fn draw(paras: &[(Kind, String)], inner: usize) -> Option<(usize, Vec<(u8, u8)>)> {
        // SAFETY: plain GDI calls on objects we create and delete here; buffers live for the calls.
        unsafe {
            let dc = CreateCompatibleDC(0);
            if dc == 0 {
                return None;
            }
            let face = wide("Tahoma\0");
            let body = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 4, 0, face.as_ptr());
            let bold = CreateFontW(-14, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 4, 0, face.as_ptr());
            let fmt = DT_WORDBREAK | DT_NOPREFIX | DT_EXPANDTABS;
            // Measure.
            let old = SelectObject(dc, body);
            let mut heights = Vec::new();
            let mut total = 0i32;
            for (k, s) in paras {
                SelectObject(dc, if *k == Kind::Title { bold } else { body });
                let w = wide(if s.is_empty() { " " } else { s });
                let mut r = Rect {
                    l: 0,
                    t: 0,
                    r: inner as i32,
                    b: 0,
                };
                DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, fmt | DT_CALCRECT);
                let gap = if *k == Kind::Title { 4 } else { 1 };
                let hh = (r.b - r.t).max(0) + gap;
                heights.push(hh);
                total += hh;
            }
            let height = (total.max(1)) as usize;
            let bih = BitmapInfoHeader {
                size: 40,
                width: inner as i32,
                height: -(height as i32),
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
                SelectObject(dc, old);
                DeleteObject(body);
                DeleteObject(bold);
                DeleteDC(dc);
                return None;
            }
            let oldb = SelectObject(dc, bmp);
            SetBkMode(dc, 1);
            let mut out = vec![(0u8, 0u8); inner * height];
            let mut y = 0i32;
            for ((k, s), hh) in paras.iter().zip(heights) {
                std::ptr::write_bytes(bits, 0, inner * height * 4);
                SelectObject(dc, if *k == Kind::Title { bold } else { body });
                SetTextColor(dc, 0x00FF_FFFF);
                let w = wide(if s.is_empty() { " " } else { s });
                let mut r = Rect {
                    l: 0,
                    t: y,
                    r: inner as i32,
                    b: y + hh,
                };
                DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, fmt);
                GdiFlush();
                let kind = *k as u8;
                for yy in y.max(0) as usize..((y + hh) as usize).min(height) {
                    for xx in 0..inner {
                        let p = bits.add((yy * inner + xx) * 4);
                        let a = (*p).max(*p.add(1)).max(*p.add(2));
                        if a > 0 {
                            out[yy * inner + xx] = (kind, a);
                        }
                    }
                }
                y += hh;
            }
            SelectObject(dc, oldb);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteObject(body);
            DeleteObject(bold);
            DeleteDC(dc);
            Some((height, out))
        }
    }
}

#[cfg(not(windows))]
mod gdi {
    use super::Kind;
    /// Host builds (tests): a fixed-size block per paragraph, no text.
    pub fn draw(paras: &[(Kind, String)], inner: usize) -> Option<(usize, Vec<(u8, u8)>)> {
        let h = paras.len() * 14;
        Some((h, vec![(0, 0); inner * h]))
    }
}
