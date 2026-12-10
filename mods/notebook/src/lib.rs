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
/// Party block: the area (checkpoint) the party stands in (byte; map cell +8, set by the step 0x585020).
const PARTY_AREA: usize = 0xA387;

/// Text manager (global pointer) and its raw lookup (thiscall: manager, group, id, GString*; `ret 0xC`); group
/// 0xC is `@CHKPOINTS`, the area names: the teleport 0x586CB0 and the scene-script interpreter 0x57C620 (after its
/// teleports) look up group 0xC with +0xA387 and hand it to the view's panes; rig: "Briarpatch Woods", as shown
/// under the view. GString construct and destroy (thiscall), as info uses.
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_GET: u32 = 0x0060_E980;
const TEXT_AREAS: u32 = 0xC;
const GS_NEW: u32 = 0x004F_A340;
const GS_DROP: u32 = 0x0041_2A40;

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
/// From the open key on until the notebook closes, the window thread posts composed characters to the game
/// thread (set only while `win::forward_chars` has the window).
static CAPTURE: AtomicBool = AtomicBool::new(false);
/// The rendered page (palette indices, `page::W * page::H`).
static PAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The composed frame (kept, so its address stays valid for the hooks after ours).
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// The game's last whole-screen blit (its arguments), sent again when the page changes.
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);

/// `GRIM_NOTEBOOK_KEYLOG` set: every key message the notebook sees goes to the (bounded) loader log, for checking
/// keyboard layouts under Wine.
static KEYLOG: AtomicBool = AtomicBool::new(false);

fn keylog(what: &str) {
    if KEYLOG.load(Ordering::Relaxed) {
        grim_runtime::log(&format!("{ID} key: {what}"));
    }
}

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

/// Where the party stands, for a note: "Briarpatch Woods (x 94, y 147, facing S)" (the name left out when the
/// area has none).
fn location() -> Option<String> {
    let party: usize = read(PARTY_VA.load(Ordering::Relaxed));
    if party == 0 {
        return None;
    }
    let x: i16 = read(party + PARTY_X);
    let y: i16 = read(party + PARTY_Y);
    let f: u8 = read(party + PARTY_FACING);
    let cell = format!("(x {x}, y {y}, facing {})", facing_name(f));
    let area: u8 = read(party + PARTY_AREA);
    let name = if area == 0 {
        String::new()
    } else {
        area_name(area)
    };
    let name = name.trim();
    Some(if name.is_empty() {
        cell
    } else {
        format!("{name} {cell}")
    })
}

/// The area's name (`@CHKPOINTS`), as the game shows it under the view.
#[cfg(target_arch = "x86")]
fn area_name(area: u8) -> String {
    let mgr: usize = read(grim_runtime::va(TEXT_MGR));
    if mgr == 0 {
        return String::new();
    }
    type GsFn = unsafe extern "thiscall" fn(usize);
    type TextFn = unsafe extern "thiscall" fn(usize, u32, u32, usize);
    // SAFETY: the game's GString constructor, text lookup and destructor (as info and party-orders call them),
    // on 32 bytes of our stack, on the game's thread.
    unsafe {
        let new: GsFn = std::mem::transmute(grim_runtime::va(GS_NEW));
        let get: TextFn = std::mem::transmute(grim_runtime::va(TEXT_GET));
        let drop: GsFn = std::mem::transmute(grim_runtime::va(GS_DROP));
        let mut g = [0u32; 8];
        let p = g.as_mut_ptr() as usize;
        new(p);
        get(mgr, TEXT_AREAS, u32::from(area), p);
        let buf = g[1] as usize;
        let len = (g[3] as usize).min(80);
        // The game's text is single-byte: each byte is kept as its Latin-1 character.
        let out = if buf == 0 {
            String::new()
        } else {
            std::slice::from_raw_parts(buf as *const u8, len)
                .iter()
                .map(|&b| char::from(b))
                .filter(|c| !c.is_control())
                .collect()
        };
        drop(p);
        out
    }
}

#[cfg(not(target_arch = "x86"))]
fn area_name(_: u8) -> String {
    String::new()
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

/// Typed characters (UTF-16 units from WM_CHAR) into the editor.
struct Chars {
    /// No key yet since the notebook opened: a character of the open key is dropped.
    first_key: bool,
    /// The high half of a surrogate pair.
    high: Option<u16>,
    open_vk: u32,
}

impl Chars {
    /// Inserts the character; true when the text changed.
    fn take(&mut self, ed: &mut editor::Editor, u: u16) -> bool {
        if self.first_key {
            self.first_key = false;
            if upper(u) == self.open_vk {
                return false;
            }
        }
        let s = match (self.high.take(), u) {
            (None, 0xD800..=0xDBFF) => {
                self.high = Some(u);
                return false;
            }
            (Some(h), 0xDC00..=0xDFFF) => String::from_utf16_lossy(&[h, u]),
            (_, u) => String::from_utf16_lossy(&[u]),
        };
        let mut changed = false;
        for ch in s.chars().filter(|c| !c.is_control()) {
            ed.insert(ch);
            changed = true;
        }
        changed
    }
}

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
        pub fn GetKeyboardLayout(tid: u32) -> usize;
        pub fn IsWindowUnicode(hwnd: usize) -> i32;
        pub fn GetForegroundWindow() -> usize;
        pub fn GetWindowThreadProcessId(hwnd: usize, pid: *mut u32) -> u32;
        pub fn PostThreadMessageW(tid: u32, message: u32, wparam: usize, lparam: isize) -> i32;
        pub fn IsWindow(hwnd: usize) -> i32;
        pub fn GetWindowLongW(hwnd: usize, index: i32) -> usize;
        pub fn SetWindowLongW(hwnd: usize, index: i32, value: usize) -> usize;
        pub fn CallWindowProcW(
            proc: usize,
            hwnd: usize,
            message: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
        pub fn OpenClipboard(hwnd: usize) -> i32;
        pub fn CloseClipboard() -> i32;
        pub fn GetClipboardData(format: u32) -> usize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GlobalLock(h: usize) -> *const u16;
        pub fn GlobalUnlock(h: usize) -> i32;
        pub fn GetCurrentProcessId() -> u32;
        pub fn GetCurrentThreadId() -> u32;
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

    const GWL_WNDPROC: i32 = -4;
    const WM_IME_CHAR: u32 = 0x286;

    /// The game window and its own procedure while the notebook forwards its characters (0 = not).
    static OLD_PROC: AtomicUsize = AtomicUsize::new(0);
    static SUB_HWND: AtomicUsize = AtomicUsize::new(0);
    /// The game thread (the notebook's loop), where the characters go.
    static LOOP_TID: AtomicU32 = AtomicU32::new(0);

    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    /// In front of the game window's procedure (window thread) while the notebook is open: what a dead key or an
    /// input method composes goes only to the window (Wine: a `WM_CHAR` with no scan code after a key 0xFC; the
    /// game thread's translation of that key gives nothing), and the game's procedure drops it. It is posted on
    /// to the notebook's loop.
    extern "system" fn sub_proc(hwnd: usize, message: u32, wparam: usize, lparam: isize) -> isize {
        let old = OLD_PROC.load(Ordering::Acquire);
        if crate::CAPTURE.load(Ordering::Relaxed) {
            if (0x100..=0x109).contains(&message) || message == WM_IME_CHAR {
                crate::keylog(&format!(
                    "window msg {message:#x} wparam {wparam:#x} lparam {:#010x}",
                    lparam as u32
                ));
            }
            match message {
                // Composed text only (no scan code); the characters of ordinary keys are made on the game
                // thread, in UTF-16 (here they have been through the ANSI code page: a Czech ě never comes).
                WM_CHAR if (lparam >> 16) & 0xFF != 0 => {}
                WM_CHAR | WM_IME_CHAR => {
                    // SAFETY: a plain Win32 call; the loop reads it with PeekMessageW (UTF-16).
                    unsafe {
                        PostThreadMessageW(
                            LOOP_TID.load(Ordering::Relaxed),
                            WM_CHAR,
                            wparam,
                            lparam,
                        )
                    };
                    return 0;
                }
                WM_DEADCHAR => return 0,
                _ => {}
            }
        }
        // SAFETY: the window's own procedure, stored when ours was put in front of it.
        unsafe { CallWindowProcW(old, hwnd, message, wparam, lparam) }
    }

    /// Puts `sub_proc` in front of the game window's procedure, from the moment the open key is taken (so what is
    /// composed while the notebook comes up is kept); false if the window wasn't found (composed characters
    /// are then lost, as before).
    pub fn forward_chars() -> bool {
        if SUB_HWND.load(Ordering::Relaxed) != 0 {
            return true;
        }
        // SAFETY: plain Win32 calls; the window is the foreground one and must belong to this process (the
        // notebook opens on a key press, so the game has the focus).
        unsafe {
            let h = GetForegroundWindow();
            let mut pid = 0u32;
            if h == 0 || GetWindowThreadProcessId(h, &mut pid) == 0 || pid != GetCurrentProcessId()
            {
                return false;
            }
            let old = GetWindowLongW(h, GWL_WNDPROC);
            if old == 0 {
                return false;
            }
            LOOP_TID.store(GetCurrentThreadId(), Ordering::Relaxed);
            OLD_PROC.store(old, Ordering::Release);
            if SetWindowLongW(h, GWL_WNDPROC, sub_proc as *const () as usize) == 0 {
                return false;
            }
            SUB_HWND.store(h, Ordering::Relaxed);
            crate::CAPTURE.store(true, Ordering::Relaxed);
            true
        }
    }

    /// Gives the window its own procedure back (`OLD_PROC` stays valid for a call still under way).
    pub fn stop_forwarding() {
        crate::CAPTURE.store(false, Ordering::Relaxed);
        let h = SUB_HWND.swap(0, Ordering::Relaxed);
        // SAFETY: as above; only if the window still exists.
        if h != 0 && unsafe { IsWindow(h) } != 0 {
            unsafe { SetWindowLongW(h, GWL_WNDPROC, OLD_PROC.load(Ordering::Acquire)) };
        }
    }

    /// For the key log: the thread's keyboard layout, the window's character set and the ANSI code page.
    pub fn layout_info() -> String {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetACP() -> u32;
        }
        // SAFETY: plain Win32 calls.
        unsafe {
            let h = GetForegroundWindow();
            format!(
                "layout {:#010x}, window {:#x} unicode {}, code page {}",
                GetKeyboardLayout(0),
                h,
                IsWindowUnicode(h),
                GetACP()
            )
        }
    }

    pub fn ctrl() -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetKeyState(0x11) < 0 }
    }

    pub fn alt() -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetKeyState(0x12) < 0 }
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
    keylog(&layout_info());

    // The open key may still be down: its auto-repeats are ignored until it comes up or is pressed afresh, and
    // its character, if the game's pump made one, is dropped when it comes before any other key.
    let mut open_held = true;
    let mut chars = Chars {
        first_key: true,
        high: None,
        open_vk: open_vk as u32,
    };
    let mut last_edit = Instant::now();
    let mut quit: Option<usize> = None;
    'outer: loop {
        let mut changed = false;
        let mut msg = Msg::default();
        // SAFETY: Win32 message calls with a message struct of our own.
        while unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) } != 0 {
            if (0x100..=0x109).contains(&msg.message) {
                keylog(&format!(
                    "loop msg {:#x} wparam {:#x} lparam {:#010x}",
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
                WM_KEYDOWN => {
                    let vk = msg.wparam;
                    // key-map's screenshot key (not one the page types with): the page is redrawn, and that
                    // frame is saved.
                    if grim_runtime::shot::request(vk as u32, msg.lparam as u32, true) {
                        changed = true;
                        continue;
                    }
                    if vk == open_vk && open_held && msg.lparam & (1 << 30) != 0 {
                        continue;
                    }
                    open_held = false;
                    chars.first_key = false;
                    // AltGr is Ctrl+Alt on Windows: AltGr+L (Polish ł) types, it doesn't stamp.
                    let c = ctrl() && !alt();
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
                            // Characters come as WM_CHAR, in the player's keyboard layout (composed ones
                            // from the window thread, see `win::forward_chars`).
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
                WM_CHAR => {
                    changed |= chars.take(&mut ed, msg.wparam as u16);
                }
                // A dead key alone types nothing; the character it composes comes as WM_CHAR.
                WM_DEADCHAR => {}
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
    if vk != 0 {
        keylog(&format!("game key vk {vk:#x} lparam {lp:#010x}"));
    }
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
    #[cfg(target_arch = "x86")]
    win::forward_chars();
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
    // Also when the notebook didn't open after all (or `run` stopped early).
    guard::call_or(ID, win::stop_forwarding, || ());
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
    KEYLOG.store(
        std::env::var_os("GRIM_NOTEBOOK_KEYLOG").is_some_and(|v| !v.is_empty()),
        Ordering::Relaxed,
    );
    // Wine sets WINEUNIXCP when its Unix side doesn't run in UTF-8, as under Proton's LC_ALL=C: its X11 driver
    // then makes only Latin-1 characters from keys (docs/re/notebook.md, s53).
    if let Ok(cp) = std::env::var("WINEUNIXCP") {
        ctx.log(&format!(
            "Wine's Unix code page is {cp}, not UTF-8: only Latin-1 letters can be typed into the notebook"
        ));
    }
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
