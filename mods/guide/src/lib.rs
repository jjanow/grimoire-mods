//! guide: the published guide inside the game (PLAN 2.54, user s67/s70).
//!
//! - **The page** (this mod): press **G** while exploring and the guide opens over the screen on the page and
//!   section for the area the party is in. Type to search the whole guide, a click (or Tab and Enter) follows a
//!   link or opens a spoiler, a right click or Backspace goes back, F1 or Ctrl+T shows the contents, F2 or Ctrl+H the party's area, the wheel and the arrow keys
//!   scroll, Escape closes. Built like the notebook's page: the key is taken in the exploring pass's own key
//!   translation, the page runs its own message loop on the game's thread after the pass, and is drawn onto a copy
//!   of the game's frame on its way to the window (gdi32 `SetDIBitsToDevice`), so fit-screen scales it with the
//!   picture at every screen size.
//! - **The pane** (side-panels' `guide` panel): the same pages in a side bar, following the party's area.
//!   side-panels draws it with this crate's text pack, parser and layout ([`pack`], [`doc`], [`layout`]), so it
//!   works with this mod switched off too.
//!
//! The text is only the published guide's own (tools/guide/build_guide.py, tools/guide/pack.py), embedded in the
//! DLL; it carries no author name, account or address.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod doc;
pub mod layout;
pub mod pack;
pub mod page;
pub mod pointer;
pub mod reader;
pub mod search;

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, KEY_LPARAM, KEY_TRANSLATE,
    KEY_TRANSLATE_PROLOGUE, KEY_VK, PARTY_PTR,
};
use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "guide";

pub static MOD: ModDef = ModDef {
    id: "guide",
    about: "The guide inside the game: G while exploring opens it on the page for the party's area (search, links, spoilers).",
    enabled: true,
    defaults: "# The key that opens the guide while exploring: a letter A..Z, a digit 0..9 or F1..F12. Escape closes\n\
               # it. The key is taken before key-map's, so don't list it there too. (The side panels can show the\n\
               # guide too: add \"guide\" to side-panels' left or right.)\n\
               key = \"G\"",
    init,
};

/// Party block: the area the party stands in (byte; the number the game looks the area's name up by), and a
/// short that is nonzero in combat.
pub const PARTY_AREA: usize = 0xA387;
const PARTY_COMBAT: usize = 0x4C10;

static OPEN_VK: AtomicU32 = AtomicU32::new(0x47);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// Set while the exploring pass runs, until its own (first) key translation.
static ARMED: AtomicBool = AtomicBool::new(false);
static GAME: AtomicUsize = AtomicUsize::new(0);
/// The open key was taken this pass: open the guide after it.
static PENDING: AtomicBool = AtomicBool::new(false);
/// The page is up: frames get it.
static OPEN: AtomicBool = AtomicBool::new(false);
static PAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);
static NOTED: AtomicU32 = AtomicU32::new(0);
/// While the page is up: the pointer's picture, where the mouse is (game pixels), and what lay under the pointer
/// the game drew last (its position and pixels), laid back so that pointer doesn't stay frozen in the margins.
static POINTER: Mutex<Option<pointer::Sprite>> = Mutex::new(None);
static MOUSE: Mutex<(i32, i32)> = Mutex::new((i32::MAX, i32::MAX));
static UNDER: Mutex<Option<(i32, i32, pointer::Sprite)>> = Mutex::new(None);

fn note_once(bit: u32, what: &str) {
    if NOTED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: {what}"));
    }
}

/// Virtual key of a key name: A..Z, 0..9, F1..F12.
pub fn parse_key(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_uppercase();
    let b = n.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
        return Some(u32::from(b[0]));
    }
    let f: u32 = n.strip_prefix('F')?.parse().ok()?;
    (1..=12).contains(&f).then_some(0x6F + f)
}

fn read<T: Copy>(addr: usize) -> T {
    // SAFETY: callers pass live game addresses.
    unsafe { (addr as *const T).read_unaligned() }
}

fn party() -> usize {
    read(PARTY_VA.load(Ordering::Relaxed))
}

fn in_combat() -> bool {
    let p = party();
    p == 0 || read::<i16>(p + PARTY_COMBAT) != 0
}

/// The area the party stands in (0: none).
fn area() -> u8 {
    let p = party();
    if p == 0 { 0 } else { read(p + PARTY_AREA) }
}

// ---- the frame (as the notebook's) ----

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
    // SAFETY: the game's BITMAPINFO (header and colour table), which lives as long as its screen.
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

fn palette() -> Option<Vec<[u8; 3]>> {
    let a = (*LAST_FULL.lock().ok()?)?;
    Some(read_dib(a[10], a[11] as u32)?.palette)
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
    if !OPEN.load(Ordering::Relaxed) {
        return None;
    }
    let dib = read_dib(bmi, usage)?;
    if start != 0 || lines as usize != dib.height || bits == 0 {
        return None;
    }
    let page = PAGE.lock().ok()?;
    if page.len() != page::W * page::H {
        return None;
    }
    let total = dib.stride * dib.height;
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != total {
        frame.resize(total, 0);
    }
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    unsafe { std::ptr::copy_nonoverlapping(bits as *const u8, frame.as_mut_ptr(), total) };
    // Game pixel (gx, gy) is window (gx, gy): memory row = sy + (h - 1) - (gy - y), column = sx + (gx - x).
    let at = |gx: i32, gy: i32| -> Option<usize> {
        let mr = sy + (h as i32 - 1) - (gy - y);
        let mc = sx + (gx - x);
        (mr >= 0
            && (mr as usize) < dib.height
            && gy >= y
            && gy < y + h as i32
            && mc >= 0
            && (mc as usize) < dib.width
            && gx >= x
            && gx < x + w as i32)
            .then(|| mr as usize * dib.stride + mc as usize)
    };
    if let Ok(u) = UNDER.lock()
        && let Some((ux, uy, under)) = u.as_ref()
    {
        under.plot(*ux, *uy, |gx, gy, v| {
            if let Some(i) = at(gx, gy) {
                frame[i] = v;
            }
        });
    }
    for row in 0..page::H {
        for col in 0..page::W {
            if let Some(i) = at(page::X + col as i32, page::Y + row as i32) {
                frame[i] = page[row * page::W + col];
            }
        }
    }
    if let (Ok(p), Ok(m)) = (POINTER.lock(), MOUSE.lock())
        && let Some(sprite) = p.as_ref()
    {
        sprite.plot(m.0, m.1, |gx, gy, v| {
            if let Some(i) = at(gx, gy) {
                frame[i] = v;
            }
        });
    }
    Some(frame.as_ptr() as usize)
}

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;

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

/// Sends the game's last frame again (with the page while it is open).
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

// ---- the page's loop ----

#[cfg(target_arch = "x86")]
mod win {
    #[repr(C)]
    #[derive(Default)]
    pub struct Msg {
        pub hwnd: usize,
        pub message: u32,
        pub wparam: usize,
        pub lparam: isize,
        pub time: u32,
        pub pt: [i32; 2],
        pub private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn PeekMessageW(msg: *mut Msg, hwnd: usize, min: u32, max: u32, remove: u32) -> i32;
        pub fn TranslateMessage(msg: *const Msg) -> i32;
        pub fn DispatchMessageW(msg: *const Msg) -> isize;
        pub fn PostQuitMessage(code: i32);
        pub fn MsgWaitForMultipleObjects(
            n: u32,
            handles: *const usize,
            wait_all: i32,
            ms: u32,
            mask: u32,
        ) -> u32;
        pub fn GetKeyState(vk: i32) -> i16;
        pub fn GetDoubleClickTime() -> u32;
        pub fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentThreadId() -> u32;
    }

    pub const WM_CLOSE: u32 = 0x10;
    pub const WM_QUIT: u32 = 0x12;
    pub const WM_KEYDOWN: u32 = 0x100;
    pub const WM_KEYUP: u32 = 0x101;
    pub const WM_CHAR: u32 = 0x102;
    pub const WM_DEADCHAR: u32 = 0x103;
    pub const WM_SYSKEYDOWN: u32 = 0x104;
    pub const WM_MOUSEMOVE: u32 = 0x200;
    pub const WM_LBUTTONDOWN: u32 = 0x201;
    pub const WM_RBUTTONDOWN: u32 = 0x204;
    pub const WM_RBUTTONDBLCLK: u32 = 0x206;
    pub const WM_MOUSEWHEEL: u32 = 0x20A;
    pub const MOUSE_BUTTONS: std::ops::RangeInclusive<u32> = 0x201..=0x209;
    pub const XBUTTONS: std::ops::RangeInclusive<u32> = 0x20B..=0x20D;
    pub const PM_REMOVE: u32 = 1;
    pub const QS_ALLINPUT: u32 = 0x4FF;

    pub fn down(vk: i32) -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetKeyState(vk) < 0 }
    }
}

/// Whether a left press is the second press of a double-click after `prev` (message time in ms, position): within
/// the double-click time and 4 game pixels.
pub fn second_press(prev: (u32, (i32, i32)), now: (u32, (i32, i32)), limit_ms: u32) -> bool {
    let (t0, (x0, y0)) = prev;
    let (t1, (x1, y1)) = now;
    t1.wrapping_sub(t0) <= limit_ms && (x1 - x0).abs() <= 4 && (y1 - y0).abs() <= 4
}

/// A key press to a reader key (None: let it make a character, or ignore it).
pub fn key_of(vk: usize, shift: bool, ctrl: bool, searching: bool) -> Option<reader::Key> {
    use reader::Key;
    Some(match vk {
        0x1B => Key::Escape,
        0x0D => Key::Enter,
        0x08 => Key::Backspace,
        0x09 if shift => Key::BackTab,
        0x09 => Key::Tab,
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x24 => Key::Home,
        0x23 => Key::End,
        // F1 and F2, or Ctrl+T (table of contents) and Ctrl+H (here): on the rig's virtual screen the F-keys
        // never reach the game's window (s70), so each has a second key.
        0x70 => Key::Contents,
        0x71 => Key::Here,
        0x54 if ctrl => Key::Contents,
        0x48 if ctrl => Key::Here,
        0x25 if !searching => Key::Back,
        _ => return None,
    })
}

#[cfg(target_arch = "x86")]
fn run() {
    use win::*;

    let Some(g) = page::gdi::Gdi::new() else {
        note_once(1, "page fonts could not be set up; guide not opened");
        return;
    };
    let here = pack::area(area());
    let mut r = reader::Reader::new(here);
    let render = |r: &mut reader::Reader| {
        let Some(pal) = palette() else {
            return;
        };
        let t0 = std::time::Instant::now();
        let px = page::render(r, &g, &pal);
        if let Ok(mut p) = PAGE.lock() {
            *p = px;
        }
        if NOTED.load(Ordering::Relaxed) & (1 << 4) == 0 {
            note_once(
                4,
                &format!(
                    "first page \"{}\" drawn in {:.1} ms",
                    r.doc.slug,
                    t0.elapsed().as_secs_f64() * 1000.0
                ),
            );
        }
    };
    render(&mut r);
    // The pointer: the game's own (its normal shape), else our arrow; it starts where the game had it.
    let (sprite, old_shape) = pointer::game::normal_pointer();
    let sprite = match sprite {
        Some(s) => s,
        None => {
            note_once(
                5,
                "the game's pointer could not be read; the page draws its own arrow",
            );
            let pal = palette().unwrap_or_default();
            let near = |c: [u8; 3]| {
                pal.iter()
                    .enumerate()
                    .min_by_key(|(_, p)| {
                        (0..3)
                            .map(|i| (i32::from(p[i]) - i32::from(c[i])).pow(2))
                            .sum::<i32>()
                    })
                    .map_or(0, |(i, _)| i as u8)
            };
            pointer::arrow(near([0, 0, 0]), near([255, 255, 255]))
        }
    };
    let mut mouse = pointer::game::pos();
    if let Ok(mut p) = POINTER.lock() {
        *p = Some(sprite);
    }
    if let Ok(mut m) = MOUSE.lock() {
        *m = mouse;
    }
    if let Ok(mut u) = UNDER.lock() {
        *u = pointer::game::under();
    }
    OPEN.store(true, Ordering::Relaxed);
    redraw();
    note_once(
        0,
        &format!(
            "opened (area {} -> {})",
            area(),
            here.map_or("no page", |a| a.slug)
        ),
    );

    let open_vk = OPEN_VK.load(Ordering::Relaxed) as usize;
    // GRIM_GUIDE_KEYLOG set: every key message the page sees goes to the (bounded) loader log.
    let keylog = std::env::var_os("GRIM_GUIDE_KEYLOG").is_some_and(|v| !v.is_empty());
    // The open key may still be down: its repeats are ignored until it comes up, and its character, if the game's
    // pump already made one, is dropped when it comes before any other key.
    let mut open_held = true;
    let mut first_key = true;
    let mut quit: Option<usize> = None;
    let pos = |lp: isize| {
        (
            lp as u32 as u16 as i16 as i32,
            (lp as u32 >> 16) as u16 as i16 as i32,
        )
    };
    // Hover (the target under a resting pointer takes the focus) waits until the mouse rests: each focus change is
    // a whole render (~50 ms), which must not hold the pointer back while it sweeps across a list of links.
    const HOVER_REST: std::time::Duration = std::time::Duration::from_millis(100);
    let mut rest: Option<std::time::Instant> = None;
    let mut last_left: Option<(u32, (i32, i32))> = None;
    'outer: loop {
        let mut changed = false;
        let mut moved = false;
        let mut msg = Msg::default();
        // SAFETY: Win32 message calls with a message struct of our own.
        while unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) } != 0 {
            if keylog && (0x100..=0x109).contains(&msg.message) {
                grim_runtime::log(&format!(
                    "{ID} key: msg {:#x} wparam {:#x} lparam {:#010x}",
                    msg.message, msg.wparam, msg.lparam as u32
                ));
            }
            match msg.message {
                WM_QUIT => {
                    quit = Some(msg.wparam);
                    break 'outer;
                }
                WM_CLOSE => {
                    // SAFETY: as above.
                    unsafe { DispatchMessageW(&msg) };
                    break 'outer;
                }
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    let vk = msg.wparam;
                    if grim_runtime::shot::request(vk as u32, msg.lparam as u32, true) {
                        changed = true;
                        continue;
                    }
                    if vk == open_vk && open_held && msg.lparam & (1 << 30) != 0 {
                        continue;
                    }
                    open_held = false;
                    // A fresh key: a character from now on is typed (G as the first letter of a search too).
                    first_key = false;
                    let alt_left = msg.message == WM_SYSKEYDOWN && vk == 0x25;
                    let k = if alt_left {
                        Some(reader::Key::Back)
                    } else {
                        key_of(vk, down(0x10), down(0x11) && !down(0x12), r.searching())
                    };
                    match k {
                        Some(k) => {
                            first_key = false;
                            match r.key(k, &g) {
                                reader::Outcome::Close => break 'outer,
                                reader::Outcome::Redraw => changed = true,
                                reader::Outcome::Nothing => {}
                            }
                        }
                        None if msg.message == WM_KEYDOWN => {
                            // Characters come as WM_CHAR in the player's keyboard layout.
                            // SAFETY: as above.
                            unsafe { TranslateMessage(&msg) };
                        }
                        None => {
                            // SAFETY: as above (Alt+F4 and the like go on to the window).
                            unsafe {
                                TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                }
                WM_KEYUP => {
                    if msg.wparam == open_vk {
                        open_held = false;
                    }
                }
                WM_CHAR => {
                    let c = char::from_u32(msg.wparam as u32).unwrap_or('\u{0}');
                    let drop_open = first_key && c.to_ascii_uppercase() as usize == open_vk;
                    first_key = false;
                    if !drop_open
                        && !c.is_control()
                        && r.key(reader::Key::Char(c), &g) == reader::Outcome::Redraw
                    {
                        changed = true;
                    }
                }
                WM_DEADCHAR => {}
                WM_MOUSEWHEEL => {
                    let notches = (msg.wparam >> 16) as u16 as i16 as i32;
                    let n = if notches.abs() < 120 {
                        notches.signum()
                    } else {
                        notches / 120
                    };
                    if r.key(reader::Key::Wheel(n), &g) == reader::Outcome::Redraw {
                        changed = true;
                    }
                }
                // Positions come in game pixels: fit-screen maps them in the window's procedure, before the game's
                // posts them to this thread.
                WM_MOUSEMOVE => {
                    mouse = pos(msg.lparam);
                    moved = true;
                    rest = Some(std::time::Instant::now());
                }
                // A left double-click acts once: its second press (a second WM_LBUTTONDOWN on the rig, where the
                // class has no CS_DBLCLKS) is dropped, so a double-click on a spoiler opens it (doesn't open and
                // shut it) and one on a link doesn't go on to whatever lies under the pointer on the new page. Two
                // right clicks go back twice.
                WM_LBUTTONDOWN
                    if last_left.is_some_and(|p| {
                        second_press(p, (msg.time, pos(msg.lparam)), unsafe {
                            GetDoubleClickTime()
                        })
                    }) =>
                {
                    last_left = None;
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                    mouse = pos(msg.lparam);
                    moved = true;
                    rest = None;
                    let left = msg.message == WM_LBUTTONDOWN;
                    last_left = left.then_some((msg.time, mouse));
                    let before = r.doc.slug.clone();
                    let out = if left {
                        page::body_point(mouse.0, mouse.1)
                            .map_or(reader::Outcome::Nothing, |(x, y)| r.click(&g, x, y))
                    } else {
                        r.right_click(&g)
                    };
                    if keylog {
                        grim_runtime::log(&format!(
                            "{ID} click: {} at ({}, {}) on {before} -> {} ({out:?})",
                            if left { "left" } else { "right" },
                            mouse.0,
                            mouse.1,
                            r.doc.slug
                        ));
                    }
                    if out == reader::Outcome::Redraw {
                        changed = true;
                    }
                }
                // Other buttons and every button release: dropped, so no click reaches the game afterwards.
                n if MOUSE_BUTTONS.contains(&n) || XBUTTONS.contains(&n) => {}
                _ => {
                    // SAFETY: as above; paint, focus and Alt+Tab go on to the window.
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        if moved && let Ok(mut m) = MOUSE.lock() {
            *m = mouse;
        }
        if let Some(t) = rest
            && t.elapsed() >= HOVER_REST
        {
            rest = None;
            if let Some((x, y)) = page::body_point(mouse.0, mouse.1)
                && r.hover(&g, x, y) == reader::Outcome::Redraw
            {
                changed = true;
            }
        }
        if moved && !changed {
            redraw();
        }
        if changed {
            let t0 = std::time::Instant::now();
            render(&mut r);
            redraw();
            if keylog {
                let f = r.focus;
                let lay = r.layout(&g);
                let focus = match f.and_then(|f| lay.targets.get(f)) {
                    Some(layout::Target::Link(l)) => format!("link {l}"),
                    Some(layout::Target::Fold(k)) => format!("fold {k}"),
                    None => "none".into(),
                };
                grim_runtime::log(&format!(
                    "{ID} page: {} scroll {} focus {focus}, drawn in {:.1} ms",
                    r.doc.slug,
                    r.scroll,
                    t0.elapsed().as_secs_f64() * 1000.0
                ));
            }
        }
        let wait = rest.map_or(250, |t| {
            HOVER_REST.saturating_sub(t.elapsed()).as_millis() as u32 + 1
        });
        // SAFETY: waits for the next message, or until the hover is due, or 250 ms.
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, wait, QS_ALLINPUT) };
    }
    OPEN.store(false, Ordering::Relaxed);
    if let Ok(mut p) = POINTER.lock() {
        *p = None;
    }
    if let Ok(mut u) = UNDER.lock() {
        *u = None;
    }
    redraw();
    if let Some(old) = old_shape {
        pointer::game::set_shape(old);
    }
    // The game's pointer goes to where the mouse is now (the page took every move): its own pump handles this
    // move as any other.
    if quit.is_none() {
        let lp = ((mouse.1 as u32 & 0xFFFF) << 16 | (mouse.0 as u32 & 0xFFFF)) as i32 as isize;
        // SAFETY: a message posted to this (the game's) thread, as the window's procedure posts mouse moves.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_MOUSEMOVE, 0, lp) };
    }
    if let Some(code) = quit {
        // SAFETY: hands the quit on to the game's own loop.
        unsafe { PostQuitMessage(code as i32) };
    }
}

#[cfg(not(target_arch = "x86"))]
fn run() {}

// ---- hooks ----

fn rd_va<T: Copy>(va: &AtomicUsize) -> T {
    read(va.load(Ordering::Relaxed))
}

/// Before the exploring pass's own key translation: takes a fresh press of the open key.
fn before_translate() {
    if !ARMED.swap(false, Ordering::Relaxed) {
        return;
    }
    let vk: u32 = rd_va(&KEY_VK_VA);
    let lp: u32 = rd_va(&KEY_LPARAM_VA);
    if vk == 0 || vk != OPEN_VK.load(Ordering::Relaxed) || lp & (1 << 30) != 0 {
        return;
    }
    let game = GAME.load(Ordering::Relaxed);
    if game == 0 || read::<u8>(game + EXPLORE_READY) != 1 || in_combat() {
        return;
    }
    // SAFETY: the game's stored key, which the translation reads next.
    unsafe { *(KEY_VK_VA.load(Ordering::Relaxed) as *mut u32) = 0 };
    PENDING.store(true, Ordering::Relaxed);
}

extern "C" fn translate_detour() {
    guard::call_or(ID, before_translate, || ());
    // SAFETY: the next hook or the original (void, no arguments).
    let next: extern "C" fn() =
        unsafe { std::mem::transmute(TRANSLATE_TRAMP.load(Ordering::Relaxed)) };
    next();
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn explore_detour(game: *mut u8) -> u64 {
    type ExploreFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    PENDING.store(false, Ordering::Relaxed);
    GAME.store(game as usize, Ordering::Relaxed);
    ARMED.store(true, Ordering::Relaxed);
    // SAFETY: the next hook or the original pass with the same `this`.
    let r = unsafe {
        let next: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
        next(game)
    };
    ARMED.store(false, Ordering::Relaxed);
    // SAFETY: a byte of the game object the pass just used.
    if PENDING.swap(false, Ordering::Relaxed) && unsafe { *game.add(EXPLORE_READY) } == 1 {
        guard::call_or(ID, run, || ());
        OPEN.store(false, Ordering::Relaxed);
    }
    r
}

#[cfg(target_arch = "x86")]
fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact signatures of what they replace and call the next in the chain.
    unsafe {
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?;
        SET_DIB_ORIG.store(o, Ordering::Relaxed);
        let t = ctx.hook(
            KEY_TRANSLATE,
            &KEY_TRANSLATE_PROLOGUE,
            translate_detour as *const () as usize,
        )?;
        TRANSLATE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            EXPLORE_PASS,
            &EXPLORE_PASS_PROLOGUE,
            explore_detour as *const () as usize,
        )?;
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let name = ctx
        .settings()
        .get("key")
        .and_then(|v| v.as_str())
        .unwrap_or("G")
        .to_string();
    let vk = match parse_key(&name) {
        Some(vk) => vk,
        None => {
            ctx.log(&format!("key \"{name}\" not understood; using G"));
            0x47
        }
    };
    OPEN_VK.store(vk, Ordering::Relaxed);
    KEY_VK_VA.store(ctx.va(KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(KEY_LPARAM), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    install(ctx)?;
    ctx.log(&format!(
        "guide on key {} ({} pages)",
        name.trim().to_ascii_uppercase(),
        pack::pages().len()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["key"].as_str(), Some("G"));
        assert_eq!(parse_key("g"), Some(0x47));
        assert_eq!(parse_key("F2"), Some(0x71));
        assert_eq!(parse_key("Tab"), None);
    }

    #[test]
    fn double_click_second_press() {
        let p = (1000, (100, 200));
        assert!(second_press(p, (1300, (102, 199)), 500));
        assert!(!second_press(p, (1600, (100, 200)), 500));
        assert!(!second_press(p, (1100, (110, 200)), 500));
        assert!(second_press((u32::MAX - 10, (0, 0)), (50, (0, 0)), 500));
    }

    #[test]
    fn keys() {
        use reader::Key;
        assert_eq!(key_of(0x09, true, false, false), Some(Key::BackTab));
        assert_eq!(key_of(0x25, false, false, false), Some(Key::Back));
        assert_eq!(key_of(0x25, false, false, true), None);
        assert_eq!(key_of(0x41, false, false, false), None);
        assert_eq!(key_of(0x54, false, true, true), Some(Key::Contents));
        assert_eq!(key_of(0x48, false, true, false), Some(Key::Here));
        assert_eq!(key_of(0x48, false, false, false), None);
    }
}
