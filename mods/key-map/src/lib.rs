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
//! `action_*` (action icon keys, no key in the game): after the pass, the action is set on the icon of the
//! character whose panel holds the pointer (else the first character) and performed, as the icon's right-click
//! list does (docs/re/action-icon.md).
//!
//! `cast_last_spell` (B): casts a character's last spell again, exploring and in combat (`cast_last.rs`).
//!
//! `fix` (F): the fix mod's FIX, exploring only (healers cure and heal, rest until their magic is back, repeat).
//! `buff_battle` (V) and `buff_travel` (T): the buffs mod's BATTLE and TRAVEL buttons, exploring only.
//!
//! `screenshot` (Pause, Scroll Lock): saves the game's picture as a PNG in `screenshots`, on every screen
//! (`screenshot.rs`).
//!
//! `toggle` (on by default): a fresh press of a `map`, `journal` or `inventory` key inside that window closes it, as
//! Escape does. Only in the key read of the window's own loop: each of the three loops' pump call is pointed at a
//! stub that marks the window while the pump runs. Not while a text field has the focus (the map's ENTER TEXT box,
//! watched through the fields' update 0x4C30B0); windows opened from the window pump elsewhere.

// The hooks are built for the 32-bit game only; host builds (tests) leave their constants unused.
#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

#[cfg(not(target_arch = "x86"))]
use grim_mod_fix as _;
use grim_runtime::addr::{
    ACTION_LISTS, EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, ICON_ACTION, ICON_WORKSHOP,
    KEY_BYTE, KEY_KIND, KEY_LPARAM, KEY_TRANSLATE, KEY_TRANSLATE_PROLOGUE, KEY_VK, PANEL_MODE,
    PANEL_REFRESH, PARTY_PTR, PERFORM, RECORD_CHOICE, RECORD_DIRTY, RECORD_FLAGS, RECORD_SIZE,
    SCREEN_PANELS,
};
use grim_runtime::{ModCtx, ModDef, guard, toml};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

mod cast_last;
mod screenshot;

const ID: &str = "key-map";

pub static MOD: ModDef = ModDef {
    id: "key-map",
    about: "Exploring keys: pick the keys for each action; adds Q/E to slide, M map, J journal, R rest, I inventory, B casts the last spell again (exploring and combat); Pause saves a screenshot.",
    enabled: true,
    defaults: "# The keys for each action on the exploring screen, separated by spaces. Only the keys listed do the\n\
               # action there; a key of the game's own layout that no action lists does nothing while exploring.\n\
               # Other screens and text boxes (console, save names, map, ...) keep the game's keys. Shift and Ctrl\n\
               # don't change a listed key. Names: A..Z, 0..9, F1..F12 (not F10), Up, Down, Left, Right, Home, End,\n\
               # PageUp, PageDown, Insert, Delete, Space, Clear (keypad 5 with NumLock off), Numpad0..Numpad9,\n\
               # NumpadPlus, NumpadMinus, NumpadMultiply, NumpadDivide, NumpadDecimal, Backquote, Minus, Equals,\n\
               # LeftBracket, RightBracket, Semicolon, Quote, Comma, Period, Slash, Backslash, Pause, ScrollLock,\n\
               # PrintScreen. An empty \"\" turns\n\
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
               # Action icon keys: set the action of the character whose panel is under the pointer (else the first\n\
               # character) and do it, as picking it from the icon's right-click list does. Exploring only.\n\
               action_autoheal = \"H\"\n\
               action_look = \"L\"\n\
               action_assay = \"\"\n\
               action_spell = \"\"\n\
               action_use = \"U\"\n\
               action_pick_lock = \"P\"\n\
               action_equip = \"\"\n\
               # Cast the last spell again: the character whose panel is under the pointer (else the first with a\n\
               # last spell; in combat the first without an order) casts the spell they last cast in this mode\n\
               # (exploring and combat are remembered apart), at the same power, straight to the target list. Not\n\
               # enough spell points for that power: the spell window opens on the spell to pick a lower power. No\n\
               # last spell yet: the spell window opens. Exploring and on the combat orders screen.\n\
               cast_last_spell = \"B\"\n\
               # FIX (the fix mod): every member who can cast cures and heals the party until no more can be cast,\n\
               # the party rests until the casters' magic is back, and again until everyone is restored. Exploring.\n\
               fix = \"F\"\n\
               # The buffs mod's two buttons: the party casts what is running low on the BATTLE list (Armorplate,\n\
               # Magic Screen, ...) or on the TRAVEL list (light, Feather Fall, ...). Exploring.\n\
               buff_battle = \"V\"\n\
               buff_travel = \"T\"\n\
               # Saves the game's picture (1024x768, as on screen without the scaling) as a PNG in the folder\n\
               # screenshots next to the game's exe, named by date and time. On every screen, the notebook too. A\n\
               # key a text box uses (letters, digits, arrows, ...) types while a text box has the focus; Pause and\n\
               # Scroll Lock are no keys of the game. Print Screen may not reach the game (systems keep it for themselves).\n\
               screenshot = \"Pause ScrollLock\"\n\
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
    /// An action icon entry (action id in the exploring list) the key sets and performs; 0 = none.
    icon: u8,
}

const ACTIONS: &[Action] = &[
    Action {
        name: "forward",
        byte: 0x48,
        game_keys: &["Up", "W"],
        icon: 0,
    },
    Action {
        name: "back",
        byte: 0x50,
        game_keys: &["Down", "S"],
        icon: 0,
    },
    Action {
        name: "turn_left",
        byte: 0x4B,
        game_keys: &["Left", "A"],
        icon: 0,
    },
    Action {
        name: "turn_right",
        byte: 0x4D,
        game_keys: &["Right", "D"],
        icon: 0,
    },
    Action {
        name: "slide_left",
        byte: 0x4F,
        game_keys: &["End", "Z"],
        icon: 0,
    },
    Action {
        name: "slide_right",
        byte: 0x51,
        game_keys: &["PageDown", "X"],
        icon: 0,
    },
    Action {
        name: "activate",
        byte: 0x20,
        game_keys: &["Space", "5", "Clear"],
        icon: 0,
    },
    Action {
        name: "activate_second",
        byte: 0x63,
        game_keys: &["C"],
        icon: 0,
    },
    Action {
        name: "help",
        byte: 0x3B,
        game_keys: &["F1"],
        icon: 0,
    },
    Action {
        name: "rest",
        byte: 0x3C,
        game_keys: &["F2"],
        icon: 0,
    },
    Action {
        name: "map",
        byte: 0x3D,
        game_keys: &["F3"],
        icon: 0,
    },
    Action {
        name: "journal",
        byte: 0x3E,
        game_keys: &["F4"],
        icon: 0,
    },
    Action {
        name: "game_menu",
        byte: 0x3F,
        game_keys: &["F5"],
        icon: 0,
    },
    Action {
        name: "quick_save",
        byte: 0x40,
        game_keys: &["F6"],
        icon: 0,
    },
    Action {
        name: "quick_mark",
        byte: 0x41,
        game_keys: &["F7"],
        icon: 0,
    },
    Action {
        name: "quick_walk",
        byte: 0x42,
        game_keys: &["F8"],
        icon: 0,
    },
    Action {
        name: "configuration",
        byte: 0x43,
        game_keys: &["F9"],
        icon: 0,
    },
    Action {
        name: "version",
        byte: 0x57,
        game_keys: &["F11"],
        icon: 0,
    },
    Action {
        name: "console",
        byte: 0x60,
        game_keys: &["Backquote"],
        icon: 0,
    },
    Action {
        name: "inventory",
        byte: 0,
        game_keys: &[],
        icon: 0,
    },
    Action {
        name: "action_autoheal",
        byte: 0,
        game_keys: &[],
        icon: 4,
    },
    Action {
        name: "action_look",
        byte: 0,
        game_keys: &[],
        icon: 6,
    },
    Action {
        name: "action_assay",
        byte: 0,
        game_keys: &[],
        icon: 5,
    },
    Action {
        name: "action_spell",
        byte: 0,
        game_keys: &[],
        icon: 7,
    },
    Action {
        name: "action_use",
        byte: 0,
        game_keys: &[],
        icon: 11,
    },
    Action {
        name: "action_pick_lock",
        byte: 0,
        game_keys: &[],
        icon: 10,
    },
    Action {
        name: "action_equip",
        byte: 0,
        game_keys: &[],
        icon: 9,
    },
    Action {
        name: "cast_last_spell",
        byte: 0,
        game_keys: &[],
        icon: ICON_CAST_LAST,
    },
    Action {
        name: "fix",
        byte: 0,
        game_keys: &[],
        icon: ICON_FIX,
    },
    Action {
        name: "buff_battle",
        byte: 0,
        game_keys: &[],
        icon: ICON_BUFF_BATTLE,
    },
    Action {
        name: "buff_travel",
        byte: 0,
        game_keys: &[],
        icon: ICON_BUFF_TRAVEL,
    },
];

/// `icon` of `cast_last_spell`: SPELL with the last spell (not an action id; those are 1..16).
const ICON_CAST_LAST: u8 = 0x80;
/// `icon` of `fix`: the fix mod's FIX.
const ICON_FIX: u8 = 0x81;
/// `icon` of `buff_battle` and `buff_travel`: the buffs mod's lists 0 and 1.
const ICON_BUFF_BATTLE: u8 = 0x82;
const ICON_BUFF_TRAVEL: u8 = 0x83;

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
        "pause" => 0x13,
        "scrolllock" => 0x91,
        "printscreen" => 0x2C,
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
/// A text field had the focus in a pass since the last key read (any screen): the screenshot key stays text.
static FIELD_FOCUS: AtomicBool = AtomicBool::new(false);
static TEXT_FIELD_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// While a toggle window's own pump runs: its index in `TOGGLE_WINDOWS` + 1 (0 = none).
static WINDOW: AtomicU8 = AtomicU8::new(0);
static PUMP_VA: AtomicUsize = AtomicUsize::new(0);
static TOGGLE_ON: AtomicBool = AtomicBool::new(false);

/// Set by the exploring pass hook; the next translation (the pass's own pump, its first call) takes it.
static ARMED: AtomicBool = AtomicBool::new(false);
/// `inventory` was pressed in this pass.
static OPEN_INVENTORY: AtomicBool = AtomicBool::new(false);
/// An action icon key was pressed in this pass: its action id (0 = none).
static ICON_ACTION_PENDING: AtomicU8 = AtomicU8::new(0);

static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static PANEL_MODE_VA: AtomicUsize = AtomicUsize::new(0);
static ACTION_LISTS_VA: AtomicUsize = AtomicUsize::new(0);
static POINTER_X_VA: AtomicUsize = AtomicUsize::new(0);
static POINTER_Y_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_DIRTY_VA: AtomicUsize = AtomicUsize::new(0);
static PANEL_REFRESH_VA: AtomicUsize = AtomicUsize::new(0);
static PERFORM_VA: AtomicUsize = AtomicUsize::new(0);
/// The pointer's latest position in game pixels (dwords; docs/re/mouse.md).
const POINTER_X: u32 = 0x006C_311C;
const POINTER_Y: u32 = 0x006C_3120;
/// A panel object's rectangle: x, y, width, height (dwords), at the same offsets as a widget's (checked on the rig, s29).
const PANEL_RECT: usize = 0x1C;

/// Which character an action icon key acts on: the one whose panel holds the pointer, else the first in the
/// party. The exploring screen has no selected character (docs/re/action-icon.md).
fn icon_key_character(in_party: [bool; 8], under_pointer: Option<usize>) -> Option<usize> {
    under_pointer
        .filter(|&i| i < 8 && in_party[i])
        .or_else(|| in_party.iter().position(|&p| p))
}

fn at<T>(va: &AtomicUsize) -> *mut T {
    va.load(Ordering::Relaxed) as *mut T
}

/// Before the translation: if the exploring pass armed it and the key is bound or switched off, take the key
/// away from the game's table and return the byte to put in its place (`Some(0)` for nothing).
fn before_translate() -> Option<(u8, u8)> {
    if let Some(put) = screenshot_key() {
        return Some(put);
    }
    if !ARMED.swap(false, Ordering::Relaxed) {
        note_other_key();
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
    if a.icon != 0 {
        // A held key would act again on every repeat.
        if kind == 1 {
            note_first(m as usize - 1, vk as u8);
            ICON_ACTION_PENDING.store(a.icon, Ordering::Relaxed);
        }
        return Some((0, 0));
    }
    note_first(m as usize - 1, vk as u8);
    if a.byte == 0 {
        OPEN_INVENTORY.store(true, Ordering::Relaxed);
        return Some((0, 0));
    }
    Some((a.byte, kind))
}

/// Any key read: a screenshot key is taken (the picture on the window is saved) and gives nothing, unless
/// a text field has the focus and the key is one it types with.
fn screenshot_key() -> Option<(u8, u8)> {
    let typing = FIELD_FOCUS.swap(false, Ordering::Relaxed);
    // SAFETY: the game's key globals, as in `before_translate`.
    let (vk, lparam) = unsafe { (*at::<u32>(&KEY_VK_VA), *at::<u32>(&KEY_LPARAM_VA)) };
    if !grim_runtime::shot::request(vk, lparam, typing) {
        return None;
    }
    guard::call(ID, screenshot::take);
    ARMED.store(false, Ordering::Relaxed);
    cast_last::OTHER_KEY.store(false, Ordering::Relaxed);
    // SAFETY: as above; the translation then gives nothing.
    unsafe { *at::<u32>(&KEY_VK_VA) = 0 };
    Some((0, 0))
}

/// Outside the exploring pass: whether this key read is a fresh press of a `cast_last_spell` key (the combat
/// orders loop takes it after its own key read; every other key read clears it).
fn note_other_key() {
    // SAFETY: the game's key globals, as in `before_translate`.
    let (vk, lparam) = unsafe { (*at::<u32>(&KEY_VK_VA), *at::<u32>(&KEY_LPARAM_VA)) };
    let hit = vk != 0
        && vk <= 0xFF
        && lparam & (1 << 30) == 0
        && MAP[vk as usize].load(Ordering::Relaxed) == action_code("cast_last_spell");
    cast_last::OTHER_KEY.store(hit, Ordering::Relaxed);
}

/// The `MAP` value of an action (its index + 1).
fn action_code(name: &str) -> u8 {
    ACTIONS
        .iter()
        .position(|a| a.name == name)
        .map_or(UNTOUCHED, |i| i as u8 + 1)
}

/// Actions already logged in this run (bit per action): the first use of each goes to the log, so a desktop check
/// can tell whether a key reached the game.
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
            orig(field);
            if *(field.add(TEXT_FIELD_FOCUS) as *const u32) != 0 {
                TYPING.store(true, Ordering::Relaxed);
                FIELD_FOCUS.store(true, Ordering::Relaxed);
            }
        }
    }

    pub unsafe extern "thiscall" fn explore_detour(game: *mut u8) -> u64 {
        cast_last::SCREEN.store(game as usize, Ordering::Relaxed);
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
        let id = ICON_ACTION_PENDING.swap(0, Ordering::Relaxed);
        // SAFETY: as above.
        if id == ICON_CAST_LAST && unsafe { *game.add(EXPLORE_READY) } == 1 {
            guard::call_or(ID, || cast_last::game::run(game), || ());
        } else if id == ICON_FIX {
            grim_mod_fix::run(game as usize);
        } else if matches!(id, ICON_BUFF_BATTLE | ICON_BUFF_TRAVEL) {
            grim_mod_buffs::run(game as usize, usize::from(id - ICON_BUFF_BATTLE));
        } else if id != 0 && unsafe { *game.add(EXPLORE_READY) } == 1 {
            guard::call_or(ID, || icon_action(game, id), || ());
        }
        r
    }

    type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    type ThisArgFn = unsafe extern "thiscall" fn(*mut u8, u32);

    fn rd<T: Copy>(va: &AtomicUsize) -> T {
        // SAFETY: a game global whose live address was set at init.
        unsafe { (va.load(Ordering::Relaxed) as *const T).read_unaligned() }
    }

    /// Sets action `id` on a character's icon and performs it, as the icon's pop-up list does after a pick
    /// (0x594CF0: store the index, dirty bit 4 on the record, panel refresh, perform).
    fn icon_action(screen: *mut u8, id: u8) {
        if rd::<u32>(&PANEL_MODE_VA) != 0 {
            return;
        }
        let party: usize = rd(&PARTY_VA);
        if party == 0 {
            return;
        }
        // SAFETY: the exploring list's (pointer, count) pair, the party's records and the screen's panel
        // pointers, as the panel code and the pop-up read them.
        unsafe {
            let lists = ACTION_LISTS_VA.load(Ordering::Relaxed) as *const u32;
            let (list, count) = (*lists as *const u32, *lists.add(1) as usize);
            if list.is_null() || count > 32 {
                return;
            }
            let Some(index) = (0..count).find(|&k| *list.add(k) == id as u32) else {
                return;
            };
            let rec = |i: usize| (party + i * RECORD_SIZE) as *mut u8;
            let panel =
                |i: usize| (screen.add(SCREEN_PANELS + 4 * i) as *const *mut u8).read_unaligned();
            let mut in_party = [false; 8];
            for (i, p) in in_party.iter_mut().enumerate() {
                *p = (rec(i).add(RECORD_FLAGS) as *const u32).read_unaligned() & 2 != 0
                    && !panel(i).is_null();
            }
            let (px, py) = (rd::<i32>(&POINTER_X_VA), rd::<i32>(&POINTER_Y_VA));
            let under = (0..8).find(|&i| {
                let p = panel(i);
                if p.is_null() {
                    return false;
                }
                let f = |o: usize| (p.add(PANEL_RECT + o) as *const i32).read_unaligned();
                let (x, y, w, h) = (f(0), f(4), f(8), f(12));
                x <= px && px < x + w && y <= py && py < y + h
            });
            let Some(ch) = icon_key_character(in_party, under) else {
                return;
            };
            let (r, p) = (rec(ch), panel(ch));
            *r.add(RECORD_CHOICE) = index as u8;
            let f: ThisArgFn = std::mem::transmute(RECORD_DIRTY_VA.load(Ordering::Relaxed));
            f(r, 4);
            let f: ThisFn = std::mem::transmute(PANEL_REFRESH_VA.load(Ordering::Relaxed));
            f(p);
            let f: ThisArgFn = std::mem::transmute(PERFORM_VA.load(Ordering::Relaxed));
            f(screen, ch as u32);
        }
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

/// Watches the text fields' focus (for `toggle` and `screenshot`).
#[cfg(target_arch = "x86")]
fn hook_text_field(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: thiscall detour with the update's signature; it calls the trampoline.
    let t = unsafe {
        ctx.hook(
            TEXT_FIELD_UPDATE,
            &TEXT_FIELD_UPDATE_PROLOGUE,
            detours::text_field_detour as *const () as usize,
        )?
    };
    TEXT_FIELD_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_text_field(_: &mut ModCtx) -> Result<(), String> {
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

#[cfg(target_arch = "x86")]
fn hook_cast_last(ctx: &mut ModCtx) -> Result<(), String> {
    cast_last::game::install(ctx)
}

#[cfg(not(target_arch = "x86"))]
fn hook_cast_last(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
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
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    PANEL_MODE_VA.store(ctx.va(PANEL_MODE), Ordering::Relaxed);
    ACTION_LISTS_VA.store(ctx.va(ACTION_LISTS), Ordering::Relaxed);
    POINTER_X_VA.store(ctx.va(POINTER_X), Ordering::Relaxed);
    POINTER_Y_VA.store(ctx.va(POINTER_Y), Ordering::Relaxed);
    RECORD_DIRTY_VA.store(ctx.va(RECORD_DIRTY), Ordering::Relaxed);
    PANEL_REFRESH_VA.store(ctx.va(PANEL_REFRESH), Ordering::Relaxed);
    PERFORM_VA.store(ctx.va(PERFORM), Ordering::Relaxed);
    hook_game(ctx)?;
    if map.contains(&action_code("cast_last_spell")) {
        hook_cast_last(ctx)?;
    }
    let (shot_keys, shot_notes) = screenshot::keys(ctx.settings());
    for n in &shot_notes {
        ctx.log(n);
    }
    let toggle = ctx.bool("toggle");
    if toggle || !shot_keys.is_empty() {
        hook_text_field(ctx)?;
    }
    if !shot_keys.is_empty() {
        for &vk in &shot_keys {
            if let Some(a) = (map[vk as usize] as usize)
                .checked_sub(1)
                .and_then(|i| ACTIONS.get(i))
            {
                ctx.log(&format!(
                    "screenshot: virtual key {vk:#04x} is also {}'s key; it takes screenshots",
                    a.name
                ));
            }
        }
        screenshot::install(ctx, &shot_keys)?;
        ctx.log(&format!(
            "screenshot: {} key(s), pictures go to screenshots next to the exe",
            shot_keys.len()
        ));
    }
    if toggle {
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
        assert_eq!(t.len(), ACTIONS.len() + 2);
        let (keys, notes) = screenshot::keys(&t);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(keys, [0x13, 0x91]);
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

    #[test]
    fn action_icon_keys() {
        let (map, notes) = build_map(&defaults());
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(map[b'L' as usize], action("action_look"));
        assert_eq!(map[b'H' as usize], action("action_autoheal"));
        // Unbound by default.
        let icons: Vec<u8> = ACTIONS.iter().map(|a| a.icon).filter(|&i| i != 0).collect();
        assert_eq!(
            icons,
            [
                4,
                6,
                5,
                7,
                11,
                10,
                9,
                ICON_CAST_LAST,
                ICON_FIX,
                ICON_BUFF_BATTLE,
                ICON_BUFF_TRAVEL
            ]
        );
        assert_eq!(map[b'F' as usize], action("fix"));
        let party = [true, true, false, true, false, false, false, false];
        assert_eq!(icon_key_character(party, Some(3)), Some(3));
        // Pointer on an empty slot or off the panels: the first character.
        assert_eq!(icon_key_character(party, Some(2)), Some(0));
        assert_eq!(icon_key_character(party, None), Some(0));
        assert_eq!(icon_key_character([false; 8], None), None);
    }
}
