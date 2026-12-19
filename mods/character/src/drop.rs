//! Drops (PLAN 2.103): a yes / no box before a valuable item goes on the floor, and UNDO (Ctrl+Z) of the last
//! drop. Notes: docs/re/item-marks.md "Drops: the floor's records, the confirm and UNDO".
//!
//! Every drop (the floor button, quick-equip's menu DROP, the character screen's DROP) is the game's floor drop
//! 0x599E90, hooked in `marks.rs` (its lock refusal first). The floor keeps an item as a 12-byte map record
//! (kind 10, tag 0x21: id, quantity and charges only), appended to the end of the square's list; the game's
//! own pick-up (the floor button empty-handed) takes the first one and builds new flags (0x5711B0: identified
//! from the party's known types, critical from the type, owner from the area), so the copy's own flags
//! (enchantments, sharpening, identified, the junk and lock marks) don't survive a drop and pick-up. UNDO
//! keeps the dropped copy whole: it takes that very record off the square (the game's removal 0x5602F0, as its
//! pick-up does) and puts the copy back as it was, into the slot it came from when that is still empty.
//!
//! UNDO lasts while the party stands on that square: a step (another cell), another area or map, a fight, a
//! save or a load clears it, and so does the record going (picked up by the floor button meanwhile).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use crate::marks::is_junk;

/// Copy flags bit 24: critical (a quest item).
const CRITICAL: u32 = 1 << 24;
/// Copy flags bit 25: this copy identified.
const IDENTIFIED: u32 = 1 << 25;
/// Copy flags bits 11..19 (sharpen, forge, poison) and 23 (enchanted): docs/re/item-stats.md.
const ENCHANTS: u32 = 0x000F_F800 | 1 << 23;
/// What a floor record doesn't keep and the game's pick-up doesn't rebuild: enchantments and the junk and lock
/// marks (bits 26, 27). game-fixes' floor fix (2.108) keeps them.
const KEPT_ONLY_BY_UNDO: u32 = ENCHANTS | 0x0C00_0000;
/// Definition word +0 bit 1: *MAGICAL*.
const DEF_MAGICAL: u16 = 1 << 1;

/// Why a drop of this item asks first (the box's second line), or None. `value`: the definition's base value
/// (+0x1E); `threshold`: `drop_confirm_value` (0: value alone never asks). Junk-marked items never ask.
pub fn reason(
    flags: u32,
    def_w0: u16,
    value: u16,
    quantity: u8,
    critical_type: bool,
    threshold: u32,
) -> Option<String> {
    if is_junk(flags) {
        return None;
    }
    let worth = u32::from(value) * u32::from(quantity.max(1));
    Some(if flags & CRITICAL != 0 || critical_type {
        "IT IS A QUEST ITEM.".to_string()
    } else if flags & ENCHANTS != 0 {
        "IT IS ENCHANTED.".to_string()
    } else if flags & IDENTIFIED == 0 {
        "IT IS NOT IDENTIFIED.".to_string()
    } else if def_w0 & DEF_MAGICAL != 0 {
        "IT IS MAGICAL.".to_string()
    } else if threshold > 0 && worth >= threshold {
        format!("IT IS WORTH {worth} GOLD.")
    } else {
        return None;
    })
}

/// A floor record (12 bytes) holds this item: kind 10, tag 0x21, the id, quantity and charges.
pub fn record_holds(rec: &[u8; 12], id: u16, charges: u8, quantity: u8) -> bool {
    rec[0] == 10
        && rec[7] & 0x7F == 0x21
        && u16::from_le_bytes([rec[3], rec[4]]) == id
        && rec[5] == quantity
        && rec[6] == charges
}

/// Where the party stands: cell (y·180 + x), area, the map's object list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub cell: i16,
    pub area: u8,
    pub list: usize,
}

/// The last drop UNDO can take back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Last {
    pub at: Spot,
    /// The floor record's index in the map's list.
    pub index: u16,
    /// The copy as it was dropped (id, charges, quantity, flags).
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
    /// The store slot it came from (a menu or screen DROP), if known.
    pub slot: Option<usize>,
}

/// UNDO is still there: same spot, no fight.
pub fn holds(last: &Last, now: Spot, fight: bool) -> bool {
    !fight && last.at == now
}

/// Where UNDO puts the item back: its own slot if still empty, else the first empty one (`empty`: the 100
/// slots' emptiness).
pub fn back_slot(from: Option<usize>, empty: &[bool]) -> Option<usize> {
    from.filter(|&s| empty.get(s).copied().unwrap_or(false))
        .or_else(|| empty.iter().position(|&e| e))
}

#[cfg(target_arch = "x86")]
pub use imp::*;

#[cfg(target_arch = "x86")]
mod imp {
    use super::*;
    use grim_mod_quick_equip::api;
    use grim_runtime::{ModCtx, guard};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    const ID: &str = "character";

    const SCR_HELD: usize = 0x28;
    /// The exploring screen's map object list: +0 the cells' first records (short each), +4 the records (12
    /// bytes; +8 previous, +10 next, a negative previous = the head of cell −n).
    const SCR_LIST: usize = 0x1F2;
    const CELL: usize = 0xA37F;
    const AREA: usize = 0xA387;
    const COMBAT: usize = 0x4C10;
    /// Options: CRITICAL ITEM LOCK (1 = NONE).
    const CRIT_LOCK: u32 = 0x006C_34E4;
    /// A record off its cell's list (thiscall: list, index; `ret 4`), as the floor pick-up does.
    const LIST_REMOVE: u32 = 0x0056_02F0;
    /// The floor button's refresh (thiscall: screen).
    const FLOOR_REFRESH: u32 = 0x0058_ABB0;
    /// Save 0x58D220 (thiscall screen, two arguments; `ret 8`), load 0x58DA30 (thiscall screen, file; `ret 4`):
    /// `push ebp; mov ebp, esp; push -1`.
    const SAVE: u32 = 0x0058_D220;
    const LOAD: u32 = 0x0058_DA30;
    const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
    /// The fight routine 0x5C4FF0 (thiscall: game object, five arguments; `ret 0x14`; docs/re/combat-timing.md),
    /// same prologue: a fight clears UNDO when it starts, whether or not an exploring pass sees it.
    const FIGHT: u32 = 0x005C_4FF0;

    pub static CONFIRM: AtomicBool = AtomicBool::new(true);
    pub static UNDO: AtomicBool = AtomicBool::new(true);
    pub static THRESHOLD: AtomicU32 = AtomicU32::new(100);
    static LAST: Mutex<Option<Last>> = Mutex::new(None);
    static SAVE_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static LOAD_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static FIGHT_TRAMP: AtomicUsize = AtomicUsize::new(0);

    type DropFn = unsafe extern "thiscall" fn(usize);
    type RemoveFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type SaveFn = unsafe extern "thiscall" fn(usize, u32, u32) -> u64;
    type LoadFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
    type FightFn = unsafe extern "thiscall" fn(usize, u32, u32, u32, u32, u32) -> u64;

    fn f<T: Copy>(addr: u32) -> T {
        let va = grim_runtime::va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&va) }
    }

    fn read<T: Copy>(addr: usize) -> T {
        // SAFETY: callers pass live game addresses.
        unsafe { (addr as *const T).read_unaligned() }
    }

    fn party() -> usize {
        read(grim_runtime::va(grim_runtime::addr::PARTY_PTR))
    }

    fn spot(screen: usize) -> Option<Spot> {
        let p = party();
        if p == 0 || screen == 0 {
            return None;
        }
        Some(Spot {
            cell: read(p + CELL),
            area: read(p + AREA),
            list: read(screen + SCR_LIST),
        })
    }

    fn fight() -> bool {
        let p = party();
        p == 0 || read::<i16>(p + COMBAT) != 0
    }

    fn record(list: usize, index: u16) -> [u8; 12] {
        read(read::<usize>(list + 4) + usize::from(index) * 12)
    }

    /// The records on `cell`, first to last (the game's order: its pick-up takes the first). Index 0 is the
    /// list's "none" (0x55FCF0 stops at it; 0x560400 asks 0x5607D0 for a free record from index 1 on).
    fn cell_records(list: usize, cell: i16) -> Vec<u16> {
        let mut v = Vec::new();
        if list == 0 || cell < 0 {
            return v;
        }
        let mut i: i16 = read(read::<usize>(list) + 2 * cell as usize);
        while i > 0 && v.len() < 4096 {
            v.push(i as u16);
            i = read(read::<usize>(list + 4) + i as usize * 12 + 10);
        }
        v
    }

    /// The last drop's record, if it is still on the party's square and UNDO still holds.
    fn live(screen: usize) -> Option<Last> {
        let last = (*LAST.lock().ok()?)?;
        let now = spot(screen)?;
        if !holds(&last, now, fight()) {
            return None;
        }
        let rec = record(now.list, last.index);
        (cell_records(now.list, now.cell).contains(&last.index)
            && record_holds(&rec, last.id, last.charges, last.quantity))
        .then_some(last)
    }

    /// Clears UNDO (`why` logged).
    pub fn clear(why: &str) {
        if let Ok(mut l) = LAST.lock()
            && l.take().is_some()
        {
            grim_runtime::log(&format!("{ID}: UNDO of the last drop cleared ({why})"));
        }
    }

    /// Every exploring pass: a step, another area or map, or a fight clears UNDO; so does its record going.
    pub fn tick(screen: usize) {
        let Ok(l) = LAST.lock() else { return };
        let Some(last) = *l else { return };
        drop(l);
        match spot(screen) {
            Some(_) if fight() => clear("a fight"),
            Some(now) if now.cell != last.at.cell => clear("the party moved"),
            Some(now) if now != last.at => clear("another area or map"),
            Some(_) if live(screen).is_none() => clear("the item was picked up"),
            Some(_) => {}
            None => clear("no game"),
        }
    }

    /// UNDO is there for the party's square.
    pub fn can_undo(screen: usize) -> bool {
        UNDO.load(Ordering::Relaxed) && live(screen).is_some()
    }

    /// Ctrl+Z: the last drop back into the party's items. Ok: the line to show.
    pub fn undo(screen: usize) -> Result<String, String> {
        if !UNDO.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let Some(last) = live(screen) else {
            clear("nothing to take back");
            return Err("Nothing dropped here to take back.".into());
        };
        if party() == 0 {
            return Err(String::new());
        }
        let empty: Vec<bool> = (0..api::SLOTS).map(|s| api::store(s).id == 0).collect();
        let slot = match back_slot(last.slot, &empty) {
            Some(s) => s,
            // Page 1 full: the last item that may leave goes to the inventory pages (2.94) first.
            None if crate::pages::ON.load(Ordering::Relaxed) => {
                let c = crate::pages::room().ok_or("The party's pack is full.")?;
                crate::pages::send(c, None).map_err(|e| {
                    if e.is_empty() {
                        "The party's pack is full.".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
                c
            }
            None => return Err("The party's pack is full.".into()),
        };
        if api::store(slot).id != 0 {
            return Err("The party's pack is full.".into());
        }
        // SAFETY: the game's removal of a map record (as the floor pick-up calls it), on the screen's list,
        // then the floor button's refresh.
        unsafe {
            f::<RemoveFn>(LIST_REMOVE)(last.at.list, u32::from(last.index));
            f::<DropFn>(FLOOR_REFRESH)(screen);
        }
        api::set_store(
            slot,
            api::Thing {
                id: last.id,
                charges: last.charges,
                quantity: last.quantity,
                flags: last.flags & !crate::pages::PAGE_MASK,
            },
        );
        api::refresh_bar(screen);
        if let Ok(mut l) = LAST.lock() {
            *l = None;
        }
        let name = api::label(screen, last.id);
        grim_runtime::log(&format!(
            "{ID}: UNDO: {name} (record {}) back from the floor into slot {slot}, flags {:08X}",
            last.index, last.flags
        ));
        Ok(format!("{name} taken back."))
    }

    /// The drop question in the game's pick box: YES, DROP IT / NO, KEEP IT (and the box's CANCEL, Escape: no).
    fn ask(screen: usize, name: &str, why: &str) -> bool {
        const YES: i32 = 1;
        const NO: i32 = 2;
        let title = format!("DROP {}? {why}", name.to_ascii_uppercase());
        crate::marks::pick(
            screen,
            &title,
            &[("YES, DROP IT", YES), ("NO, KEEP IT", NO)],
        ) == Some(YES)
    }

    /// The floor drop (after the lock test): the question for a valuable item, the game's drop, then UNDO's
    /// record. `next`: the next hook or the game's floor drop.
    pub fn floor_drop(screen: usize, next: impl FnOnce()) {
        let held = |s: usize| -> (u16, u8, u8, u32) {
            (
                read(s + SCR_HELD),
                read(s + SCR_HELD + 2),
                read(s + SCR_HELD + 3),
                read(s + SCR_HELD + 4),
            )
        };
        let (id, charges, quantity, flags) = if screen == 0 {
            (0, 0, 0, 0)
        } else {
            held(screen)
        };
        // Empty-handed: the game's pick-up (of the square's first item).
        if id == 0 {
            next();
            return;
        }
        let crit_type = crate::marks::critical_type(id);
        // SAFETY: the options record's CRITICAL ITEM LOCK.
        let crit_lock = unsafe { *(grim_runtime::va(CRIT_LOCK) as *const u32) } != 1;
        let refused = flags & CRITICAL != 0 && crit_lock;
        let mut asked = false;
        if !refused && CONFIRM.load(Ordering::Relaxed) {
            let d = api::definition_bytes(id).unwrap_or_default();
            let b = |o: usize| d.get(o).copied().unwrap_or(0);
            let why = reason(
                flags,
                u16::from_le_bytes([b(0), b(1)]),
                u16::from_le_bytes([b(0x1E), b(0x1F)]),
                quantity,
                crit_type,
                THRESHOLD.load(Ordering::Relaxed),
            );
            if let Some(why) = why {
                asked = true;
                let name = api::label(screen, id);
                if !guard::call_or(ID, || ask(screen, &name, &why), || false) {
                    grim_runtime::log(&format!("{ID}: drop of {name} not confirmed: kept"));
                    return;
                }
            }
        }
        let from = api::drop_source();
        next();
        if refused || held(screen).0 != 0 || !UNDO.load(Ordering::Relaxed) {
            return;
        }
        // A drop happened: the earlier one is no longer the last.
        clear("another drop");
        let Some(at) = spot(screen) else { return };
        let Some(&index) = cell_records(at.list, at.cell)
            .iter()
            .rev()
            .find(|&&i| record_holds(&record(at.list, i), id, charges, quantity))
        else {
            grim_runtime::log(&format!(
                "{ID}: drop of item {id}: no floor record found, no UNDO"
            ));
            return;
        };
        if let Ok(mut l) = LAST.lock() {
            *l = Some(Last {
                at,
                index,
                id,
                charges,
                quantity,
                flags,
                slot: from,
            });
        }
        grim_runtime::log(&format!(
            "{ID}: dropped item {id} x{quantity} (flags {flags:08X}, from slot {from:?}) as record {index} \
             on cell {} area {}; floor list {:?}",
            at.cell,
            at.area,
            cell_records(at.list, at.cell)
        ));
        // The hint where taking it back matters: what the floor would lose (docs/re/item-marks.md); with
        // game-fixes' floor fix (2.108) the floor keeps the flags, so only the plain hint.
        let floor_keeps = grim_mod_game_fixes::floor::ON.load(Ordering::Relaxed);
        if flags & ENCHANTS != 0 && !floor_keeps {
            crate::marks::say(
                screen,
                &[
                    "THE FLOOR WIPES ENCHANTMENTS:",
                    "CTRL+Z TAKES IT BACK AS IT WAS.",
                ],
            );
        } else if (flags & KEPT_ONLY_BY_UNDO != 0 && !floor_keeps) || asked {
            crate::marks::say(screen, &["CTRL+Z: TAKE IT BACK."]);
        }
    }

    unsafe extern "thiscall" fn save_detour(screen: usize, a: u32, b: u32) -> u64 {
        guard::call_or(ID, || clear("a save"), || ());
        // SAFETY: the next hook or the game's save, same arguments.
        unsafe {
            std::mem::transmute::<usize, SaveFn>(SAVE_TRAMP.load(Ordering::Relaxed))(screen, a, b)
        }
    }

    unsafe extern "thiscall" fn load_detour(screen: usize, file: u32) -> u64 {
        guard::call_or(ID, || clear("a load"), || ());
        // SAFETY: the next hook or the game's load, same arguments.
        unsafe {
            std::mem::transmute::<usize, LoadFn>(LOAD_TRAMP.load(Ordering::Relaxed))(screen, file)
        }
    }

    unsafe extern "thiscall" fn fight_detour(
        g: usize,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        e: u32,
    ) -> u64 {
        guard::call_or(ID, || clear("a fight"), || ());
        // SAFETY: the next hook or the game's fight routine, same arguments.
        unsafe {
            std::mem::transmute::<usize, FightFn>(FIGHT_TRAMP.load(Ordering::Relaxed))(
                g, a, b, c, d, e,
            )
        }
    }

    /// The save, load and fight hooks that clear UNDO (each on its own: a failed one is logged).
    pub fn install(ctx: &mut ModCtx) {
        if !UNDO.load(Ordering::Relaxed) {
            return;
        }
        // SAFETY: the detours have the exact signatures of what they replace and call the next in the chain.
        unsafe {
            match ctx.hook(SAVE, &PROLOGUE, save_detour as *const () as usize) {
                Ok(t) => SAVE_TRAMP.store(t, Ordering::Relaxed),
                Err(e) => ctx.log(&format!("UNDO's save hook not installed ({e})")),
            }
            match ctx.hook(LOAD, &PROLOGUE, load_detour as *const () as usize) {
                Ok(t) => LOAD_TRAMP.store(t, Ordering::Relaxed),
                Err(e) => ctx.log(&format!("UNDO's load hook not installed ({e})")),
            }
            match ctx.hook(FIGHT, &PROLOGUE, fight_detour as *const () as usize) {
                Ok(t) => FIGHT_TRAMP.store(t, Ordering::Relaxed),
                Err(e) => ctx.log(&format!("UNDO's fight hook not installed ({e})")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons() {
        let id = IDENTIFIED;
        assert_eq!(reason(id, 0, 10, 1, false, 100), None);
        assert_eq!(
            reason(0, 0, 10, 1, false, 100).as_deref(),
            Some("IT IS NOT IDENTIFIED.")
        );
        assert_eq!(
            reason(id | 1 << 23, 0, 0, 1, false, 100).as_deref(),
            Some("IT IS ENCHANTED.")
        );
        assert_eq!(
            reason(id | 1 << 12, 0, 0, 1, false, 100).as_deref(),
            Some("IT IS ENCHANTED.")
        );
        assert_eq!(
            reason(id, DEF_MAGICAL, 0, 1, false, 100).as_deref(),
            Some("IT IS MAGICAL.")
        );
        assert_eq!(
            reason(id, 0, 0, 1, true, 100).as_deref(),
            Some("IT IS A QUEST ITEM.")
        );
        assert_eq!(
            reason(id | CRITICAL, 0, 0, 1, false, 100).as_deref(),
            Some("IT IS A QUEST ITEM.")
        );
        // Value × quantity against the threshold; 0 turns it off.
        assert_eq!(
            reason(id, 0, 30, 4, false, 100).as_deref(),
            Some("IT IS WORTH 120 GOLD.")
        );
        assert_eq!(reason(id, 0, 30, 3, false, 100), None);
        assert_eq!(
            reason(id, 0, 30, 0, false, 30).as_deref(),
            Some("IT IS WORTH 30 GOLD.")
        );
        assert_eq!(reason(id, 0, 900, 1, false, 0), None);
        // Junk never asks.
        assert_eq!(
            reason(crate::marks::JUNK, DEF_MAGICAL, 900, 1, false, 100),
            None
        );
    }

    #[test]
    fn floor_record() {
        let mut r = [0u8; 12];
        r[0] = 10;
        r[3..5].copy_from_slice(&157u16.to_le_bytes());
        r[5] = 4;
        r[6] = 12;
        r[7] = 0x21;
        assert!(record_holds(&r, 157, 12, 4));
        assert!(!record_holds(&r, 157, 12, 3));
        assert!(!record_holds(&r, 158, 12, 4));
        r[7] = 0xA1;
        assert!(record_holds(&r, 157, 12, 4));
        r[0] = 9;
        assert!(!record_holds(&r, 157, 12, 4));
    }

    #[test]
    fn undo_holds_and_slots() {
        let at = Spot {
            cell: 500,
            area: 3,
            list: 0x1000,
        };
        let last = Last {
            at,
            index: 7,
            id: 1,
            charges: 1,
            quantity: 1,
            flags: 0,
            slot: Some(4),
        };
        assert!(holds(&last, at, false));
        assert!(!holds(&last, at, true));
        assert!(!holds(&last, Spot { cell: 501, ..at }, false));
        assert!(!holds(&last, Spot { area: 4, ..at }, false));
        assert!(!holds(&last, Spot { list: 0x2000, ..at }, false));
        let mut e = vec![false; 100];
        assert_eq!(back_slot(Some(4), &e), None);
        e[9] = true;
        assert_eq!(back_slot(Some(4), &e), Some(9));
        e[4] = true;
        assert_eq!(back_slot(Some(4), &e), Some(4));
        assert_eq!(back_slot(None, &e), Some(4));
    }
}
