//! key-map: the exploring screen's keys, one setting per action (community R1: rebinding, Q/E, M for the map,
//! hotkeys; docs/re/key-map.md).
//!
//! The game reads every key through one byte per pump pass: the translation 0x4B8730 turns the last `WM_KEYDOWN`'s
//! virtual key into a byte through a fixed table (letters as ASCII, arrows and End/PgDn as PC scan codes, F1..F11
//! as 0x3B..0x57). The exploring screen acts on that byte: the 3D view's six moves, its two hot spots, and the
//! F-key switch of the exploring pass. Nothing else polls the keyboard except Shift and Alt.
//!
//! The mod changes only the translation that runs in the exploring pass's own pump (the first call of the pass,
//! armed by the pass hook): if the pressed virtual key is bound, the byte becomes its action's byte. A key of the
//! game's own layout that no action lists any more gives nothing there. Every other screen, text box and window
//! opened from the pass (console, save name, map, workshop, ...) runs its own pump and keeps the game's keys.
//!
//! `inventory` has no key in the game: it runs the backpack icon (0x598BE0 with 4) after the pass.
//!
//! `toggle` (on by default): a fresh press of a `map`, `journal` or `inventory` key inside that window closes it, as
//! Escape does. Only in the key read of the window's own loop: each of the three loops' pump call is pointed at a
//! stub that marks the window while the pump runs. Not while a text field has the focus (the map's ENTER TEXT box,
//! watched through the fields' update 0x4C30B0); windows opened from the window pump elsewhere.

// The hooks are built for the 32-bit game only; host builds (tests) leave their constants unused.
#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, ICON_ACTION, ICON_WORKSHOP, KEY_BYTE,
    KEY_KIND, KEY_LPARAM, KEY_TRANSLATE, KEY_TRANSLATE_PROLOGUE, KEY_VK,
};
use grim_runtime::{ModCtx, ModDef, guard, toml};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "key-map";

pub static MOD: ModDef = ModDef {
    id: "key-map",
    about: "Exploring keys: pick the keys for each action; adds Q/E to slide, M map, J journal, R rest, I inventory.",
    enabled: true,
    defaults: "# The keys for each action on the exploring screen, separated by spaces. Only the keys listed do the\n\
               # action there; a key of the game's own layout that no action lists does nothing while exploring.\n\
               # Other screens and text boxes (console, save names, map, ...) keep the game's keys. Shift and Ctrl\n\
               # don't change a listed key. Names: A..Z, 0..9, F1..F12 (not F10), Up, Down, Left, Right, Home, End,\n\
               # PageUp, PageDown, Insert, Delete, Space, Clear (keypad 5 with NumLock off), Numpad0..Numpad9,\n\
               # NumpadPlus, NumpadMinus, NumpadMultiply, NumpadDivide, NumpadDecimal, Backquote, Minus, Equals,\n\
               # LeftBracket, RightBracket, Semicolon, Quote, Comma, Period, Slash, Backslash. An empty \"\" turns\n\
               # an action's keys off. A key belongs to one action: listed twice, the first action keeps it (the log\n\
               # says so), so take it out of the other list when you move it. The game's own layout is in each\n\
               # list; the mod adds the Numpad keys for NumLock on, Q, E, R, M, J and I.\n\
               forward = \"Up W Numpad8\"\n\
               back = \"Down S Numpad2\"\n\
               turn_left = \"Left A Numpad4\"\n\
               turn_right = \"Right D Numpad6\"\n\
               slide_left = \"End Z Numpad1 Q\"\n\
               slide_right = \"PageDown X Numpad3 E\"\n\
               # Use what is in front of the party (Space, 5); the second spot (C) where there are two.\n\
               activate = \"Space 5 Clear Numpad5\"\n\
               activate_second = \"C\"\n\
               help = \"F1\"\n\
               rest = \"F2 R\"\n\
               map = \"F3 M\"\n\
               journal = \"F4 J\"\n\
               game_menu = \"F5\"\n\
               quick_save = \"F6\"\n\
               quick_mark = \"F7\"\n\
               quick_walk = \"F8\"\n\
               configuration = \"F9\"\n\
               version = \"F11\"\n\
               console = \"Backquote\"\n\
               # Opens the inventory workshop, as the backpack icon does (no key in the game).\n\
               inventory = \"I\"\n\
               # A map, journal or inventory key pressed again closes that window, as Escape does (the game's own\n\
               # F3 / F4 only open them). Not while typing in a text box (the map's ENTER TEXT).\n\
               toggle = true",
    init,
};

/// An action: its setting name, the key byte the exploring screen acts on (0 = `inventory`, run after the pass),
/// and the game's own keys for it.
struct Action {
    name: &'static str,
    byte: u8,
    game_keys: &'static [&'static str],
}

const ACTIONS: &[Action] = &[
    Action {
        name: "forward",
        byte: 0x48,
        game_keys: &["Up", "W"],
    },
    Action {
        name: "back",
        byte: 0x50,
        game_keys: &["Down", "S"],
    },
    Action {
        name: "turn_left",
        byte: 0x4B,
        game_keys: &["Left", "A"],
    },
    Action {
        name: "turn_right",
        byte: 0x4D,
        game_keys: &["Right", "D"],
    },
    Action {
        name: "slide_left",
        byte: 0x4F,
        game_keys: &["End", "Z"],
    },
    Action {
        name: "slide_right",
        byte: 0x51,
        game_keys: &["PageDown", "X"],
    },
    Action {
        name: "activate",
        byte: 0x20,
        game_keys: &["Space", "5", "Clear"],
    },
    Action {
        name: "activate_second",
        byte: 0x63,
        game_keys: &["C"],
    },
    Action {
        name: "help",
        byte: 0x3B,
        game_keys: &["F1"],
    },
    Action {
        name: "rest",
        byte: 0x3C,
        game_keys: &["F2"],
    },
    Action {
        name: "map",
        byte: 0x3D,
        game_keys: &["F3"],
    },
    Action {
        name: "journal",
        byte: 0x3E,
        game_keys: &["F4"],
    },
    Action {
        name: "game_menu",
        byte: 0x3F,
        game_keys: &["F5"],
    },
    Action {
        name: "quick_save",
        byte: 0x40,
        game_keys: &["F6"],
    },
    Action {
        name: "quick_mark",
        byte: 0x41,
        game_keys: &["F7"],
    },
    Action {
        name: "quick_walk",
        byte: 0x42,
        game_keys: &["F8"],
    },
    Action {
        name: "configuration",
        byte: 0x43,
        game_keys: &["F9"],
    },
    Action {
        name: "version",
        byte: 0x57,
        game_keys: &["F11"],
    },
    Action {
        name: "console",
        byte: 0x60,
        game_keys: &["Backquote"],
    },
    Action {
        name: "inventory",
        byte: 0,
        game_keys: &[],
    },
];

/// Key names and their virtual keys. Escape, Enter, Tab and Backspace are left out: the game's windows use them
/// everywhere (escape-back too), and Tab carries event codes. F10 is a menu key in Windows (`WM_SYSKEYDOWN`), which
/// the game never stores.
fn vk_of(name: &str) -> Option<u8> {
    let n = name.to_ascii_lowercase();
    let b = n.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return Some(b[0].to_ascii_uppercase());
    }
    if let Some(d) = n.strip_prefix("numpad").and_then(|d| d.parse::<u8>().ok()) {
        return (d <= 9).then_some(0x60 + d);
    }
    if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()) {
        return ((1..=12).contains(&f) && f != 10).then_some(0x6F + f);
    }
    Some(match n.as_str() {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "space" => 0x20,
        "clear" => 0x0C,
        "numpadmultiply" => 0x6A,
        "numpadplus" => 0x6B,
        "numpadminus" => 0x6D,
        "numpaddecimal" => 0x6E,
        "numpaddivide" => 0x6F,
        "semicolon" => 0xBA,
        "equals" => 0xBB,
        "comma" => 0xBC,
        "minus" => 0xBD,
        "period" => 0xBE,
        "slash" => 0xBF,
        "backquote" => 0xC0,
        "leftbracket" => 0xDB,
        "backslash" => 0xDC,
        "rightbracket" => 0xDD,
        "quote" => 0xDE,
        _ => return None,
    })
}

/// What a virtual key does while exploring.
const UNTOUCHED: u8 = 0;
const OFF: u8 = 0xFF;

/// Builds the table (per virtual key: `UNTOUCHED`, `OFF` or action index + 1) from the settings; problems come
/// back as log lines, and the rest still applies.
fn build_map(settings: &toml::Table) -> ([u8; 256], Vec<String>) {
    let mut map = [UNTOUCHED; 256];
    let mut notes = Vec::new();
    // The game's own keys first: off unless an action lists them below.
    for a in ACTIONS {
        for k in a.game_keys {
            map[vk_of(k).expect("game key names are known") as usize] = OFF;
        }
    }
    let mut owner: [Option<&str>; 256] = [None; 256];
    for (i, a) in ACTIONS.iter().enumerate() {
        let list = match settings.get(a.name) {
            Some(toml::Value::String(s)) => s.clone(),
            Some(_) => {
                notes.push(format!(
                    "{}: not a text of key names; the game's keys kept",
                    a.name
                ));
                a.game_keys.join(" ")
            }
            None => a.game_keys.join(" "),
        };
        for name in list.split([' ', ',']).filter(|s| !s.is_empty()) {
            let Some(vk) = vk_of(name) else {
                notes.push(format!("{}: unknown key name {name:?}, skipped", a.name));
                continue;
            };
            if let Some(o) = owner[vk as usize] {
                notes.push(format!("{}: {name} is already {o}'s key, skipped", a.name));
                continue;
            }
            owner[vk as usize] = Some(a.name);
            map[vk as usize] = i as u8 + 1;
        }
    }
    (map, notes)
}

static MAP: [AtomicU8; 256] = [const { AtomicU8::new(UNTOUCHED) }; 256];

static KEY_TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ICON_ACTION_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_BYTE_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_KIND_VA: AtomicUsize = AtomicUsize::new(0);

/// The windows `toggle` closes: the pump call of the window's own loop (given at 0x400000, `call` to the pump's
/// thunk 0x408B7A) and the action whose keys close it.
const PUMP_THUNK: u32 = 0x0040_8B7A;
struct ToggleWindow {
    call_at: u32,
    action: &'static str,
}
const TOGGLE_WINDOWS: &[ToggleWindow] = &[
    // The map's loop 0x51DA70: pump, Escape closes, update 0x51D820 (its ENTER TEXT field included).
    ToggleWindow {
        call_at: 0x0051_DA9F,
        action: "map",
    },
    // The quest notes' loop in 0x50BDC0.
    ToggleWindow {
        call_at: 0x0050_BE1D,
        action: "journal",
    },
    // The inventory workshop's loop in 0x620840 (item windows pump elsewhere).
    ToggleWindow {
        call_at: 0x0062_08ED,
        action: "inventory",
    },
];

/// The `call rel32` at `at` to `target` (both at the same base).
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

/// A text entry field's per-pass update (`FTextEntryField`, thiscall): takes typed keys while the field has the
/// focus (+0x5C, set by a click on it, cleared by Enter).
const TEXT_FIELD_UPDATE: u32 = 0x004C_30B0;
/// `push ebp; mov ebp, esp; sub esp, 8`
const TEXT_FIELD_UPDATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
const TEXT_FIELD_FOCUS: usize = 0x5C;
/// A text field had the focus in a pass since the last toggle window key read (the map's ENTER TEXT box).
static TYPING: AtomicBool = AtomicBool::new(false);
static TEXT_FIELD_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// Diagnostic (s21, the console takes no letters on the user's desktop `[?]`): the first `FIELD_LOG_MAX` keys a text
/// field sees in a run go to the log with the field's state, before and after its update.
const FIELD_LOG_MAX: u32 = 40;
static FIELD_LOGGED: AtomicU32 = AtomicU32::new(0);
/// `FTextEntryField`: +0x50 enabled, +0x58 locked `[?]`, +0x5C focus, +0x99 text pointer.
struct FieldState {
    key: u8,
    kind: u8,
    vk: u32,
    lparam: u32,
    enabled: u32,
    locked: u32,
    focus: u32,
    len: usize,
}

/// # Safety
/// `field` is a live `FTextEntryField`.
unsafe fn field_text_len(field: *mut u8) -> usize {
    // SAFETY: the field's text buffer, NUL-terminated (the game's own `strlen` on it).
    unsafe {
        let p = (field.add(0x99) as *const *const u8).read_unaligned();
        if p.is_null() {
            return 0;
        }
        std::ffi::CStr::from_ptr(p.cast()).to_bytes().len()
    }
}

fn field_state(field: *mut u8) -> Option<FieldState> {
    if FIELD_LOGGED.load(Ordering::Relaxed) >= FIELD_LOG_MAX {
        return None;
    }
    // SAFETY: the game's key globals and fields of the field object about to be updated.
    unsafe {
        let key = *at::<u8>(&KEY_BYTE_VA);
        if key == 0 {
            return None;
        }
        let rd = |o: usize| (field.add(o) as *const u32).read_unaligned();
        Some(FieldState {
            key,
            kind: *at::<u8>(&KEY_KIND_VA),
            vk: *at::<u32>(&KEY_VK_VA),
            lparam: *at::<u32>(&KEY_LPARAM_VA),
            enabled: rd(0x50),
            locked: rd(0x58),
            focus: rd(TEXT_FIELD_FOCUS),
            len: field_text_len(field),
        })
    }
}

fn log_field(field: *mut u8, b: FieldState) {
    FIELD_LOGGED.fetch_add(1, Ordering::Relaxed);
    // SAFETY: as in `field_state`, after the update.
    let (focus, len) = unsafe {
        (
            (field.add(TEXT_FIELD_FOCUS) as *const u32).read_unaligned(),
            field_text_len(field),
        )
    };
    grim_runtime::log(&format!(
        "{ID}: text field {field:p}: key {:#04x} kind {} (vk {:#x} lparam {:#x}), enabled {} locked {} focus {} -> {}, \
         text {} -> {} chars",
        b.key, b.kind, b.vk, b.lparam, b.enabled, b.locked, b.focus, focus, b.len, len
    ));
}

/// While a toggle window's own pump runs: its index in `TOGGLE_WINDOWS` + 1 (0 = none).
static WINDOW: AtomicU8 = AtomicU8::new(0);
static PUMP_VA: AtomicUsize = AtomicUsize::new(0);
static TOGGLE_ON: AtomicBool = AtomicBool::new(false);

/// Set by the exploring pass hook; the next translation (the pass's own pump, its first call) takes it.
static ARMED: AtomicBool = AtomicBool::new(false);
/// `inventory` was pressed in this pass.
static OPEN_INVENTORY: AtomicBool = AtomicBool::new(false);

fn at<T>(va: &AtomicUsize) -> *mut T {
    va.load(Ordering::Relaxed) as *mut T
}

/// Before the translation: if the exploring pass armed it and the key is bound or switched off, take the key
/// away from the game's table and return the byte to put in its place (`Some(0)` for nothing).
fn before_translate() -> Option<(u8, u8)> {
    if !ARMED.swap(false, Ordering::Relaxed) {
        return toggle_close();
    }
    // SAFETY: the game's key globals (addresses set at init); the game thread is the only one using them.
    let vk = unsafe { *at::<u32>(&KEY_VK_VA) };
    if vk == 0 || vk > 0xFF {
        return None;
    }
    let m = MAP[vk as usize].load(Ordering::Relaxed);
    if m == UNTOUCHED {
        return None;
    }
    // SAFETY: as above.
    let lparam = unsafe { *at::<u32>(&KEY_LPARAM_VA) };
    let kind = if lparam & (1 << 30) != 0 { 2 } else { 1 };
    // SAFETY: as above. With no key stored the translation clears the key byte, the kind and the stored key, and
    // returns; no event code, Shift or Alt variant comes into it.
    unsafe { *at::<u32>(&KEY_VK_VA) = 0 };
    if m == OFF {
        return Some((0, 0));
    }
    let a = &ACTIONS[m as usize - 1];
    // With `toggle`, a held key would close its window on the press and open it again on the first repeat.
    if kind == 2
        && TOGGLE_ON.load(Ordering::Relaxed)
        && TOGGLE_WINDOWS.iter().any(|w| w.action == a.name)
    {
        return Some((0, 0));
    }
    note_first(m as usize - 1, vk as u8);
    if a.byte == 0 {
        OPEN_INVENTORY.store(true, Ordering::Relaxed);
        return Some((0, 0));
    }
    Some((a.byte, kind))
}

/// The `MAP` value of an action (its index + 1).
fn action_code(name: &str) -> u8 {
    ACTIONS
        .iter()
        .position(|a| a.name == name)
        .map_or(UNTOUCHED, |i| i as u8 + 1)
}

/// Actions already logged in this run (bit per action): the first use of each goes to the log, so a desktop check
/// can tell whether a key reached the game (s21: the console seen on the rig but not on a desktop `[?]`).
static LOGGED: AtomicU32 = AtomicU32::new(0);

fn note_first(i: usize, vk: u8) {
    if LOGGED.fetch_or(1 << i, Ordering::Relaxed) & (1 << i) == 0 {
        grim_runtime::log(&format!(
            "{ID}: first {} key this run (virtual key {vk:#04x})",
            ACTIONS[i].name
        ));
    }
}

/// In a toggle window's own key read: a fresh press of one of its action's keys becomes Escape.
fn toggle_close() -> Option<(u8, u8)> {
    let w = WINDOW.load(Ordering::Relaxed) as usize;
    let win = w.checked_sub(1).and_then(|i| TOGGLE_WINDOWS.get(i))?;
    // The window's fields were updated after its last key read: a focused one takes this key as a letter.
    if TYPING.swap(false, Ordering::Relaxed) {
        return None;
    }
    // SAFETY: the game's key globals, as in `before_translate`.
    let vk = unsafe { *at::<u32>(&KEY_VK_VA) };
    if vk == 0 || vk > 0xFF || MAP[vk as usize].load(Ordering::Relaxed) != action_code(win.action) {
        return None;
    }
    // SAFETY: as above.
    if unsafe { *at::<u32>(&KEY_LPARAM_VA) } & (1 << 30) != 0 {
        return None;
    }
    // SAFETY: as above; the translation then gives nothing, and the byte is set afterwards.
    unsafe { *at::<u32>(&KEY_VK_VA) = 0 };
    if LOGGED.fetch_or(1 << 31, Ordering::Relaxed) & (1 << 31) == 0 {
        grim_runtime::log(&format!(
            "{ID}: first window closed by its {} key this run",
            win.action
        ));
    }
    Some((1, 1))
}

extern "C" fn key_translate_detour() {
    let put = guard::call_or(ID, before_translate, || None);
    // SAFETY: the trampoline runs the next hook or the original (void, no arguments).
    let next: extern "C" fn() =
        unsafe { std::mem::transmute(KEY_TRANSLATE_TRAMP.load(Ordering::Relaxed)) };
    next();
    if let Some((byte, kind)) = put {
        // SAFETY: as in `before_translate`.
        unsafe {
            *at::<u8>(&KEY_BYTE_VA) = byte;
            *at::<u8>(&KEY_KIND_VA) = if byte == 0 { 0 } else { kind };
        }
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    type ExploreFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    type IconFn = unsafe extern "thiscall" fn(*mut u8, u32);

    type FieldFn = unsafe extern "thiscall" fn(*mut u8);

    pub unsafe extern "thiscall" fn text_field_detour(field: *mut u8) {
        // SAFETY: the trampoline runs the original update with the same `this`; then a field of that object.
        unsafe {
            let orig: FieldFn = std::mem::transmute(TEXT_FIELD_TRAMP.load(Ordering::Relaxed));
            let before = guard::call_or(ID, || field_state(field), || None);
            orig(field);
            if let Some(b) = before {
                guard::call_or(ID, || log_field(field, b), || ());
            }
            if *(field.add(TEXT_FIELD_FOCUS) as *const u32) != 0 {
                TYPING.store(true, Ordering::Relaxed);
            }
        }
    }

    pub unsafe extern "thiscall" fn explore_detour(game: *mut u8) -> u64 {
        OPEN_INVENTORY.store(false, Ordering::Relaxed);
        ARMED.store(true, Ordering::Relaxed);
        // SAFETY: the trampoline runs the next hook or the original pass with the same `this`.
        let r = unsafe {
            let next: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
            next(game)
        };
        ARMED.store(false, Ordering::Relaxed);
        // SAFETY: a byte of the game object the pass just used.
        if OPEN_INVENTORY.swap(false, Ordering::Relaxed) && unsafe { *game.add(EXPLORE_READY) } == 1
        {
            // SAFETY: the backpack icon's own call, on the same object, from the same loop level.
            unsafe {
                let icon: IconFn = std::mem::transmute(ICON_ACTION_VA.load(Ordering::Relaxed));
                icon(game, ICON_WORKSHOP);
            }
        }
        r
    }
}

/// One stub per toggle window: marks the window, runs the pump, clears the mark. The pump takes no arguments and
/// keeps no register the caller needs that a call wouldn't (cdecl, plain `ret`).
#[cfg(target_arch = "x86")]
macro_rules! window_stub {
    ($name:ident, $n:literal) => {
        #[unsafe(naked)]
        extern "C" fn $name() {
            core::arch::naked_asm!(
                concat!("mov byte ptr [{w}], ", $n),
                "call dword ptr [{p}]",
                "mov byte ptr [{w}], 0",
                "ret",
                w = sym WINDOW,
                p = sym PUMP_VA,
            )
        }
    };
}
#[cfg(target_arch = "x86")]
window_stub!(stub_1, 1);
#[cfg(target_arch = "x86")]
window_stub!(stub_2, 2);
#[cfg(target_arch = "x86")]
window_stub!(stub_3, 3);

/// Points each toggle window's pump call at its stub.
#[cfg(target_arch = "x86")]
fn hook_toggle(ctx: &mut ModCtx) -> Result<(), String> {
    let stubs: [extern "C" fn(); 3] = [stub_1, stub_2, stub_3];
    // SAFETY: thiscall detour with the update's signature; it calls the trampoline.
    let t = unsafe {
        ctx.hook(
            TEXT_FIELD_UPDATE,
            &TEXT_FIELD_UPDATE_PROLOGUE,
            detours::text_field_detour as *const () as usize,
        )?
    };
    TEXT_FIELD_TRAMP.store(t, Ordering::Relaxed);
    PUMP_VA.store(ctx.va(PUMP_THUNK), Ordering::Relaxed);
    for (w, stub) in TOGGLE_WINDOWS.iter().zip(stubs) {
        // Both at the preferred base: the call is relative, so the bytes are the same at any load address.
        let expect = call_bytes(w.call_at as usize, PUMP_THUNK as usize);
        let at = ctx.va(w.call_at);
        ctx.patch(
            w.call_at,
            &expect,
            &call_bytes(at, stub as *const () as usize),
        )?;
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_toggle(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(target_arch = "x86")]
fn hook_game(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: void function without arguments; the detour calls the trampoline.
    let t = unsafe {
        ctx.hook(
            KEY_TRANSLATE,
            &KEY_TRANSLATE_PROLOGUE,
            key_translate_detour as *const () as usize,
        )?
    };
    KEY_TRANSLATE_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: thiscall detour with the pass's signature (returns EDX:EAX).
    let t = unsafe {
        ctx.hook(
            EXPLORE_PASS,
            &EXPLORE_PASS_PROLOGUE,
            detours::explore_detour as *const () as usize,
        )?
    };
    EXPLORE_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_game(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let (map, notes) = build_map(ctx.settings());
    for n in &notes {
        ctx.log(n);
    }
    for (slot, v) in MAP.iter().zip(map) {
        slot.store(v, Ordering::Relaxed);
    }
    KEY_VK_VA.store(ctx.va(KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(KEY_LPARAM), Ordering::Relaxed);
    KEY_BYTE_VA.store(ctx.va(KEY_BYTE), Ordering::Relaxed);
    KEY_KIND_VA.store(ctx.va(KEY_KIND), Ordering::Relaxed);
    ICON_ACTION_VA.store(ctx.va(ICON_ACTION), Ordering::Relaxed);
    hook_game(ctx)?;
    if ctx.bool("toggle") {
        hook_toggle(ctx)?;
        TOGGLE_ON.store(true, Ordering::Relaxed);
        ctx.log("toggle: the map, journal and inventory keys close their windows");
    }
    let bound = map.iter().filter(|&&v| v != UNTOUCHED && v != OFF).count();
    let off = map.iter().filter(|&&v| v == OFF).count();
    ctx.log(&format!(
        "exploring keys: {bound} bound, {off} of the game's switched off"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> toml::Table {
        MOD.defaults.parse().unwrap()
    }

    fn action(name: &str) -> u8 {
        ACTIONS.iter().position(|a| a.name == name).unwrap() as u8 + 1
    }

    #[test]
    fn defaults_cover_every_action_and_the_game_layout() {
        let t = defaults();
        assert_eq!(t.len(), ACTIONS.len() + 1);
        assert_eq!(t["toggle"].as_bool(), Some(true));
        for a in ACTIONS {
            let s = t[a.name].as_str().unwrap();
            for k in a.game_keys {
                assert!(s.split(' ').any(|x| x == *k), "{}: {k} missing", a.name);
            }
        }
        let (map, notes) = build_map(&t);
        assert!(notes.is_empty(), "{notes:?}");
        // Nothing of the game's layout is switched off by default.
        assert!(!map.contains(&OFF));
        assert_eq!(map[b'Q' as usize], action("slide_left"));
        assert_eq!(map[b'W' as usize], action("forward"));
        assert_eq!(map[0x68], action("forward"));
        assert_eq!(map[b'M' as usize], action("map"));
        assert_eq!(map[b'I' as usize], action("inventory"));
        // Not bound: Enter, Escape, Tab, other letters.
        for vk in [0x0D, 0x1B, 0x09, b'K' as usize] {
            assert_eq!(map[vk], UNTOUCHED);
        }
    }

    #[test]
    fn rebinding_frees_the_game_key() {
        // Q/E turn, A/D slide (a common request).
        let mut t = defaults();
        t.insert("turn_left".into(), "Left Q".into());
        t.insert("turn_right".into(), "Right E".into());
        t.insert("slide_left".into(), "End Z A".into());
        t.insert("slide_right".into(), "PageDown X D".into());
        let (map, notes) = build_map(&t);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(map[b'A' as usize], action("slide_left"));
        assert_eq!(map[b'Q' as usize], action("turn_left"));
        // Numpad4 is no longer listed: off while exploring.
        assert_eq!(map[0x64], UNTOUCHED);
        t.insert("activate_second".into(), "".into());
        let (map, _) = build_map(&t);
        assert_eq!(map[b'C' as usize], OFF);
    }

    #[test]
    fn bad_names_and_duplicates_are_skipped() {
        let mut t = defaults();
        t.insert("map".into(), "F3 M Bogus W F10".into());
        t.insert("help".into(), toml::Value::Integer(3));
        let (map, notes) = build_map(&t);
        assert_eq!(notes.len(), 4, "{notes:?}");
        // W stays forward's (the first action listing it).
        assert_eq!(map[b'W' as usize], action("forward"));
        // help falls back to the game's key.
        assert_eq!(map[0x70], action("help"));
    }

    #[test]
    fn toggle_windows() {
        for w in TOGGLE_WINDOWS {
            assert_ne!(action_code(w.action), UNTOUCHED, "{}", w.action);
        }
        // The map loop's call at 0x51DA9F to the pump thunk, as in the exe.
        assert_eq!(
            call_bytes(0x51_DA9F, PUMP_THUNK as usize),
            [0xE8, 0xD6, 0xB0, 0xEE, 0xFF]
        );
    }

    #[test]
    fn key_names() {
        assert_eq!(vk_of("q"), Some(b'Q'));
        assert_eq!(vk_of("7"), Some(b'7'));
        assert_eq!(vk_of("F12"), Some(0x7B));
        assert_eq!(vk_of("f10"), None);
        assert_eq!(vk_of("Numpad9"), Some(0x69));
        assert_eq!(vk_of("PageDown"), Some(0x22));
        assert_eq!(vk_of("Escape"), None);
        assert_eq!(vk_of("Enter"), None);
        assert_eq!(vk_of("Tab"), None);
    }
}
