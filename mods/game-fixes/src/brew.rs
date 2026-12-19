//! One of a stack is used where the game means one (`more_stacks`, PLAN 2.110, 2.116). Notes: docs/re/items.md
//! ("More items stack", "Who takes what from a stack").
//!
//! The game's recipes use up both items whole: the item bar's 0x599860 (thiscall: bar; the item dropped on,
//! the held item; `ret 8`) writes the product over the item dropped on (0x599A13) and clears the held one
//! (0x599A63); the workshop's MERGE 0x61D240 (thiscall: workshop; slot; `ret 4`) takes the held item off the
//! pointer into a local it then drops (0x61D60C: 0x56D630, thiscall: the exploring screen; out record), clears
//! the slot (0x61D61D) and makes the product in the slot. With herbs and reagents in stacks (`more_stacks`) that
//! would brew a whole stack into one product, so:
//! - the bar's clear of the held item takes one instead (quantity - 1; cleared at 0), and after the workshop's
//!   take off the pointer the rest of a stack goes back onto the pointer (0x56D5E0, thiscall: screen; item);
//! - at the entry of both routines, a stack dropped on (more than one, a plain item, a pair some recipe makes
//!   something of) is peeled: the rest goes into a free store slot and one stays for the recipe; after the
//!   routine, if that one is still there unchanged (no recipe made, a failed roll), the rest goes back. With no
//!   free store slot (two for the character screen's MERGE when the held item is a stack too: it puts the held
//!   rest back into the store) the routine is not run and answers "not merged" (logged): the bar then swaps the
//!   two items, as for any pair that makes nothing; the workshop leaves both where they are.
//!
//! The same two replacements serve three more places that clear a whole record where the game means one item
//! (s105, 2.116):
//! - the scripts' `GetMouse(flag)` 0x4D5840 (an NPC script taking "the X" the player hands over: herbs, a
//!   Moongate Crystal, a Large Bird Egg, rare fish, a Paragon, a bottle of milk ...; true gives it to the NPC,
//!   false destroys it) takes the held record with 0x56D630 at 0x4D587D: one goes, the rest back on the pointer;
//! - a trap's breakage roll 0x585EC0 (map traps through 0x586400: each party slot whose definition has word +0
//!   bit 12, fragile, can break) clears the slot at 0x5860D1: one of a stack breaks;
//! - the spell on a bones item (class `8`, 0x5BF290: raises the NPC whose bones they are) clears the held or
//!   picked record at 0x5BF79A: one set of bones is used.
//!
//! The recipes and the bones touch only items that `more_stacks` stacks. The script take and the trap are
//! outright fixes (s105): they also give one of the game's own quantity stacks (definition word +0 bit 9:
//! Iron Rations, cookies, berries; NPC35 ate a whole stack of rations as one meal), with or without
//! `more_stacks`. Of a stack of items that each hold charges the one taken is a fresh item (the stack stores
//! only its top item's count), as split-stack splits them.

/// An item record's fields (id, charges, quantity, flags).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Rec {
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

/// What to do before a recipe routine runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan {
    /// Leave everything to the game.
    Leave,
    /// Move the rest of the target stack (quantity - 1) to a free store slot.
    Peel,
    /// Don't run the routine: no room for the rest.
    NoRoom,
}

/// The decision for target `t` (the stack dropped on) and `held`: `plain` whether `more_stacks` stacks `t`,
/// `pair` whether the two make something, `free` the free store slots, `held_rest` whether the held item's rest
/// will need a slot too (the character screen's MERGE puts it back into the store).
pub fn plan(t: Rec, held: Rec, plain: bool, pair: bool, free: usize, held_rest: bool) -> Plan {
    if t.id == 0 || held.id == 0 || t.id == held.id || t.quantity < 2 || !plain || !pair {
        return Plan::Leave;
    }
    if free < 1 + usize::from(held_rest) {
        return Plan::NoRoom;
    }
    Plan::Peel
}

/// After the routine: whether the rest goes back onto the target (the one item is still there unchanged and the
/// rest still where it was put).
pub fn restore(before: Rec, target_now: Rec, rest_now: Rec) -> bool {
    target_now
        == Rec {
            quantity: 1,
            ..before
        }
        && rest_now
            == Rec {
                quantity: before.quantity - 1,
                ..before
            }
}

#[cfg(target_arch = "x86")]
pub use live::{install, install_outright};

#[cfg(target_arch = "x86")]
mod live {
    use crate::plain;
    use grim_runtime::{ModCtx, guard};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const BAR_RECIPE: u32 = 0x0059_9860;
    const WS_MERGE: u32 = 0x0061_D240;
    /// Both: `push ebp; mov ebp, esp; push -1`.
    const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
    /// `call 0x406082` (the record clear) on the bar's held item (ecx = [ebp+0xC]).
    const BAR_CLEAR_HELD: u32 = 0x0059_9A63;
    const BAR_CLEAR_HELD_OLD: [u8; 5] = [0xE8, 0x1A, 0xC6, 0xE6, 0xFF];
    const CLEAR_ITEM: u32 = 0x0040_6082;
    /// `call 0x4048A4` (thunk of 0x56D630, the take off the pointer; ecx = the exploring screen, push ebp-0xA0).
    const WS_TAKE_HELD: u32 = 0x0061_D60C;
    const WS_TAKE_HELD_OLD: [u8; 5] = [0xE8, 0x93, 0x72, 0xDE, 0xFF];
    const TAKE_HELD: u32 = 0x0040_48A4;
    /// The put on the pointer (thiscall: the exploring screen; item record, which it clears).
    const SET_HELD: u32 = 0x0056_D5E0;
    /// `GetMouse` 0x4D5840: `call 0x4048A4` (the take off the pointer; ecx = the exploring screen [0x6C36B8]).
    const SCRIPT_TAKE_HELD: u32 = 0x004D_587D;
    const SCRIPT_TAKE_HELD_OLD: [u8; 5] = [0xE8, 0x22, 0xF0, 0xF2, 0xFF];
    /// The trap breakage 0x585EC0: `call 0x406082` on the party slot (ecx = game + 0x48F0 + slot * 8).
    const TRAP_BREAK: u32 = 0x0058_60D1;
    const TRAP_BREAK_OLD: [u8; 5] = [0xE8, 0xAC, 0xFF, 0xE7, 0xFF];
    /// The bones spell 0x5BF290: `call 0x406082` on the bones record (ecx = [ebp-0x44], the pointer's or a slot).
    const BONES_USE: u32 = 0x005B_F79A;
    const BONES_USE_OLD: [u8; 5] = [0xE8, 0xE3, 0x68, 0xE4, 0xFF];
    /// The game object global; the party's 100 store records at +0x48F0.
    const GAME_PTR: u32 = 0x006C_34B0;
    const STORE: usize = 0x48F0;
    /// The workshop's item list (the party's store).
    const WS_LIST: usize = 0x74;

    static BAR_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static WS_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static CLEAR_VA: AtomicUsize = AtomicUsize::new(0);
    static TAKE_VA: AtomicUsize = AtomicUsize::new(0);
    static SET_HELD_VA: AtomicUsize = AtomicUsize::new(0);
    static GAME_VA: AtomicUsize = AtomicUsize::new(0);

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
    struct Item {
        id: u16,
        charges: u8,
        quantity: u8,
        flags: u32,
    }

    type ClearFn = unsafe extern "thiscall" fn(*mut Item);
    type HeldFn = unsafe extern "thiscall" fn(usize, *mut Item) -> u32;
    type BarFn = unsafe extern "thiscall" fn(usize, *mut Item, *mut Item) -> u32;
    type WsFn = unsafe extern "thiscall" fn(usize, u32) -> u32;

    fn store() -> Option<*mut Item> {
        // SAFETY: the game object's global.
        let game = unsafe { *(GAME_VA.load(Ordering::Relaxed) as *const usize) };
        (game != 0).then(|| (game + STORE) as *mut Item)
    }

    fn def(id: u16) -> Option<&'static [u8]> {
        let p = crate::item_def(id);
        // SAFETY: a 0x72-byte definition record from the game's lookup.
        (!p.is_null()).then(|| unsafe { std::slice::from_raw_parts(p, 0x72) })
    }

    /// The peeled stack: the record dropped on, what it held, the store slot holding the rest.
    struct Peel {
        target: *mut Item,
        before: Item,
        rest: *mut Item,
    }

    enum Pre {
        None,
        Peeled(Peel),
        NoRoom,
    }

    fn rec(i: Item) -> super::Rec {
        super::Rec {
            id: i.id,
            charges: i.charges,
            quantity: i.quantity,
            flags: i.flags,
        }
    }

    /// Before a recipe: peel the stack `target` if `held` and it make something together (`held_rest`: the
    /// held item's rest needs a store slot afterwards too).
    fn peel(target: *mut Item, held: Item, held_rest: bool) -> Pre {
        if target.is_null() || !plain::on() {
            return Pre::None;
        }
        // SAFETY: a record the game passes (a store slot).
        let t = unsafe { *target };
        let pair = || match (def(t.id), def(held.id)) {
            (Some(dt), Some(dh)) => plain::recipe_pair(t.id, dt, held.id, dh),
            _ => false,
        };
        let Some(s) = store() else {
            return Pre::None;
        };
        // SAFETY: the party's 100 store records.
        let free: Vec<*mut Item> = (0..100)
            .map(|i| unsafe { s.add(i) })
            .filter(|&p| p != target && unsafe { (*p).id } == 0)
            .collect();
        let held_rest = held_rest && held.quantity > 1 && plain::is_plain(held.id);
        let plain_t = t.id != 0 && plain::is_plain(t.id);
        match super::plan(
            rec(t),
            rec(held),
            plain_t,
            plain_t && pair(),
            free.len(),
            held_rest,
        ) {
            super::Plan::Leave => Pre::None,
            super::Plan::NoRoom => Pre::NoRoom,
            super::Plan::Peel => {
                // Not the last free slot when the held rest needs one (the character screen gives it the slot
                // it came from, the first free one).
                let rest = if held_rest {
                    free[free.len() - 1]
                } else {
                    free[0]
                };
                // SAFETY: two distinct store records.
                unsafe {
                    *rest = Item {
                        quantity: t.quantity - 1,
                        ..t
                    };
                    (*target).quantity = 1;
                }
                Pre::Peeled(Peel {
                    target,
                    before: t,
                    rest,
                })
            }
        }
    }

    /// After the recipe: the rest goes back if the one item is still there.
    fn unpeel(p: Peel) {
        // SAFETY: the records peel() wrote.
        unsafe {
            if super::restore(rec(p.before), rec(*p.target), rec(*p.rest)) {
                (*p.target).quantity = p.before.quantity;
                *p.rest = Item::default();
            } else {
                grim_runtime::log(&format!(
                    "{}: a recipe took one item {} of {}",
                    crate::ID,
                    p.before.id,
                    p.before.quantity
                ));
            }
        }
    }

    fn no_room(id: u16) {
        grim_runtime::log(&format!(
            "{}: recipe with a stack (item {id}; 0 = the workshop's slot) not run: no free slot for the rest",
            crate::ID
        ));
    }

    unsafe extern "thiscall" fn bar_detour(this: usize, target: *mut Item, held: *mut Item) -> u32 {
        let orig: BarFn = unsafe { std::mem::transmute(BAR_TRAMP.load(Ordering::Relaxed)) };
        let pre = guard::call_or(
            crate::ID,
            || {
                // SAFETY: the held record the game passes.
                let h = if held.is_null() {
                    Item::default()
                } else {
                    unsafe { *held }
                };
                peel(target, h, false)
            },
            || Pre::None,
        );
        match pre {
            Pre::NoRoom => {
                // SAFETY: as above.
                no_room(unsafe { (*target).id });
                0
            }
            Pre::None => unsafe { orig(this, target, held) },
            Pre::Peeled(p) => {
                let r = unsafe { orig(this, target, held) };
                guard::call_or(crate::ID, || unpeel(p), || ());
                r
            }
        }
    }

    unsafe extern "thiscall" fn ws_detour(ws: usize, slot: u32) -> u32 {
        let orig: WsFn = unsafe { std::mem::transmute(WS_TRAMP.load(Ordering::Relaxed)) };
        let pre = guard::call_or(
            crate::ID,
            || {
                if ws == 0 || slot >= 100 {
                    return Pre::None;
                }
                // SAFETY: the workshop object's item list pointer and its pointer-held item, as 0x61D240 reads
                // them (+0xDC the exploring screen, its held item at +0x28).
                unsafe {
                    let list = *((ws + WS_LIST) as *const usize);
                    let screen = *((ws + 0xDC) as *const usize);
                    if list == 0 || screen == 0 {
                        return Pre::None;
                    }
                    let held = *((screen + 0x28) as *const Item);
                    peel((list as *mut Item).add(slot as usize), held, true)
                }
            },
            || Pre::None,
        );
        match pre {
            Pre::NoRoom => {
                no_room(0);
                0
            }
            Pre::None => unsafe { orig(ws, slot) },
            Pre::Peeled(p) => {
                let r = unsafe { orig(ws, slot) };
                guard::call_or(crate::ID, || unpeel(p), || ());
                r
            }
        }
    }

    /// Definition word +0: bit 9 stacks by quantity, bit 6 used up at 0 charges (the next item of the stack then
    /// gets a fresh count); byte +6 4 = ammunition, +0x2D bit 5 missile ammunition; +0x65 a fresh item's charges.
    const DEF_STACK_QTY: u16 = 1 << 9;
    const DEF_USED_UP: u16 = 1 << 6;

    fn def_w0(id: u16) -> u16 {
        def(id).map_or(0, |d| u16::from_le_bytes([d[0], d[1]]))
    }

    /// Whether one of `it` may be taken instead of the record: a stack of two or more that `more_stacks` stacks,
    /// or (`native`) one the game itself counts by quantity (definition word +0 bit 9: rations, cookies, berries).
    fn one_of(it: &Item, native: bool) -> bool {
        it.quantity > 1 && (plain::is_plain(it.id) || native && def_w0(it.id) & DEF_STACK_QTY != 0)
    }

    /// The charges of the one item taken off `it`: a stack of items that each hold charges (bits 6 and 9, not
    /// ammunition) stores only its top item's count and the others are fresh, so the one taken is a fresh one
    /// (the definition's lowest count); otherwise the record's charges.
    fn taken_charges(it: &Item) -> u8 {
        match def(it.id) {
            Some(d) => {
                let w0 = u16::from_le_bytes([d[0], d[1]]);
                let charged = w0 & DEF_STACK_QTY != 0
                    && w0 & DEF_USED_UP != 0
                    && d[6] != 4
                    && d[0x2D] & (1 << 5) == 0;
                if charged { d[0x65] } else { it.charges }
            }
            None => it.charges,
        }
    }

    /// In place of a record clear: one of a stack ([`one_of`]) is used, the rest stays; anything else is cleared
    /// as the game does.
    fn take_one_of(rec: *mut Item, native: bool) {
        let one = guard::call_or(
            crate::ID,
            || {
                if rec.is_null() {
                    return false;
                }
                // SAFETY: the record the game was about to clear.
                let it = unsafe { &mut *rec };
                if one_of(it, native) {
                    it.quantity -= 1;
                    grim_runtime::log(&format!(
                        "{}: one of a stack used (item {}, {} left)",
                        crate::ID,
                        it.id,
                        it.quantity
                    ));
                    true
                } else {
                    false
                }
            },
            || false,
        );
        if !one {
            let clear: ClearFn = unsafe { std::mem::transmute(CLEAR_VA.load(Ordering::Relaxed)) };
            // SAFETY: the game's own call, as it was.
            unsafe { clear(rec) };
        }
    }

    /// In place of a take off the pointer: the held item is taken as before; of a stack ([`one_of`]) only one
    /// goes, the rest back onto the pointer.
    fn take_held_of(screen: usize, out: *mut Item, native: bool) -> u32 {
        let take: HeldFn = unsafe { std::mem::transmute(TAKE_VA.load(Ordering::Relaxed)) };
        // SAFETY: the game's own call, as it was.
        let r = unsafe { take(screen, out) };
        guard::call_or(
            crate::ID,
            || {
                if out.is_null() || screen == 0 {
                    return;
                }
                // SAFETY: the record the game just filled; the screen's held item (+0x28) is now empty.
                let it = unsafe { *out };
                if one_of(&it, native) {
                    let mut rest = Item {
                        quantity: it.quantity - 1,
                        ..it
                    };
                    // SAFETY: the out record keeps one; the rest goes on the pointer.
                    unsafe {
                        (*out).quantity = 1;
                        (*out).charges = taken_charges(&it);
                        let set: HeldFn = std::mem::transmute(SET_HELD_VA.load(Ordering::Relaxed));
                        set(screen, &mut rest);
                    }
                    grim_runtime::log(&format!(
                        "{}: one of a held stack taken (item {}, {} back on the pointer)",
                        crate::ID,
                        it.id,
                        it.quantity - 1
                    ));
                }
            },
            || (),
        );
        r
    }

    /// The recipes' and the bones' clear: `more_stacks` stacks only.
    unsafe extern "thiscall" fn take_one(rec: *mut Item) {
        take_one_of(rec, false)
    }

    /// The workshop's take: `more_stacks` stacks only.
    unsafe extern "thiscall" fn take_held(screen: usize, out: *mut Item) -> u32 {
        take_held_of(screen, out, false)
    }

    /// The trap breakage: the game's own quantity stacks too (outright).
    unsafe extern "thiscall" fn take_one_any(rec: *mut Item) {
        take_one_of(rec, true)
    }

    /// `GetMouse`: the game's own quantity stacks too (outright).
    unsafe extern "thiscall" fn take_held_any(screen: usize, out: *mut Item) -> u32 {
        take_held_of(screen, out, true)
    }

    fn store_vas(ctx: &mut ModCtx) {
        CLEAR_VA.store(ctx.va(CLEAR_ITEM), Ordering::Relaxed);
        TAKE_VA.store(ctx.va(TAKE_HELD), Ordering::Relaxed);
        SET_HELD_VA.store(ctx.va(SET_HELD), Ordering::Relaxed);
        GAME_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    }

    /// Always on (a plain game bug, PLAN 2.116): a script's `GetMouse` and a trap's breakage take one of a stack,
    /// the game's own quantity stacks and (with `more_stacks`) the ones it adds.
    pub fn install_outright(ctx: &mut ModCtx) -> Result<(), String> {
        store_vas(ctx);
        call_to(
            ctx,
            SCRIPT_TAKE_HELD,
            &SCRIPT_TAKE_HELD_OLD,
            take_held_any as *const () as usize,
        )?;
        call_to(
            ctx,
            TRAP_BREAK,
            &TRAP_BREAK_OLD,
            take_one_any as *const () as usize,
        )?;
        ctx.log("a script taking a held item and a trap's breakage take one of a stack");
        Ok(())
    }

    fn call_to(ctx: &mut ModCtx, at: u32, old: &[u8; 5], to: usize) -> Result<(), String> {
        let site = ctx.va(at) as u32;
        let mut new = [0xE8, 0, 0, 0, 0];
        new[1..].copy_from_slice(&(to as u32).wrapping_sub(site.wrapping_add(5)).to_le_bytes());
        ctx.patch(at, old, &new)
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        store_vas(ctx);
        call_to(
            ctx,
            BAR_CLEAR_HELD,
            &BAR_CLEAR_HELD_OLD,
            take_one as *const () as usize,
        )?;
        call_to(
            ctx,
            WS_TAKE_HELD,
            &WS_TAKE_HELD_OLD,
            take_held as *const () as usize,
        )?;
        call_to(
            ctx,
            BONES_USE,
            &BONES_USE_OLD,
            take_one as *const () as usize,
        )?;
        // SAFETY: the detours have the routines' thiscall signatures; trampolines stored before the game runs.
        unsafe {
            let t = ctx.hook(BAR_RECIPE, &PROLOGUE, bar_detour as *const () as usize)?;
            BAR_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(WS_MERGE, &PROLOGUE, ws_detour as *const () as usize)?;
            WS_TRAMP.store(t, Ordering::Relaxed);
        }
        ctx.log("more_stacks: a recipe and raising bones take one of a stack");
        Ok(())
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_outright(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: u16, q: u8) -> Rec {
        Rec {
            id,
            charges: 1,
            quantity: q,
            flags: 1 << 25,
        }
    }

    #[test]
    fn plans() {
        // Amaranth 2 dropped on by Nightshade 3, a pair, slots free.
        assert_eq!(plan(r(33, 2), r(28, 3), true, true, 5, true), Plan::Peel);
        // One item, the same id, no recipe, not a more_stacks item, nothing held: the game's own.
        assert_eq!(plan(r(33, 1), r(28, 3), true, true, 5, true), Plan::Leave);
        assert_eq!(plan(r(33, 2), r(33, 3), true, true, 5, true), Plan::Leave);
        assert_eq!(plan(r(33, 2), r(28, 3), true, false, 5, true), Plan::Leave);
        assert_eq!(plan(r(33, 2), r(28, 3), false, true, 5, true), Plan::Leave);
        assert_eq!(
            plan(r(33, 2), Rec::default(), true, true, 5, true),
            Plan::Leave
        );
        // Room: one slot for the target's rest, a second when the held rest goes back into the store.
        assert_eq!(plan(r(33, 2), r(28, 3), true, true, 0, false), Plan::NoRoom);
        assert_eq!(plan(r(33, 2), r(28, 3), true, true, 1, false), Plan::Peel);
        assert_eq!(plan(r(33, 2), r(28, 3), true, true, 1, true), Plan::NoRoom);
        assert_eq!(plan(r(33, 2), r(28, 3), true, true, 2, true), Plan::Peel);
    }

    #[test]
    fn restores() {
        let before = r(33, 3);
        // Nothing made (no recipe, a failed roll): the one is still there, the rest goes back.
        assert!(restore(before, r(33, 1), r(33, 2)));
        // A product in its place, or the one gone: the rest stays where it was put.
        assert!(!restore(before, r(89, 1), r(33, 2)));
        assert!(!restore(before, Rec::default(), r(33, 2)));
        // The rest's slot changed meanwhile: leave both.
        assert!(!restore(before, r(33, 1), Rec::default()));
        assert!(!restore(
            before,
            Rec {
                flags: 0,
                ..r(33, 1)
            },
            r(33, 2)
        ));
    }
}
