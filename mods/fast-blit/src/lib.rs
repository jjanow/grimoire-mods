//! Sends only the changed part of each frame to the screen.
//!
//! The game draws every frame into one 8-bit DIB with a colour table (1152×804) and copies the whole screen
//! (1025×769) to the window with gdi32 `SetDIBitsToDevice`, even when only the cursor moved. Under Proton the
//! game's 1024×768 fullscreen mode is emulated: Wine scales every window update up to the real monitor with a
//! smoothing (`HALFTONE`) stretch on the game's own thread. On a 3440×1440 screen that stretch was 56 % of the
//! game's CPU time while walking (perf on the headless rig, `docs/findings/frame-cost.md`), paid on the full screen
//! every frame.
//!
//! This mod keeps a copy of what was last sent, compares each new frame with it, and passes the original call only
//! the bounding box of the rows and columns that changed (nothing at all when nothing changed). What reaches the
//! window is the same picture. A frame is sent whole when the DIB, its place or its colour table changes, after the
//! system asked for a repaint (`BeginPaint` the game didn't ask for with `InvalidateRect`), and after other drawing
//! on the window (`TextOutA`, `StretchDIBits`). Calls this mod doesn't understand (other pixel formats,
//! palette-index colours, top-down DIBs, partial scan lines) pass through untouched.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use grim_runtime::{ModCtx, ModDef, guard};

pub static MOD: ModDef = ModDef {
    id: "fast-blit",
    about: "Smoother play under Proton: sends only the changed part of each frame to the screen.",
    enabled: true,
    defaults: "# Developers: log frame counts and how much of the screen was sent every N seconds (0 = off).\n\
               stats_secs = 0",
    init,
};

const ID: &str = "fast-blit";

static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static BEGIN_PAINT_ORIG: AtomicUsize = AtomicUsize::new(0);
static TEXT_OUT_ORIG: AtomicUsize = AtomicUsize::new(0);
static INVALIDATE_ORIG: AtomicUsize = AtomicUsize::new(0);
/// The game asked for a repaint itself (`InvalidateRect`): the window image wasn't lost, so the `BeginPaint` that
/// follows needs no full frame.
static GAME_INVALIDATED: AtomicBool = AtomicBool::new(false);
static N_PAINT: AtomicU32 = AtomicU32::new(0);
static N_PAINT_FULL: AtomicU32 = AtomicU32::new(0);
static STRETCH_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// Other drawing straight onto the window (text, stretched blits): it forces a full frame next.
static N_OTHER: AtomicU32 = AtomicU32::new(0);
/// Set by `BeginPaint` and at start: the next frame is sent whole.
static FORCE_FULL: AtomicBool = AtomicBool::new(true);
/// The first call passed through is logged once, to see what the game sends.
static LOGGED: AtomicBool = AtomicBool::new(false);

static N_FULL: AtomicU32 = AtomicU32::new(0);
static N_PART: AtomicU32 = AtomicU32::new(0);
static N_NONE: AtomicU32 = AtomicU32::new(0);
static N_PASS: AtomicU32 = AtomicU32::new(0);
/// Pixels sent and pixels asked for, to give the share of the screen actually sent.
static PX_SENT: AtomicU64 = AtomicU64::new(0);
static PX_ASKED: AtomicU64 = AtomicU64::new(0);

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;
type BeginPaintFn = extern "system" fn(isize, usize) -> isize;
type TextOutFn = extern "system" fn(isize, i32, i32, usize, i32) -> i32;
type StretchDibFn = extern "system" fn(
    isize,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    usize,
    usize,
    u32,
    u32,
) -> i32;

#[cfg(windows)]
fn on_window(dc: isize) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn WindowFromDC(dc: isize) -> isize;
    }
    // SAFETY: plain Win32 call; any handle value is accepted.
    unsafe { WindowFromDC(dc) != 0 }
}
#[cfg(not(windows))]
fn on_window(_dc: isize) -> bool {
    true
}

/// Something other than our blit drew on the window: what is there no longer matches our copy, so the next frame
/// is sent whole (as the game itself would have).
fn other_drawing(dc: isize) {
    if on_window(dc) {
        N_OTHER.fetch_add(1, Ordering::Relaxed);
        FORCE_FULL.store(true, Ordering::Relaxed);
    }
}

extern "system" fn text_out_detour(dc: isize, x: i32, y: i32, s: usize, n: i32) -> i32 {
    guard::call_or(ID, || other_drawing(dc), || ());
    // SAFETY: the original `TextOutA`, stored before the import slot was swapped; same signature.
    let orig: TextOutFn = unsafe { std::mem::transmute(TEXT_OUT_ORIG.load(Ordering::Relaxed)) };
    orig(dc, x, y, s, n)
}

#[allow(clippy::too_many_arguments)]
extern "system" fn stretch_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    dw: i32,
    dh: i32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    bits: usize,
    bmi: usize,
    usage: u32,
    rop: u32,
) -> i32 {
    guard::call_or(ID, || other_drawing(dc), || ());
    // SAFETY: the original `StretchDIBits`, stored before the import slot was swapped; same signature.
    let orig: StretchDibFn =
        unsafe { std::mem::transmute(STRETCH_DIB_ORIG.load(Ordering::Relaxed)) };
    orig(dc, x, y, dw, dh, sx, sy, sw, sh, bits, bmi, usage, rop)
}

/// What was last sent: the call's geometry and a copy of the DIB rows it covered.
struct Last {
    key: [i64; 6],
    stride: usize,
    /// Copy of the whole DIB (`stride` × rows), indexed like the game's buffer.
    copy: Vec<u8>,
    /// Per memory row, the columns where `copy` matches the window (see `diff`).
    valid: Vec<(u32, u32)>,
    /// The colour table sent with it.
    table: Vec<u8>,
}
static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// The rectangle to send, in DIB columns and memory rows (bottom-up: memory row 0 is the bottom line).
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    /// The call isn't one we diff: pass it through unchanged.
    Pass,
    Full,
    Nothing,
    /// Columns `c0..=c1`, memory rows `r0..=r1`.
    Part {
        c0: usize,
        c1: usize,
        r0: usize,
        r1: usize,
    },
}

/// Compares the rows `r0..r0+h` and columns `c0..c0+w` (pixels of `px` bytes) of `cur` with `copy`, updates
/// `copy`, and returns the bounding box of what changed (columns, then rows, inclusive).
///
/// `valid[r]` is the column range of row `r` (inclusive; empty when start > end) where `copy` is known to match
/// the window. Columns outside it count as changed, and are then known.
fn diff(
    cur: &[u8],
    copy: &mut [u8],
    valid: &mut [(u32, u32)],
    stride: usize,
    px: usize,
    (c0, w): (usize, usize),
    (r0, h): (usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let (b0, b1) = (c0 * px, (c0 + w) * px);
    let (lo, hi) = (c0 as u32, (c0 + w - 1) as u32);
    let mut bb: Option<(usize, usize, usize, usize)> = None;
    for (r, v) in valid.iter_mut().enumerate().skip(r0).take(h) {
        let o = r * stride;
        let (a, b) = (&cur[o + b0..o + b1], &mut copy[o + b0..o + b1]);
        let (vl, vh) = *v;
        let (x0, x1) = if vl <= lo && hi <= vh {
            if a == b {
                continue;
            }
            let first = a
                .iter()
                .zip(b.iter())
                .position(|(x, y)| x != y)
                .unwrap_or(0);
            let last = a.len()
                - 1
                - a.iter()
                    .rev()
                    .zip(b.iter().rev())
                    .position(|(x, y)| x != y)
                    .unwrap_or(0);
            (c0 + first / px, c0 + last / px)
        } else {
            // Merge with the known range when they touch; otherwise forget the old one.
            *v = if vl <= vh && lo <= vh.saturating_add(1) && vl <= hi.saturating_add(1) {
                (vl.min(lo), vh.max(hi))
            } else {
                (lo, hi)
            };
            (c0, c0 + w - 1)
        };
        b.copy_from_slice(a);
        bb = Some(match bb {
            None => (x0, x1, r, r),
            Some((p0, p1, q0, _)) => (p0.min(x0), p1.max(x1), q0, r),
        });
    }
    bb
}

/// Reads the BITMAPINFOHEADER fields we need: header size, width, height, bit count, compression, colours used.
///
/// # Safety
/// `bmi` points to a valid BITMAPINFOHEADER (the game passes it to gdi32 in the same call).
unsafe fn header(bmi: usize) -> (u32, i32, i32, u16, u32, u32) {
    let p = bmi as *const u8;
    // SAFETY: per the function's contract; unaligned reads of the header's fixed fields.
    unsafe {
        (
            (p as *const u32).read_unaligned(),
            (p.add(4) as *const i32).read_unaligned(),
            (p.add(8) as *const i32).read_unaligned(),
            (p.add(14) as *const u16).read_unaligned(),
            (p.add(16) as *const u32).read_unaligned(),
            (p.add(32) as *const u32).read_unaligned(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn plan(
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
) -> Plan {
    if bits == 0 || bmi == 0 {
        return Plan::Pass;
    }
    // SAFETY: the game passes a valid header to gdi32 in this same call.
    let (hsize, bw, bh, bpp, comp, used) = unsafe { header(bmi) };
    // 8, 16 or 32 bits a pixel, uncompressed or bit fields, colours given as RGB (a palette-index table would
    // follow the DC's palette, which this mod can't see), bottom-up, all scan lines given, rectangle inside the DIB.
    let ok = matches!(bpp, 8 | 16 | 32)
        && (comp == 0 || comp == 3)
        && usage == 0
        && (40..=124).contains(&hsize)
        && used <= 256
        && bw > 0
        && bh > 0
        && start == 0
        && lines as i32 == bh
        && sx >= 0
        && sy >= 0
        && w > 0
        && h > 0
        && sx as i64 + w as i64 <= bw as i64
        && sy as i64 + h as i64 <= bh as i64;
    if !ok {
        if !LOGGED.swap(true, Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "{ID}: passing through: dest {x},{y} {w}x{h} src {sx},{sy} scans {start}+{lines} \
                 DIB {bw}x{bh} {bpp} bpp comp {comp} usage {usage}"
            ));
        }
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return Plan::Pass;
    }
    let px = bpp as usize / 8;
    let stride = (bw as usize * px).div_ceil(4) * 4;
    let len = stride * bh as usize;
    // SAFETY: a bottom-up DIB of `bh` lines holds `stride * bh` bytes; gdi32 reads them in this call.
    let cur = unsafe { std::slice::from_raw_parts(bits as *const u8, len) };
    // The colour table (or the three bit-field masks) after the header: a change there (a palette fade) changes
    // every pixel on screen without touching the bits, so it forces a full frame.
    let colours = if bpp == 8 {
        if used == 0 { 256 } else { used as usize }
    } else if comp == 3 && hsize == 40 {
        3
    } else {
        0
    };
    // SAFETY: gdi32 reads the same table in this call.
    let table =
        unsafe { std::slice::from_raw_parts((bmi + hsize as usize) as *const u8, colours * 4) };
    // The DIB and where it sits on the window: DIB column c shows at window x `c + ox`, memory row r at window
    // y `oy - r`. Calls for any rectangle of the same DIB at the same place compare against one copy.
    let ox = x as i64 - sx as i64;
    let oy = y as i64 + h as i64 - 1 + sy as i64;
    let key = [
        ox,
        oy,
        bits as i64,
        bw as i64,
        bh as i64,
        ((usage as i64) << 32) | comp as i64,
    ];
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let force = FORCE_FULL.swap(false, Ordering::Relaxed);
    let fresh = match last.as_ref() {
        Some(l) => l.key != key || l.stride != stride || l.copy.len() != len || l.table != table,
        None => true,
    };
    if fresh {
        *last = Some(Last {
            key,
            stride,
            copy: cur.to_vec(),
            valid: vec![(1, 0); bh as usize],
            table: table.to_vec(),
        });
    }
    let Some(l) = last.as_mut() else {
        return Plan::Pass;
    };
    if force {
        l.valid.fill((1, 0));
    }
    let (c0, w, r0, h) = (sx as usize, w as usize, sy as usize, h as usize);
    match diff(cur, &mut l.copy, &mut l.valid, stride, px, (c0, w), (r0, h)) {
        None => Plan::Nothing,
        Some(bb) if bb == (c0, c0 + w - 1, r0, r0 + h - 1) => Plan::Full,
        Some((c0, c1, r0, r1)) => Plan::Part { c0, c1, r0, r1 },
    }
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
    // SAFETY: the original, stored before the import slot was swapped; same signature.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    let p = guard::call_or(
        ID,
        || plan(x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
        || Plan::Pass,
    );
    let asked = w as u64 * h as u64;
    match p {
        Plan::Pass => {
            N_PASS.fetch_add(1, Ordering::Relaxed);
            orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage)
        }
        Plan::Full => {
            N_FULL.fetch_add(1, Ordering::Relaxed);
            PX_SENT.fetch_add(asked, Ordering::Relaxed);
            PX_ASKED.fetch_add(asked, Ordering::Relaxed);
            orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage)
        }
        Plan::Nothing => {
            N_NONE.fetch_add(1, Ordering::Relaxed);
            PX_ASKED.fetch_add(asked, Ordering::Relaxed);
            // SetDIBitsToDevice returns the number of scan lines set.
            lines as i32
        }
        Plan::Part { c0, c1, r0, r1 } => {
            N_PART.fetch_add(1, Ordering::Relaxed);
            let (pw, ph) = ((c1 - c0 + 1) as u32, (r1 - r0 + 1) as u32);
            PX_SENT.fetch_add(pw as u64 * ph as u64, Ordering::Relaxed);
            PX_ASKED.fetch_add(asked, Ordering::Relaxed);
            // Memory row r shows on window line y + (h - 1) - (r - sy); the sub-rectangle's lower-left corner is
            // memory row r0.
            let dx = x + (c0 as i32 - sx);
            let dy = y + (h as i32 - 1) - (r1 as i32 - sy);
            orig(
                dc, dx, dy, pw, ph, c0 as i32, r0 as i32, start, lines, bits, bmi, usage,
            );
            lines as i32
        }
    }
}

extern "system" fn invalidate_detour(hwnd: isize, rect: usize, erase: i32) -> i32 {
    GAME_INVALIDATED.store(true, Ordering::Relaxed);
    // SAFETY: the original `InvalidateRect`, stored before the import slot was swapped; same signature.
    let orig: extern "system" fn(isize, usize, i32) -> i32 =
        unsafe { std::mem::transmute(INVALIDATE_ORIG.load(Ordering::Relaxed)) };
    orig(hwnd, rect, erase)
}

extern "system" fn begin_paint_detour(hwnd: isize, ps: usize) -> isize {
    N_PAINT.fetch_add(1, Ordering::Relaxed);
    if !GAME_INVALIDATED.swap(false, Ordering::Relaxed) {
        N_PAINT_FULL.fetch_add(1, Ordering::Relaxed);
        FORCE_FULL.store(true, Ordering::Relaxed);
    }
    // SAFETY: the original `BeginPaint`, stored before the import slot was swapped; same signature.
    let orig: BeginPaintFn =
        unsafe { std::mem::transmute(BEGIN_PAINT_ORIG.load(Ordering::Relaxed)) };
    orig(hwnd, ps)
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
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
            "BeginPaint",
            begin_paint_detour as *const () as usize,
        )?;
        BEGIN_PAINT_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "USER32.dll",
            "InvalidateRect",
            invalidate_detour as *const () as usize,
        )?;
        INVALIDATE_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "GDI32.dll",
            "TextOutA",
            text_out_detour as *const () as usize,
        )?;
        TEXT_OUT_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "GDI32.dll",
            "StretchDIBits",
            stretch_dib_detour as *const () as usize,
        )?;
        STRETCH_DIB_ORIG.store(o, Ordering::Relaxed);
    }
    ctx.log("screen updates limited to the changed area");
    let secs = ctx.int("stats_secs").unwrap_or(0).clamp(0, 3600) as u64;
    if secs > 0 {
        std::thread::Builder::new()
            .name("grim-fast-blit-stats".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(secs));
                    let take = |a: &AtomicU32| a.swap(0, Ordering::Relaxed);
                    let (f, p, n, s) = (take(&N_FULL), take(&N_PART), take(&N_NONE), take(&N_PASS));
                    let o = take(&N_OTHER);
                    let (bp, bpf) = (take(&N_PAINT), take(&N_PAINT_FULL));
                    let sent = PX_SENT.swap(0, Ordering::Relaxed);
                    let asked = PX_ASKED.swap(0, Ordering::Relaxed);
                    grim_runtime::log(&format!(
                        "{ID}: last {secs} s: frames full {f}, partial {p}, unchanged {n}, passed through {s}; \
                         {:.1}% of the pixels sent; other drawing on the window {o}; \
                         repaints {bp} ({bpf} not asked for by the game)",
                        if asked > 0 { sent as f64 * 100.0 / asked as f64 } else { 0.0 }
                    ));
                }
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: (u32, u32) = (1, 0);

    #[test]
    fn unknown_rows_are_sent_whole_then_only_changes() {
        let (w, h, stride) = (10usize, 6usize, 20usize);
        let mut cur = vec![0u8; stride * h];
        let mut copy = cur.clone();
        let mut valid = vec![EMPTY; h];
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (0, w), (0, h)),
            Some((0, 9, 0, 5))
        );
        assert!(valid.iter().all(|&v| v == (0, 9)));
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (0, w), (0, h)),
            None
        );
        // pixel (3, row 1) and (7, row 4)
        cur[stride + 6] = 1;
        cur[4 * stride + 15] = 9;
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (0, w), (0, h)),
            Some((3, 7, 1, 4))
        );
        assert_eq!(copy, cur);
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (0, w), (0, h)),
            None
        );
    }

    #[test]
    fn a_small_first_call_leaves_the_rest_unknown() {
        let (w, h, stride) = (8usize, 4usize, 8usize);
        let cur = vec![0u8; stride * h];
        let mut copy = cur.clone();
        let mut valid = vec![EMPTY; h];
        // 8-bit pixels: columns 2..4 of rows 1..2 first
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 1, (2, 3), (1, 2)),
            Some((2, 4, 1, 2))
        );
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 1, (2, 3), (1, 2)),
            None
        );
        // then the whole DIB: nothing is known outside that box, so all of it goes
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 1, (0, w), (0, h)),
            Some((0, 7, 0, 3))
        );
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 1, (0, w), (0, h)),
            None
        );
    }

    #[test]
    fn diff_respects_the_window() {
        let stride = 20;
        let mut cur = vec![0u8; stride * 4];
        let mut copy = cur.clone();
        let mut valid = vec![(0, 9); 4];
        cur[0] = 5; // column 0, outside the compared columns 2..10
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (2, 8), (0, 4)),
            None
        );
        cur[2 * stride + 2 * 9 + 1] = 5; // column 9 row 2
        assert_eq!(
            diff(&cur, &mut copy, &mut valid, stride, 2, (2, 8), (0, 4)),
            Some((9, 9, 2, 2))
        );
    }
}
