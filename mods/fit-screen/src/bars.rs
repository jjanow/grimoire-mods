//! The bars beside the picture, for another mod to draw in (side-panels; PLAN 2.46, docs/re/side-panels.md).
//!
//! A bar painter registers [`BarHooks`] before the game window opens. fit-screen then:
//! - starts a timer on the game window ([`TICK_MS`]) and calls `tick` on the window thread at each `WM_TIMER`
//!   (the message is not passed to the game);
//! - asks `owns` for each mouse message; a message the painter owns goes to `mouse` (client pixels, the wheel's
//!   screen position converted) instead of the game. A button pressed in the picture keeps every message (clamped
//!   to the picture's edge, as before) until all buttons are up; one pressed in a bar keeps them in the bar;
//! - shows the system arrow while the pointer is in an owned bar (the game hides it with `ShowCursor(FALSE)` at
//!   0x518C73 and draws its own cursor into the picture) and hides it again over the picture. On entering a bar
//!   the game gets one move to [`PARKED`], outside its picture, so its own cursor is not drawn meanwhile;
//! - after `WM_PAINT`, sends the side bars again from its copy of the client area.
//!
//! The painter draws with [`put`]: the pixels go into fit-screen's 32-bit copy of the client area (so every later
//! whole-window send carries them) and that rectangle goes to the window through the original `SetDIBitsToDevice`.
//! The copy is made anew (black) when the layout changes; [`generation`] counts those, so the painter knows to draw
//! everything again.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering};

use super::{BitmapInfoHeader, HWND, Layout, OUT, SET_DIB_ORIG, SetDibFn, client, layout, scale};

/// The timer's period: about 8 a second.
pub const TICK_MS: u32 = 125;
/// The timer's id on the game window.
pub(crate) const TIMER_ID: usize = 0x6D50;

/// A bar painter's callbacks, all called on the window thread.
pub struct BarHooks {
    /// At each timer tick.
    pub tick: fn(),
    /// Whether the painter takes the mouse at client point (x, y) (no button held).
    pub owns: fn(i32, i32) -> bool,
    /// A mouse message the painter owns: message, wParam, client x, y.
    pub mouse: fn(u32, usize, i32, i32),
}

static HOOKS: OnceLock<&'static BarHooks> = OnceLock::new();

/// A mod with buttons of its own drawn into the picture (buffs). It hears every pointer move over the window (the
/// game keeps them too, so the game's own pointer stays) and takes the presses, releases and wheel turns that begin
/// where `owns` says so; the game gets none of those. Window thread, client pixels.
pub struct PictureHook {
    pub owns: fn(i32, i32) -> bool,
    pub mouse: fn(u32, usize, i32, i32),
}

static PICTURE: OnceLock<&'static PictureHook> = OnceLock::new();
/// A press that began on the picture hook's place is still held.
static PICTURE_HELD: AtomicBool = AtomicBool::new(false);

/// Registers the picture hook (once; later calls are ignored). Call it from the mod's `init`.
pub fn set_picture_hook(h: &'static PictureHook) {
    let _ = PICTURE.set(h);
}

/// Whether the picture hook takes this message.
fn picture_takes(h: &PictureHook, msg: u32, wp: usize, x: i32, y: i32) -> bool {
    if msg == 0x200 {
        (h.mouse)(msg, wp, x, y);
        // A release outside the window never came: no button is down any more, the game gets its pointer back.
        return PICTURE_HELD.load(Ordering::Relaxed)
            && (wp & 0x13 != 0 || {
                PICTURE_HELD.store(false, Ordering::Relaxed);
                false
            });
    }
    let held = PICTURE_HELD.load(Ordering::Relaxed);
    if !held && (HELD.load(Ordering::Relaxed) != 0 || !(h.owns)(x, y)) {
        return false;
    }
    // Buttons still down after this message (MK_LBUTTON, MK_RBUTTON, MK_MBUTTON).
    PICTURE_HELD.store(wp & 0x13 != 0, Ordering::Relaxed);
    (h.mouse)(msg, wp, x, y);
    true
}

/// A screen that takes the bars for a while (the character screen, PLAN 2.84): while it is set it gets every
/// mouse message of the window (picture and bars, client pixels; the game gets none), the bar painter's `tick`
/// is not called, and the system arrow shows over the bars only. `mouse` runs on the window thread.
pub struct Overlay {
    pub mouse: fn(u32, usize, i32, i32),
}

static OVERLAY: std::sync::Mutex<Option<&'static Overlay>> = std::sync::Mutex::new(None);
static CLAIMED: AtomicBool = AtomicBool::new(false);

/// Takes the bars for `o` (Some) or gives them back (None). Given back, the bar painter draws everything again
/// (the generation moves on); with no painter the bars are cleared to black.
pub fn claim(o: Option<&'static Overlay>) {
    let on = o.is_some();
    *OVERLAY.lock().unwrap_or_else(|e| e.into_inner()) = o;
    if CLAIMED.swap(on, Ordering::Relaxed) && !on {
        HELD.store(0, Ordering::Relaxed);
        if IN_BAR.load(Ordering::Relaxed) {
            cursor(false);
        }
        if hooks().is_none() {
            clear_sides();
        }
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// The bars are taken by an overlay: a bar painter leaves them alone meanwhile.
pub fn claimed() -> bool {
    CLAIMED.load(Ordering::Relaxed)
}

fn overlay() -> Option<&'static Overlay> {
    if !claimed() {
        return None;
    }
    *OVERLAY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Blacks out the side bars in the copy and sends them.
fn clear_sides() {
    {
        let mut guard = OUT.lock().unwrap_or_else(|e| e.into_inner());
        let Some(out) = guard.as_mut() else {
            return;
        };
        let l = out.lay;
        let (cw, ch) = (l.cw as usize, l.ch as usize);
        let right = (l.dx + l.dw) as usize;
        for r in 0..ch {
            let row = &mut out.buf[r * cw..(r + 1) * cw];
            row[..l.dx.max(0) as usize].fill(0);
            row[right.min(cw)..].fill(0);
        }
    }
    resend_sides();
}

/// The window procedure routes mouse messages through [`mouse`] (a bar painter or an overlay is there).
pub(crate) fn routing() -> bool {
    hooks().is_some() || claimed() || PICTURE.get().is_some()
}
pub(crate) static ACTIVE: AtomicBool = AtomicBool::new(false);
pub(crate) static GENERATION: AtomicU32 = AtomicU32::new(0);
/// Which side the buttons held went down on: 0 none, 1 picture, 2 bar.
static HELD: AtomicU8 = AtomicU8::new(0);
static IN_BAR: AtomicBool = AtomicBool::new(false);
/// How many `ShowCursor(TRUE)` calls we made to show the arrow (undone over the picture).
static SHOWN: AtomicI32 = AtomicI32::new(0);
static LOGGED_ARROW: AtomicBool = AtomicBool::new(false);

/// Registers the bar painter (once; later calls are ignored). Call it from the painter's `init`.
pub fn set_hooks(h: &'static BarHooks) {
    let _ = HOOKS.set(h);
}

pub(crate) fn hooks() -> Option<&'static BarHooks> {
    HOOKS.get().copied()
}

/// fit-screen is on and its hooks are in.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Counts the client-area copies made: a new one is black and needs every bar drawn again.
pub fn generation() -> u32 {
    GENERATION.load(Ordering::Relaxed)
}

/// The current layout of the game window's client area (None before the window exists).
pub fn current() -> Option<Layout> {
    let hwnd = HWND.load(Ordering::Relaxed) as isize;
    let (cw, ch) = client(hwnd)?;
    Some(layout(cw, ch, scale()))
}

/// True if the rectangle lies inside the client area and outside the picture.
fn in_bars(l: &Layout, x: i32, y: i32, w: i32, h: i32) -> bool {
    let inside = x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= l.cw && y + h <= l.ch;
    let clear = x + w <= l.dx || x >= l.dx + l.dw || y + h <= l.dy || y >= l.dy + l.dh;
    inside && clear
}

/// Puts `px` (`w`×`h` pixels 0x00RRGGBB, top row first) at client (x, y) and sends that rectangle. Only for
/// layout `lay` and only outside the picture; false if that doesn't hold or there is no scaled picture yet (draw
/// again later).
pub fn put(lay: &Layout, x: i32, y: i32, w: i32, h: i32, px: &[u32]) -> bool {
    if !in_bars(lay, x, y, w, h) || px.len() < (w * h) as usize {
        return false;
    }
    let mut guard = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(out) = guard.as_mut() else {
        return false;
    };
    if out.lay != *lay {
        return false;
    }
    let (cw, ch) = (lay.cw as usize, lay.ch as usize);
    for r in 0..h as usize {
        let o = (ch - 1 - (y as usize + r)) * cw + x as usize;
        out.buf[o..o + w as usize].copy_from_slice(&px[r * w as usize..][..w as usize]);
    }
    send(lay, &out.buf, &[(x, y, w, h)]);
    true
}

/// Sends the side bars again from the copy (after a repaint).
pub(crate) fn resend_sides() {
    let guard = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(out) = guard.as_ref() else {
        return;
    };
    let l = out.lay;
    let right = l.dx + l.dw;
    let mut rects = Vec::new();
    if l.dx > 0 {
        rects.push((0, 0, l.dx, l.ch));
    }
    if right < l.cw {
        rects.push((right, 0, l.cw - right, l.ch));
    }
    send(&l, &out.buf, &rects);
}

/// Sends rectangles of the client-area copy `buf` (bottom-up) to the game window, from the window thread.
fn send(lay: &Layout, buf: &[u32], rects: &[(i32, i32, i32, i32)]) {
    let hwnd = HWND.load(Ordering::Relaxed) as isize;
    let orig = SET_DIB_ORIG.load(Ordering::Relaxed);
    if hwnd == 0 || orig == 0 || rects.is_empty() {
        return;
    }
    // SAFETY: the original `SetDIBitsToDevice`, stored before the import slot was swapped.
    let orig: SetDibFn = unsafe { std::mem::transmute(orig) };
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
    let dc = sys::get_dc(hwnd);
    if dc == 0 {
        return;
    }
    for &(x, y, w, h) in rects {
        orig(
            dc,
            x,
            y,
            w as u32,
            h as u32,
            x,
            lay.ch - (y + h),
            0,
            lay.ch as u32,
            buf.as_ptr() as usize,
            &info as *const BitmapInfoHeader as usize,
            0,
        );
    }
    sys::release_dc(hwnd, dc);
}

// ---- mouse ----

const MK_BUTTONS: usize = 0x1 | 0x2 | 0x10 | 0x20 | 0x40;

fn is_down(msg: u32) -> bool {
    matches!(
        msg,
        0x201 | 0x203 | 0x204 | 0x206 | 0x207 | 0x209 | 0x20B | 0x20D
    )
}

fn is_wheel(msg: u32) -> bool {
    msg == 0x20A || msg == 0x20E
}

/// Decides who gets a mouse message: true = the painter (the caller then drops it). `held` is the side the held
/// buttons went down on, `owns` whether the painter owns the point. Returns (to the painter, new `held`).
pub(crate) fn route(msg: u32, wp: usize, held: u8, owns: bool) -> (bool, u8) {
    if is_wheel(msg) {
        // The wheel never starts or ends a press.
        return (if held == 0 { owns } else { held == 2 }, held);
    }
    let bar = match held {
        1 => false,
        2 => true,
        _ => owns,
    };
    let held = if wp & MK_BUTTONS == 0 {
        0
    } else if held == 0 && is_down(msg) {
        if bar { 2 } else { 1 }
    } else {
        held
    };
    (bar, held)
}

/// Where the game is told the pointer is while it is in a bar: outside its picture, so its cursor routine
/// (0x4B9340: draws the sprite only at x <= 0x3FF, y <= 0x2FF) leaves it out of the picture.
pub(crate) const PARKED: isize = 0x0800_0800;

/// Sent to the painter (only) when the pointer leaves the bars for the picture.
pub const WM_MOUSELEAVE: u32 = 0x2A3;

/// What the window procedure does with a mouse message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Route {
    /// To the game (mapped to its pixels).
    Game,
    /// To the painter only.
    Painter,
    /// To the painter; the pointer just entered a bar: the game gets a move to [`PARKED`] instead.
    Park,
}

/// The window procedure's part.
pub(crate) fn mouse(hwnd: isize, msg: u32, wp: usize, lp: isize) -> Route {
    let (mut x, mut y) = (
        lp as u32 as u16 as i16 as i32,
        (lp as u32 >> 16) as u16 as i16 as i32,
    );
    if is_wheel(msg) {
        (x, y) = sys::screen_to_client(hwnd, x, y);
    }
    if let Some(o) = overlay() {
        // Everything to the overlay; the arrow only where the pointer is over a bar.
        if !is_wheel(msg) {
            let in_bar = current()
                .is_some_and(|l| x < l.dx || x >= l.dx + l.dw || y < l.dy || y >= l.dy + l.dh);
            cursor(in_bar);
        }
        (o.mouse)(msg, wp, x, y);
        return Route::Painter;
    }
    if let Some(p) = PICTURE.get()
        && picture_takes(p, msg, wp, x, y)
    {
        return Route::Painter;
    }
    let Some(h) = hooks() else {
        return Route::Game;
    };
    let held = HELD.load(Ordering::Relaxed);
    // Only a message without a held press asks the painter (it keeps a press where it began).
    let owns = held == 0 && (h.owns)(x, y);
    let (bar, held) = route(msg, wp, held, owns);
    HELD.store(held, Ordering::Relaxed);
    let changed = !is_wheel(msg) && cursor(bar);
    if !bar {
        if changed {
            // The pointer left the bars: the painter hears it as WM_MOUSELEAVE.
            (h.mouse)(WM_MOUSELEAVE, 0, x, y);
        }
        return Route::Game;
    }
    let entered = changed;
    (h.mouse)(msg, wp, x, y);
    if entered { Route::Park } else { Route::Painter }
}

/// The system arrow over the bars, none over the picture (the game draws its own there). True when the pointer
/// just entered or left the bars.
fn cursor(in_bar: bool) -> bool {
    if IN_BAR.swap(in_bar, Ordering::Relaxed) == in_bar {
        return false;
    }
    if in_bar {
        let mut n = 0;
        let mut count = -1;
        while n < 16 && count < 0 {
            n += 1;
            count = sys::show_cursor(true);
        }
        SHOWN.store(n, Ordering::Relaxed);
        // The count alone changes nothing until the cursor is set again.
        sys::arrow();
        if !LOGGED_ARROW.swap(true, Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "{}: pointer in a bar: arrow shown ({n} ShowCursor call(s), count {count})",
                super::ID
            ));
        }
    } else {
        for _ in 0..SHOWN.swap(0, Ordering::Relaxed) {
            sys::show_cursor(false);
        }
    }
    true
}

#[cfg(windows)]
mod sys {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
        fn ShowCursor(show: i32) -> i32;
        fn ScreenToClient(hwnd: isize, p: *mut Point) -> i32;
        fn LoadCursorA(inst: isize, name: usize) -> isize;
        fn SetCursor(c: isize) -> isize;
    }
    /// Sets the standard arrow (the game's class cursor too).
    pub fn arrow() {
        // SAFETY: plain Win32 calls; IDC_ARROW is a system cursor (not destroyed).
        unsafe { SetCursor(LoadCursorA(0, 0x7F00)) };
    }
    pub fn get_dc(hwnd: isize) -> isize {
        // SAFETY: plain Win32 call.
        unsafe { GetDC(hwnd) }
    }
    pub fn release_dc(hwnd: isize, dc: isize) {
        // SAFETY: the DC from `get_dc` for the same window.
        unsafe { ReleaseDC(hwnd, dc) };
    }
    pub fn show_cursor(show: bool) -> i32 {
        // SAFETY: plain Win32 call.
        unsafe { ShowCursor(show as i32) }
    }
    pub fn screen_to_client(hwnd: isize, x: i32, y: i32) -> (i32, i32) {
        let mut p = Point { x, y };
        // SAFETY: plain Win32 call writing into our POINT.
        unsafe { ScreenToClient(hwnd, &mut p) };
        (p.x, p.y)
    }
}

#[cfg(not(windows))]
mod sys {
    pub fn get_dc(_: isize) -> isize {
        0
    }
    pub fn release_dc(_: isize, _: isize) {}
    pub fn show_cursor(_: bool) -> i32 {
        0
    }
    pub fn arrow() {}
    pub fn screen_to_client(_: isize, x: i32, y: i32) -> (i32, i32) {
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn picture_hook_takes_presses_that_begin_on_it() {
        use super::*;
        fn owns(x: i32, _: i32) -> bool {
            x < 10
        }
        fn mouse(_: u32, _: usize, _: i32, _: i32) {}
        let h = PictureHook { owns, mouse };
        // A move is the game's too.
        assert!(!picture_takes(&h, 0x200, 0, 5, 5));
        // Pressed on it: kept until released, also outside.
        assert!(picture_takes(&h, 0x201, 1, 5, 5));
        assert!(picture_takes(&h, 0x200, 1, 50, 5));
        assert!(picture_takes(&h, 0x202, 0, 50, 5));
        assert!(!picture_takes(&h, 0x201, 1, 50, 5));
    }

    use super::*;

    #[test]
    fn rectangles_must_avoid_the_picture() {
        let l = layout(3440, 1440, super::super::Scale::Fit);
        assert!(in_bars(&l, 0, 0, 760, 1440));
        assert!(in_bars(&l, 2680, 0, 760, 1440));
        assert!(!in_bars(&l, 0, 0, 761, 1440));
        assert!(!in_bars(&l, 2679, 0, 10, 10));
        assert!(!in_bars(&l, 2680, 0, 761, 1440));
    }

    #[test]
    fn presses_stay_where_they_began() {
        const MOVE: u32 = 0x200;
        const LDOWN: u32 = 0x201;
        const LUP: u32 = 0x202;
        // Plain moves follow the pointer.
        assert_eq!(route(MOVE, 0, 0, true), (true, 0));
        assert_eq!(route(MOVE, 0, 0, false), (false, 0));
        // Pressed in the picture: the bar doesn't get the drag or the release.
        let (bar, held) = route(LDOWN, 1, 0, false);
        assert_eq!((bar, held), (false, 1));
        assert_eq!(route(MOVE, 1, held, true), (false, 1));
        assert_eq!(route(LUP, 0, held, true), (false, 0));
        // Pressed in a bar: kept there until released.
        let (bar, held) = route(LDOWN, 1, 0, true);
        assert_eq!((bar, held), (true, 2));
        assert_eq!(route(MOVE, 1, held, false), (true, 2));
        assert_eq!(route(LUP, 0, held, false), (true, 0));
        // A second button while one is held changes nothing.
        assert_eq!(route(0x204, 3, 1, true), (false, 1));
        // The wheel goes where the pointer is, or with the press.
        assert_eq!(route(0x20A, 0, 0, true), (true, 0));
        assert_eq!(route(0x20A, 0, 1, true), (false, 1));
    }
}
