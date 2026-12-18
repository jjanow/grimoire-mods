//! **A two-handed weapon leaves the shield in the Alter hand** (PLAN 2.87, s90; docs/re/item-stats.md
//! "Comparison"). The equip routine 0x5F4A30 (thiscall: record; item*, curse*) swaps the item into its own place
//! only, and its check 0x5F48B0 (thiscall: record, id) never looks at the two-handed bit (definition word +0 bit
//! 2). So a shield stayed worn beside a two-handed weapon and its armour kept counting in the recompute
//! (0x5F3B40), though the panel greys that hand; and a shield could be put into the Alter hand beside one.
//!
//! The fix, always on:
//! - **Equip:** a two-handed weapon going into the Prime hand of a party member takes the Alter hand's item off
//!   through the game's take-off 0x5F4C50 (sound, recompute, the hands' attack lists) into the party's pack
//!   (the first empty slot, never the slot the new item is being equipped from).
//! - **Check:** refuses that weapon when the Alter item can't come off (cursed) or the pack has no empty slot,
//!   and refuses any item for the Alter hand while the Prime hand holds a two-handed weapon. Every equip route
//!   asks this check first: the equipment screen (0x5915A0), the EQUIP action (0x5912B0), the combat EQUIP order
//!   (0x5CE490), and quick-equip's menus, which name the reason ([`refusal`]).
//! - **Loading a game:** party members that already wear both get the Alter item moved into the pack (left worn
//!   when the pack is full or it is cursed).
//!
//! Characters outside the party (creation's starting kit, 0x4EB450) keep the game's behaviour.

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The check, the equip, the take-off check and take-off (thiscall on the record), and the game load (thiscall:
/// screen, file; `ret 4`): all start `push ebp; mov ebp, esp; push -1`.
const CHECK: u32 = 0x005F_48B0;
const EQUIP: u32 = 0x005F_4A30;
const LOAD: u32 = 0x0058_DA30;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
const CAN_TAKE_OFF: u32 = 0x005F_4C10; // (record, place) -> al
const TAKE_OFF: u32 = 0x005F_4C50; // (record, out*, place)
/// The exploring screen (global written at start-up) and its item bar (+0x1B4): rebuild 0x508900 and show
/// 0x5088C0 (thiscall: bar), as the combat EQUIP order and quick-equip refresh it. The equipment screen doesn't
/// (its swap with the pointer leaves the pack alone), so the bar would show the Alter item's cell empty.
const SCREEN_PTR: u32 = 0x006C_36B8;
const SCR_BAR: usize = 0x1B4;
const BAR_REBUILD: u32 = 0x0050_8900;
const BAR_SHOW: u32 = 0x0050_88C0;
/// Item definitions: cdecl (0x13, 0, 0x72, id) -> the 0x72-byte record.
const ITEM_DEF: u32 = 0x0056_6340;
/// The party block: eight records of 0x43C bytes (flags +0x18, bit 1 in the party); the pack's 100 items of 8
/// bytes at +0x48F0.
const PARTY_PTR: u32 = 0x006C_34B0;
const RECORD_SIZE: usize = 0x43C;
const REC_FLAGS: usize = 0x18;
const STORE: usize = 0x48F0;
const STORE_SLOTS: usize = 100;
/// Record: the worn items, 12 bytes per place from +0x2DD (id word first).
const REC_WORN: usize = 0x2DD;
const REC_WORN_STRIDE: usize = 0xC;
const PRIME: usize = 6;
const ALTER: usize = 7;
/// Definition: word +0 bit 2 two-handed, byte +0xA the place.
const DEF_PLACE: usize = 0xA;

/// Why the check refuses an item for the two-handed rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A two-handed weapon, and the pack has no room for the Alter hand's item.
    PackFull,
    /// A two-handed weapon, and the Alter hand's item (this id) is cursed.
    AlterCursed(u16),
    /// An item for the Alter hand while the Prime hand holds a two-handed weapon.
    HandsFull,
}

/// What the rule says about putting an item on a character, from plain facts (no game memory).
pub fn rule(
    item_place: u8,
    item_two_handed: bool,
    prime_two_handed: bool,
    alter: Option<(u16, bool)>,
    pack_room: bool,
) -> Option<Refusal> {
    match item_place as usize {
        PRIME if item_two_handed => match alter {
            Some((id, true)) => Some(Refusal::AlterCursed(id)),
            Some(_) if !pack_room => Some(Refusal::PackFull),
            _ => None,
        },
        ALTER if prime_two_handed => Some(Refusal::HandsFull),
        _ => None,
    }
}

#[cfg(target_arch = "x86")]
static ACTIVE: AtomicBool = AtomicBool::new(false);
#[cfg(target_arch = "x86")]
static CHECK_TRAMP: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static EQUIP_TRAMP: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static LOAD_TRAMP: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
mod live {
    use super::*;

    type CheckFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type EquipFn = unsafe extern "thiscall" fn(usize, *mut [u32; 2], *mut u32) -> u32;
    type LoadFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type CanTakeFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type TakeFn = unsafe extern "thiscall" fn(usize, *mut [u32; 2], u32);
    type DefFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    type BarFn = unsafe extern "thiscall" fn(usize);

    fn f<T: Copy>(addr: u32) -> T {
        let a = grim_runtime::va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&a) }
    }

    fn party() -> usize {
        // SAFETY: the global pointer to the party block.
        unsafe { *(grim_runtime::va(PARTY_PTR) as *const usize) }
    }

    /// `rec` is one of the eight party records and in the party.
    fn in_party(rec: usize) -> bool {
        let p = party();
        if p == 0 || rec < p {
            return false;
        }
        let off = rec - p;
        // SAFETY: a party record's flags.
        off.is_multiple_of(RECORD_SIZE)
            && off / RECORD_SIZE < 8
            && unsafe { *((rec + REC_FLAGS) as *const u32) } & 2 != 0
    }

    /// (place, two-handed) of item `id`.
    fn def(id: u16) -> Option<(u8, bool)> {
        if id == 0 {
            return None;
        }
        // SAFETY: the data pack's definition lookup.
        let d = unsafe { f::<DefFn>(ITEM_DEF)(0x13, 0, 0x72, u32::from(id)) };
        if d.is_null() {
            return None;
        }
        // SAFETY: a 0x72-byte definition.
        unsafe { Some((*d.add(DEF_PLACE), *d & 4 != 0)) }
    }

    fn worn(rec: usize, place: usize) -> u16 {
        // SAFETY: the record's worn item id.
        unsafe { *((rec + REC_WORN + place * REC_WORN_STRIDE) as *const u16) }
    }

    fn slot(s: usize) -> *mut [u32; 2] {
        (party() + STORE + s * 8) as *mut [u32; 2]
    }

    /// The first empty pack slot other than the one at `not`.
    fn empty_slot(not: usize) -> Option<usize> {
        // SAFETY: the pack's item ids.
        (0..STORE_SLOTS)
            .find(|&s| slot(s) as usize != not && unsafe { *(slot(s) as *const u16) } == 0)
    }

    fn cursed(rec: usize, place: usize) -> bool {
        // SAFETY: the game's take-off check (the curse bits).
        unsafe { f::<CanTakeFn>(CAN_TAKE_OFF)(rec, place as u32) & 0xFF == 0 }
    }

    pub fn refusal(rec: usize, id: u16) -> Option<Refusal> {
        if !ACTIVE.load(Ordering::Relaxed) || !in_party(rec) {
            return None;
        }
        let (place, two) = def(id)?;
        let alter = worn(rec, ALTER);
        rule(
            place,
            two,
            def(worn(rec, PRIME)).is_some_and(|d| d.1),
            (alter != 0).then(|| (alter, cursed(rec, ALTER))),
            empty_slot(0).is_some(),
        )
    }

    /// The Alter hand's item off into the pack (not slot `not`); false if it stays.
    fn push_alter(rec: usize, not: usize) -> bool {
        if worn(rec, ALTER) == 0 || cursed(rec, ALTER) {
            return false;
        }
        let Some(s) = empty_slot(not) else {
            return false;
        };
        let mut it = [0u32; 2];
        // SAFETY: the game's take-off of the Alter hand (sound, recompute, hands) into our buffer.
        unsafe {
            f::<TakeFn>(TAKE_OFF)(rec, &mut it, ALTER as u32);
            *slot(s) = it;
        }
        true
    }

    /// The item bar redrawn from the pack.
    fn bar() {
        // SAFETY: the screen global, its bar object and the game's two bar calls.
        unsafe {
            let screen = *(grim_runtime::va(SCREEN_PTR) as *const usize);
            if screen == 0 {
                return;
            }
            let b = *((screen + SCR_BAR) as *const usize);
            if b != 0 {
                f::<BarFn>(BAR_REBUILD)(b);
                f::<BarFn>(BAR_SHOW)(b);
            }
        }
    }

    pub unsafe extern "thiscall" fn check(rec: usize, id: u32) -> u32 {
        // SAFETY: the original check with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, CheckFn>(CHECK_TRAMP.load(Ordering::Relaxed))(rec, id)
        };
        if r & 0xFF == 0 {
            return r;
        }
        match grim_runtime::guard::call(super::super::ID, || refusal(rec, id as u16)) {
            Some(Some(_)) => r & !0xFF,
            _ => r,
        }
    }

    pub unsafe extern "thiscall" fn equip(rec: usize, item: *mut [u32; 2], curse: *mut u32) -> u32 {
        // SAFETY: the item the caller hands in (id word first), read before the swap.
        let id = unsafe { *(item as *const u16) };
        // SAFETY: the original equip with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, EquipFn>(EQUIP_TRAMP.load(Ordering::Relaxed))(
                rec, item, curse,
            )
        };
        grim_runtime::guard::call(super::super::ID, || {
            if in_party(rec)
                && def(id).is_some_and(|(p, two)| usize::from(p) == PRIME && two)
                && push_alter(rec, item as usize)
            {
                bar();
                grim_runtime::log(
                    "two-handed weapon put on: the Alter hand's item went into the pack",
                );
            }
        });
        r
    }

    pub unsafe extern "thiscall" fn load(screen: usize, file: u32) -> u32 {
        // SAFETY: the original load with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, LoadFn>(LOAD_TRAMP.load(Ordering::Relaxed))(screen, file)
        };
        grim_runtime::guard::call(super::super::ID, || {
            let p = party();
            if p == 0 {
                return;
            }
            for ch in 0..8 {
                let rec = p + ch * RECORD_SIZE;
                if in_party(rec)
                    && worn(rec, ALTER) != 0
                    && def(worn(rec, PRIME)).is_some_and(|d| d.1)
                {
                    let moved = push_alter(rec, 0);
                    grim_runtime::log(&format!(
                        "load: member {ch} wore a two-handed weapon and an Alter item: {}",
                        if moved {
                            "moved into the pack"
                        } else {
                            "left worn (pack full or cursed)"
                        }
                    ));
                }
            }
        });
        r
    }
}

/// Why the two-handed rule refuses item `id` for the character record at `rec` (a party member), or None (also
/// with game-fixes off). For quick-equip's refusal texts.
#[cfg(target_arch = "x86")]
pub fn refusal(rec: usize, id: u16) -> Option<Refusal> {
    live::refusal(rec, id)
}

#[cfg(not(target_arch = "x86"))]
pub fn refusal(_: usize, _: u16) -> Option<Refusal> {
    None
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: thiscall detours with the hooked functions' arguments; trampolines stored before the game runs.
    unsafe {
        let t = ctx.hook(CHECK, &PROLOGUE, live::check as *const () as usize)?;
        CHECK_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(EQUIP, &PROLOGUE, live::equip as *const () as usize)?;
        EQUIP_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(LOAD, &PROLOGUE, live::load as *const () as usize)?;
        LOAD_TRAMP.store(t, Ordering::Relaxed);
    }
    ACTIVE.store(true, Ordering::Relaxed);
    ctx.log("a two-handed weapon puts the Alter hand's item into the pack; no shield beside one");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_handed_needs_a_free_alter_hand() {
        assert_eq!(rule(6, true, false, None, false), None);
        assert_eq!(rule(6, true, false, Some((5, false)), true), None);
        assert_eq!(
            rule(6, true, false, Some((5, false)), false),
            Some(Refusal::PackFull)
        );
        assert_eq!(
            rule(6, true, false, Some((5, true)), true),
            Some(Refusal::AlterCursed(5))
        );
        assert_eq!(rule(6, false, true, Some((5, false)), false), None);
    }

    #[test]
    fn nothing_beside_a_two_handed_weapon() {
        assert_eq!(rule(7, false, true, None, true), Some(Refusal::HandsFull));
        assert_eq!(rule(7, false, false, None, true), None);
        assert_eq!(rule(3, false, true, None, true), None);
    }
}
