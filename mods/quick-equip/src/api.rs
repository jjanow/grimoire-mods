//! What the character screen (mod `character`, PLAN 2.84) uses: reads of the party's records and items, and
//! moves that go through the game's own routines (its equip check, equip, take-off, curses, the spell some items
//! cast when put on, the hands, the two-handed rule of game-fixes). Every move answers with the line the screen
//! shows: the game's own texts (`@GENERAL`, `@GUI`), as its equipment screen and the workshop say them.
//!
//! These work whatever quick-equip's own settings are; only the party block must be there.

use super::*;

/// An item record (8 bytes): id, charges, quantity, flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Thing {
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

impl From<Item> for Thing {
    fn from(i: Item) -> Thing {
        Thing {
            id: i.id,
            charges: i.charges,
            quantity: i.quantity,
            flags: i.flags,
        }
    }
}

/// The party block is there (a game is loaded).
pub fn ready() -> bool {
    party() != 0
}

/// Member `ch` (0..7) is in the party.
pub fn present(ch: usize) -> bool {
    ch < 8 && in_party(ch)
}

/// The character's name as the record holds it.
pub fn char_name(ch: usize) -> String {
    plain_name(ch)
}

/// The character's record (for reads the screen makes itself).
pub fn record_of(ch: usize) -> usize {
    record(ch)
}

/// The item id worn at `place` (1 Head .. 10 Quill), 0 for none.
pub fn worn_at(ch: usize, place: u8) -> u16 {
    if place == 0 || place > logic::LOCATIONS {
        return 0;
    }
    worn(ch, place)
}

/// The party's item in store slot `slot` (0..99).
pub fn store(slot: usize) -> Thing {
    if slot >= STORE_SLOTS {
        return Thing::default();
    }
    store_get(slot).into()
}

pub const SLOTS: usize = STORE_SLOTS;

/// Swaps two store slots (a move within the party's items; an empty slot takes the item).
pub fn swap_store(a: usize, b: usize) {
    if a < STORE_SLOTS && b < STORE_SLOTS && a != b {
        let (x, y) = (store_get(a), store_get(b));
        store_set(a, y);
        store_set(b, x);
    }
}

/// An item's definition fields (None for no item or an unknown id).
#[cfg(target_arch = "x86")]
pub fn definition(id: u16) -> Option<Def> {
    def(id)
}

#[cfg(not(target_arch = "x86"))]
pub fn definition(_: u16) -> Option<Def> {
    None
}

/// The item's name as the game shows it (the unidentified form for an unknown type). `screen`: the exploring
/// screen.
#[cfg(target_arch = "x86")]
pub fn label(screen: usize, id: u16) -> String {
    if id == 0 {
        String::new()
    } else {
        item_name(screen, id)
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn label(_: usize, id: u16) -> String {
    format!("#{id}")
}

/// A text of the game's (group, id): `@GENERAL` is 1, `@GUI` 0x20; others by their code number.
#[cfg(target_arch = "x86")]
pub fn game_text(group: u32, id: u32) -> String {
    text(group, id)
}

#[cfg(not(target_arch = "x86"))]
pub fn game_text(_: u32, _: u32) -> String {
    String::new()
}

/// Whether `ch` may wear item `id` (the game's check, with game-fixes' two-handed rule).
pub fn may_wear(ch: usize, id: u16) -> bool {
    can_wear(ch, id)
}

/// Puts the item of store slot `slot` on `ch`. Ok: the line to show (empty when nothing worth saying); Err: the
/// refusal, in the game's words. What was worn there goes back into the slot (or the first empty one).
#[cfg(target_arch = "x86")]
pub fn put_on(screen: usize, ch: usize, slot: usize) -> Result<String, String> {
    let it = store_get(slot);
    if it.id == 0 || !in_party(ch) {
        return Err(String::new());
    }
    let iname = item_name(screen, it.id);
    let who = name(ch);
    if !def(it.id).is_some_and(|d| d.wearable()) {
        sound(SOUND_NO);
        return Err(logic::fill(&general(T_NOT_WEARABLE), &who, &iname));
    }
    if !can_equip(ch, it.id) {
        sound(SOUND_NO);
        let (g, t, itm) = refused(screen, ch, it.id, &iname);
        return Err(logic::fill(&text(g, t), &who, &itm));
    }
    store_set(slot, Item::default());
    let msg = match equip(screen, ch, it) {
        Equipped::On { old, cursed } => {
            if let Some(o) = old {
                put_back(slot, o);
            }
            if cursed {
                logic::fill(&general(T_CURSED), &who, &iname)
            } else {
                String::new()
            }
        }
        Equipped::UsedUp => String::new(),
    };
    panel_hands(screen, ch);
    bar(screen);
    grim_runtime::log(&format!(
        "{ID}: {who} put on {iname} on the character screen"
    ));
    Ok(msg)
}

/// Takes the item at `place` off `ch` into store slot `to` (if empty) or the first empty slot.
#[cfg(target_arch = "x86")]
pub fn take_off_to(
    screen: usize,
    ch: usize,
    place: u8,
    to: Option<usize>,
) -> Result<String, String> {
    let id = worn_at(ch, place);
    if id == 0 || !in_party(ch) {
        return Err(String::new());
    }
    let iname = item_name(screen, id);
    let who = name(ch);
    let slot = match to {
        Some(s) if s < STORE_SLOTS && store_get(s).id == 0 => s,
        _ => match store_empty() {
            Some(s) => s,
            None => {
                sound(SOUND_NO);
                return Err(logic::fill(&text(GUI, T_INVENTORY_FULL), &who, &iname));
            }
        },
    };
    match take_off(ch, place) {
        Some(it) => {
            store_set(slot, it);
            panel_hands(screen, ch);
            panels(screen);
            bar(screen);
            grim_runtime::log(&format!(
                "{ID}: {who} took off {iname} on the character screen"
            ));
            Ok(String::new())
        }
        None => {
            sound(SOUND_NO);
            Err(logic::fill(&general(T_CURSED), &who, &iname))
        }
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn put_on(_: usize, _: usize, _: usize) -> Result<String, String> {
    Err(String::new())
}

#[cfg(not(target_arch = "x86"))]
pub fn take_off_to(_: usize, _: usize, _: u8, _: Option<usize>) -> Result<String, String> {
    Err(String::new())
}

// ---- the workshop's crafts (the character screen's Workshop tab) ----

/// The item definition's raw 0x72 bytes (craft flags, merge recipes), None for no item.
#[cfg(target_arch = "x86")]
pub fn definition_bytes(id: u16) -> Option<Vec<u8>> {
    if id == 0 {
        return None;
    }
    type DefFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the data pack's record lookup for item definitions (type 0x13, 0x72 bytes each).
    let p = unsafe {
        std::mem::transmute::<usize, DefFn>(grim_runtime::va(ITEM_DEF))(
            0x13,
            0,
            0x72,
            u32::from(id),
        )
    };
    if p.is_null() {
        return None;
    }
    // SAFETY: a 0x72-byte definition record.
    Some(unsafe { std::slice::from_raw_parts(p, 0x72) }.to_vec())
}

#[cfg(not(target_arch = "x86"))]
pub fn definition_bytes(_: u16) -> Option<Vec<u8>> {
    None
}

/// The workshop station where the party stands: 0 none, 1 forge, 2 hearth, 3 shrine, 4 alchemy bench or
/// cauldron (`screen`: the exploring screen).
#[cfg(target_arch = "x86")]
pub fn station(screen: usize) -> u8 {
    crate::craft::station(screen)
}

#[cfg(not(target_arch = "x86"))]
pub fn station(_: usize) -> u8 {
    0
}

/// The game lets `ch` MERGE (capability 0x1C: awake and able).
#[cfg(target_arch = "x86")]
pub fn may_merge(ch: usize) -> bool {
    crate::craft::capable(ch, crate::craft::CAP_MERGE)
}

#[cfg(not(target_arch = "x86"))]
pub fn may_merge(_: usize) -> bool {
    false
}

/// Craft `k` (1 FORGE, 2 SHARPEN, 3 POISON, 4 ENCHANT) by `ch` on store slot `slot`, through the game's routine
/// at the party's station. Ok: done; Err: the game's refusal (empty if it said nothing).
#[cfg(target_arch = "x86")]
pub fn craft(screen: usize, ch: usize, k: u8, slot: usize) -> Result<String, String> {
    let before = store_get(slot);
    let r = crate::craft::craft(screen, ch, k, slot);
    if r.is_ok() {
        panels(screen);
        grim_runtime::log(&format!(
            "{ID}: {} craft {k} on {} (flags {:08x} -> {:08x}) on the character screen",
            name(ch),
            item_name(screen, before.id),
            before.flags,
            store_get(slot).flags
        ));
    }
    r
}

#[cfg(not(target_arch = "x86"))]
pub fn craft(_: usize, _: usize, _: u8, _: usize) -> Result<String, String> {
    Err(String::new())
}

/// MERGE by `ch`: slot `a` into slot `b`, the game's routine (stack, recipe, roll, its line).
#[cfg(target_arch = "x86")]
pub fn merge(screen: usize, ch: usize, a: usize, b: usize) -> Result<String, String> {
    let r = crate::craft::merge(screen, ch, a, b);
    bar(screen);
    grim_runtime::log(&format!(
        "{ID}: {} merge slot {a} into {b}: {:?} on the character screen",
        name(ch),
        r
    ));
    r
}

#[cfg(not(target_arch = "x86"))]
pub fn merge(_: usize, _: usize, _: usize, _: usize) -> Result<String, String> {
    Err(String::new())
}

/// The workshop text box's setter (0x6145C0, thiscall: box, GString) was called: true if the box is the craft
/// calls' stand-in (the text is kept for their answer; the game's setter must not run).
#[cfg(target_arch = "x86")]
pub fn craft_line(this: usize, gstr: usize) -> bool {
    crate::craft::line_set(this, gstr)
}

#[cfg(not(target_arch = "x86"))]
pub fn craft_line(_: usize, _: usize) -> bool {
    false
}
