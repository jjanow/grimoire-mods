//! Grid marks (PLAN 2.80, option E of 2.78): cells holding an item the character on screen can't wear are drawn
//! dimmed. Drawn onto a copy of each frame as it goes to the window (gdi32 `SetDIBitsToDevice`), as the info
//! mod's panel and the notebook are, so the game's own screen is never touched and the marks are gone the first
//! frame after they no longer apply.
//!
//! The screens' passes name the rectangles each pass ([`set`]); a set not renewed within [`TTL_MS`] expires (the
//! screen closed, or one of the game's windows runs its own loop over it). The game's pointer, drawn into the
//! frame before it is presented, stays bright over a dimmed cell ([`crate::pointer`], PLAN 2.83), and so does
//! the info mod's item panel and the game's caption box beside it ([`keep_bright`], [`crate::pointer::caption`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use grim_runtime::guard;

use crate::ID;
use crate::logic::dim_table;

/// How long a set of marks stays without being renewed.
pub const TTL_MS: u64 = 250;
/// Brightness kept in a marked cell, in eighths.
const KEEP: u32 = 3;

struct Marks {
    rects: Vec<[i32; 4]>,
    until: Instant,
}

static MARKS: Mutex<Option<Marks>> = Mutex::new(None);
/// The palette hash and its dim table.
static DIM: Mutex<Option<(u64, Vec<u8>)>> = Mutex::new(None);
/// Our copy of the frame (kept, so its address stays the same for the mods that run after us).
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
pub static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// The game's last whole-screen blit, sent again when the marks change on a still screen.
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);
/// The info mod's panel in the frame now on its way (game pixels: x, y, width, height). The info mod hooks the
/// blit after this mod, so it sees the frame first and lays its panel beside the pointer before the marks are
/// drawn; the marks leave the panel alone (PLAN 2.83).
static PANEL: Mutex<Option<[i32; 4]>> = Mutex::new(None);

/// The rectangle the marks must leave as it is in the frame now being sent (the info mod's panel), or None.
/// Set by the info mod for each frame, before it passes the frame on.
pub fn keep_bright(r: Option<[i32; 4]>) {
    if let Ok(mut k) = PANEL.lock() {
        *k = r;
    }
}

fn in_rect(r: &[i32; 4], gx: i32, gy: i32) -> bool {
    gx >= r[0] && gx < r[0] + r[2] && gy >= r[1] && gy < r[1] + r[3]
}

/// The marks for this pass (game pixels: x, y, width, height). A change resends the last frame, so a still
/// screen shows it at once.
pub fn set(rects: Vec<[i32; 4]>) {
    let changed = {
        let Ok(mut m) = MARKS.lock() else { return };
        let until = Instant::now() + Duration::from_millis(TTL_MS);
        let live = m.as_ref().filter(|m| m.until > Instant::now());
        let changed = live.map(|l| &l.rects) != Some(&rects);
        *m = Some(Marks { rects, until });
        changed
    };
    if changed {
        redraw();
    }
}

/// Drops the marks at once (a screen closed or a menu opens).
pub fn clear() {
    let had = MARKS
        .lock()
        .ok()
        .and_then(|mut m| m.take())
        .is_some_and(|m| m.until > Instant::now() && !m.rects.is_empty());
    if had {
        redraw();
    }
}

fn redraw() {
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
    // SAFETY: the previous `SetDIBitsToDevice` in the chain, stored when the import slot was swapped.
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
    let ours = guard::call_or(
        ID,
        || compose(x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
        || None,
    );
    orig(
        dc,
        x,
        y,
        w,
        h,
        sx,
        sy,
        start,
        lines,
        ours.unwrap_or(bits),
        bmi,
        usage,
    )
}

/// The frame's size and colour table: an 8-bit bottom-up DIB with a colour table (as the info mod reads it).
fn read_dib(bmi: usize, usage: u32) -> Option<(usize, usize, Vec<[u8; 3]>)> {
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
        let pal = (0..n)
            .map(|i| [*t.add(i * 4 + 2), *t.add(i * 4 + 1), *t.add(i * 4)])
            .collect();
        Some((width as usize, height as usize, pal))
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
    let rects = {
        let m = MARKS.lock().ok()?;
        match m.as_ref() {
            Some(m) if m.until > Instant::now() && !m.rects.is_empty() => m.rects.clone(),
            _ => return None,
        }
    };
    let (width, height, pal) = read_dib(bmi, usage)?;
    if start != 0 || lines as usize != height || bits == 0 {
        return None;
    }
    let stride = (width + 3) & !3;
    let hash = pal.iter().fold(0xcbf29ce484222325u64, |a, c| {
        (a ^ (u64::from(c[0]) | u64::from(c[1]) << 8 | u64::from(c[2]) << 16))
            .wrapping_mul(0x100000001b3)
    });
    let mut dim = DIM.lock().ok()?;
    if dim.as_ref().map(|d| d.0) != Some(hash) {
        let mut t = dim_table(&pal, KEEP);
        t.resize(256, 0);
        *dim = Some((hash, t));
    }
    let table = &dim.as_ref()?.1;
    let total = stride * height;
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != total {
        frame.resize(total, 0);
    }
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    unsafe { std::ptr::copy_nonoverlapping(bits as *const u8, frame.as_mut_ptr(), total) };
    // The game's pointer is already in the frame (it draws its sprite before presenting); leave its pixels
    // bright so a dimmed cell does not darken the pointer (PLAN 2.83).
    let ptr = crate::pointer::mask();
    // So do the info mod's panel and the game's own caption box (the item's name), both beside the pointer.
    let keep: Vec<[i32; 4]> = [
        PANEL.lock().ok().and_then(|k| *k),
        crate::pointer::caption(),
    ]
    .into_iter()
    .flatten()
    .collect();
    // Game pixel (gx, gy) is window (gx, gy): memory row = sy + (h - 1) - (gy - y), column = sx + (gx - x).
    for r in &rects {
        for gy in r[1].max(y)..(r[1] + r[3]).min(y + h as i32) {
            let mr = sy + (h as i32 - 1) - (gy - y);
            if mr < 0 || mr as usize >= height {
                continue;
            }
            let row = mr as usize * stride;
            for gx in r[0].max(x)..(r[0] + r[2]).min(x + w as i32) {
                let mc = sx + (gx - x);
                if mc < 0 || mc as usize >= width {
                    continue;
                }
                if ptr.as_ref().is_some_and(|p| p.covers(gx, gy))
                    || keep.iter().any(|k| in_rect(k, gx, gy))
                {
                    continue;
                }
                let p = &mut frame[row + mc as usize];
                *p = table[usize::from(*p)];
            }
        }
    }
    Some(frame.as_ptr() as usize)
}
