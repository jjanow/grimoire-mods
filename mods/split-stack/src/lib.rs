//! split-stack: Shift + left click on a stack in the item bar or the Inventory Workshop's grid picks up half of it.
//!
//! The game has no way to split a stack (throwing knives, arrows, darts, lead balls), so one character can't hand
//! part of one to another. With this mod, Shift + click on a stacked item takes half of it (rounded down; the
//! larger half stays) onto the pointer, as a plain click takes the whole item; a plain click then drops it on an
//! empty slot or merges it back (the game's own handling). A stack counted by quantity (definition word +0 bit 9,
//! quantity ≥ 2) splits its quantity, each part keeping the item's charges and flags; an item that stacks by
//! charges (definition word +0x20 bit 15, charges ≥ 2: wands, potions, rations) splits its charges only with
//! `split_charges` (off by default: a shop pays the full price per item whatever its charges, 0x5E1300, so a wand
//! split in two would sell for twice as much). A stack of items that each hold charges (definition bits 6 and 9, not
//! ammunition: the Caduceus of Life, berries, rations) splits its quantity, and the picked part's top item gets a
//! fresh charge count (as the game gives the next item of a stack), not a copy of the top's, so splitting and
//! merging back (game-fixes `charged_stacks`) keeps the uses. Items that game-fixes' `more_stacks` stacks (scrolls,
//! spellbooks, keys, treasure ...) split their quantity like arrows. Anything else: Shift + click does what a click does.
//! The character screen (mods/character, `split.rs`, PLAN 2.114) splits by the same rules through [`api::split_def`].
//! Notes: docs/re/split-stacks.md.
//!
//! - **Item bar** (exploring screen and the other screens that show it): its click handler 0x599B50 (thiscall,
//!   the party's item holder; party slot 0..99, a byte; `ret 8`) is hooked at its entry. With the modifier down,
//!   the bar in its normal mode, nothing on the pointer and a splittable item in the slot, the detour writes the
//!   rest back into the slot, hands a copy holding the picked part to the holder's "put on the pointer" 0x56D5E0
//!   and redraws the bar (0x508900, 0x5088C0), as the game's own pick-up does; otherwise the game's handler runs.
//! - **Inventory Workshop**: a left click on the grid goes to the swap block of its update 0x620840 (0x620E31): the
//!   item on the pointer (if any) is taken off, the clicked cell's item put on the pointer, the cell cleared, and
//!   the old pointer item put in the cell. A stub at 0x620EA8 (the cell is not empty) does the split instead when
//!   nothing was held, and goes on at 0x620ECE, past the cell clear, to the grid refresh.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

// Only the 32-bit build asks game-fixes (`more_stacks`).
#[cfg(not(target_arch = "x86"))]
use grim_mod_game_fixes as _;
use grim_runtime::{ModCtx, ModDef};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

const ID: &str = "split-stack";

pub static MOD: ModDef = ModDef {
    id: "split-stack",
    about: "Shift + click on a stack (arrows, darts, lead balls, berries, rations) in the item bar, the Inventory Workshop or the character screen's grid picks up half of it (the character screen also has a SPLIT button). For stacks whose items each hold charges (the Caduceus of Life, berries, rations) the picked half starts with a fresh item, as the game gives the next item of a stack, so merging it back loses nothing. Stacks of scrolls, spellbooks and the other items game-fixes' more_stacks stacks split the same way.",
    enabled: true,
    defaults: "# Key held while clicking a stack to pick up half of it: \"shift\", \"ctrl\" or \"alt\".\n\
               modifier = \"shift\"\n\
               # Also split items counted only by charges (wands, potions). Off: a shop pays full price for each part\n\
               # whatever its charges, so a split wand would sell for twice as much. Rations split by count either way.\n\
               split_charges = false",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Item bar click handler (thiscall: the party's item holder; party slot 0..99, a byte; `ret 8`). Prologue
/// `push ebp; mov ebp, esp; push -1`.
const BAR_CLICK: u32 = 0x0059_9B50;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Puts an item on the pointer (thiscall: holder, item; `ret 4`): copies it to the holder's +0x28, sets the
/// pointer's picture, clears the item passed.
const SET_HELD: u32 = 0x0056_D5E0;
/// The item bar's rebuild and redraw (thiscall: the bar), called after every change the click handler makes.
const BAR_REBUILD: u32 = 0x0050_8900;
const BAR_SHOW: u32 = 0x0050_88C0;
/// Workshop update 0x620840, left click on a cell holding an item: `lea ecx, [ebp-0x20]; push ecx; mov edx,
/// [ebp-0x14]` (the cell's copy goes on the pointer next, then the cell is cleared).
const WS_PICKUP: u32 = 0x0062_0EA8;
const WS_PICKUP_OLD: [u8; 7] = [0x8D, 0x4D, 0xE0, 0x51, 0x8B, 0x55, 0xEC];
/// Same block, after the cell is cleared: `cmp dword [ebp-0xE0], 0` (was anything held?), then the refresh.
const WS_AFTER: u32 = 0x0062_0ECE;

/// Global holding the game object; its party items are 100 records at +0x48F0.
const GAME_PTR: u32 = 0x006C_34B0;
const PARTY_ITEMS: usize = 0x48F0;
const PARTY_SLOTS: u32 = 100;
/// Holder: the item on the pointer (8 bytes) and the item bar object.
const HOLDER_HELD: usize = 0x28;
const HOLDER_BAR: usize = 0x1B4;
/// Item bar: nonzero while the bar is in its other mode (0x5B4360 reads it; the handler then does not pick up).
const BAR_MODE: usize = 0xA9;
/// Workshop object: the grid's item list (the party's 100 items, 8-byte records).
const WS_LIST: usize = 0x74;
/// Workshop object: the party's item holder.
const WS_HOLDER: usize = 0xDC;

/// Data-pack record lookup (cdecl: resource type, entry within the type, record size, index) → record address.
const RECORD: u32 = 0x0056_6340;
/// Random number in a range (thiscall, `this` unused: min, max; `ret 8`): rand() % (max - min + 1) + min.
const RANGE: u32 = 0x0056_9C80;
/// Item definitions: resource type 0x13 (`RPGITEMS.DBS`), 0x72 bytes each, indexed by item id.
const ITEM_DEFS: u32 = 0x13;
const ITEM_DEF_SIZE: u32 = 0x72;
/// Item definition word +0, bit 9: stacks by quantity.
const DEF_STACK_QTY: u16 = 1 << 9;
/// Item definition word +0x20, bit 15: stacks by charges.
const DEF_STACK_CHARGES_AT: usize = 0x20;
const DEF_STACK_CHARGES: u16 = 1 << 15;

static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static SET_HELD_VA: AtomicUsize = AtomicUsize::new(0);
static BAR_REBUILD_VA: AtomicUsize = AtomicUsize::new(0);
static BAR_SHOW_VA: AtomicUsize = AtomicUsize::new(0);
static BAR_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WS_AFTER_VA: AtomicUsize = AtomicUsize::new(0);
static SPLIT_CHARGES: AtomicBool = AtomicBool::new(false);
/// Virtual key of the modifier.
static MODIFIER: AtomicI32 = AtomicI32::new(0x10);
/// The mod is on and its hooks are in.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// A party item (8 bytes): id, charges, quantity, flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Item {
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

/// The split as other mods use it (the character screen's SPLIT, PLAN 2.114): the same rules as Shift + click.
pub mod api {
    use super::*;

    /// Why an item doesn't split.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Why {
        /// A stacking item, but only one of it (or one charge).
        Single,
        /// It stacks by charges only, and `split_charges` is off.
        ChargesOff,
        /// It doesn't stack at all.
        NoStack,
    }

    /// Splits `it` by its definition record `def` (0x72 bytes): `(left in the slot, picked up)`, half picked
    /// (rounded down). `plain`: game-fixes' `more_stacks` stacks this item; `charges`: the `split_charges`
    /// setting; `fresh(lo, hi)`: a fresh item's charges, asked for only for a stack of charged items.
    pub fn split_def(
        it: Item,
        def: &[u8],
        plain: bool,
        charges: bool,
        fresh: impl FnOnce(u8, u8) -> u8,
    ) -> Result<(Item, Item), Why> {
        let w = |o: usize| u16::from_le_bytes([def[o], def[o + 1]]);
        if it.id == 0 || def.len() < ITEM_DEF_SIZE as usize {
            return Err(Why::NoStack);
        }
        let (w0, w20) = (w(0), w(DEF_STACK_CHARGES_AT));
        let charged = is_charged_stack(w0, def[DEF_CLASS], def[DEF_ATTACKS]);
        // Only the top's charges are kept: the picked part's top gets a fresh count.
        let fresh =
            (charged && it.quantity >= 2).then(|| fresh(def[DEF_FRESH_MIN], def[DEF_FRESH_MAX]));
        if charged && fresh.is_none() {
            return Err(Why::Single);
        }
        let w0 = if plain { w0 | DEF_STACK_QTY } else { w0 };
        if let Some(parts) = split(it, w0, w20, charges, fresh) {
            return Ok(parts);
        }
        Err(
            if charged || (w20 & DEF_STACK_CHARGES == 0 && w0 & DEF_STACK_QTY != 0) {
                Why::Single
            } else if w20 & DEF_STACK_CHARGES != 0 {
                if charges {
                    Why::Single
                } else {
                    Why::ChargesOff
                }
            } else {
                Why::NoStack
            },
        )
    }

    /// split-stack is on (its hooks are in).
    pub fn enabled() -> bool {
        ENABLED.load(Ordering::Relaxed)
    }

    /// The modifier's virtual key (Shift by default).
    pub fn modifier_vk() -> i32 {
        MODIFIER.load(Ordering::Relaxed)
    }

    /// The `split_charges` setting (off while split-stack is off).
    pub fn split_charges() -> bool {
        SPLIT_CHARGES.load(Ordering::Relaxed)
    }

    /// A fresh item's charges: the game's own random pick in lo..=hi (0x569C80, as 0x53F590 refills a stack).
    #[cfg(target_arch = "x86")]
    pub fn fresh_charges(lo: u8, hi: u8) -> u8 {
        if lo >= hi {
            return lo;
        }
        type RandFn = unsafe extern "thiscall" fn(*mut u8, i32, i32) -> i32;
        let mut scratch = 0u32;
        // SAFETY: rand() % (hi - lo + 1) + lo; `this` is not read.
        let r = unsafe {
            let f: RandFn = std::mem::transmute(grim_runtime::va(RANGE));
            f(&mut scratch as *mut u32 as *mut u8, lo as i32, hi as i32)
        };
        r.clamp(lo as i32, hi as i32) as u8
    }

    #[cfg(not(target_arch = "x86"))]
    pub fn fresh_charges(lo: u8, _: u8) -> u8 {
        lo
    }
}

/// Splits `it` by its definition words (+0, +0x20): `(left in the slot, picked up)`, or `None` if it can't split.
/// The picked part is half, rounded down.
/// Items that stack by charges split only with `charges` (the `split_charges` setting).
/// `fresh` is given for a stack of charged items ([`is_charged_stack`]): only its top item's charges are stored,
/// the others are fresh, so the picked part splits by quantity and its top gets `fresh` charges (a new item's
/// count) instead of a copy of the top's.
fn split(it: Item, w0: u16, w20: u16, charges: bool, fresh: Option<u8>) -> Option<(Item, Item)> {
    if it.id == 0 {
        return None;
    }
    let (mut rest, mut pick) = (it, it);
    if let Some(f) = fresh {
        if it.quantity < 2 {
            return None;
        }
        pick.quantity = it.quantity / 2;
        rest.quantity = it.quantity - pick.quantity;
        pick.charges = f;
    } else if w20 & DEF_STACK_CHARGES != 0 {
        // Merged back by charges (0x53F7D0), so split by charges only.
        if !charges || it.charges < 2 {
            return None;
        }
        pick.charges = it.charges / 2;
        rest.charges = it.charges - pick.charges;
    } else if w0 & DEF_STACK_QTY != 0 && it.quantity >= 2 {
        pick.quantity = it.quantity / 2;
        rest.quantity = it.quantity - pick.quantity;
    } else {
        return None;
    }
    Some((rest, pick))
}

/// Definition word +0 bit 6: used up at 0 charges, the stack's next item then gets a fresh count.
const DEF_USED_UP: u16 = 1 << 6;
/// Definition byte +6 (class; 4 = ammunition) and +0x2D (attack mask; bit 5 = missile ammunition).
const DEF_CLASS: usize = 6;
const DEF_ATTACKS: usize = 0x2D;
/// Definition bytes +0x65, +0x66: a fresh item's charges, random in that range.
const DEF_FRESH_MIN: usize = 0x65;
const DEF_FRESH_MAX: usize = 0x66;

/// A stack of items that each hold charges (definition bits 6 and 9, not ammunition: the Caduceus of Life,
/// berries, rations, cookies), as game-fixes' `charged_stacks` merges them.
fn is_charged_stack(w0: u16, class: u8, attacks: u8) -> bool {
    w0 & DEF_STACK_QTY != 0 && w0 & DEF_USED_UP != 0 && class != 4 && attacks & (1 << 5) == 0
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }

    type BarFn = unsafe extern "thiscall" fn(*mut u8, u32, u32);
    type SetHeldFn = unsafe extern "thiscall" fn(*mut u8, *mut Item);
    type BarDrawFn = unsafe extern "thiscall" fn(*mut u8);
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;

    fn modifier_down() -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetAsyncKeyState(MODIFIER.load(Ordering::Relaxed)) < 0 }
    }

    /// `slot` split by its item's definition: `(left, picked)`.
    fn split_slot(slot: *const Item) -> Option<(Item, Item)> {
        // SAFETY: an item record of the game's (party slot or workshop cell).
        let it = unsafe { slot.read_unaligned() };
        if it.id == 0 {
            return None;
        }
        // SAFETY: the game's own lookup, as 0x4280A0 calls it (loads the table if it isn't cached).
        let def = unsafe {
            let f: RecordFn = std::mem::transmute(RECORD_VA.load(Ordering::Relaxed));
            f(ITEM_DEFS, 0, ITEM_DEF_SIZE, it.id as u32)
        };
        if def.is_null() {
            return None;
        }
        // SAFETY: a 0x72-byte item definition record.
        let def = unsafe { std::slice::from_raw_parts(def, ITEM_DEF_SIZE as usize) };
        // game-fixes `more_stacks` (scrolls, spellbooks ...): a quantity stack its merge hook joins back.
        api::split_def(
            it,
            def,
            grim_mod_game_fixes::plain::is_plain(it.id),
            SPLIT_CHARGES.load(Ordering::Relaxed),
            api::fresh_charges,
        )
        .ok()
    }

    /// Splits the item at `slot` onto `holder`'s pointer if it can. True if done.
    fn split_onto(holder: *mut u8, slot: *mut Item) -> bool {
        if holder.is_null() || slot.is_null() {
            return false;
        }
        // SAFETY: the holder's item on the pointer (+0x28, an item record).
        if unsafe { (holder.add(HOLDER_HELD) as *const u16).read_unaligned() } != 0 {
            return false;
        }
        let Some((rest, mut pick)) = split_slot(slot) else {
            return false;
        };
        // SAFETY: the slot checked above; the holder's own "put on the pointer" with a copy on our stack (it
        // clears the copy, as it does the game's).
        unsafe {
            slot.write_unaligned(rest);
            let f: SetHeldFn = std::mem::transmute(SET_HELD_VA.load(Ordering::Relaxed));
            f(holder, &mut pick);
        }
        true
    }

    fn bar_split(holder: *mut u8, slot: u32) -> bool {
        if slot >= PARTY_SLOTS || holder.is_null() || !modifier_down() {
            return false;
        }
        // SAFETY: the holder's bar pointer and the bar's mode byte, as 0x599B50 reads them; the game object's
        // party items.
        unsafe {
            let bar = (holder.add(HOLDER_BAR) as *const *mut u8).read_unaligned();
            if bar.is_null() || *bar.add(BAR_MODE) != 0 {
                return false;
            }
            let game = *(GAME_PTR_VA.load(Ordering::Relaxed) as *const *mut u8);
            if game.is_null() {
                return false;
            }
            let at = game.add(PARTY_ITEMS + 8 * slot as usize) as *mut Item;
            if !split_onto(holder, at) {
                return false;
            }
            let f: BarDrawFn = std::mem::transmute(BAR_REBUILD_VA.load(Ordering::Relaxed));
            f(bar);
            let f: BarDrawFn = std::mem::transmute(BAR_SHOW_VA.load(Ordering::Relaxed));
            f(bar);
        }
        true
    }

    pub unsafe extern "thiscall" fn bar_detour(holder: *mut u8, slot: u32, flag: u32) {
        if grim_runtime::guard::call_or(ID, || bar_split(holder, slot), || false) {
            return;
        }
        // SAFETY: the trampoline runs the game's handler with the same arguments.
        unsafe {
            let f: BarFn = std::mem::transmute(BAR_TRAMP.load(Ordering::Relaxed));
            f(holder, slot, flag)
        }
    }

    /// Workshop left click on `cell` (an item in it; `held` the id that was on the pointer): split if nothing was
    /// held and the modifier is down. Nonzero if done.
    extern "C" fn ws_split(ws: *mut u8, cell: u32, held: u32) -> u32 {
        grim_runtime::guard::call_or(
            ID,
            || {
                if ws.is_null() || held != 0 || cell >= PARTY_SLOTS || !modifier_down() {
                    return 0;
                }
                // SAFETY: the workshop object's grid list and holder, as the update reads them.
                unsafe {
                    let list = (ws.add(WS_LIST) as *const *mut Item).read_unaligned();
                    let holder = (ws.add(WS_HOLDER) as *const *mut u8).read_unaligned();
                    if list.is_null() {
                        return 0;
                    }
                    split_onto(holder, list.add(cell as usize)) as u32
                }
            },
            || 0,
        )
    }

    /// At 0x620EA8 (EBP is the update's frame: [ebp-0x14] the workshop, [ebp-0xCC] the cell, [ebp-0xE0] the id
    /// that was held): the split and on past the cell clear, or the game's pick-up through the trampoline.
    #[unsafe(naked)]
    pub extern "C" fn ws_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp - 0xe0]",
            "push dword ptr [ebp - 0xcc]",
            "push dword ptr [ebp - 0x14]",
            "call {f}",
            "add esp, 12",
            "test eax, eax",
            "jnz 2f",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            "2:",
            "popad",
            "popfd",
            "jmp dword ptr [{r}]",
            f = sym ws_split,
            t = sym WS_TRAMP,
            r = sym WS_AFTER_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
fn hook(ctx: &mut ModCtx) -> Result<(), String> {
    use detours::*;
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(RECORD), Ordering::Relaxed);
    SET_HELD_VA.store(ctx.va(SET_HELD), Ordering::Relaxed);
    BAR_REBUILD_VA.store(ctx.va(BAR_REBUILD), Ordering::Relaxed);
    BAR_SHOW_VA.store(ctx.va(BAR_SHOW), Ordering::Relaxed);
    WS_AFTER_VA.store(ctx.va(WS_AFTER), Ordering::Relaxed);
    // SAFETY: thiscall detour with the handler's signature; trampoline stored before the game runs.
    let t = unsafe { ctx.hook(BAR_CLICK, &PROLOGUE, bar_detour as *const () as usize)? };
    BAR_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack, and goes on either through the trampoline (the
    // replaced instructions) or past the cell clear, where the code reloads what it uses from the frame.
    let t = unsafe { ctx.hook(WS_PICKUP, &WS_PICKUP_OLD, ws_stub as *const () as usize)? };
    WS_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

/// Virtual key for a `modifier` setting.
fn modifier_key(name: &str) -> Option<i32> {
    match name.to_ascii_lowercase().as_str() {
        "shift" => Some(0x10),
        "ctrl" | "control" => Some(0x11),
        "alt" => Some(0x12),
        _ => None,
    }
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let name = ctx
        .settings()
        .get("modifier")
        .and_then(|v| v.as_str())
        .unwrap_or("shift")
        .to_string();
    let key = modifier_key(&name)
        .ok_or_else(|| format!("modifier = \"{name}\": use \"shift\", \"ctrl\" or \"alt\""))?;
    MODIFIER.store(key, Ordering::Relaxed);
    let charges = ctx.bool("split_charges");
    SPLIT_CHARGES.store(charges, Ordering::Relaxed);
    hook(ctx)?;
    ENABLED.store(true, Ordering::Relaxed);
    ctx.log(&format!(
        "{name} + click on a stack (item bar, workshop) picks up half{}",
        if charges {
            "; items counted by charges too"
        } else {
            ""
        }
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(c: u8, q: u8) -> Item {
        Item {
            id: 0xB4,
            charges: c,
            quantity: q,
            flags: 1 << 25,
        }
    }

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["modifier"].as_str(), Some("shift"));
        assert_eq!(t["split_charges"].as_bool(), Some(false));
        assert_eq!(modifier_key("shift"), Some(0x10));
        assert_eq!(modifier_key("Alt"), Some(0x12));
        assert_eq!(modifier_key("meta"), None);
    }

    #[test]
    fn quantity_split() {
        let (rest, pick) = split(item(12, 10), DEF_STACK_QTY, 0, false, None).unwrap();
        assert_eq!((rest.quantity, pick.quantity), (5, 5));
        assert_eq!((rest.charges, pick.charges), (12, 12));
        assert_eq!(pick.flags, 1 << 25);
        let (rest, pick) = split(item(1, 3), DEF_STACK_QTY, 0, false, None).unwrap();
        assert_eq!((rest.quantity, pick.quantity), (2, 1));
        assert!(split(item(1, 1), DEF_STACK_QTY, 0, false, None).is_none());
        // Not stackable by quantity: couldn't be merged back.
        assert!(split(item(1, 4), 0, 0, false, None).is_none());
    }

    #[test]
    fn charges_split() {
        let (rest, pick) = split(item(9, 1), 0, DEF_STACK_CHARGES, true, None).unwrap();
        assert_eq!((rest.charges, pick.charges), (5, 4));
        assert_eq!((rest.quantity, pick.quantity), (1, 1));
        assert!(split(item(1, 1), 0, DEF_STACK_CHARGES, true, None).is_none());
        // Off (the default): a charge-stacking item doesn't split.
        assert!(split(item(9, 1), 0, DEF_STACK_CHARGES, false, None).is_none());
        assert!(
            split(
                Item {
                    id: 0,
                    ..item(9, 1)
                },
                0,
                DEF_STACK_CHARGES,
                true,
                None
            )
            .is_none()
        );
    }

    #[test]
    fn charged_stack_split() {
        // Caduceus of Life 27/3 (charges/quantity): the picked one gets a fresh count, not a copy of 27.
        let (rest, pick) = split(item(27, 3), 0x0660, 0, false, Some(9)).unwrap();
        assert_eq!((rest.charges, rest.quantity), (27, 2));
        assert_eq!((pick.charges, pick.quantity), (9, 1));
        // Iron Rations (bit 15 too) split by quantity as well.
        let (rest, pick) = split(item(1, 17), 0x0260, DEF_STACK_CHARGES, false, Some(1)).unwrap();
        assert_eq!((rest.quantity, pick.quantity, pick.charges), (9, 8, 1));
        assert!(split(item(7, 1), 0x0660, 0, false, Some(9)).is_none());
        assert!(is_charged_stack(0x0660, 5, 0));
        assert!(is_charged_stack(0x0260, 0, 0));
        assert!(!is_charged_stack(0x32f0, 4, 0x20));
        assert!(!is_charged_stack(0x2262, 5, 0x20));
    }

    fn def(w0: u16, w20: u16, class: u8, attacks: u8, lo: u8, hi: u8) -> Vec<u8> {
        let mut d = vec![0u8; ITEM_DEF_SIZE as usize];
        d[..2].copy_from_slice(&w0.to_le_bytes());
        d[0x20..0x22].copy_from_slice(&w20.to_le_bytes());
        d[DEF_CLASS] = class;
        d[DEF_ATTACKS] = attacks;
        d[DEF_FRESH_MIN] = lo;
        d[DEF_FRESH_MAX] = hi;
        d
    }

    #[test]
    fn split_def_as_the_click() {
        use api::{Why, split_def};
        let never = |_, _| -> u8 { panic!("no fresh count for this kind") };
        // Arrows (ammunition: class 4, missile bit).
        let arrows = def(0x32f0, 0, 4, 0x20, 0, 0);
        let (rest, pick) = split_def(item(1, 25), &arrows, false, false, never).unwrap();
        assert_eq!((rest.quantity, pick.quantity), (13, 12));
        assert_eq!(
            split_def(item(1, 1), &arrows, false, false, never),
            Err(Why::Single)
        );
        // A scroll: doesn't stack in the game, does with more_stacks (plain).
        let scroll = def(0, 0, 6, 0, 0, 0);
        assert_eq!(
            split_def(item(1, 4), &scroll, false, false, never),
            Err(Why::NoStack)
        );
        let (rest, pick) = split_def(item(1, 4), &scroll, true, false, never).unwrap();
        assert_eq!((rest.quantity, pick.quantity), (2, 2));
        // A wand counted by charges: only with split_charges.
        let wand = def(0, DEF_STACK_CHARGES, 5, 0, 0, 0);
        assert_eq!(
            split_def(item(9, 1), &wand, false, false, never),
            Err(Why::ChargesOff)
        );
        let (rest, pick) = split_def(item(9, 1), &wand, false, true, never).unwrap();
        assert_eq!((rest.charges, pick.charges), (5, 4));
        assert_eq!(
            split_def(item(1, 1), &wand, false, true, never),
            Err(Why::Single)
        );
        // Caduceus of Life 27/3: the picked one gets the fresh count.
        let cad = def(0x0660, 0, 5, 0, 8, 12);
        let (rest, pick) = split_def(item(27, 3), &cad, false, false, |lo, hi| {
            assert_eq!((lo, hi), (8, 12));
            9
        })
        .unwrap();
        assert_eq!(
            (rest.charges, rest.quantity, pick.charges, pick.quantity),
            (27, 2, 9, 1)
        );
        assert_eq!(
            split_def(item(27, 1), &cad, false, true, never),
            Err(Why::Single)
        );
        // Iron Rations (bit 15 too) with one left: still a single, not a charge split.
        let rations = def(0x0260, DEF_STACK_CHARGES, 0, 0, 1, 1);
        assert_eq!(
            split_def(item(1, 1), &rations, false, true, never),
            Err(Why::Single)
        );
        assert_eq!(
            split_def(item(1, 2), &[0; 4], false, true, never),
            Err(Why::NoStack)
        );
    }
}
