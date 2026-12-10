//! **A found power cell fired once** (`power_cells`; community B16 "a whole stack of 99 in the first shot", user
//! decision s45: 99 shots per cell). Notes: docs/re/items.md ("Power cells from TREASURE.DBS").
//!
//! The Muon Beamgun and the Phased Plasma Rifle fire power cells (items 249, 961..963) like arrows: one from the
//! quantity (+3) per shot (0x53F750 from the attack routine 0x5CF0F0); the charges byte (+2) is never read for a
//! shot. The make-item routine 0x501950 gives 99 cells of 1 charge (99 shots), and TREASURE.DBS tables 28, 57 and
//! 134 stacks of 99. But 0x4FD5E0, which turns every rolled treasure table into items (hoards, fight loot, shops,
//! 0x4EB450, 0x572F70), sets charges to the definition's +0x65, 99 for the cells, and quantity to the table's
//! count, 1 in tables 132, 142 and 146: a single cell with 99 charges, gone after one shot.
//!
//! `power_cells` gives every cell the make-item form, charges 1 and the shots in the quantity ([`normalise`]): a
//! single cell with charges above 1 becomes that many (99), a stack keeps its quantity; either way charges become
//! 1, so the last cell of a stack never counts again. Applied where treasure is made (0x4FD5E0, after the record
//! is filled), to the party's items and equipment at each game start (new game, Quick Start, a loaded save), and
//! just before a shot takes one (the two calls of 0x53F750 in 0x5CF0F0; cells kept elsewhere in a save, such as
//! a container, are fixed on their first shot). Cells have no use kind and don't merge by charges, so nothing
//! puts 99 charges back on a fixed cell. A save can't tell a found single cell from the last one of a stack
//! fired before the fix: both hold 1 / 99 and both get 99 shots once.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicU32, AtomicUsize};

/// Most shots a single cell gets (the definitions' charges are 99..99; a stack's quantity is a byte).
pub const MAX_SHOTS: u8 = 99;

/// The make-item form of a power cell's (quantity, charges): `None` when it already has it.
pub fn normalise(quantity: u8, charges: u8) -> Option<(u8, u8)> {
    if charges <= 1 || quantity == 0 {
        return None;
    }
    let q = if quantity == 1 {
        charges.min(MAX_SHOTS)
    } else {
        quantity
    };
    Some((q, 1))
}

/// A power cell: stacked by quantity (definition word +0 bit 9), fired as missile ammunition (attack mask +0x2D
/// bit 5), and not class 4 (arrows, darts and stones: their charges byte is a leftover range, not shots). Only
/// items 249 and 961..963 match.
pub fn is_cell(w0: u16, class: u8, attacks: u8) -> bool {
    w0 & super::DEF_STACK_QTY != 0
        && class != super::CLASS_AMMO
        && attacks & super::ATTACK_MISSILE != 0
}

/// 0x4FD5E0 after a record's charges are set (`mov ecx,[ebp-0x34]; push ecx; lea ecx,[ebp-0x24]`): the record
/// is [ebp+8] + [ebp-0x38] × 8.
const MADE: u32 = 0x004F_D6EC;
const MADE_OLD: [u8; 7] = [0x8B, 0x4D, 0xCC, 0x51, 0x8D, 0x4D, 0xDC];
/// The two shots' `call 0x405209` (thunk of 0x53F750, fastcall: ECX the item) in 0x5CF0F0, and what follows.
const SHOT_CALLS: [u32; 2] = [0x005D_0143, 0x005D_04A7];
const SHOT_CALL_OLD: [[u8; 5]; 2] = [
    [0xE8, 0xC1, 0x50, 0xE3, 0xFF],
    [0xE8, 0x5D, 0x4D, 0xE3, 0xFF],
];
const SPEND: u32 = 0x0040_5209;
/// Game start 0x5A3E70 (no arguments): `push ebp; mov ebp, esp; sub esp, 0x28` (metabol.rs hooks it too; hooks
/// chain).
const GAME_START: u32 = 0x005A_3E70;
const GAME_START_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];
/// The party's shared items: 100 records at game +0x48F0. Party member i at game + i × 0x43C, equipment slots of
/// 12 bytes (an item record first) at +0x2DD, slots 0..10 (10 = ammunition, +0x355).
const PARTY_ITEMS: usize = 0x48F0;
const PARTY_ITEM_COUNT: usize = 100;
const CHAR_SIZE: usize = 0x43C;
const SLOTS: usize = 0x2DD;
const SLOT_SIZE: usize = 12;
const SLOT_COUNT: usize = 11;

static MADE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SPEND_VA: AtomicUsize = AtomicUsize::new(0);
static AFTER_SHOT_VA: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static START_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Fixes one item record in place if it is a power cell; true if it changed.
///
/// # Safety
/// `item` must point at a live 8-byte item record (id, charges, quantity, flags).
#[cfg(target_arch = "x86")]
unsafe fn fix(item: *mut u8, why: &str) -> bool {
    // SAFETY: the caller's record; the definition is the game's 0x72-byte record.
    unsafe {
        let id = *(item as *const u16);
        if id == 0 {
            return false;
        }
        let (charges, quantity) = (*item.add(2), *item.add(3));
        let Some((q, c)) = normalise(quantity, charges) else {
            return false;
        };
        let def = super::item_def(id);
        if def.is_null()
            || !is_cell(
                *(def as *const u16),
                *def.add(super::DEF_CLASS),
                *def.add(super::DEF_ATTACKS),
            )
        {
            return false;
        }
        *item.add(2) = c;
        *item.add(3) = q;
        if LOGGED.fetch_add(1, Ordering::Relaxed) < 16 {
            grim_runtime::log(&format!(
                "{ID}: power cell {id} ({why}): quantity {quantity} charges {charges} -> quantity {q} charges {c}"
            ));
        }
        true
    }
}

#[cfg(target_arch = "x86")]
extern "C" fn made(item: *mut u8) {
    guard::call_or(
        ID,
        || {
            if !item.is_null() {
                // SAFETY: the record 0x4FD5E0 has just filled.
                unsafe { fix(item, "treasure") };
            }
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
extern "C" fn shot(item: *mut u8) {
    guard::call_or(
        ID,
        || {
            if !item.is_null() {
                // SAFETY: the record the attack routine is about to take one from.
                unsafe { fix(item, "shot") };
            }
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
extern "C" fn start() {
    guard::call_or(
        ID,
        || {
            let g = super::game();
            if g.is_null() {
                return;
            }
            // SAFETY: the live game object: 100 party item records and eight party members' slot tables.
            unsafe {
                for i in 0..PARTY_ITEM_COUNT {
                    fix(g.add(PARTY_ITEMS + i * 8), "party items, game start");
                }
                for m in 0..8 {
                    for s in 0..SLOT_COUNT {
                        fix(
                            g.add(m * CHAR_SIZE + SLOTS + s * SLOT_SIZE),
                            "equipment, game start",
                        );
                    }
                }
            }
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x4FD6EC: `made(record)` with every register and flag kept, then the replaced instructions.
    #[unsafe(naked)]
    pub extern "C" fn made_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "mov eax, dword ptr [ebp+8]",
            "mov ecx, dword ptr [ebp-0x38]",
            "lea eax, [eax+ecx*8]",
            "push eax",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym made,
            t = sym MADE_TRAMP,
        )
    }

    /// Replaces a shot's `call 0x405209` (ECX the item): `shot(item)`, then the call, then on after it.
    macro_rules! shot_stub {
        ($name:ident, $i:literal) => {
            #[unsafe(naked)]
            pub extern "C" fn $name() {
                core::arch::naked_asm!(
                    "pushad",
                    "push ecx",
                    "call {f}",
                    "add esp, 4",
                    "popad",
                    "call dword ptr [{spend}]",
                    concat!("jmp dword ptr [{after} + ", $i, " * 4]"),
                    f = sym shot,
                    spend = sym SPEND_VA,
                    after = sym AFTER_SHOT_VA,
                )
            }
        };
    }
    shot_stub!(shot_stub_0, 0);
    shot_stub!(shot_stub_1, 1);

    /// At 0x5A3E70: `start()`, every register and flag kept, then the game start.
    #[unsafe(naked)]
    pub extern "C" fn start_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym start,
            t = sym START_TRAMP,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    super::GAME_PTR_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    super::RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    SPEND_VA.store(ctx.va(SPEND), Ordering::Relaxed);
    // SAFETY: each stub keeps the registers, flags and stack the replaced code expects; trampolines and jump
    // targets are stored before the game runs.
    unsafe {
        let t = ctx.hook(MADE, &MADE_OLD, detours::made_stub as *const () as usize)?;
        MADE_TRAMP.store(t, Ordering::Relaxed);
        let stubs = [
            detours::shot_stub_0 as *const () as usize,
            detours::shot_stub_1 as *const () as usize,
        ];
        for i in 0..2 {
            AFTER_SHOT_VA[i].store(ctx.va(SHOT_CALLS[i] + 5), Ordering::Relaxed);
            ctx.hook(SHOT_CALLS[i], &SHOT_CALL_OLD[i], stubs[i])?;
        }
        let t = ctx.hook(
            GAME_START,
            &GAME_START_PROLOGUE,
            detours::start_stub as *const () as usize,
        )?;
        START_TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log("power cells hold their shots in the quantity: a found single cell fires 99 times");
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
    fn cell_forms() {
        // Tables 132, 142, 146: one cell, 99 charges → 99 shots.
        assert_eq!(normalise(1, 99), Some((99, 1)));
        // Tables 28, 57, 134: 99 × 99 → 99 shots, not 9801.
        assert_eq!(normalise(99, 99), Some((99, 1)));
        // A stack fired down keeps its count; its last cell no longer re-counts.
        assert_eq!(normalise(40, 99), Some((40, 1)));
        // Already in the make-item form, or empty.
        assert_eq!(normalise(99, 1), None);
        assert_eq!(normalise(1, 1), None);
        assert_eq!(normalise(0, 99), None);
        assert_eq!(normalise(1, 0), None);
        assert_eq!(normalise(1, 200), Some((99, 1)));
    }

    #[test]
    fn only_cells() {
        // Power cells: word 0 0x2262, class 5, mask 0x20.
        assert!(is_cell(0x2262, 5, 0x20));
        // Arrows (class 4) keep their leftover charges.
        assert!(!is_cell(0x2262, 4, 0x20));
        // Not stacked by quantity, or not missile ammunition.
        assert!(!is_cell(0x0062, 5, 0x20));
        assert!(!is_cell(0x2262, 5, 0x00));
    }
}
