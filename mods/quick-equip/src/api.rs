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

/// Sets the flags of the item in store slot `slot` (the character screen's junk and lock marks, PLAN 2.97/2.98,
/// copy flags bits 26 and 27: docs/re/item-marks.md). An empty slot is left alone.
pub fn set_store_flags(slot: usize, flags: u32) {
    if slot < STORE_SLOTS && store_get(slot).id != 0 {
        let mut it = store_get(slot);
        it.flags = flags;
        store_set(slot, it);
    }
}

/// The item `ch` wears at `place` (1..10), the whole record; empty when none.
#[cfg(target_arch = "x86")]
pub fn worn_thing(ch: usize, place: u8) -> Thing {
    if !present(ch) || place == 0 || place > logic::LOCATIONS {
        return Thing::default();
    }
    // SAFETY: the record's worn item at its place, 8 bytes.
    unsafe { worn_item(ch, place).read_unaligned() }.into()
}

#[cfg(not(target_arch = "x86"))]
pub fn worn_thing(_: usize, _: u8) -> Thing {
    Thing::default()
}

/// Sets the flags of the item `ch` wears at `place` (as [`set_store_flags`]).
#[cfg(target_arch = "x86")]
pub fn set_worn_flags(ch: usize, place: u8, flags: u32) {
    if worn_thing(ch, place).id != 0 {
        let p = worn_item(ch, place);
        // SAFETY: as in `worn_thing`; only the flags dword (+4) is written.
        unsafe { std::ptr::addr_of_mut!((*p).flags).write_unaligned(flags) };
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn set_worn_flags(_: usize, _: u8, _: u32) {}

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

// ---- LOOK, USE, ASSAY, DROP (the character screen's item buttons, PLAN 2.88) ----

/// An item button of the character screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAct {
    Look,
    Use,
    Assay,
    Drop,
    /// Carry the item out of the character screen on the game's pointer (PLAN 2.90); the screen does it with
    /// [`to_pointer`] once it has closed, not through [`item_act`].
    Take,
}

/// The first empty store slot.
pub fn empty_slot() -> Option<usize> {
    store_empty()
}

/// The game's stack merge 0x53F7D0 (thiscall: the item merged into, the other item, out word; `ret 8`), the one
/// the item bar's drop (0x599860) calls, on two of the party's store slots in place: `other` into `into`. It
/// compares the ids only; game-fixes' `charged_stacks` hook runs first when it is on. Some: the out word (1
/// quantities added, 2 charges added); None: nothing merged (another id, not stackable, `into` already full).
/// Callers check everything else (flags, quantities) first: the character screen's AUTO-STACK.
#[cfg(target_arch = "x86")]
pub fn stack_merge(into: usize, other: usize) -> Option<u32> {
    const MERGE: u32 = 0x0053_F7D0;
    if !ready() || into >= STORE_SLOTS || other >= STORE_SLOTS || into == other {
        return None;
    }
    type MergeFn = unsafe extern "thiscall" fn(*mut Item, *mut Item, *mut u32) -> u32;
    let mut out = 0u32;
    // SAFETY: two distinct item records of the party's store, as the bar passes its slot and the pointer item.
    let r = unsafe {
        std::mem::transmute::<usize, MergeFn>(grim_runtime::va(MERGE))(
            store_at(into),
            store_at(other),
            &mut out,
        )
    };
    (r & 0xFF != 0).then_some(out)
}

#[cfg(not(target_arch = "x86"))]
pub fn stack_merge(_: usize, _: usize) -> Option<u32> {
    None
}

/// game-fixes' `charged_stacks` is on: merging stacks of charged items (Caduceus, berries, rations) keeps every
/// use. Off, the game's merge loses uses there.
pub fn charged_stacks_kept() -> bool {
    grim_mod_game_fixes::charged_stacks_on()
}

/// Definition bits 6 and 9 and not ammunition: a stack of charged items (game-fixes `charged_stacks`).
pub fn is_charged_stack(w0: u16, class: u8, attacks: u8) -> bool {
    grim_mod_game_fixes::is_charged_stack(w0, class, attacks)
}

/// `charged_stacks` merges `other` (charges, quantity) into `into` itself, keeping every use (refill `lo..=hi`).
pub fn charged_merge_keeps_uses(into: (u8, u8), other: (u8, u8), lo: u8, hi: u8) -> bool {
    grim_mod_game_fixes::keeps_uses(into, other, lo, hi)
}

/// The store slot a DROP from a menu or the character screen is taking its item from, while the game's floor
/// drop runs (None: the player's own drop of what the pointer holds).
#[cfg(target_arch = "x86")]
pub fn drop_source() -> Option<usize> {
    let s = DROP_SLOT.load(Ordering::Relaxed);
    (s < STORE_SLOTS).then_some(s)
}

/// The party's item record in store slot `slot` written whole (UNDO of a drop puts the copy back as it was).
#[cfg(target_arch = "x86")]
pub fn set_store(slot: usize, t: Thing) {
    if slot < STORE_SLOTS {
        store_set(
            slot,
            Item {
                id: t.id,
                charges: t.charges,
                quantity: t.quantity,
                flags: t.flags,
            },
        );
    }
}

/// Rebuilds and shows the exploring screen's item bar (after the party's items changed).
#[cfg(target_arch = "x86")]
pub fn refresh_bar(screen: usize) {
    if screen != 0 {
        bar(screen);
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn refresh_bar(_: usize) {}

/// Puts the party's item of store slot `slot` on the game's pointer (the exploring screen's held item), as
/// picking it up from the bar does; the slot is left empty. False when something is held already.
#[cfg(target_arch = "x86")]
pub fn to_pointer(screen: usize, slot: usize) -> bool {
    if screen == 0 || slot >= STORE_SLOTS || held(screen).id != 0 {
        return false;
    }
    let it = store_get(slot);
    if it.id == 0 {
        return false;
    }
    store_set(slot, Item::default());
    set_held(screen, it);
    bar(screen);
    grim_runtime::log(&format!(
        "{ID}: {} carried out of the character screen",
        item_name(screen, it.id)
    ));
    true
}

#[cfg(not(target_arch = "x86"))]
pub fn to_pointer(_: usize, _: usize) -> bool {
    false
}

/// The item on the game's pointer (the exploring screen's held item, screen +0x28); id 0 when none.
#[cfg(target_arch = "x86")]
pub fn pointer(screen: usize) -> Thing {
    if screen == 0 {
        return Thing::default();
    }
    held(screen).into()
}

#[cfg(not(target_arch = "x86"))]
pub fn pointer(_: usize) -> Thing {
    Thing::default()
}

/// Takes the item on the game's pointer into the empty store slot `slot` through the game's take-off-the-pointer
/// 0x56D630 (which restores the normal pointer), as a click on an empty bar cell does (PLAN 2.109: the character
/// screen carries it from there). False when nothing is held or the slot is not empty.
#[cfg(target_arch = "x86")]
pub fn from_pointer(screen: usize, slot: usize) -> bool {
    if screen == 0 || slot >= STORE_SLOTS || held(screen).id == 0 || store_get(slot).id != 0 {
        return false;
    }
    let it = take_held(screen);
    if it.id == 0 {
        return false;
    }
    store_set(slot, it);
    bar(screen);
    grim_runtime::log(&format!(
        "{ID}: {} taken off the pointer into the character screen",
        item_name(screen, it.id)
    ));
    true
}

#[cfg(not(target_arch = "x86"))]
pub fn from_pointer(_: usize, _: usize) -> bool {
    false
}

/// The game's "[sub] IN NO SHAPE TO "[tag]"" for `ch` and the action's name, with the game's own call (which
/// also writes it to the exploring screen's box).
#[cfg(target_arch = "x86")]
fn no_shape(screen: usize, ch: usize, action: u32, tag: &str) -> String {
    type MsgFn = unsafe extern "thiscall" fn(usize, u32, u32);
    // SAFETY: the game's refusal, as the actions show it.
    unsafe { f::<MsgFn>(NO_SHAPE)(screen, action, ch as u32) };
    logic::fill(&text(GUI, T_NO_SHAPE), &name(ch), "").replace("[tag]", tag)
}

/// LOOK, USE, ASSAY or DROP of the party's item in store slot `slot` by `ch`, through the exploring screen's own
/// actions with the item on the pointer (the game's tests, windows, place events and texts); what is left goes
/// back to its slot; ASSAY as that action does it, its window at game pixel (`x`, `y`) until a click or key.
/// The game's windows run loops of their own, so the caller lets them show. Ok: a line to show (empty for
/// none); Err: a refusal.
#[cfg(target_arch = "x86")]
pub fn item_act(
    screen: usize,
    ch: usize,
    act: ItemAct,
    slot: usize,
    (x, y): (i32, i32),
) -> Result<String, String> {
    let it = store_get(slot);
    if slot >= STORE_SLOTS || it.id == 0 || !in_party(ch) || held(screen).id != 0 {
        return Err(String::new());
    }
    let iname = item_name(screen, it.id);
    let who = name(ch);
    let r = match act {
        ItemAct::Look if !can_act(ch, CAP_LOOK) => Err(no_shape(screen, ch, ACTION_LOOK, "LOOK")),
        ItemAct::Look => {
            with_held(screen, slot, || look(screen, ch, true));
            Ok(String::new())
        }
        ItemAct::Use if !can_act(ch, CAP_USE) => Err(no_shape(screen, ch, ACTION_USE, "USE")),
        ItemAct::Use => {
            with_held(screen, slot, || use_held(screen, ch));
            panels(screen);
            let now = store_get(slot);
            Ok(if now.id != it.id {
                format!("{who} used the {iname}; it is gone.")
            } else if now.charges != it.charges {
                format!("{who} used the {iname} ({} charges left).", now.charges)
            } else if now.quantity != it.quantity {
                format!("{who} used one {iname} ({} left).", now.quantity)
            } else {
                String::new()
            })
        }
        ItemAct::Assay if !can_act(ch, CAP_ASSAY) => {
            Err(no_shape(screen, ch, ACTION_ASSAY, "ASSAY"))
        }
        ItemAct::Assay => Ok(assay_item(screen, ch, store_at(slot), x, y)),
        ItemAct::Drop if drop_refused(it) => {
            sound(SOUND_CRITICAL);
            Err(text(GUI, T_CRITICAL))
        }
        ItemAct::Take => Err(String::new()),
        ItemAct::Drop => {
            drop_slot(screen, slot);
            if store_get(slot) == it {
                Ok(String::new())
            } else {
                bar(screen);
                Ok(format!("{iname} DROPPED"))
            }
        }
    };
    settle_input();
    grim_runtime::log(&format!(
        "{ID}: {act:?} {iname} by {who} on the character screen"
    ));
    r
}

/// LOOK, USE, ASSAY or DROP of the item `ch` wears at `place`. LOOK works on a copy on the pointer, ASSAY on the
/// worn record itself; DROP takes it off first (the game's take-off, its curse
/// refusal); USE is the game's from the party's items only, so it asks for the item to be taken off.
#[cfg(target_arch = "x86")]
pub fn worn_act(
    screen: usize,
    ch: usize,
    act: ItemAct,
    place: u8,
    at: (i32, i32),
) -> Result<String, String> {
    let id = worn_at(ch, place);
    if id == 0 || !in_party(ch) || held(screen).id != 0 {
        return Err(String::new());
    }
    let iname = item_name(screen, id);
    let who = name(ch);
    let r = match act {
        ItemAct::Use => Err(format!("Take the {iname} off to use it.")),
        ItemAct::Take => Err(String::new()),
        ItemAct::Drop => {
            let Some(slot) = store_empty() else {
                sound(SOUND_NO);
                return Err(logic::fill(&text(GUI, T_INVENTORY_FULL), &who, &iname));
            };
            take_off_to(screen, ch, place, Some(slot))?;
            return item_act(screen, ch, ItemAct::Drop, slot, at);
        }
        ItemAct::Look if !can_act(ch, CAP_LOOK) => Err(no_shape(screen, ch, ACTION_LOOK, "LOOK")),
        ItemAct::Assay if !can_act(ch, CAP_ASSAY) => {
            Err(no_shape(screen, ch, ACTION_ASSAY, "ASSAY"))
        }
        ItemAct::Assay => Ok(assay_item(screen, ch, worn_item(ch, place), at.0, at.1)),
        ItemAct::Look => {
            let w = worn_item(ch, place);
            // SAFETY: the worn record's item, read and written as 8 bytes.
            let before = unsafe { w.read_unaligned() };
            set_held(screen, before);
            look(screen, ch, true);
            let after = take_held(screen);
            if after.id == before.id {
                // SAFETY: as above; the copy comes back as LOOK left it.
                unsafe { w.write_unaligned(after) };
            }
            Ok(String::new())
        }
    };
    settle_input();
    grim_runtime::log(&format!(
        "{ID}: {act:?} worn {iname} by {who} on the character screen"
    ));
    r
}

#[cfg(not(target_arch = "x86"))]
pub fn item_act(_: usize, _: usize, _: ItemAct, _: usize, _: (i32, i32)) -> Result<String, String> {
    Err(String::new())
}

#[cfg(not(target_arch = "x86"))]
pub fn worn_act(_: usize, _: usize, _: ItemAct, _: u8, _: (i32, i32)) -> Result<String, String> {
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

// ---- ASSAY ALL (the character screen, PLAN 2.99) ----

/// The party's items whose copy is not identified (flags bit 25 clear, what the game's ASSAY tests): the store
/// slots in order, then what each member wears (places 1..10).
#[cfg(target_arch = "x86")]
fn unidentified_items() -> Vec<*mut Item> {
    let mut v = Vec::new();
    if !ready() {
        return v;
    }
    let open = |p: *mut Item| {
        // SAFETY: a store record or a worn record's leading item, read as 8 bytes (worn ones are unaligned).
        let it = unsafe { p.read_unaligned() };
        it.id != 0 && it.flags >> 25 & 1 == 0
    };
    v.extend((0..STORE_SLOTS).map(store_at).filter(|&p| open(p)));
    for ch in (0..8).filter(|&ch| in_party(ch)) {
        for place in 1..=logic::LOCATIONS {
            if worn(ch, place) != 0 && open(worn_item(ch, place)) {
                v.push(worn_item(ch, place));
            }
        }
    }
    v
}

/// How many of the party's items (pack and worn) are not identified.
#[cfg(target_arch = "x86")]
pub fn unidentified() -> usize {
    unidentified_items().len()
}

#[cfg(not(target_arch = "x86"))]
pub fn unidentified() -> usize {
    0
}

/// ASSAY ALL by `ch`: the game's identify test 0x58F710 (thiscall: screen; item, record, 0 — what the
/// exploring ASSAY 0x58FEA0 passes) on every item [`unidentified`] counts, in turn, with no ASSAY ITEM window
/// (the game opens it after a success only to show the item; the screen's grid shows the new names). The test
/// has no roll: Assaying (+8 for the item's skill) + the party's Identify value against the definition's +0x19,
/// or free for a known type, the character's own item or Magic Moth (docs/re/skills.md); each success teaches
/// Assaying a point, sets the type bit (later copies of it follow) and uses up a plain Identify, as one ASSAY
/// at a time would. Refused, as the game's ASSAY, when the character can't (capability 8). One sound at the
/// end: 0x41 if anything was identified, else the game's failure sound. Ok: (identified names, tried).
#[cfg(target_arch = "x86")]
pub fn assay_all(screen: usize, ch: usize) -> Result<(Vec<String>, usize), String> {
    if screen == 0 || !in_party(ch) || held(screen).id != 0 {
        return Err(String::new());
    }
    if !can_act(ch, CAP_ASSAY) {
        return Err(no_shape(screen, ch, ACTION_ASSAY, "ASSAY"));
    }
    type IdFn = unsafe extern "thiscall" fn(usize, *mut Item, usize, u32) -> u32;
    let items = unidentified_items();
    let mut done = Vec::new();
    for &p in &items {
        // SAFETY: the exploring screen, a live item record of the party and the character's record, the
        // arguments 0x58FEA0 passes; the routine writes only the copy's flags, the party's type bits, the
        // Identify effect, the journal and the character's Assaying.
        let ok = unsafe { f::<IdFn>(0x0058_F710)(screen, p, record(ch), 0) } & 0xFF == 1;
        if ok {
            // SAFETY: as above.
            done.push(item_name(screen, unsafe { p.read_unaligned() }.id));
        }
    }
    if !items.is_empty() {
        sound(if done.is_empty() { SOUND_NO } else { 0x41 });
    }
    if !done.is_empty() {
        bar(screen);
    }
    settle_input();
    grim_runtime::log(&format!(
        "{ID}: ASSAY ALL by {}: {} of {} identified ({})",
        name(ch),
        done.len(),
        items.len(),
        done.join(", ")
    ));
    Ok((done, items.len()))
}

#[cfg(not(target_arch = "x86"))]
pub fn assay_all(_: usize, _: usize) -> Result<(Vec<String>, usize), String> {
    Err(String::new())
}
