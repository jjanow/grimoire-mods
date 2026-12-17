//! quick-equip: equipping without carrying items on the pointer (PLAN 2.78; docs/re/quick-equip.md).
//!
//! In the **Inventory Workshop** (`I` or the backpack icon) a right-click on an item opens a menu: EQUIP ON
//! <name> for every party member (greyed for those who may not wear it), then ASSAY (the game's own right-click,
//! which a plain right-click opened before). Shift + right-click puts the item on the selected character at once.
//! An item that can't be worn anywhere keeps the game's right-click (ASSAY) without a menu. Whatever the
//! character wore in that place goes back into the grid cell the new item came from.
//!
//! With an item on the pointer, a click on a character's **portrait** in the workshop puts it on that character
//! (`drop_on_portrait`); the old item goes into the party's pack (onto the pointer if the pack is full).
//!
//! On the **equipment screen** a right-click on a worn item takes it off into the party's pack. A click on an
//! empty place (nothing on the pointer), or a right-click on one, opens a list of the party's items that fit
//! there, best first, greyed where this character may not wear them (`slot_picker`). With `equip_best` on, the
//! list starts with EQUIP BEST, which fills every empty place that has an armour or damage number with the best
//! item the character may wear.
//!
//! On the **item bar** (exploring and on the equipment screen) a right-click on something wearable opens the same
//! EQUIP ON menu (`bar_menu`); on the equipment screen Shift + right-click puts it on that screen's character.
//! The info mod's item panel ends with who in the party may wear the item ([`wearers`]).
//!
//! Everything goes through the game's own routines: its equip check (race, class, sex, a cursed item in the
//! place), its equip and take-off (curses, the spell some items cast when put on, the hands' attack lists, the
//! load), its sounds and its refusal texts. Only the way the item travels changes.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod logic;

use grim_runtime::{ModCtx, ModDef, guard};
use logic::Def;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const ID: &str = "quick-equip";

pub static MOD: ModDef = ModDef {
    id: "quick-equip",
    about: "Equip without the pointer: right-click an item in the Inventory Workshop to put it on a character, right-click a worn item to take it off, click an empty place on the equipment screen to pick what goes there.",
    enabled: true,
    defaults: "# Inventory Workshop: a right-click on an item that can be worn opens a menu (EQUIP ON each party member,\n\
               # ASSAY); Shift + right-click puts it on the selected character at once. Whatever was worn there goes\n\
               # back into the grid. Items that can't be worn keep the game's right-click (ASSAY).\n\
               grid_menu = true\n\
               # Item bar (exploring and on the equipment screen): a right-click on an item that can be worn opens the\n\
               # EQUIP ON menu; on the equipment screen Shift + right-click puts it on that screen's character at once.\n\
               bar_menu = true\n\
               # Inventory Workshop: with an item on the pointer, a click on a character's portrait puts it on that\n\
               # character (instead of selecting the character).\n\
               drop_on_portrait = true\n\
               # Equipment screen: a right-click on a worn item takes it off into the party's pack.\n\
               right_click_take_off = true\n\
               # Equipment screen: a click on an empty place (nothing on the pointer), or a right-click on one, lists\n\
               # the party's items that fit there, best first; those the character may not wear are greyed.\n\
               slot_picker = true\n\
               # Adds EQUIP BEST at the top of that list: fills every empty place that has an armour or damage number\n\
               # (not rings, adornments or quills) with the best item the character may wear. Unidentified items\n\
               # may be cursed, so it is off unless you want it.\n\
               equip_best = false",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The party block (global pointer): character records of 0x43C bytes; the party's 100 items at +0x48F0
/// (8 bytes each). Both screens open only while exploring (short +0x4C10 holds the panels' mode, 1 or more
/// while a sub-screen is up, so it is no combat test here).
const PARTY_PTR: u32 = 0x006C_34B0;
const RECORD_SIZE: usize = 0x43C;
const STORE: usize = 0x48F0;
const STORE_SLOTS: usize = 100;
/// Character record: flags (bit 1 in the party), name (C string), worn items (12 bytes per location from 1),
/// and the "weapon hands changed" dword the equipment screen sets.
const REC_FLAGS: usize = 0x18;
const REC_NAME: usize = 0x04;
const REC_WORN: usize = 0x2DD;
const REC_WORN_STRIDE: usize = 0xC;
const REC_HANDS_CHANGED: usize = 0x399;

/// Inventory Workshop object: the selected character, the party's items (the grid's list), the message line,
/// the grid, the exploring screen (which holds the item on the pointer).
const WS_CHAR: usize = 0x70;
const WS_LIST: usize = 0x74;
const WS_LINE: usize = 0xB4;
/// The workshop's window (its vtable +0x10 redraws it whole, as for the message line).
const WS_WINDOW: usize = 0x8C;
const WS_GRID: usize = 0xA8;
const WS_SCREEN: usize = 0xDC;
/// Grid: the button of this pass's click (1 = right).
const GRID_BUTTON: usize = 0xA5;
/// The workshop's per-pass sort-button check (thiscall: workshop), first in each pass of its loop 0x620840.
const WS_PASS: u32 = 0x0062_0780;
const WS_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
/// In 0x620840: `call 0x40755E` (the grid's clicked cell 0x622BD0, thiscall on the grid; -1 none).
const WS_CELL_CALL: u32 = 0x0062_0A12;
const WS_CELL_OLD: [u8; 5] = [0xE8, 0x47, 0x6B, 0xDE, 0xFF];
/// In 0x620840's panel loop: `call 0x4079F0` (a panel's clicked element 0x557910, thiscall on the panel; 0 and
/// 10 = portrait and name plate, which select the character).
const WS_PANEL_CALL: u32 = 0x0062_0FC4;
const WS_PANEL_OLD: [u8; 5] = [0xE8, 0x27, 0x6A, 0xDE, 0xFF];
const PANEL_RECORD: usize = 0xC1;
/// The grid's refresh (thiscall: workshop).
const WS_REFRESH: u32 = 0x0061_F350;
/// Message line: set the text (thiscall: line, GString*); then its vtable +0x10 draws it.
const LINE_SET: u32 = 0x0061_45C0;

/// The equipment screen (thiscall: exploring screen, character; `ret 4`).
const EQ_OPEN: u32 = 0x0059_15A0;
const EQ_OPEN_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Its update (thiscall: equipment screen): +0x24 = 0 nothing, 1..10 a place clicked, -2, -1 EXIT; the places'
/// widgets at +0x38 + 4 * place.
const EQ_UPDATE: u32 = 0x004A_8460;
const EQ_UPDATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
const EQ_RESULT: usize = 0x24;
const EQ_RECORD: usize = 0x04;
const EQ_WIDGETS: usize = 0x38;
const WIDGET_ID: usize = 0x18;
/// The equipment screen's redraw (thiscall: equipment screen).
const EQ_REDRAW: u32 = 0x004A_79A0;
/// Widget event of this pass: kind (1 left click released, 3 right) and the widget's id.
const EVENT_KIND: u32 = 0x006C_3420;
const EVENT_WIDGET: u32 = 0x006C_3424;
const EVENT_OVER: i32 = 3;
/// Mouse event of this pass (2 left down, 3 held, 4 left up, 5 right up; 0x419530 returns it).
const MOUSE_EVENT: u32 = 0x006C_3428;
const MOUSE_RIGHT_UP: i32 = 5;

/// The exploring pass (thiscall: exploring screen; EDX:EAX), and its "exploring" byte (1 while no window is up).
const EXPLORE_PASS: u32 = 0x005A_3900;
const EXPLORE_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x30];
const EXPLORE_READY: usize = 0x2E2;
/// The mouse event's position (game pixels).
const MOUSE_X: u32 = 0x006C_342C;
const MOUSE_Y: u32 = 0x006C_3430;
/// Party block: the first party item the bar shows (byte); the bar's nine cells (rig s34, info mod).
const BAR_FIRST: usize = 0x4C12;

/// The bar cell (0..8) at game pixel (x, y), on the exploring and equipment screens.
pub fn bar_cell(x: i32, y: i32) -> Option<usize> {
    if !(499..=536).contains(&y) || !(323..661).contains(&x) {
        return None;
    }
    Some(((f64::from(x - 323)) / 37.5) as usize)
}

/// Exploring screen: the item on the pointer (8 bytes), the message box, the pick boxes' parent window, the
/// item bar.
const SCR_HELD: usize = 0x28;
const SCR_BOX: usize = 0x4FD;
const SCR_PARENT: usize = 0x170;
const SCR_BAR: usize = 0x1B4;

/// Game routines (thiscall unless noted).
const ITEM_DEF: u32 = 0x0056_6340; // cdecl (type 0x13, 0, 0x72, id) -> definition
const CAN_EQUIP: u32 = 0x005F_48B0; // (record, id) -> al
const EQUIP: u32 = 0x005F_4A30; // (record, item*, curse*) -> al: something was worn there (now in item*)
const CAN_TAKE_OFF: u32 = 0x005F_4C10; // (record, place) -> al (not cursed)
const TAKE_OFF: u32 = 0x005F_4C50; // (record, out*, place); plays the sound
const HANDS: u32 = 0x005F_3830; // (record): the hands' attack lists
const PANELS: u32 = 0x0056_C4F0; // (screen): redraw the eight panels
const SOUND: u32 = 0x0060_9710; // cdecl (sound, 1)
const CAST: u32 = 0x005B_B090; // (screen, caster, spell, power, 100, target*, 0)
const USE_CHARGE: u32 = 0x0053_F590; // (item*)
const ITEM_NAME: u32 = 0x0056_E040; // (screen, GString*, id, 0)
const BAR_REBUILD: u32 = 0x0050_8900; // (bar)
const BAR_SHOW: u32 = 0x0050_88C0; // (bar)
const BOX_CLEAR1: u32 = 0x0061_0C90; // (box)
const BOX_CLEAR2: u32 = 0x0061_13B0; // (box)
const BOX_SUB: u32 = 0x005B_31C0; // (box, GString*, kind 0 [sub] / 9 [itm])
const BOX_SHOW: u32 = 0x0061_18B0; // (box, text, 0x15, 1, 1, 0xC)
const TEXT_PTR: u32 = 0x0060_E910; // (text manager, group, id) -> text
const SOUND_EQUIP: u32 = 0x4D;
const SOUND_CURSED: u32 = 0x40;
const SOUND_NO: u32 = 0x2E;

/// Pick box (Pickbox.cpp, as escape-back and party-orders use it).
const NEW: u32 = 0x0062_B491;
const PICK_SIZE: usize = 0x65;
const PICK_BUILD: u32 = 0x0055_8FE0;
const PICK_ADD: u32 = 0x0055_91F0;
const PICK_LAYOUT: u32 = 0x0055_9360;
const PICK_RUN: u32 = 0x0055_9EE0;
const PICK_CLOSE: u32 = 0x0055_9E10;
const PICK_DELETE: u32 = 0x004F_0510;
/// GString { vtable, buffer, capacity, length }.
const GS_NEW: u32 = 0x004F_A340;
const GS_SET: u32 = 0x004F_A4E0;
const GS_DROP: u32 = 0x0041_2A40;
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_GET: u32 = 0x0060_E980; // (manager, group, id, GString*)
/// `@GENERAL` texts: "[sub] CANNOT EQUIP THIS ITEM", "[itm] IS CURSED!", "ITEM CANNOT BE EQUIPPED".
const GENERAL: u32 = 1;
const T_CANNOT: u32 = 21;
const T_CURSED: u32 = 23;
const T_NOT_WEARABLE: u32 = 64;
/// `@EQUIP` (group 9): the places' names.
const T_EQUIP_GROUP: u32 = 9;

// Pick box ids.
const ID_ASSAY: i32 = 0x200;
const ID_BEST: i32 = 0x201;
const ID_EQUIP_ON: i32 = 0x100; // + character
const ID_SLOT: i32 = 0x300; // + store slot

static ON_GRID: AtomicBool = AtomicBool::new(false);
static ON_PORTRAIT: AtomicBool = AtomicBool::new(false);
static ON_TAKE_OFF: AtomicBool = AtomicBool::new(false);
static ON_PICKER: AtomicBool = AtomicBool::new(false);
static ON_BEST: AtomicBool = AtomicBool::new(false);
static ON_BAR: AtomicBool = AtomicBool::new(false);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// The right release stays in the mouse event for a few passes: act on it once.
static RIGHT_DONE: AtomicBool = AtomicBool::new(false);

static WS_PASS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQ_OPEN_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQ_UPDATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CELL_ORIG: AtomicUsize = AtomicUsize::new(0);
static PANEL_ORIG: AtomicUsize = AtomicUsize::new(0);
/// The workshop whose loop runs (set every pass), and the exploring screen.
static WS: AtomicUsize = AtomicUsize::new(0);
/// Set while one of our pick boxes is open (the info mod hides its item panel meanwhile).
static MENU_OPEN: AtomicBool = AtomicBool::new(false);

/// True while a quick-equip menu or list is open.
pub fn menu_open() -> bool {
    MENU_OPEN.load(Ordering::Relaxed)
}
static SCREEN: AtomicUsize = AtomicUsize::new(0);

fn va(addr: u32) -> usize {
    grim_runtime::va(addr)
}

fn party() -> usize {
    // SAFETY: the global pointer to the party block.
    unsafe { *(va(PARTY_PTR) as *const usize) }
}

fn record(ch: usize) -> usize {
    party() + ch * RECORD_SIZE
}

fn in_party(ch: usize) -> bool {
    // SAFETY: a record's flags.
    party() != 0 && ch < 8 && unsafe { *((record(ch) + REC_FLAGS) as *const u32) } & 2 != 0
}

fn char_of(rec: usize) -> Option<usize> {
    let p = party();
    if p == 0 || rec < p {
        return None;
    }
    let off = rec - p;
    (off.is_multiple_of(RECORD_SIZE) && off / RECORD_SIZE < 8).then_some(off / RECORD_SIZE)
}

fn plain_name(ch: usize) -> String {
    // SAFETY: the record's name, a C string of at most 0x13 bytes.
    let b = unsafe { std::slice::from_raw_parts((record(ch) + REC_NAME) as *const u8, 0x14) };
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn name(ch: usize) -> String {
    plain_name(ch).to_ascii_uppercase()
}

/// Set once the mod's hooks are in (any option on).
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// For the info mod's item panel: who in the party may wear item `id` ("Can wear: Flint, Lucia"), or None for
/// an item that can't be worn (or with this mod off).
#[cfg(target_arch = "x86")]
pub fn wearers(id: u16) -> Option<String> {
    if !ACTIVE.load(Ordering::Relaxed) || party() == 0 {
        return None;
    }
    let d = game::def(id)?;
    if d.location == 0 {
        return None;
    }
    let names: Vec<String> = (0..8)
        .filter(|&c| in_party(c) && game::can_equip(c, id))
        .map(plain_name)
        .collect();
    Some(if names.is_empty() {
        "Nobody in the party can wear it.".to_string()
    } else {
        format!("Can wear: {}.", names.join(", "))
    })
}

#[cfg(not(target_arch = "x86"))]
pub fn wearers(_: u16) -> Option<String> {
    None
}

/// An item (8 bytes): id, charges, quantity, flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
struct Item {
    id: u16,
    charges: u8,
    quantity: u8,
    flags: u32,
}

fn store_at(slot: usize) -> *mut Item {
    (party() + STORE + slot * 8) as *mut Item
}

fn store_get(slot: usize) -> Item {
    // SAFETY: one of the party's 100 item records.
    unsafe { *store_at(slot) }
}

fn store_set(slot: usize, it: Item) {
    // SAFETY: as in `store_get`.
    unsafe { *store_at(slot) = it }
}

fn store_empty() -> Option<usize> {
    (0..STORE_SLOTS).find(|&s| store_get(s).id == 0)
}

fn worn(ch: usize, place: u8) -> u16 {
    // SAFETY: the record's worn item id at its place.
    unsafe { *((record(ch) + REC_WORN + usize::from(place) * REC_WORN_STRIDE) as *const u16) }
}

#[cfg(target_arch = "x86")]
mod game {
    use super::*;

    type ThisFn = unsafe extern "thiscall" fn(usize);
    type ThisRetFn = unsafe extern "thiscall" fn(usize) -> i32;
    type ThisArgFn = unsafe extern "thiscall" fn(usize, usize);
    type DefFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    type CanEquipFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type EquipFn = unsafe extern "thiscall" fn(usize, *mut Item, *mut u32) -> u32;
    type CanTakeFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type TakeFn = unsafe extern "thiscall" fn(usize, *mut Item, u32);
    type SoundFn = unsafe extern "C" fn(u32, u32);
    type CastFn = unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, *mut i32, u32);
    type ItemRefFn = unsafe extern "thiscall" fn(*mut Item);
    type NameFn = unsafe extern "thiscall" fn(usize, *mut u8, u32, u32);
    type TextFn = unsafe extern "thiscall" fn(usize, u32, u32, *mut u8);
    type TextPtrFn = unsafe extern "thiscall" fn(usize, u32, u32) -> usize;
    type BoxSubFn = unsafe extern "thiscall" fn(usize, *mut u8, u32);
    type BoxShowFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32);
    type NewFn = unsafe extern "C" fn(usize) -> usize;
    type BuildFn =
        unsafe extern "thiscall" fn(usize, usize, *const u8, u32, u32, u32, u32, u32) -> usize;
    type AddFn = unsafe extern "thiscall" fn(usize, *mut u8, i32, u32, i32);
    type SetFn = unsafe extern "thiscall" fn(*mut u8, *const u8);
    type GsFn = unsafe extern "thiscall" fn(*mut u8);
    type ArgFn = unsafe extern "thiscall" fn(usize, u32);

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }

    pub fn shift() -> bool {
        // SAFETY: a plain Win32 query.
        unsafe { GetAsyncKeyState(0x10) < 0 }
    }

    fn f<T: Copy>(addr: u32) -> T {
        let a = va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&a) }
    }

    /// A game GString on our stack.
    pub struct GStr([u32; 8]);

    impl GStr {
        pub fn new() -> GStr {
            let mut g = GStr([0; 8]);
            // SAFETY: GString's constructor on our buffer (0x10 bytes used).
            unsafe { f::<GsFn>(GS_NEW)(g.ptr()) };
            g
        }
        pub fn from(s: &str) -> GStr {
            let mut g = GStr::new();
            let mut c: Vec<u8> = s.bytes().filter(|&b| b != 0).collect();
            c.push(0);
            // SAFETY: GString's assign copies the C string.
            unsafe { f::<SetFn>(GS_SET)(g.ptr(), c.as_ptr()) };
            g
        }
        pub fn ptr(&mut self) -> *mut u8 {
            self.0.as_mut_ptr() as *mut u8
        }
        pub fn buffer(&self) -> *const u8 {
            self.0[1] as *const u8
        }
        pub fn text(&self) -> String {
            let p = self.buffer();
            if p.is_null() {
                return String::new();
            }
            // SAFETY: the GString's buffer is a C string.
            unsafe { std::ffi::CStr::from_ptr(p as *const std::ffi::c_char) }
                .to_string_lossy()
                .into_owned()
        }
    }

    impl Drop for GStr {
        fn drop(&mut self) {
            // SAFETY: GString's destructor.
            unsafe { f::<GsFn>(GS_DROP)(self.ptr()) };
        }
    }

    fn text_mgr() -> usize {
        // SAFETY: the text manager's global pointer.
        unsafe { *(va(TEXT_MGR) as *const usize) }
    }

    pub fn text(group: u32, id: u32) -> String {
        let tm = text_mgr();
        if tm == 0 {
            return String::new();
        }
        let mut g = GStr::new();
        // SAFETY: the text manager's lookup into our GString.
        unsafe { f::<TextFn>(TEXT_GET)(tm, group, id, g.ptr()) };
        g.text()
    }

    pub fn def(id: u16) -> Option<Def> {
        if id == 0 {
            return None;
        }
        // SAFETY: the data pack's record lookup for item definitions (type 0x13, 0x72 bytes each).
        let p = unsafe { f::<DefFn>(ITEM_DEF)(0x13, 0, 0x72, u32::from(id)) };
        if p.is_null() {
            return None;
        }
        // SAFETY: a 0x72-byte definition record.
        Def::parse(unsafe { std::slice::from_raw_parts(p, 0x72) })
    }

    pub fn item_name(screen: usize, id: u16) -> String {
        let mut g = GStr::new();
        // SAFETY: the game's item name (the unidentified form for an unknown type) into our GString.
        unsafe { f::<NameFn>(ITEM_NAME)(screen, g.ptr(), u32::from(id), 0) };
        g.text()
    }

    pub fn can_equip(ch: usize, id: u16) -> bool {
        // SAFETY: the game's equip check on the record (race, class, sex, a cursed item in the place).
        unsafe { f::<CanEquipFn>(CAN_EQUIP)(record(ch), u32::from(id)) & 0xFF != 0 }
    }

    pub fn sound(s: u32) {
        // SAFETY: the game's sound call.
        unsafe { f::<SoundFn>(SOUND)(s, 1) }
    }

    pub fn panels(screen: usize) {
        // SAFETY: redraws the eight panels.
        unsafe { f::<ThisFn>(PANELS)(screen) }
    }

    pub fn bar(screen: usize) {
        // SAFETY: the item bar object of the exploring screen: rebuild and show.
        unsafe {
            let b = *((screen + SCR_BAR) as *const usize);
            if b != 0 {
                f::<ThisFn>(BAR_REBUILD)(b);
                f::<ThisFn>(BAR_SHOW)(b);
            }
        }
    }

    /// What became of an equip.
    pub enum Equipped {
        /// Put on; what was worn there (if anything) and whether the new item is cursed.
        On { old: Option<Item>, cursed: bool },
        /// Its spell was cast and it was used up (the equipment screen's way for items that cast when put on).
        UsedUp,
    }

    /// Puts `it` on character `ch`, as the equipment screen does with an item on the pointer (0x5915A0, place
    /// clicked = the item's place): the spell some items cast when put on, then the game's equip, the hands,
    /// the sound, the panels. The check (`can_equip`) must have passed. `it` is the item, out of its old place.
    pub fn equip(screen: usize, ch: usize, mut it: Item) -> Equipped {
        let Some(d) = def(it.id) else {
            return Equipped::On {
                old: Some(it),
                cursed: false,
            };
        };
        let rec = record(ch);
        if d.casts_on_equip(it.charges) {
            if d.equip_sound != 0 {
                sound(u32::from(d.equip_sound));
            }
            let mut target = [-1i32; 9];
            // SAFETY: the record's first dword (the caster), as the equipment screen passes it.
            let caster = unsafe { *(rec as *const u32) };
            target[0] = caster as i32;
            // SAFETY: the game's spell cast and charge use, with the equipment screen's arguments.
            unsafe {
                f::<CastFn>(CAST)(
                    screen,
                    caster,
                    u32::from(d.equip_spell),
                    u32::from(d.equip_power),
                    100,
                    target.as_mut_ptr(),
                    0,
                );
                f::<ItemRefFn>(USE_CHARGE)(&mut it);
            }
            if it.id == 0 {
                panels(screen);
                return Equipped::UsedUp;
            }
        }
        let mut curse = 0u32;
        // SAFETY: the game's equip on the record; `it` receives what was worn there.
        let had = unsafe { f::<EquipFn>(EQUIP)(rec, &mut it, &mut curse) } & 0xFF != 0;
        if had {
            let hands = matches!(d.location, logic::LOC_PRIME | logic::LOC_ALTER);
            // SAFETY: the record's dword the equipment screen sets, and the hands' refresh.
            unsafe {
                *((rec + REC_HANDS_CHANGED) as *mut u32) = hands as u32;
                if hands {
                    f::<ThisFn>(HANDS)(rec);
                }
            }
        }
        sound(if curse != 0 {
            SOUND_CURSED
        } else {
            SOUND_EQUIP
        });
        panels(screen);
        Equipped::On {
            old: had.then_some(it),
            cursed: curse != 0,
        }
    }

    /// Takes the item at `place` off character `ch`; None if nothing is worn there or it is cursed.
    pub fn take_off(ch: usize, place: u8) -> Option<Item> {
        let id = worn(ch, place);
        if id == 0 {
            return None;
        }
        let rec = record(ch);
        // SAFETY: the game's take-off check (the curse bits).
        if unsafe { f::<CanTakeFn>(CAN_TAKE_OFF)(rec, u32::from(place)) } & 0xFF == 0 {
            return None;
        }
        let mut it = Item::default();
        // SAFETY: the game's take-off (sound, load, the hands for Prime and Alter).
        unsafe { f::<TakeFn>(TAKE_OFF)(rec, &mut it, u32::from(place)) };
        let hands = matches!(place, logic::LOC_PRIME | logic::LOC_ALTER);
        // SAFETY: as in `equip`.
        unsafe {
            *((rec + REC_HANDS_CHANGED) as *mut u32) = hands as u32;
            if hands {
                f::<ThisFn>(HANDS)(rec);
            }
        }
        Some(it)
    }

    /// A message on the workshop's line.
    pub fn ws_line(ws: usize, msg: &str) {
        // SAFETY: the workshop's message line object: set the text, then draw it (vtable +0x10).
        unsafe {
            let line = *((ws + WS_LINE) as *const usize);
            if line == 0 {
                return;
            }
            let mut g = GStr::from(msg);
            f::<ThisArgFn>(LINE_SET)(line, g.ptr() as usize);
            let vt = *(line as *const usize);
            let draw: ThisFn = std::mem::transmute(*((vt + 0x10) as *const usize));
            draw(line);
        }
    }

    /// A message in the exploring screen's box (as the equipment screen shows its refusals), with `[sub]` and
    /// `[itm]` filled.
    pub fn box_msg(screen: usize, group: u32, id: u32, sub: &str, itm: &str) {
        let tm = text_mgr();
        // SAFETY: the screen's message box, the game's substitution and text calls as 0x5915A0 makes them.
        unsafe {
            let bx = *((screen + SCR_BOX) as *const usize);
            if bx == 0 || tm == 0 {
                return;
            }
            f::<ThisFn>(BOX_CLEAR1)(bx);
            f::<ThisFn>(BOX_CLEAR2)(bx);
            let mut s = GStr::from(sub);
            let mut i = GStr::from(itm);
            f::<BoxSubFn>(BOX_SUB)(bx, s.ptr(), 0);
            f::<BoxSubFn>(BOX_SUB)(bx, i.ptr(), 9);
            let t = f::<TextPtrFn>(TEXT_PTR)(tm, group, id);
            f::<BoxShowFn>(BOX_SHOW)(bx, t, 0x15, 1, 1, 0xC);
        }
    }

    /// A pick box with `entries` (label, id, enabled) under `title`; the picked id or -1.
    pub fn pick(screen: usize, title: &str, entries: &[(String, i32, bool)]) -> i32 {
        let t = GStr::from(title);
        // SAFETY: the game's own pick box sequence on a box from its allocator, parented as the game's do; the box
        // copies the labels.
        unsafe {
            let parent = *((screen + SCR_PARENT) as *const usize);
            let pb = f::<NewFn>(NEW)(PICK_SIZE);
            if pb == 0 {
                return -1;
            }
            f::<BuildFn>(PICK_BUILD)(pb, parent, t.buffer(), 3, 0, 0, 0, 0);
            for (label, id, on) in entries {
                let mut g = GStr::from(label);
                f::<AddFn>(PICK_ADD)(pb, g.ptr(), *id, *on as u32, -1);
            }
            f::<ThisFn>(PICK_LAYOUT)(pb);
            MENU_OPEN.store(true, Ordering::Relaxed);
            let r = f::<ThisRetFn>(PICK_RUN)(pb);
            MENU_OPEN.store(false, Ordering::Relaxed);
            f::<ThisFn>(PICK_CLOSE)(pb);
            f::<ArgFn>(PICK_DELETE)(pb, 1);
            r
        }
    }

    pub fn ws_refresh(ws: usize) {
        // SAFETY: the grid's refresh.
        unsafe { f::<ThisFn>(WS_REFRESH)(ws) }
    }

    /// Redraws the workshop's whole window (after a spell's picture was drawn over it).
    pub fn ws_redraw(ws: usize) {
        // SAFETY: the workshop's window object and its vtable's redraw (+0x10).
        unsafe {
            let w = *((ws + WS_WINDOW) as *const usize);
            if w == 0 {
                return;
            }
            let vt = *(w as *const usize);
            let draw: ThisFn = std::mem::transmute(*((vt + 0x10) as *const usize));
            draw(w);
        }
    }

    pub fn eq_redraw(eq: usize) {
        // SAFETY: the equipment screen's redraw.
        unsafe { f::<ThisFn>(EQ_REDRAW)(eq) }
    }

    pub fn held(screen: usize) -> Item {
        // SAFETY: the item on the pointer.
        unsafe { *((screen + SCR_HELD) as *const Item) }
    }

    pub fn take_held(screen: usize) -> Item {
        let mut it = Item::default();
        // SAFETY: the game's take-off-the-pointer (restores the normal pointer).
        unsafe { f::<ThisArgFn>(0x0056_D630)(screen, &mut it as *mut Item as usize) };
        it
    }

    pub fn set_held(screen: usize, mut it: Item) {
        // SAFETY: the game's put-on-the-pointer (copies the item, sets the picture, clears ours).
        unsafe { f::<ThisArgFn>(0x0056_D5E0)(screen, &mut it as *mut Item as usize) };
    }

    /// ASSAY of grid cell `cell`, as the workshop's right-click runs it (0x620840 from 0x620AD4): the
    /// selected character's identify check (with the item's helper skill), then the ASSAY ITEM window, or
    /// "FAILED TO ID". The game keeps that window up only while the pointer rests on it; after our menu the
    /// pointer is elsewhere, so here it stays until a click or a key.
    pub fn assay(ws: usize, cell: usize) {
        type IdFn = unsafe extern "thiscall" fn(usize, *mut Item, usize, u32) -> u32;
        type HelperFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
        type RectFn = unsafe extern "thiscall" fn(usize, *mut u32, u32);
        type PointFn = unsafe extern "thiscall" fn(*mut u32, *mut i32);
        type MakeFn =
            unsafe extern "thiscall" fn(usize, usize, *mut u8, *mut Item, i32, i32, u32) -> usize;
        type PumpFn = unsafe extern "C" fn();
        // SAFETY: the workshop's fields and the game's routines with the arguments 0x620840 passes.
        unsafe {
            let screen = *((ws + WS_SCREEN) as *const usize);
            let sel = *((ws + WS_CHAR) as *const u32) as usize;
            let grid = *((ws + WS_GRID) as *const usize);
            let window = *((ws + WS_WINDOW) as *const usize);
            let item = store_at(cell);
            let id = (*item).id;
            let raw = f::<DefFn>(ITEM_DEF)(0x13, 0, 0x72, u32::from(id));
            if screen == 0 || grid == 0 || window == 0 || raw.is_null() || id == 0 {
                return;
            }
            let skill = *raw.add(8);
            let w0 = u16::from_le_bytes([*raw, *raw.add(1)]);
            let helper = if skill != 0 && w0 >> 13 & 1 == 1 {
                f::<HelperFn>(0x0061_C330)(ws, u32::from(skill))
            } else {
                0
            };
            let known = (*item).flags >> 25 & 1 == 1;
            let ok = f::<IdFn>(0x0058_F710)(screen, item, record(sel), helper) & 0xFF == 1;
            let iname = item_name(screen, id);
            if !ok {
                sound(SOUND_NO);
                ws_line(ws, &logic::fill(&general(0x42), "", &iname));
                return;
            }
            if !known {
                sound(0x41);
            }
            let mut rect = [0u32; 8];
            f::<RectFn>(0x0050_62A0)(grid, rect.as_mut_ptr(), cell as u32);
            let mut pt = [0i32; 2];
            f::<PointFn>(0x0041_DE80)(rect.as_mut_ptr(), pt.as_mut_ptr());
            let mut g = GStr::from(&iname);
            let obj = f::<NewFn>(NEW)(0xBE);
            if obj == 0 {
                return;
            }
            let win = f::<MakeFn>(0x0042_3690)(obj, window, g.ptr(), item, pt[0], pt[1], 0);
            let vcall = |o: usize, off: usize| {
                let vt = *(o as *const usize);
                let m: ThisFn = std::mem::transmute(*((vt + off) as *const usize));
                m(o)
            };
            vcall(win, 0x10);
            let pump: PumpFn = f(0x004B_A180);
            let mouse = va(MOUSE_EVENT) as *mut i32;
            let key = va(0x006C_3438) as *mut u8;
            // Let the release that picked ASSAY pass, then wait for a click or a key.
            let mut settle = 0;
            while matches!(*mouse, 4 | 5) && settle < 60 {
                pump();
                vcall(win, 0xC);
                settle += 1;
            }
            loop {
                pump();
                vcall(win, 0xC);
                if matches!(*mouse, 4 | 5) || *key != 0 {
                    break;
                }
            }
            *mouse = 0;
            *key = 0;
            *(va(EVENT_KIND) as *mut i32) = 0;
            let vt = *(win as *const usize);
            let del: unsafe extern "thiscall" fn(usize, u32) =
                std::mem::transmute(*(vt as *const usize));
            del(win, 1);
            ws_redraw(ws);
            ws_refresh(ws);
        }
    }

    pub fn place_name(place: u8) -> String {
        text(T_EQUIP_GROUP, u32::from(place)).to_ascii_uppercase()
    }

    pub fn general(id: u32) -> String {
        text(GENERAL, id)
    }
}

#[cfg(target_arch = "x86")]
use game::*;

// ---- the workshop ----

/// Equips store slot `slot` on `ch` in the workshop: the old item takes the slot. A refusal goes to the line.
#[cfg(target_arch = "x86")]
fn ws_equip(ws: usize, screen: usize, ch: usize, slot: usize) {
    let it = store_get(slot);
    let iname = item_name(screen, it.id);
    let Some(d) = def(it.id) else { return };
    if d.location == 0 {
        sound(SOUND_NO);
        ws_line(ws, &general(T_NOT_WEARABLE));
        return;
    }
    if !can_equip(ch, it.id) {
        sound(SOUND_NO);
        ws_line(ws, &logic::fill(&general(T_CANNOT), &name(ch), &iname));
        return;
    }
    store_set(slot, Item::default());
    let cast = d.casts_on_equip(it.charges);
    let r = equip(screen, ch, it);
    if cast {
        ws_redraw(ws);
    }
    match r {
        Equipped::On { old, cursed } => {
            if let Some(o) = old {
                store_set(slot, o);
            }
            let msg = if cursed {
                logic::fill(&general(T_CURSED), &name(ch), &iname)
            } else {
                format!("{} NOW WEARS {}", name(ch), iname)
            };
            ws_line(ws, &msg);
            grim_runtime::log(&format!(
                "{ID}: {} put on {} ({}){}",
                name(ch),
                iname,
                it.id,
                if cursed { ", cursed" } else { "" }
            ));
        }
        Equipped::UsedUp => ws_line(ws, &format!("{iname} IS USED UP")),
    }
    ws_refresh(ws);
}

/// The right-click on a grid cell: true if handled here (the game then sees no click).
#[cfg(target_arch = "x86")]
fn grid_right_click(ws: usize, cell: usize) -> bool {
    // SAFETY: the workshop's screen pointer and selected character.
    let (screen, sel) = unsafe {
        (
            *((ws + WS_SCREEN) as *const usize),
            *((ws + WS_CHAR) as *const u32) as usize,
        )
    };
    if screen == 0 || cell >= STORE_SLOTS {
        return false;
    }
    // SAFETY: the grid's list is the party's store (checked here, so the cell is a store slot).
    if unsafe { *((ws + WS_LIST) as *const usize) } != store_at(0) as usize {
        return false;
    }
    let it = store_get(cell);
    let Some(d) = def(it.id) else { return false };
    if d.location == 0 {
        return false;
    }
    if shift() {
        ws_equip(ws, screen, sel, cell);
        return true;
    }
    let mut order: Vec<usize> = (0..8).filter(|&c| in_party(c)).collect();
    order.sort_by_key(|&c| c != sel);
    let mut entries: Vec<(String, i32, bool)> = order
        .iter()
        .map(|&c| {
            (
                format!("EQUIP ON {}", name(c)),
                ID_EQUIP_ON + c as i32,
                can_equip(c, it.id),
            )
        })
        .collect();
    entries.push(("ASSAY".into(), ID_ASSAY, true));
    let r = pick(screen, &item_name(screen, it.id), &entries);
    match r {
        ID_ASSAY => {
            assay(ws, cell);
            true
        }
        r if (ID_EQUIP_ON..ID_EQUIP_ON + 8).contains(&r) => {
            ws_equip(ws, screen, (r - ID_EQUIP_ON) as usize, cell);
            true
        }
        _ => true,
    }
}

/// A portrait clicked in the workshop with an item on the pointer: put it on that character. True if handled.
#[cfg(target_arch = "x86")]
fn portrait_drop(ws: usize, ch: usize) -> bool {
    // SAFETY: the workshop's screen pointer.
    let screen = unsafe { *((ws + WS_SCREEN) as *const usize) };
    if screen == 0 {
        return false;
    }
    let h = held(screen);
    let Some(d) = def(h.id) else { return false };
    let iname = item_name(screen, h.id);
    if d.location == 0 {
        sound(SOUND_NO);
        ws_line(ws, &general(T_NOT_WEARABLE));
        return true;
    }
    if !can_equip(ch, h.id) {
        sound(SOUND_NO);
        ws_line(ws, &logic::fill(&general(T_CANNOT), &name(ch), &iname));
        return true;
    }
    let it = take_held(screen);
    let r = equip(screen, ch, it);
    if d.casts_on_equip(it.charges) {
        ws_redraw(ws);
    }
    match r {
        Equipped::On { old, cursed } => {
            if let Some(o) = old {
                match store_empty() {
                    Some(s) => store_set(s, o),
                    None => set_held(screen, o),
                }
            }
            ws_line(
                ws,
                &if cursed {
                    logic::fill(&general(T_CURSED), &name(ch), &iname)
                } else {
                    format!("{} NOW WEARS {}", name(ch), iname)
                },
            );
            grim_runtime::log(&format!(
                "{ID}: {} put on {} from the pointer",
                name(ch),
                iname
            ));
        }
        Equipped::UsedUp => ws_line(ws, &format!("{iname} IS USED UP")),
    }
    ws_refresh(ws);
    true
}

// ---- the equipment screen ----

/// Right-click on a worn item: off into the pack.
#[cfg(target_arch = "x86")]
fn eq_take_off(eq: usize, screen: usize, ch: usize, place: u8) {
    let id = worn(ch, place);
    let iname = item_name(screen, id);
    let Some(slot) = store_empty() else {
        sound(SOUND_NO);
        grim_runtime::log(&format!("{ID}: no room in the pack for {iname}"));
        return;
    };
    match take_off(ch, place) {
        Some(it) => {
            store_set(slot, it);
            eq_redraw(eq);
            panels(screen);
            bar(screen);
            grim_runtime::log(&format!("{ID}: {} took off {}", name(ch), iname));
        }
        None => {
            sound(SOUND_NO);
            box_msg(screen, GENERAL, T_CURSED, &name(ch), &iname);
        }
    }
}

/// The slot picker: the party's items that fit `place`.
#[cfg(target_arch = "x86")]
fn eq_picker(eq: usize, screen: usize, ch: usize, place: u8) {
    let mut v = Vec::new();
    let mut all = Vec::new();
    for s in 0..STORE_SLOTS {
        let it = store_get(s);
        let Some(d) = def(it.id) else { continue };
        if d.location == 0 {
            continue;
        }
        let ok = can_equip(ch, it.id);
        all.push((s, d, ok));
        if d.location != place {
            continue;
        }
        let mut label = item_name(screen, it.id);
        if it.quantity > 1 {
            label += &format!(" x{}", it.quantity);
        }
        let note = d.note();
        if !note.is_empty() {
            label += &format!("  {note}");
        }
        v.push(logic::Choice {
            slot: s,
            label,
            allowed: ok,
            score: d.score(),
        });
    }
    let best = ON_BEST.load(Ordering::Relaxed);
    if v.is_empty() && !best {
        sound(SOUND_NO);
        return;
    }
    let mut entries: Vec<(String, i32, bool)> = Vec::new();
    if best {
        entries.push(("EQUIP BEST".into(), ID_BEST, true));
    }
    for c in logic::order(v) {
        entries.push((c.label, ID_SLOT + c.slot as i32, c.allowed));
    }
    let r = pick(
        screen,
        &format!("{}: {}", name(ch), place_name(place)),
        &entries,
    );
    if r == ID_BEST {
        let mut empty = [false; logic::LOCATIONS as usize + 1];
        for p in 1..=logic::LOCATIONS {
            empty[p as usize] = worn(ch, p) == 0;
        }
        let plan = logic::best_fill(&empty, &all);
        for (p, s) in &plan {
            let it = store_get(*s);
            if it.id == 0 || worn(ch, *p) != 0 || !can_equip(ch, it.id) {
                continue;
            }
            store_set(*s, Item::default());
            if let Equipped::On { old, cursed } = equip(screen, ch, it) {
                if let Some(o) = old {
                    store_set(*s, o);
                }
                if cursed {
                    box_msg(
                        screen,
                        GENERAL,
                        T_CURSED,
                        &name(ch),
                        &item_name(screen, it.id),
                    );
                }
            }
        }
        grim_runtime::log(&format!(
            "{ID}: {} equip best: {} item(s)",
            name(ch),
            plan.len()
        ));
    } else if r >= ID_SLOT && ((r - ID_SLOT) as usize) < STORE_SLOTS {
        let s = (r - ID_SLOT) as usize;
        let it = store_get(s);
        if it.id == 0 {
            return;
        }
        let iname = item_name(screen, it.id);
        if !can_equip(ch, it.id) {
            sound(SOUND_NO);
            box_msg(screen, GENERAL, T_CANNOT, &name(ch), &iname);
            return;
        }
        store_set(s, Item::default());
        match equip(screen, ch, it) {
            Equipped::On { old, cursed } => {
                if let Some(o) = old {
                    store_set(s, o);
                }
                if cursed {
                    box_msg(screen, GENERAL, T_CURSED, &name(ch), &iname);
                }
                grim_runtime::log(&format!(
                    "{ID}: {} put on {} from the list",
                    name(ch),
                    iname
                ));
            }
            Equipped::UsedUp => {}
        }
    } else {
        return;
    }
    eq_redraw(eq);
    panels(screen);
    bar(screen);
}

// ---- the item bar ----

/// A right-click on a bar cell holding something wearable: the EQUIP ON menu (with Shift and a character given,
/// that character at once). Messages go to the screen's box. True if handled.
#[cfg(target_arch = "x86")]
fn bar_right_click(screen: usize, cell: usize, shift_char: Option<usize>) -> bool {
    // SAFETY: the bar's first party item (a byte of the party block).
    let first = usize::from(unsafe { *((party() + BAR_FIRST) as *const u8) });
    let slot = (first + cell) % STORE_SLOTS;
    let it = store_get(slot);
    let Some(d) = def(it.id) else { return false };
    if d.location == 0 {
        return false;
    }
    let iname = item_name(screen, it.id);
    let ch = match shift_char.filter(|_| shift()) {
        Some(c) => c,
        None => {
            let entries: Vec<(String, i32, bool)> = (0..8)
                .filter(|&c| in_party(c))
                .map(|c| {
                    (
                        format!("EQUIP ON {}", name(c)),
                        ID_EQUIP_ON + c as i32,
                        can_equip(c, it.id),
                    )
                })
                .collect();
            let r = pick(screen, &iname, &entries);
            if !(ID_EQUIP_ON..ID_EQUIP_ON + 8).contains(&r) {
                return true;
            }
            (r - ID_EQUIP_ON) as usize
        }
    };
    if !can_equip(ch, it.id) {
        sound(SOUND_NO);
        box_msg(screen, GENERAL, T_CANNOT, &name(ch), &iname);
        return true;
    }
    store_set(slot, Item::default());
    match equip(screen, ch, it) {
        Equipped::On { old, cursed } => {
            if let Some(o) = old {
                store_set(slot, o);
            }
            if cursed {
                box_msg(screen, GENERAL, T_CURSED, &name(ch), &iname);
            }
            grim_runtime::log(&format!("{ID}: {} put on {} from the bar", name(ch), iname));
        }
        Equipped::UsedUp => {}
    }
    bar(screen);
    true
}

/// The bar cell under this pass's right release, if one is fresh.
fn right_release_bar() -> Option<usize> {
    // SAFETY: the mouse event globals.
    let (mouse, x, y) = unsafe {
        (
            *(va(MOUSE_EVENT) as *const i32),
            *(va(MOUSE_X) as *const i32),
            *(va(MOUSE_Y) as *const i32),
        )
    };
    if mouse != MOUSE_RIGHT_UP {
        RIGHT_DONE.store(false, Ordering::Relaxed);
        return None;
    }
    if RIGHT_DONE.load(Ordering::Relaxed) {
        return None;
    }
    bar_cell(x, y)
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    pub unsafe extern "thiscall" fn ws_pass(ws: usize) {
        WS.store(ws, Ordering::Relaxed);
        // SAFETY: the workshop's exploring screen pointer.
        let s = unsafe { *((ws + WS_SCREEN) as *const usize) };
        if s != 0 {
            SCREEN.store(s, Ordering::Relaxed);
        }
        // SAFETY: the trampoline runs the game's pass check.
        unsafe {
            let orig: unsafe extern "thiscall" fn(usize) =
                std::mem::transmute(WS_PASS_TRAMP.load(Ordering::Relaxed));
            orig(ws)
        }
    }

    /// Replaces the workshop's call of the grid's clicked cell.
    pub unsafe extern "thiscall" fn ws_cell(grid: usize) -> i32 {
        // SAFETY: the original getter.
        let cell = unsafe {
            let orig: unsafe extern "thiscall" fn(usize) -> i32 =
                std::mem::transmute(CELL_ORIG.load(Ordering::Relaxed));
            orig(grid)
        };
        let ws = WS.load(Ordering::Relaxed);
        // SAFETY: the grid's button byte of this pass.
        if cell < 0 || ws == 0 || unsafe { *((grid + GRID_BUTTON) as *const u8) } != 1 {
            return cell;
        }
        // SAFETY: the grid we were handed is this workshop's.
        if unsafe { *((ws + WS_GRID) as *const usize) } != grid {
            return cell;
        }
        if guard::call_or(ID, || grid_right_click(ws, cell as usize), || false) {
            -1
        } else {
            cell
        }
    }

    /// Replaces the workshop's call of a panel's clicked element.
    pub unsafe extern "thiscall" fn ws_panel(panel: usize) -> i32 {
        // SAFETY: the original element getter.
        let e = unsafe {
            let orig: unsafe extern "thiscall" fn(usize) -> i32 =
                std::mem::transmute(PANEL_ORIG.load(Ordering::Relaxed));
            orig(panel)
        };
        if e != 0 && e != 10 {
            return e;
        }
        let ws = WS.load(Ordering::Relaxed);
        if ws == 0 {
            return e;
        }
        let handled = guard::call_or(
            ID,
            || {
                // SAFETY: the panel's record pointer and the workshop's screen.
                let rec = unsafe { *((panel + PANEL_RECORD) as *const usize) };
                let screen = unsafe { *((ws + WS_SCREEN) as *const usize) };
                let Some(ch) = char_of(rec) else { return false };
                screen != 0 && held(screen).id != 0 && portrait_drop(ws, ch)
            },
            || false,
        );
        if handled { -1 } else { e }
    }

    pub unsafe extern "thiscall" fn explore_pass(screen: usize) -> u64 {
        // SAFETY: the trampoline runs the next hook or the pass.
        let r = unsafe {
            let orig: unsafe extern "thiscall" fn(usize) -> u64 =
                std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
            orig(screen)
        };
        guard::call_or(
            ID,
            || {
                // SAFETY: the screen's "exploring" byte.
                if unsafe { *((screen + EXPLORE_READY) as *const u8) } != 1 || held(screen).id != 0
                {
                    return;
                }
                if let Some(cell) = right_release_bar() {
                    RIGHT_DONE.store(true, Ordering::Relaxed);
                    SCREEN.store(screen, Ordering::Relaxed);
                    bar_right_click(screen, cell, None);
                }
            },
            || (),
        );
        r
    }

    pub unsafe extern "thiscall" fn eq_open(screen: usize, ch: u32) -> u64 {
        SCREEN.store(screen, Ordering::Relaxed);
        // SAFETY: the trampoline runs the equipment screen.
        unsafe {
            let orig: unsafe extern "thiscall" fn(usize, u32) -> u64 =
                std::mem::transmute(EQ_OPEN_TRAMP.load(Ordering::Relaxed));
            orig(screen, ch)
        }
    }

    pub unsafe extern "thiscall" fn eq_update(eq: usize) {
        // SAFETY: the trampoline runs the update (and the hooks chained before ours).
        unsafe {
            let orig: unsafe extern "thiscall" fn(usize) =
                std::mem::transmute(EQ_UPDATE_TRAMP.load(Ordering::Relaxed));
            orig(eq);
        }
        guard::call_or(ID, || after_update(eq), || ());
    }

    fn after_update(eq: usize) {
        let screen = SCREEN.load(Ordering::Relaxed);
        if screen == 0 {
            return;
        }
        // SAFETY: the screen's result, record and place widgets; the widget event globals.
        let (result, rec, kind, wid, mouse) = unsafe {
            (
                *((eq + EQ_RESULT) as *const i32),
                *((eq + EQ_RECORD) as *const usize),
                *(va(EVENT_KIND) as *const i32),
                *(va(EVENT_WIDGET) as *const i32),
                *(va(MOUSE_EVENT) as *const i32),
            )
        };
        if mouse != MOUSE_RIGHT_UP {
            RIGHT_DONE.store(false, Ordering::Relaxed);
        }
        let Some(ch) = char_of(rec) else { return };
        let held_id = held(screen).id;
        if ON_BAR.load(Ordering::Relaxed)
            && result == 0
            && held_id == 0
            && let Some(cell) = right_release_bar()
        {
            RIGHT_DONE.store(true, Ordering::Relaxed);
            if bar_right_click(screen, cell, Some(ch)) {
                eq_redraw(eq);
                panels(screen);
            }
            return;
        }
        if result == 0
            && kind == EVENT_OVER
            && mouse == MOUSE_RIGHT_UP
            && held_id == 0
            && !RIGHT_DONE.load(Ordering::Relaxed)
        {
            let place = (1..=logic::LOCATIONS).find(|&p| {
                // SAFETY: the place widgets 1..10.
                let w = unsafe { *((eq + EQ_WIDGETS + 4 * usize::from(p)) as *const usize) };
                w != 0 && unsafe { *((w + WIDGET_ID) as *const i32) } == wid
            });
            let Some(place) = place else { return };
            RIGHT_DONE.store(true, Ordering::Relaxed);
            if worn(ch, place) != 0 {
                if ON_TAKE_OFF.load(Ordering::Relaxed) {
                    eq_take_off(eq, screen, ch, place);
                }
            } else if ON_PICKER.load(Ordering::Relaxed) {
                eq_picker(eq, screen, ch, place);
            }
            return;
        }
        if (1..=i32::from(logic::LOCATIONS)).contains(&result)
            && held_id == 0
            && ON_PICKER.load(Ordering::Relaxed)
            && worn(ch, result as u8) == 0
        {
            // SAFETY: the result field: the game sees no click.
            unsafe { *((eq + EQ_RESULT) as *mut i32) = 0 };
            eq_picker(eq, screen, ch, result as u8);
        }
    }
}

#[cfg(target_arch = "x86")]
fn call_to(ctx: &mut ModCtx, at: u32, old: &[u8; 5], stub: usize) -> Result<usize, String> {
    let site = ctx.va(at) as u32;
    let orig = site
        .wrapping_add(5)
        .wrapping_add(u32::from_le_bytes([old[1], old[2], old[3], old[4]]));
    let mut new = [0xE8, 0, 0, 0, 0];
    new[1..].copy_from_slice(
        &(stub as u32)
            .wrapping_sub(site.wrapping_add(5))
            .to_le_bytes(),
    );
    ctx.patch(at, old, &new)?;
    Ok(orig as usize)
}

#[cfg(target_arch = "x86")]
fn hook_game(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY (all): detours with the hooked functions' exact conventions; trampolines stored before the game runs.
    unsafe {
        if ON_GRID.load(Ordering::Relaxed) || ON_PORTRAIT.load(Ordering::Relaxed) {
            let t = ctx.hook(
                WS_PASS,
                &WS_PASS_PROLOGUE,
                detours::ws_pass as *const () as usize,
            )?;
            WS_PASS_TRAMP.store(t, Ordering::Relaxed);
        }
        if ON_GRID.load(Ordering::Relaxed) {
            let o = call_to(
                ctx,
                WS_CELL_CALL,
                &WS_CELL_OLD,
                detours::ws_cell as *const () as usize,
            )?;
            CELL_ORIG.store(o, Ordering::Relaxed);
        }
        if ON_PORTRAIT.load(Ordering::Relaxed) {
            let o = call_to(
                ctx,
                WS_PANEL_CALL,
                &WS_PANEL_OLD,
                detours::ws_panel as *const () as usize,
            )?;
            PANEL_ORIG.store(o, Ordering::Relaxed);
        }
        if ON_BAR.load(Ordering::Relaxed) {
            let t = ctx.hook(
                EXPLORE_PASS,
                &EXPLORE_PASS_PROLOGUE,
                detours::explore_pass as *const () as usize,
            )?;
            EXPLORE_TRAMP.store(t, Ordering::Relaxed);
        }
        if ON_TAKE_OFF.load(Ordering::Relaxed)
            || ON_PICKER.load(Ordering::Relaxed)
            || ON_BAR.load(Ordering::Relaxed)
        {
            let t = ctx.hook(
                EQ_OPEN,
                &EQ_OPEN_PROLOGUE,
                detours::eq_open as *const () as usize,
            )?;
            EQ_OPEN_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                EQ_UPDATE,
                &EQ_UPDATE_PROLOGUE,
                detours::eq_update as *const () as usize,
            )?;
            EQ_UPDATE_TRAMP.store(t, Ordering::Relaxed);
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_game(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let on = |k: &str, a: &AtomicBool| {
        let v = ctx.bool(k);
        a.store(v, Ordering::Relaxed);
        v
    };
    let names = [
        ("grid_menu", &ON_GRID),
        ("drop_on_portrait", &ON_PORTRAIT),
        ("right_click_take_off", &ON_TAKE_OFF),
        ("slot_picker", &ON_PICKER),
        ("equip_best", &ON_BEST),
        ("bar_menu", &ON_BAR),
    ];
    let set: Vec<&str> = names
        .iter()
        .filter(|(k, a)| on(k, a))
        .map(|(k, _)| *k)
        .collect();
    if set.iter().all(|k| *k == "equip_best") {
        ctx.log("all options off");
        return Ok(());
    }
    hook_game(ctx)?;
    ACTIVE.store(true, Ordering::Relaxed);
    ctx.log(&format!("on: {}", set.join(", ")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        for k in [
            "grid_menu",
            "bar_menu",
            "drop_on_portrait",
            "right_click_take_off",
            "slot_picker",
        ] {
            assert_eq!(t[k].as_bool(), Some(true), "{k}");
        }
        assert_eq!(t["equip_best"].as_bool(), Some(false));
    }

    #[test]
    fn bar_cells() {
        assert_eq!(bar_cell(342, 517), Some(0));
        assert_eq!(bar_cell(655, 517), Some(8));
        assert_eq!(bar_cell(300, 517), None);
        assert_eq!(bar_cell(342, 400), None);
    }

    #[test]
    fn item_is_eight_bytes() {
        assert_eq!(std::mem::size_of::<Item>(), 8);
    }
}
