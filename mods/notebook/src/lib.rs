//! notebook: an in-game notebook (PLAN 2.26, user s27; community NR1). Press **N** while exploring and a page
//! opens over the screen; type notes, Escape closes it. The text is kept in `mods\notebook.txt`, a plain text
//! file (one notebook for all games; it can be edited outside the game too), saved on close and every few
//! seconds while typing.
//!
//! How: the key is taken in the exploring pass's own key translation (as key-map does), before the game or
//! key-map see it, and only while the exploring screen takes input and the party is not in a fight. After the
//! pass, the notebook runs its own message loop on the game's thread (the game waits, as it does under its own
//! windows): keys and clicks go to the notebook, everything else to the game's window as usual. The page is
//! drawn onto a copy of the game's last frame as it goes to the window (gdi32 `SetDIBitsToDevice`), so the
//! game's screen is never touched, and fit-screen and fast-blit treat it as any frame.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod editor;
pub mod page;

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, KEY_LPARAM, KEY_TRANSLATE,
    KEY_TRANSLATE_PROLOGUE, KEY_VK, PARTY_PTR,
};
use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "notebook";

pub static MOD: ModDef = ModDef {
    id: "notebook",
    about: "An in-game notebook: N while exploring opens a page for your own notes (kept in mods\\notebook.txt).",
    enabled: true,
    defaults: "# The key that opens the notebook while exploring: a letter A..Z, a digit 0..9 or F1..F12. Escape\n\
               # closes it. The key is taken before key-map's, so don't list it there too.\n\
               key = \"N\"",
    init,
};

/// Party block: x and y of the party's cell (shorts), the facing (byte), and a short that is nonzero in combat.
const PARTY_X: usize = 0xA379;
const PARTY_Y: usize = 0xA37B;
const PARTY_FACING: usize = 0xA37D;
const PARTY_COMBAT: usize = 0x4C10;

const FILE: &str = "notebook.txt";

static OPEN_VK: AtomicU32 = AtomicU32::new(0x4E);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// Set while the exploring pass runs, until its own (first) key translation.
static ARMED: AtomicBool = AtomicBool::new(false);
/// The exploring pass's game object while it runs.
static GAME: AtomicUsize = AtomicUsize::new(0);
/// The open key was taken this pass: open the notebook after it.
static PENDING: AtomicBool = AtomicBool::new(false);
/// The notebook is up: frames get the page.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The rendered page (palette indices, `page::W * page::H`).
static PAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The composed frame (kept, so its address stays valid for the hooks after ours).
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The game's last whole-screen blit (its arguments), sent again when the page changes.
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);

/// First-use notes for the log (a bit each).
static NOTED: AtomicU32 = AtomicU32::new(0);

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

/// A character's code, letters upper-cased (as virtual keys are).
fn upper(u: u16) -> u32 {
    let c = u32::from(u);
    if (0x61..=0x7A).contains(&c) {
        c - 0x20
    } else {
        c
    }
}

fn facing_name(f: u8) -> &'static str {
    match f {
        0 => "N",
        1 => "E",
        2 => "S",
        3 => "W",
        _ => "?",
    }
}

fn read<T: Copy>(addr: usize) -> T {
    // SAFETY: callers pass live game addresses.
    unsafe { (addr as *const T).read_unaligned() }
}

/// Where the party stands, for a note: "(x 94, y 147, facing S)".
fn location() -> Option<String> {
    let party: usize = read(PARTY_VA.load(Ordering::Relaxed));
    if party == 0 {
        return None;
    }
    let x: i16 = read(party + PARTY_X);
    let y: i16 = read(party + PARTY_Y);
    let f: u8 = read(party + PARTY_FACING);
    Some(format!("(x {x}, y {y}, facing {})", facing_name(f)))
}

fn in_combat() -> bool {
    let party: usize = read(PARTY_VA.load(Ordering::Relaxed));
    party == 0 || read::<i16>(party + PARTY_COMBAT) != 0
}

fn path() -> Option<std::path::PathBuf> {
    Some(grim_runtime::mods_dir()?.join(FILE))
}

/// The notebook's text: empty when there is no file yet. A file that can't be read is an error (the notebook
/// then doesn't open, so a save can never replace notes it failed to read).
fn load() -> Result<String, String> {
    let p = path().ok_or("no mods folder")?;
    match std::fs::read(&p) {
        Ok(b) => Ok(decode(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// UTF-8 (a byte-order mark dropped); a file saved in another code page (Notepad's ANSI) is read as Latin-1, so
/// no byte is lost when it is saved again as UTF-8.
pub fn decode(b: Vec<u8>) -> String {
    let s = match String::from_utf8(b) {
        Ok(s) => s,
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    };
    s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s)
}

/// Writes the notebook through a temporary file, so a crash mid-write never leaves half a notebook.
fn save(text: &str) -> Result<(), String> {
    let p = path().ok_or("no mods folder")?;
    let tmp = p.with_extension("txt.tmp");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

// ---- the frame ----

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

/// The palette of the game's last whole frame.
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
    for row in 0..page::H {
        let gy = page::Y + row as i32;
        let mr = sy + (h as i32 - 1) - (gy - y);
        if mr < 0 || mr as usize >= dib.height || gy < y || gy >= y + h as i32 {
            continue;
        }
        for col in 0..page::W {
            let gx = page::X + col as i32;
            let mc = sx + (gx - x);
            if mc < 0 || mc as usize >= dib.width || gx < x || gx >= x + w as i32 {
                continue;
            }
            frame[mr as usize * dib.stride + mc as usize] = page[row * page::W + col];
        }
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

// ---- the notebook's loop ----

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
        pub fn OpenClipboard(hwnd: usize) -> i32;
        pub fn CloseClipboard() -> i32;
        pub fn GetClipboardData(format: u32) -> usize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GlobalLock(h: usize) -> *const u16;
        pub fn GlobalUnlock(h: usize) -> i32;
    }

    pub const WM_CLOSE: u32 = 0x10;
    pub const WM_QUIT: u32 = 0x12;
    pub const WM_KEYDOWN: u32 = 0x100;
    pub const WM_KEYUP: u32 = 0x101;
    pub const WM_CHAR: u32 = 0x102;
    pub const WM_DEADCHAR: u32 = 0x103;
    pub const WM_MOUSEWHEEL: u32 = 0x20A;
    pub const MOUSE_BUTTONS: std::ops::RangeInclusive<u32> = 0x201..=0x209;
    pub const XBUTTONS: std::ops::RangeInclusive<u32> = 0x20B..=0x20D;
    pub const PM_REMOVE: u32 = 1;
    pub const QS_ALLINPUT: u32 = 0x4FF;

    pub fn ctrl() -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetKeyState(0x11) < 0 }
    }

    /// The clipboard's text (at most 20 000 characters).
    pub fn clipboard() -> Option<String> {
        // SAFETY: the clipboard is opened and closed here; the locked text is read up to its NUL.
        unsafe {
            if OpenClipboard(0) == 0 {
                return None;
            }
            let h = GetClipboardData(13);
            let mut out = None;
            if h != 0 {
                let p = GlobalLock(h);
                if !p.is_null() {
                    let mut v = Vec::new();
                    while v.len() < 20_000 && *p.add(v.len()) != 0 {
                        v.push(*p.add(v.len()));
                    }
                    out = Some(String::from_utf16_lossy(&v));
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
            out
        }
    }
}

#[cfg(target_arch = "x86")]
fn run() {
    use std::time::{Duration, Instant};
    use win::*;

    let Some(m) = page::metrics() else {
        note_once(1, "page font could not be set up; notebook not opened");
        return;
    };
    let text = match load() {
        Ok(t) => t,
        Err(e) => {
            note_once(
                3,
                &format!("could not read {FILE} ({e}); notebook not opened"),
            );
            return;
        }
    };
    let mut ed = editor::Editor::new(&text, m.cols(), m.rows());
    let open_vk = OPEN_VK.load(Ordering::Relaxed) as usize;
    let help =
        "Esc closes   Ctrl+L: where the party stands   Ctrl+V: paste   kept in mods\\notebook.txt";
    let mut save_note = String::new();
    let render = |ed: &editor::Editor, save_note: &str| {
        let Some(pal) = palette() else {
            return;
        };
        let (l, _) = ed.cursor();
        let status = format!("line {} of {}{save_note}", l + 1, ed.line_count());
        let chrome = page::Chrome {
            title: "NOTEBOOK",
            status: &status,
            help,
        };
        if let Some(px) = page::render(ed, m, &chrome, &pal)
            && let Ok(mut p) = PAGE.lock()
        {
            *p = px;
        }
    };
    let store = |ed: &mut editor::Editor, note: &mut String| {
        if !ed.dirty {
            return;
        }
        match save(&ed.text()) {
            Ok(()) => {
                ed.dirty = false;
                note.clear();
            }
            Err(e) => {
                *note = "   NOT SAVED".into();
                note_once(2, &format!("could not save {FILE}: {e}"));
            }
        }
    };

    render(&ed, &save_note);
    OPEN.store(true, Ordering::Relaxed);
    redraw();
    note_once(0, "opened");

    // The open key may still be down: its auto-repeats are ignored until it comes up or is pressed afresh, and
    // its character, if the game's pump made one, is dropped when it comes before any other key.
    let mut open_held = true;
    let mut first_key = true;
    let mut high: Option<u16> = None;
    let mut last_edit = Instant::now();
    let mut quit: Option<usize> = None;
    'outer: loop {
        let mut changed = false;
        let mut msg = Msg::default();
        // SAFETY: Win32 message calls with a message struct of our own.
        while unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) } != 0 {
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
                WM_KEYDOWN => {
                    let vk = msg.wparam;
                    if vk == open_vk && open_held && msg.lparam & (1 << 30) != 0 {
                        continue;
                    }
                    open_held = false;
                    first_key = false;
                    let c = ctrl();
                    changed = true;
                    match vk {
                        0x1B => break 'outer,
                        0x0D => ed.newline(),
                        0x08 => ed.backspace(),
                        0x2E => ed.delete(),
                        0x25 => ed.left(),
                        0x27 => ed.right(),
                        0x26 => ed.up(),
                        0x28 => ed.down(),
                        0x21 => ed.page_up(),
                        0x22 => ed.page_down(),
                        0x24 if c => ed.start_of_text(),
                        0x23 if c => ed.end_of_text(),
                        0x24 => ed.home(),
                        0x23 => ed.end(),
                        0x56 if c => {
                            if let Some(t) = clipboard() {
                                ed.insert_str(&t);
                            }
                        }
                        0x4C if c => {
                            if let Some(l) = location() {
                                ed.insert_str(&l);
                                ed.insert(' ');
                            }
                        }
                        _ => {
                            // Characters come as WM_CHAR, in the player's keyboard layout.
                            // SAFETY: as above.
                            unsafe { TranslateMessage(&msg) };
                        }
                    }
                }
                WM_KEYUP => {
                    if msg.wparam == open_vk {
                        open_held = false;
                    }
                }
                WM_CHAR | WM_DEADCHAR => {
                    let u = msg.wparam as u16;
                    if msg.message == WM_DEADCHAR {
                        continue;
                    }
                    if first_key {
                        first_key = false;
                        if upper(u) == open_vk as u32 {
                            continue;
                        }
                    }
                    let s = match (high.take(), u) {
                        (None, 0xD800..=0xDBFF) => {
                            high = Some(u);
                            continue;
                        }
                        (Some(h), 0xDC00..=0xDFFF) => String::from_utf16_lossy(&[h, u]),
                        (_, u) => String::from_utf16_lossy(&[u]),
                    };
                    for ch in s.chars().filter(|c| !c.is_control()) {
                        ed.insert(ch);
                        changed = true;
                    }
                }
                WM_MOUSEWHEEL => {
                    let notches = (msg.wparam >> 16) as u16 as i16 / 120;
                    ed.scroll(-(notches as isize) * 3);
                    changed = true;
                }
                n if MOUSE_BUTTONS.contains(&n) || XBUTTONS.contains(&n) => {}
                _ => {
                    // SAFETY: as above; everything else (paint, focus, Alt+Tab, mouse moves) goes on to the window.
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        if changed {
            if ed.dirty {
                last_edit = Instant::now();
            }
            render(&ed, &save_note);
            redraw();
        }
        if ed.dirty && last_edit.elapsed() > Duration::from_secs(3) {
            store(&mut ed, &mut save_note);
            // After a failed save, the next try comes 3 s later, not at every pass.
            last_edit = Instant::now();
            render(&ed, &save_note);
            redraw();
        }
        // SAFETY: waits for the next message, or 250 ms.
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 250, QS_ALLINPUT) };
    }
    store(&mut ed, &mut save_note);
    OPEN.store(false, Ordering::Relaxed);
    redraw();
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
        .unwrap_or("N")
        .to_string();
    let vk = match parse_key(&name) {
        Some(vk) => vk,
        None => {
            ctx.log(&format!("key \"{name}\" not understood; using N"));
            0x4E
        }
    };
    OPEN_VK.store(vk, Ordering::Relaxed);
    KEY_VK_VA.store(ctx.va(KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(KEY_LPARAM), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    install(ctx)?;
    ctx.log(&format!(
        "notebook on key {}",
        name.trim().to_ascii_uppercase()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["key"].as_str(), Some("N"));
    }

    #[test]
    fn decoding() {
        assert_eq!(decode(b"\xef\xbb\xbfnotes".to_vec()), "notes");
        assert_eq!(decode("caf\u{e9}".as_bytes().to_vec()), "caf\u{e9}");
        assert_eq!(decode(b"caf\xe9".to_vec()), "caf\u{e9}");
        assert_eq!(upper(u16::from(b'n')), 0x4E);
        assert_eq!(upper(u16::from(b'7')), 0x37);
    }

    #[test]
    fn keys() {
        assert_eq!(parse_key("N"), Some(0x4E));
        assert_eq!(parse_key(" n "), Some(0x4E));
        assert_eq!(parse_key("7"), Some(0x37));
        assert_eq!(parse_key("F1"), Some(0x70));
        assert_eq!(parse_key("f12"), Some(0x7B));
        assert_eq!(parse_key("F13"), None);
        assert_eq!(parse_key("Tab"), None);
        assert_eq!(parse_key(""), None);
    }
}
