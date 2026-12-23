//! fit-screen: the game fills the monitor, in a borderless window, without changing the screen mode
//! (docs/re/display.md).
//!
//! The game always draws a 1024×768 picture. In FULLSCREEN it opens a screen-sized pop-up that stays on top
//! (`WS_EX_TOPMOST`) and switches the monitor to a mode from its list, which holds only modes from 1024×768 to
//! 2048×1536 (0x4E0120): on 1440p ultrawide and 4K monitors the picture is either a small box in the middle or the
//! whole desktop is switched to a lower mode. Its own SCALE TO FIT stretches to full height, nearest-neighbour, and
//! only in a mode wider than 1024. Being on top and changing modes is also what makes Alt-Tab fail.
//!
//! This mod:
//! - passes "not fullscreen, no scaling" to the graphics init (two `movzx` at 0x4CA5CE and 0x4CA5D6 become
//!   `xor`): no mode change; the game draws its 1024×768 at the window's top-left with `SetDIBitsToDevice`;
//! - drops `WS_EX_TOPMOST` from the fullscreen window (it already covers the monitor at its own resolution);
//!   in windowed mode makes the window resizable and sizes it for a 1024×768 picture (× `window_zoom`);
//! - scales each `SetDIBitsToDevice` of the picture to the window (`scale`, `filter`), black bars around it;
//!   fast-blit hooks the same import on top of this one, so only the changed area is scaled and sent;
//! - maps the mouse back: the window procedure gets mouse positions in game pixels.
//!
//! When the window is exactly 1024×768 and the picture sits at its top-left (the windowed default), every call
//! passes through unchanged.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use grim_runtime::{ModCtx, ModDef, guard};

mod bars;
mod xbr;
pub use bars::{
    BarHooks, Overlay, PictureHook, TICK_MS, WM_MOUSELEAVE, active, claim, claimed, current,
    generation, put, set_hooks, set_picture_hook,
};

pub static MOD: ModDef = ModDef {
    id: "fit-screen",
    about: "Fullscreen without a mode change, the picture scaled to fill the monitor; Alt-Tab works; resizable window.",
    enabled: true,
    defaults: "# How the 1024x768 picture fills the screen or window: \"fit\" (as large as fits, shape kept, black bars),\n\
               # \"integer\" (largest whole multiple: every pixel the same size, wider bars), \"stretch\" (fills it all,\n\
               # shape not kept), \"off\" (actual size, centred).\n\
               scale = \"fit\"\n\
               # Pixels when the scale is not a whole number: \"sharp\" (crisp, only pixel edges blended), \"nearest\"\n\
               # (crisp, uneven pixel sizes), \"smooth\" (blurred), \"xbr\" (slow: as sharp, with diagonal and curved\n\
               # edges smoothed by Hyllian's xBR edge rules; about 4x the CPU, fewer frames and a laggy mouse on\n\
               # wide or 4K screens).\n\
               filter = \"sharp\"\n\
               # Windowed (the game's FULLSCREEN off): the window can be resized and maximised.\n\
               resizable_window = true\n\
               # Windowed: the starting size as a multiple of 1024x768 (1 to 4), reduced to fit the screen.\n\
               window_zoom = 1",
    init,
};

const ID: &str = "fit-screen";

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// In the startup routine 0x4CA380, the two flags pushed for the graphics init 0x4DF490 (args 3 and 2):
/// `movzx ecx, byte [ebp-0xA6]` (SCALE TO FIT from game.cfg +8) and `movzx edx, byte [ebp-0xA5]` (FULLSCREEN,
/// game.cfg +4). Each becomes `xor reg, reg` and a 5-byte `nop`.
const SCALE_FLAG: u32 = 0x004C_A5CE;
const SCALE_FLAG_OLD: [u8; 7] = [0x0F, 0xB6, 0x8D, 0x5A, 0xFF, 0xFF, 0xFF];
const SCALE_FLAG_NEW: [u8; 7] = [0x31, 0xC9, 0x0F, 0x1F, 0x44, 0x00, 0x00];
const FULL_FLAG: u32 = 0x004C_A5D6;
const FULL_FLAG_OLD: [u8; 7] = [0x0F, 0xB6, 0x95, 0x5B, 0xFF, 0xFF, 0xFF];
const FULL_FLAG_NEW: [u8; 7] = [0x31, 0xD2, 0x0F, 0x1F, 0x44, 0x00, 0x00];

/// The window styles WinMain 0x5188F0 uses: fullscreen `WS_POPUP | WS_VISIBLE` with `WS_EX_TOPMOST`, windowed
/// `WS_VISIBLE` + caption, system menu, minimise and maximise boxes (1030×796).
const STYLE_FULL: u32 = 0x9000_0000;
const STYLE_WINDOWED: u32 = 0x10CB_0000;
const WS_EX_TOPMOST: u32 = 0x8;
const WS_THICKFRAME: u32 = 0x0004_0000;

/// The game's picture.
const GW: i32 = 1024;
const GH: i32 = 768;

// ---- settings ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scale {
    Fit,
    Integer,
    Stretch,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    Sharp,
    Nearest,
    Smooth,
    /// `sharp`, with xBR edge smoothing (`xbr.rs`).
    Xbr,
}

static SCALE: AtomicU8 = AtomicU8::new(0);
static FILTER: AtomicU8 = AtomicU8::new(0);
static RESIZABLE: AtomicBool = AtomicBool::new(true);
static ZOOM: AtomicU8 = AtomicU8::new(1);

fn scale() -> Scale {
    match SCALE.load(Ordering::Relaxed) {
        1 => Scale::Integer,
        2 => Scale::Stretch,
        3 => Scale::Off,
        _ => Scale::Fit,
    }
}

fn filter() -> Filter {
    match FILTER.load(Ordering::Relaxed) {
        1 => Filter::Nearest,
        2 => Filter::Smooth,
        3 => Filter::Xbr,
        _ => Filter::Sharp,
    }
}

// ---- layout ----

/// Where the picture goes in a client area of `cw`×`ch`: at (`dx`, `dy`), `dw`×`dh` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub cw: i32,
    pub ch: i32,
    pub dx: i32,
    pub dy: i32,
    pub dw: i32,
    pub dh: i32,
}

impl Layout {
    /// The picture at its own size at the top-left: nothing to do.
    pub fn identity(&self) -> bool {
        (self.dx, self.dy, self.dw, self.dh) == (0, 0, GW, GH)
    }
}

fn layout(cw: i32, ch: i32, s: Scale) -> Layout {
    let (cw, ch) = (cw.max(1), ch.max(1));
    let fit = || {
        if cw as i64 * 3 >= ch as i64 * 4 {
            ((ch * 4 / 3).max(1), ch)
        } else {
            (cw, (cw * 3 / 4).max(1))
        }
    };
    let (dw, dh) = match s {
        Scale::Fit => fit(),
        Scale::Stretch => (cw, ch),
        Scale::Integer => {
            let k = (cw / GW).min(ch / GH);
            if k >= 1 { (GW * k, GH * k) } else { fit() }
        }
        Scale::Off => {
            if cw >= GW && ch >= GH {
                (GW, GH)
            } else {
                fit()
            }
        }
    };
    Layout {
        cw,
        ch,
        dx: (cw - dw) / 2,
        dy: (ch - dh) / 2,
        dw,
        dh,
    }
}

/// A window position (client pixels) as a game pixel. Outside the picture it is held at the nearest edge.
fn to_game(l: &Layout, x: i32, y: i32) -> (i32, i32) {
    let gx = ((x - l.dx) as i64 * GW as i64).div_euclid(l.dw as i64);
    let gy = ((y - l.dy) as i64 * GH as i64).div_euclid(l.dh as i64);
    (
        gx.clamp(0, GW as i64 - 1) as i32,
        gy.clamp(0, GH as i64 - 1) as i32,
    )
}

/// For each of `n` output pixels along one axis: the two source pixels it blends and the weight of the second
/// (0..=256), for `src` source pixels.
fn axis(src: i32, n: i32, f: Filter) -> Vec<(u16, u16, u16)> {
    let s = n as f64 / src as f64;
    let last = src - 1;
    (0..n)
        .map(|i| {
            let c = (i as f64 + 0.5) / s;
            if f == Filter::Nearest || n == src {
                let a = (c.floor() as i32).clamp(0, last) as u16;
                return (a, a, 0);
            }
            let p = c - 0.5;
            let a = p.floor();
            let mut t = p - a;
            if matches!(f, Filter::Sharp | Filter::Xbr) && s > 1.0 {
                t = ((t - 0.5) * s + 0.5).clamp(0.0, 1.0);
            }
            let a = a as i32;
            let (a, b) = (a.clamp(0, last) as u16, (a + 1).clamp(0, last) as u16);
            let w = (t * 256.0).round() as u16;
            match w {
                0 => (a, a, 0),
                256 => (b, b, 0),
                _ => (a, b, w),
            }
        })
        .collect()
}

/// The output range `lo..hi` (along one axis) whose pixels read any source pixel in `g0..=g1`.
fn touched(tab: &[(u16, u16, u16)], g0: i32, g1: i32) -> Option<(usize, usize)> {
    let hit = |&(a, b, _): &(u16, u16, u16)| (b as i32) >= g0 && (a as i32) <= g1;
    let lo = tab.iter().position(hit)?;
    let hi = tab.iter().rposition(hit)? + 1;
    Some((lo, hi))
}

fn lerp(c0: u32, c1: u32, w: u32) -> u32 {
    if w == 0 {
        return c0;
    }
    let v = 256 - w;
    let rb = (((c0 & 0xFF00FF) * v + (c1 & 0xFF00FF) * w) >> 8) & 0xFF00FF;
    let g = (((c0 & 0xFF00) * v + (c1 & 0xFF00) * w) >> 8) & 0xFF00;
    rb | g
}

/// The game's 8-bit picture: pixel (gx, gy) is `bits[(oy - gy) * stride + gx - ox]`.
struct Src<'a> {
    bits: &'a [u8],
    stride: usize,
    ox: i64,
    oy: i64,
    pal: [u32; 256],
}

impl Src<'_> {
    #[inline]
    fn row(&self, gy: u16) -> usize {
        (self.oy - gy as i64) as usize * self.stride
    }
    #[inline]
    fn px(&self, row: usize, gx: u16) -> u32 {
        self.pal[self.bits[row + (gx as i64 - self.ox) as usize] as usize]
    }
}

/// Our 32-bit picture of the whole client area (bottom-up, as gdi32 wants it), with the tables for its layout.
struct Out {
    lay: Layout,
    filter: Filter,
    cols: Vec<(u16, u16, u16)>,
    rows: Vec<(u16, u16, u16)>,
    buf: Vec<u32>,
    /// The game picture (1024×768 palette indices, top row first) and colour table last scaled: calls that
    /// change nothing cost a compare only (the loading screen copies its unchanged picture ~1 200 times a
    /// second; fast-blit, when on, already cuts those calls down).
    seen: Vec<u8>,
    pal: [u32; 256],
    /// The `xbr` filter's edge rules (`None` for the others).
    xbr: Option<xbr::Xbr>,
}

impl Out {
    fn new(lay: Layout, filter: Filter) -> Out {
        let (cols, rows) = (axis(GW, lay.dw, filter), axis(GH, lay.dh, filter));
        Out {
            lay,
            filter,
            xbr: (filter == Filter::Xbr).then(|| xbr::Xbr::new(&cols, &rows)),
            cols,
            rows,
            buf: vec![0; lay.cw as usize * lay.ch as usize],
            seen: vec![0; (GW * GH) as usize],
            pal: [0; 256],
        }
    }

    /// After `sync` (`changed` None) or `changes` (the box it returned): brings the filter's own state up to date
    /// and returns the game-pixel box whose output must be recomputed (`xbr`: the box plus the 2 pixels its edge
    /// rules reach).
    fn refresh(&mut self, changed: Option<(i32, i32, i32, i32)>) -> (i32, i32, i32, i32) {
        let all = (0, GW - 1, 0, GH - 1);
        let Some(x) = self.xbr.as_mut() else {
            return changed.unwrap_or(all);
        };
        let (c0, c1, r0, r1) = match changed {
            None => {
                x.palette(&self.pal);
                all
            }
            Some((c0, c1, r0, r1)) => (
                (c0 - 2).max(0),
                (c1 + 2).min(GW - 1),
                (r0 - 2).max(0),
                (r1 + 2).min(GH - 1),
            ),
        };
        x.rules(&self.seen, (c0, c1), (r0, r1));
        (c0, c1, r0, r1)
    }

    /// Takes the whole picture and colour table from `src` as seen.
    fn sync(&mut self, src: &Src) {
        self.pal = src.pal;
        for gy in 0..GH as usize {
            let o = src.row(gy as u16) + (-src.ox) as usize;
            self.seen[gy * GW as usize..][..GW as usize]
                .copy_from_slice(&src.bits[o..o + GW as usize]);
        }
    }

    /// Compares game pixels `x0..=x1` × `y0..=y1` of `src` with what was seen, takes them as seen, and returns the
    /// bounding box of those that changed.
    fn changes(
        &mut self,
        src: &Src,
        (x0, x1): (i32, i32),
        (y0, y1): (i32, i32),
    ) -> Option<(i32, i32, i32, i32)> {
        let mut bb: Option<(i32, i32, i32, i32)> = None;
        let n = (x1 - x0 + 1) as usize;
        for gy in y0..=y1 {
            let o = src.row(gy as u16) + (x0 as i64 - src.ox) as usize;
            let a = &src.bits[o..o + n];
            let b = &mut self.seen[gy as usize * GW as usize + x0 as usize..][..n];
            if a == b {
                continue;
            }
            let first = a
                .iter()
                .zip(b.iter())
                .position(|(p, q)| p != q)
                .unwrap_or(0) as i32;
            let last = (n
                - 1
                - a.iter()
                    .rev()
                    .zip(b.iter().rev())
                    .position(|(p, q)| p != q)
                    .unwrap_or(0)) as i32;
            b.copy_from_slice(a);
            let (c0, c1) = (x0 + first, x0 + last);
            bb = Some(match bb {
                None => (c0, c1, gy, gy),
                Some((p0, p1, q0, _)) => (p0.min(c0), p1.max(c1), q0, gy),
            });
        }
        bb
    }

    /// Recomputes picture pixels `i0..i1` × `j0..j1` (picture coordinates).
    fn render(&mut self, src: &Src, (i0, i1): (usize, usize), (j0, j1): (usize, usize)) {
        let (cw, ch) = (self.lay.cw as usize, self.lay.ch as usize);
        let (dx, dy) = (self.lay.dx as usize, self.lay.dy as usize);
        if let Some(x) = &self.xbr {
            // From the seen copy: the rules were made from it (`refresh`).
            x.render(
                &self.seen,
                &self.pal,
                (&self.cols, &self.rows),
                &mut self.buf,
                (cw, ch, dx, dy),
                (i0, i1),
                (j0, j1),
            );
            return;
        }
        let cols = &self.cols[i0..i1];
        for j in j0..j1 {
            let (ra, rb, wy) = self.rows[j];
            let (pa, pb) = (src.row(ra), src.row(rb));
            let wy = wy as u32;
            let o = (ch - 1 - (dy + j)) * cw + dx + i0;
            let line = &mut self.buf[o..o + cols.len()];
            for (d, &(ca, cb, wx)) in line.iter_mut().zip(cols) {
                let wx = wx as u32;
                let top = lerp(src.px(pa, ca), src.px(pa, cb), wx);
                *d = if wy == 0 {
                    top
                } else {
                    lerp(top, lerp(src.px(pb, ca), src.px(pb, cb), wx), wy)
                };
            }
        }
    }
}

static OUT: Mutex<Option<Out>> = Mutex::new(None);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static WNDPROC_ORIG: AtomicUsize = AtomicUsize::new(0);
static REGISTER_ORIG: AtomicUsize = AtomicUsize::new(0);
static CREATE_ORIG: AtomicUsize = AtomicUsize::new(0);
/// The game's window (from `CreateWindowExA`).
static HWND: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicBool = AtomicBool::new(false);
/// Set by `WM_PAINT` (and at start): the next picture is sent whole.
static FORCE: AtomicBool = AtomicBool::new(true);

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;
type WndProcFn = extern "system" fn(isize, u32, usize, isize) -> isize;
type RegisterFn = extern "system" fn(*const WndClassA) -> u16;
type CreateFn = extern "system" fn(
    u32,
    usize,
    usize,
    u32,
    i32,
    i32,
    i32,
    i32,
    isize,
    isize,
    isize,
    usize,
) -> isize;

#[repr(C)]
#[derive(Clone, Copy)]
struct WndClassA {
    style: u32,
    wnd_proc: usize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: usize,
    class_name: usize,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(windows)]
mod sys {
    use super::Rect;
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetClientRect(hwnd: isize, r: *mut Rect) -> i32;
        pub fn AdjustWindowRectEx(r: *mut Rect, style: u32, menu: i32, ex: u32) -> i32;
        pub fn GetSystemMetrics(i: i32) -> i32;
    }
}

/// The client size of `hwnd`.
fn client(hwnd: isize) -> Option<(i32, i32)> {
    #[cfg(windows)]
    {
        let mut r = Rect::default();
        // SAFETY: plain Win32 call writing into our RECT.
        if hwnd == 0 || unsafe { sys::GetClientRect(hwnd, &mut r) } == 0 {
            return None;
        }
        Some((r.right - r.left, r.bottom - r.top))
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

// ---- the picture ----

/// Reads what we need of the game's BITMAPINFO: width, height, bit count, compression, colours used, and the colour
/// table as pixels.
///
/// # Safety
/// `bmi` points to a valid BITMAPINFO (the game passes it to gdi32 in the same call).
unsafe fn read_bmi(bmi: usize) -> Option<(i32, i32, [u32; 256])> {
    let p = bmi as *const u8;
    // SAFETY: per the contract; unaligned reads of the header's fixed fields.
    let (hsize, bw, bh, bpp, comp, used) = unsafe {
        (
            (p as *const u32).read_unaligned(),
            (p.add(4) as *const i32).read_unaligned(),
            (p.add(8) as *const i32).read_unaligned(),
            (p.add(14) as *const u16).read_unaligned(),
            (p.add(16) as *const u32).read_unaligned(),
            (p.add(32) as *const u32).read_unaligned(),
        )
    };
    if bpp != 8 || comp != 0 || !(40..=124).contains(&hsize) || used > 256 || bw <= 0 || bh <= 0 {
        return None;
    }
    let n = if used == 0 { 256 } else { used as usize };
    let mut pal = [0u32; 256];
    for (k, e) in pal.iter_mut().enumerate().take(n) {
        // SAFETY: gdi32 reads the same table in this call; RGBQUAD is blue, green, red, 0: as a little-endian u32,
        // the 32-bit DIB pixel.
        *e = unsafe { (p.add(hsize as usize + 4 * k) as *const u32).read_unaligned() } & 0xFF_FFFF;
    }
    Some((bw, bh, pal))
}

/// Scales one `SetDIBitsToDevice` call of the game's picture and sends the result. `None`: not ours to scale (the
/// caller passes the call on unchanged).
#[allow(clippy::too_many_arguments)]
fn scaled(
    orig: SetDibFn,
    dc: isize,
    (x, y, w, h): (i32, i32, u32, u32),
    (sx, sy, start, lines): (i32, i32, u32, u32),
    bits: usize,
    bmi: usize,
    usage: u32,
) -> Option<i32> {
    let hwnd = HWND.load(Ordering::Relaxed) as isize;
    if bits == 0 || bmi == 0 || usage != 0 || start != 0 || hwnd == 0 || !on_window(dc, hwnd) {
        return None;
    }
    if STATS_ON.load(Ordering::Relaxed) {
        stats_call();
    }
    let (cw, ch) = client(hwnd)?;
    let lay = layout(cw, ch, scale());
    let mut guard = OUT.lock().unwrap_or_else(|e| e.into_inner());
    if lay.identity() {
        *guard = None;
        return None;
    }
    // SAFETY: the game passes a valid BITMAPINFO to gdi32 in this call.
    let Some((bw, bh, pal)) = (unsafe { read_bmi(bmi) }) else {
        return log_pass("not an 8-bit DIB with a colour table");
    };
    // Bottom-up, all lines given: DIB column c shows at window x `c + ox`, memory row r at window y `oy - r`
    // (as in fast-blit). The whole 1024×768 picture must be inside the DIB.
    let ox = x as i64 - sx as i64;
    let oy = y as i64 + h as i64 - 1 + sy as i64;
    if lines as i32 != bh
        || ox > 0
        || GW as i64 - 1 - ox >= bw as i64
        || oy < GH as i64 - 1
        || oy >= bh as i64
    {
        return log_pass(&format!(
            "dest {x},{y} {w}x{h} src {sx},{sy} DIB {bw}x{bh} lines {lines}"
        ));
    }
    let stride = (bw as usize).div_ceil(4) * 4;
    let src = Src {
        // SAFETY: a bottom-up 8-bit DIB of `bh` lines holds `stride * bh` bytes; gdi32 reads them in this call.
        bits: unsafe { std::slice::from_raw_parts(bits as *const u8, stride * bh as usize) },
        stride,
        ox,
        oy,
        pal,
    };
    let f = filter();
    let fresh = !matches!(guard.as_ref(), Some(o) if o.lay == lay && o.filter == f);
    if fresh {
        *guard = Some(Out::new(lay, f));
        bars::GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    let out = guard.as_mut()?;
    // After a repaint the window's image may be gone (Alt-Tab, minimise): send everything, bars included.
    let force = FORCE.swap(false, Ordering::Relaxed);
    // The game pixels this call covers.
    let (g0x, g1x) = (x.max(0), (x + w as i32).min(GW) - 1);
    let (g0y, g1y) = (y.max(0), (y + h as i32).min(GH) - 1);
    let t0 = STATS_ON
        .load(Ordering::Relaxed)
        .then(std::time::Instant::now);
    let why = if fresh {
        0
    } else if force {
        1
    } else if out.pal != src.pal {
        2
    } else {
        3
    };
    let (rx, ry, rw, rh) = if why < 3 {
        // The whole client area, black bars included.
        out.sync(&src);
        out.refresh(None);
        out.render(&src, (0, lay.dw as usize), (0, lay.dh as usize));
        (0, 0, lay.cw, lay.ch)
    } else {
        if g0x > g1x || g0y > g1y {
            return Some(lines as i32);
        }
        let Some(bb) = out.changes(&src, (g0x, g1x), (g0y, g1y)) else {
            return Some(lines as i32);
        };
        let (c0, c1, r0, r1) = out.refresh(Some(bb));
        let (Some(cx), Some(cy)) = (touched(&out.cols, c0, c1), touched(&out.rows, r0, r1)) else {
            return Some(lines as i32);
        };
        out.render(&src, cx, cy);
        (
            lay.dx + cx.0 as i32,
            lay.dy + cy.0 as i32,
            (cx.1 - cx.0) as i32,
            (cy.1 - cy.0) as i32,
        )
    };
    if let Some(t0) = t0 {
        stats(why, t0.elapsed(), rw as u64 * rh as u64);
    }
    let info = BitmapInfoHeader {
        size: 40,
        width: lay.cw,
        height: lay.ch,
        planes: 1,
        bit_count: 32,
        compression: 0,
        size_image: 0,
        x_ppm: 0,
        y_ppm: 0,
        clr_used: 0,
        clr_important: 0,
    };
    // Bottom-up: the rectangle's lower-left corner is memory row ch - (ry + rh).
    orig(
        dc,
        rx,
        ry,
        rw as u32,
        rh as u32,
        rx,
        lay.ch - (ry + rh),
        0,
        lay.ch as u32,
        out.buf.as_ptr() as usize,
        &info as *const BitmapInfoHeader as usize,
        0,
    );
    Some(lines as i32)
}

/// `stats = true` (not in the defaults; for measuring): every 10 s the loader log gets the scaling work done since
/// the last line.
static STATS_ON: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Stats {
    since: Option<std::time::Instant>,
    /// Pictures scaled whole after a new layout, a repaint, a colour-table change; and partial ones.
    count: [u32; 4],
    time: [std::time::Duration; 4],
    max: std::time::Duration,
    pixels: u64,
    /// The game's picture calls: count, the previous one, the longest gap between two.
    calls: u32,
    last: Option<std::time::Instant>,
    gap: std::time::Duration,
}

/// Counts one picture call of the game (with `stats`), for the longest gap between pictures.
fn stats_call() {
    let mut g = STATS.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(Stats::default);
    let now = std::time::Instant::now();
    if let Some(l) = s.last {
        s.gap = s.gap.max(now - l);
    }
    s.last = Some(now);
    s.calls += 1;
}

static STATS: Mutex<Option<Stats>> = Mutex::new(None);

fn stats(why: usize, took: std::time::Duration, pixels: u64) {
    let mut g = STATS.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(Stats::default);
    let since = *s.since.get_or_insert_with(std::time::Instant::now);
    s.count[why] += 1;
    s.time[why] += took;
    s.max = s.max.max(took);
    s.pixels += pixels;
    let el = since.elapsed();
    if el.as_secs() >= 10 {
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        grim_runtime::log(&format!(
            "{ID} stats {:.1} s: whole new/repaint/colours {}/{}/{} ({:.0}/{:.0}/{:.0} ms), partial {} ({:.0} ms), \
             max {:.1} ms, {:.1} Mpx; {} picture calls, longest gap {:.0} ms",
            el.as_secs_f64(),
            s.count[0],
            s.count[1],
            s.count[2],
            ms(s.time[0]),
            ms(s.time[1]),
            ms(s.time[2]),
            s.count[3],
            ms(s.time[3]),
            ms(s.max),
            s.pixels as f64 / 1e6,
            s.calls,
            ms(s.gap)
        ));
        let last = s.last;
        *s = Stats::default();
        s.last = last;
    }
}

fn log_pass(what: &str) -> Option<i32> {
    if !LOGGED.swap(true, Ordering::Relaxed) {
        grim_runtime::log(&format!("{ID}: not scaled, passed through: {what}"));
    }
    None
}

#[cfg(windows)]
fn on_window(dc: isize, hwnd: isize) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn WindowFromDC(dc: isize) -> isize;
    }
    // SAFETY: plain Win32 call; any handle value is accepted.
    unsafe { WindowFromDC(dc) == hwnd }
}
#[cfg(not(windows))]
fn on_window(_dc: isize, _hwnd: isize) -> bool {
    true
}

#[allow(clippy::too_many_arguments)]
extern "system" fn set_dib_detour(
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
    // SAFETY: what the import slot held before our hook; same signature.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    guard::call_or(
        ID,
        || {
            scaled(
                orig,
                dc,
                (x, y, w, h),
                (sx, sy, start, lines),
                bits,
                bmi,
                usage,
            )
        },
        || None,
    )
    .unwrap_or_else(|| orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage))
}

// ---- the window ----

const WM_PAINT: u32 = 0x0F;
const WM_TIMER: u32 = 0x113;
const WM_MOUSEFIRST: u32 = 0x200;
const WM_MOUSEWHEEL: u32 = 0x20A;
const WM_MOUSELAST: u32 = 0x20E;

/// Mouse messages carry client positions; the game expects them in its 1024×768 pixels. (The wheel messages carry
/// screen positions and are left alone.)
fn map_mouse(hwnd: isize, msg: u32, lp: isize) -> isize {
    if !(WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg) || msg == WM_MOUSEWHEEL || msg == 0x20E {
        return lp;
    }
    let Some((cw, ch)) = client(hwnd) else {
        return lp;
    };
    let lay = layout(cw, ch, scale());
    if lay.identity() {
        return lp;
    }
    let (x, y) = (
        lp as u32 as u16 as i16 as i32,
        (lp as u32 >> 16) as u16 as i16 as i32,
    );
    let (gx, gy) = to_game(&lay, x, y);
    ((gy as u32) << 16 | (gx as u32 & 0xFFFF)) as i32 as isize
}

extern "system" fn wnd_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == WM_PAINT {
        FORCE.store(true, Ordering::Relaxed);
    }
    if let Some(h) = bars::hooks() {
        // The bar painter's own timer (it guards its own callbacks); not while an overlay has the bars.
        if msg == WM_TIMER && wp == bars::TIMER_ID {
            if !bars::claimed() {
                (h.tick)();
            }
            return 0;
        }
    }
    if bars::routing() {
        // The bar painter's (or an overlay's) share of the mouse.
        if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg) {
            match guard::call_or(ID, || bars::mouse(hwnd, msg, wp, lp), || bars::Route::Game) {
                bars::Route::Game => {}
                bars::Route::Painter => return 0,
                bars::Route::Park => {
                    // SAFETY: the game's window procedure, stored when the class was registered.
                    let orig: WndProcFn =
                        unsafe { std::mem::transmute(WNDPROC_ORIG.load(Ordering::Relaxed)) };
                    orig(hwnd, WM_MOUSEFIRST, 0, bars::PARKED);
                    return 0;
                }
            }
        }
    }
    let lp = guard::call_or(ID, || map_mouse(hwnd, msg, lp), || lp);
    // SAFETY: the game's window procedure, stored when the class was registered.
    let orig: WndProcFn = unsafe { std::mem::transmute(WNDPROC_ORIG.load(Ordering::Relaxed)) };
    let r = orig(hwnd, msg, wp, lp);
    if msg == WM_PAINT && (bars::hooks().is_some() || bars::claimed()) {
        // The bars come back at once, not with the game's next picture.
        guard::call(ID, bars::resend_sides);
    }
    r
}

extern "system" fn register_detour(wc: *const WndClassA) -> u16 {
    // SAFETY: the original `RegisterClassA`, stored before the import slot was swapped.
    let orig: RegisterFn = unsafe { std::mem::transmute(REGISTER_ORIG.load(Ordering::Relaxed)) };
    if wc.is_null() || WNDPROC_ORIG.load(Ordering::Relaxed) != 0 {
        return orig(wc);
    }
    // SAFETY: the game passes a valid WNDCLASSA; we pass a copy on with our procedure in front of its own.
    let mut c = unsafe { *wc };
    WNDPROC_ORIG.store(c.wnd_proc, Ordering::Relaxed);
    c.wnd_proc = wnd_proc as *const () as usize;
    orig(&c)
}

/// The windowed window's size for a client area of 1024×768 × `window_zoom` (reduced to fit the screen).
#[cfg(windows)]
fn windowed_size(style: u32) -> Option<(i32, i32)> {
    // SAFETY: plain Win32 calls.
    let (sw, sh) = unsafe { (sys::GetSystemMetrics(0), sys::GetSystemMetrics(1)) };
    let mut z = ZOOM.load(Ordering::Relaxed).clamp(1, 4) as i32;
    loop {
        let mut r = Rect {
            left: 0,
            top: 0,
            right: GW * z,
            bottom: GH * z,
        };
        // SAFETY: as above, into our RECT.
        if unsafe { sys::AdjustWindowRectEx(&mut r, style, 0, 0) } == 0 {
            return None;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if z == 1 || (w <= sw && h <= sh) {
            return Some((w, h));
        }
        z -= 1;
    }
}
#[cfg(not(windows))]
fn windowed_size(_style: u32) -> Option<(i32, i32)> {
    None
}

/// The bar painter's timer on the game window (window thread: `CreateWindowExA` runs there).
#[cfg(windows)]
fn start_timer(hwnd: isize) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetTimer(hwnd: isize, id: usize, ms: u32, f: usize) -> usize;
    }
    // SAFETY: plain Win32 call; no callback (WM_TIMER goes to the window procedure).
    if unsafe { SetTimer(hwnd, bars::TIMER_ID, bars::TICK_MS, 0) } == 0 {
        grim_runtime::log(&format!("{ID}: could not start the bar timer"));
    }
}
#[cfg(not(windows))]
fn start_timer(_hwnd: isize) {}

#[allow(clippy::too_many_arguments)]
extern "system" fn create_detour(
    ex: u32,
    class: usize,
    name: usize,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: isize,
    menu: isize,
    inst: isize,
    param: usize,
) -> isize {
    // SAFETY: the original `CreateWindowExA`, stored before the import slot was swapped.
    let orig: CreateFn = unsafe { std::mem::transmute(CREATE_ORIG.load(Ordering::Relaxed)) };
    let (ex, style, w, h) = guard::call_or(
        ID,
        || {
            if parent != 0 {
                (ex, style, w, h)
            } else if style == STYLE_FULL && ex & WS_EX_TOPMOST != 0 {
                grim_runtime::log(&format!(
                    "{ID}: fullscreen: borderless {w}x{h} window, not on top, no mode change"
                ));
                (ex & !WS_EX_TOPMOST, style, w, h)
            } else if style == STYLE_WINDOWED {
                let style = if RESIZABLE.load(Ordering::Relaxed) {
                    style | WS_THICKFRAME
                } else {
                    style
                };
                let (w, h) = windowed_size(style).unwrap_or((w, h));
                grim_runtime::log(&format!("{ID}: windowed: {w}x{h} window"));
                (ex, style, w, h)
            } else {
                (ex, style, w, h)
            }
        },
        || (ex, style, w, h),
    );
    let hwnd = orig(
        ex, class, name, style, x, y, w, h, parent, menu, inst, param,
    );
    if parent == 0 && (style & !WS_THICKFRAME == STYLE_WINDOWED || style == STYLE_FULL) {
        HWND.store(hwnd as usize, Ordering::Relaxed);
        if hwnd != 0 && bars::hooks().is_some() {
            start_timer(hwnd);
        }
    }
    hwnd
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let get = |k: &str| {
        ctx.settings()
            .get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    let s = match get("scale").as_str() {
        "integer" => Scale::Integer,
        "stretch" => Scale::Stretch,
        "off" => Scale::Off,
        "fit" | "" => Scale::Fit,
        other => {
            return Err(format!(
                "scale = \"{other}\": use fit, integer, stretch or off"
            ));
        }
    };
    let f = match get("filter").as_str() {
        "nearest" => Filter::Nearest,
        "smooth" => Filter::Smooth,
        "xbr" => Filter::Xbr,
        "sharp" | "" => Filter::Sharp,
        other => {
            return Err(format!(
                "filter = \"{other}\": use sharp, nearest, smooth or xbr"
            ));
        }
    };
    SCALE.store(s as u8, Ordering::Relaxed);
    FILTER.store(f as u8, Ordering::Relaxed);
    RESIZABLE.store(ctx.bool("resizable_window"), Ordering::Relaxed);
    xbr::MAX_THREADS.store(
        ctx.settings()
            .get("threads")
            .and_then(|v| v.as_integer())
            .unwrap_or(0)
            .clamp(0, 64) as usize,
        Ordering::Relaxed,
    );
    STATS_ON.store(
        ctx.settings()
            .get("stats")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        Ordering::Relaxed,
    );
    ZOOM.store(
        ctx.int("window_zoom").unwrap_or(1).clamp(1, 4) as u8,
        Ordering::Relaxed,
    );
    ctx.patch(FULL_FLAG, &FULL_FLAG_OLD, &FULL_FLAG_NEW)?;
    ctx.patch(SCALE_FLAG, &SCALE_FLAG_OLD, &SCALE_FLAG_NEW)?;
    // SAFETY: the detours have the exact signatures of the functions they replace.
    unsafe {
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?;
        SET_DIB_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "USER32.dll",
            "RegisterClassA",
            register_detour as *const () as usize,
        )?;
        REGISTER_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "USER32.dll",
            "CreateWindowExA",
            create_detour as *const () as usize,
        )?;
        CREATE_ORIG.store(o, Ordering::Relaxed);
    }
    ctx.log(&format!(
        "no screen mode change; picture scale {s:?}, filter {f:?}"
    ));
    bars::ACTIVE.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["scale"].as_str(), Some("fit"));
        assert_eq!(t["filter"].as_str(), Some("sharp"));
        assert_eq!(t["window_zoom"].as_integer(), Some(1));
    }

    #[test]
    fn layouts() {
        // 3440×1440: full height, 4:3, centred.
        assert_eq!(
            layout(3440, 1440, Scale::Fit),
            Layout {
                cw: 3440,
                ch: 1440,
                dx: 760,
                dy: 0,
                dw: 1920,
                dh: 1440
            }
        );
        // 4K: integer gives 2×.
        let l = layout(3840, 2160, Scale::Integer);
        assert_eq!((l.dx, l.dy, l.dw, l.dh), (896, 312, 2048, 1536));
        // Too small for integer or off: fit.
        assert_eq!(
            layout(800, 600, Scale::Integer),
            layout(800, 600, Scale::Fit)
        );
        assert_eq!(layout(800, 600, Scale::Off), layout(800, 600, Scale::Fit));
        assert_eq!(layout(1920, 1080, Scale::Stretch).dw, 1920);
        let l = layout(1920, 1080, Scale::Off);
        assert_eq!((l.dx, l.dy, l.dw, l.dh), (448, 156, 1024, 768));
        assert!(layout(1024, 768, Scale::Fit).identity());
        assert!(!layout(1280, 768, Scale::Fit).identity());
    }

    #[test]
    fn mouse_maps_back() {
        let l = layout(3440, 1440, Scale::Fit);
        assert_eq!(to_game(&l, 760, 0), (0, 0));
        assert_eq!(to_game(&l, 760 + 1919, 1439), (1023, 767));
        assert_eq!(to_game(&l, 0, 2000), (0, 767));
        assert_eq!(to_game(&l, 760 + 960, 720), (512, 384));
    }

    #[test]
    fn integer_scale_is_exact_with_every_filter() {
        for f in [Filter::Sharp, Filter::Nearest] {
            let t = axis(4, 8, f);
            assert_eq!(
                t.iter().map(|e| (e.0, e.2)).collect::<Vec<_>>(),
                vec![
                    (0, 0),
                    (0, 0),
                    (1, 0),
                    (1, 0),
                    (2, 0),
                    (2, 0),
                    (3, 0),
                    (3, 0)
                ],
                "{f:?}"
            );
        }
        // Smooth blends between pixels even at 2×.
        assert!(axis(4, 8, Filter::Smooth).iter().any(|e| e.2 != 0));
        // 1:1 never blends.
        assert!(axis(1024, 1024, Filter::Smooth).iter().all(|e| e.2 == 0));
    }

    #[test]
    fn sharp_blends_only_at_pixel_edges() {
        // 1.875× (768 -> 1440): each source pixel is 1.875 output pixels; at most one output pixel per source
        // pixel edge is blended (smooth blends nearly all of them).
        let t = axis(768, 1440, Filter::Sharp);
        let blended = t.iter().filter(|e| e.2 != 0).count();
        assert!(blended > 0 && blended <= 768, "{blended}");
        let smooth = axis(768, 1440, Filter::Smooth)
            .iter()
            .filter(|e| e.2 != 0)
            .count();
        assert!(smooth > 1300, "{smooth}");
        // 4.5×: most output pixels are a single source pixel.
        let b = axis(100, 450, Filter::Sharp)
            .iter()
            .filter(|e| e.2 != 0)
            .count();
        assert!(b <= 100, "{b}");
        // Monotonic, covers the whole source.
        assert!(t.windows(2).all(|p| p[0].0 <= p[1].0));
        assert_eq!((t[0].0, t[1439].0), (0, 767));
    }

    #[test]
    fn touched_range() {
        let t = axis(4, 8, Filter::Nearest);
        assert_eq!(touched(&t, 1, 1), Some((2, 4)));
        assert_eq!(touched(&t, 0, 3), Some((0, 8)));
        let s = axis(4, 8, Filter::Smooth);
        // Bilinear: pixel 1's neighbours read it too.
        let (lo, hi) = touched(&s, 1, 1).unwrap();
        assert!(lo < 2 && hi > 4);
    }

    #[test]
    fn lerp_channels() {
        assert_eq!(lerp(0x000000, 0xFFFFFF, 128), 0x7F7F7F);
        assert_eq!(lerp(0x123456, 0xABCDEF, 0), 0x123456);
        assert_eq!(lerp(0xFF0000, 0x0000FF, 64), 0xBF003F);
    }

    /// A picture of flat areas with lines, rectangles and diagonals (so edge rules fire in some places only), in a
    /// 1024×768 bottom-up DIB at the window's top-left; returns (bits, stride, oy, palette).
    fn shapes() -> (Vec<u8>, usize, i64, [u32; 256]) {
        let stride = GW as usize;
        let oy = (GH - 1) as i64;
        let mut bits = vec![0u8; stride * GH as usize];
        let mut put = |x: i32, y: i32, c: u8| {
            if (0..GW).contains(&x) && (0..GH).contains(&y) {
                bits[(oy - y as i64) as usize * stride + x as usize] = c;
            }
        };
        for t in 0..700 {
            put(t, t, 1);
            put(1023 - t, t / 2, 2);
            put(t + 100, 400 + (t as f64 * 0.3) as i32, 3);
        }
        for y in 500..600 {
            for x in 600..760 {
                put(x, y, if (x + y) % 37 < 3 { 5 } else { 4 });
            }
        }
        let mut pal = [0u32; 256];
        for (k, p) in pal.iter_mut().enumerate() {
            *p = (k as u32 * 0x31_57_7B) & 0xFF_FFFF;
        }
        pal[0] = 0x10_2030;
        (bits, stride, oy, pal)
    }

    #[test]
    fn xbr_partial_update_matches_whole_frame() {
        let (mut bits, stride, oy, pal) = shapes();
        for (cw, ch) in [(3440, 1440), (1500, 1000), (3840, 2160)] {
            let lay = layout(cw, ch, Scale::Fit);
            fn mk(bits: &[u8], stride: usize, oy: i64, pal: [u32; 256]) -> Src<'_> {
                Src {
                    bits,
                    stride,
                    ox: 0,
                    oy,
                    pal,
                }
            }

            let mut a = Out::new(lay, Filter::Xbr);
            a.sync(&mk(&bits, stride, oy, pal));
            a.refresh(None);
            a.render(
                &mk(&bits, stride, oy, pal),
                (0, lay.dw as usize),
                (0, lay.dh as usize),
            );
            // Changes at the corners, the edges and in the middle, some making and some removing edges.
            for (gx, gy, c) in [
                (0i32, 0i32, 7u8),
                (1023, 767, 1),
                (0, 767, 2),
                (1023, 0, 3),
                (512, 0, 0),
                (300, 300, 0),
                (301, 302, 1),
                (650, 550, 4),
                (700, 555, 9),
            ] {
                bits[(oy - gy as i64) as usize * stride + gx as usize] = c;
                let s = mk(&bits, stride, oy, pal);
                let Some(bb) = a.changes(&s, (0, GW - 1), (0, GH - 1)) else {
                    continue;
                };
                let (c0, c1, r0, r1) = a.refresh(Some(bb));
                let cx = touched(&a.cols, c0, c1).unwrap();
                let cy = touched(&a.rows, r0, r1).unwrap();
                a.render(&s, cx, cy);
            }
            let mut b = Out::new(lay, Filter::Xbr);
            b.sync(&mk(&bits, stride, oy, pal));
            b.refresh(None);
            b.render(
                &mk(&bits, stride, oy, pal),
                (0, lay.dw as usize),
                (0, lay.dh as usize),
            );
            assert!(a.buf == b.buf, "{cw}x{ch}");
            // Where no rule fires the picture is sharp's: compare with sharp and check they differ only near shapes.
            let mut s = Out::new(lay, Filter::Sharp);
            s.render(
                &mk(&bits, stride, oy, pal),
                (0, lay.dw as usize),
                (0, lay.dh as usize),
            );
            let diff = a.buf.iter().zip(&s.buf).filter(|(p, q)| p != q).count();
            assert!(diff > 0 && diff < a.buf.len() / 20, "{diff}");
        }
    }

    #[test]
    #[ignore]
    fn xbr_full_frame_time() {
        let (bits, stride, oy, pal) = shapes();
        // A busy picture too: rules nearly everywhere.
        let noise: Vec<u8> = (0..bits.len()).map(|i| (i * 7 % 251) as u8).collect();
        let mut pics = vec![("shapes", bits, pal), ("noise", noise, pal)];
        // XBR_FRAME: a game screenshot as raw 1024×768 RGB, top row first, at most 256 colours.
        if let Ok(p) = std::env::var("XBR_FRAME") {
            let rgb = std::fs::read(p).unwrap();
            let (mut b, mut pl, mut n) = (vec![0u8; (GW * GH) as usize], [0u32; 256], 0);
            let mut idx = std::collections::HashMap::new();
            for (k, c) in rgb.chunks(3).enumerate() {
                let v = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
                let i = *idx.entry(v).or_insert_with(|| {
                    pl[n] = v;
                    n += 1;
                    n - 1
                });
                let (x, y) = (k % GW as usize, k / GW as usize);
                b[(oy as usize - y) * stride + x] = i as u8;
            }
            pics.push(("game", b, pl));
        }
        for (cw, ch) in [(3440, 1440), (3840, 2160)] {
            let lay = layout(cw, ch, Scale::Fit);
            for (name, b, pal) in &pics {
                let pal = *pal;
                let s = Src {
                    bits: b,
                    stride,
                    ox: 0,
                    oy,
                    pal,
                };
                for f in [Filter::Sharp, Filter::Xbr] {
                    let mut o = Out::new(lay, f);
                    let (mut prep, mut draw) = (0.0, 0.0);
                    for _ in 0..5 {
                        let t = std::time::Instant::now();
                        o.sync(&s);
                        o.refresh(None);
                        prep += t.elapsed().as_secs_f64() * 200.0;
                        let t = std::time::Instant::now();
                        o.render(&s, (0, lay.dw as usize), (0, lay.dh as usize));
                        draw += t.elapsed().as_secs_f64() * 200.0;
                    }
                    eprintln!("{cw}x{ch} {name} {f:?}: rules {prep:.1} ms, render {draw:.1} ms");
                }
            }
        }
    }

    #[test]
    fn render_matches_whole_frame_after_a_partial_update() {
        // A 1024×768 picture in a 1025×770 DIB at the window's top-left, scaled into 1500×1000.
        let (bw, bh) = (1025i32, 770i32);
        let stride = (bw as usize).div_ceil(4) * 4;
        let mut bits: Vec<u8> = (0..stride * bh as usize)
            .map(|i| (i * 7 % 251) as u8)
            .collect();
        let mut pal = [0u32; 256];
        for (k, p) in pal.iter_mut().enumerate() {
            *p = (k as u32 * 0x010203) & 0xFF_FFFF;
        }
        let lay = layout(1500, 1000, Scale::Fit);
        let oy = (GH - 1) as i64;
        let mut a = Out::new(lay, Filter::Sharp);
        let full = |o: &mut Out, b: &[u8]| {
            let s = Src {
                bits: b,
                stride,
                ox: 0,
                oy,
                pal,
            };
            o.render(&s, (0, lay.dw as usize), (0, lay.dh as usize));
        };
        full(&mut a, &bits);
        // Change a few game pixels, update only what they touch.
        for (gx, gy) in [(10usize, 20i64), (500, 300), (1023, 767)] {
            bits[(oy - gy) as usize * stride + gx] ^= 0x55;
        }
        for (gx, gy) in [(10, 20), (500, 300), (1023, 767)] {
            let s = Src {
                bits: &bits,
                stride,
                ox: 0,
                oy,
                pal,
            };
            let cx = touched(&a.cols, gx, gx).unwrap();
            let cy = touched(&a.rows, gy, gy).unwrap();
            a.render(&s, cx, cy);
        }
        let mut b = Out::new(lay, Filter::Sharp);
        full(&mut b, &bits);
        assert!(a.buf == b.buf);
        // Change detection: the first compare finds every pixel that differs from the empty copy, the next none,
        // then exactly a changed pixel.
        {
            let s = Src {
                bits: &bits,
                stride,
                ox: 0,
                oy,
                pal,
            };
            b.sync(&s);
            assert_eq!(b.changes(&s, (0, GW - 1), (0, GH - 1)), None);
        }
        bits[(oy - 300) as usize * stride + 40] ^= 1;
        bits[(oy - 310) as usize * stride + 45] ^= 1;
        let s = Src {
            bits: &bits,
            stride,
            ox: 0,
            oy,
            pal,
        };
        assert_eq!(
            b.changes(&s, (0, GW - 1), (0, GH - 1)),
            Some((40, 45, 300, 310))
        );
        assert_eq!(b.changes(&s, (0, GW - 1), (0, GH - 1)), None);
        // Bars stay black.
        assert_eq!(b.buf[0], 0);
    }
}
