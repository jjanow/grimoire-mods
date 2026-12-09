//! **Curse and heavy Encumbrance lose every turn** (notes: docs/re/combat.md, "Losing the turn"). Before each
//! combatant acts (party members and monsters), 0x5CD400 tests its conditions; for Encumbrance (≥ 60 %), Curse
//! (any) and the others it makes a save 0x5F0F10(type, attack = the condition's percent, 0) (thiscall on the
//! character; `ret 0xC`; fails when random 1..resistance < attack) with the type from CONDMODS. Encumbrance and
//! Curse have type 0, which is no resistance: slot 0 (+0x1C5, +0x1C7) is empty, so random 1..0 = 0 always fails
//! and the turn is always lost. Only a past Irritation fills slot 0 (80, through the condition-modifier bug), and
//! nothing ever decays it.
//!
//! `curse_encumbrance_turns` replaces the save's two calls in 0x5CD400 (0x5CD513, 0x5CD55C): for type 0 the
//! empty resistance counts as 100 and the turn is lost when random 1..100 ≤ the percent, a chance of exactly the
//! condition's percent (60 % Encumbrance: 60 %; Curse 25 %: 25 %). Slot 0 is not read at all, so a slot filled
//! by an old Irritation counts as 100 too, and no resistance growth runs on the nameless slot. Other types go to
//! the game's save as before; other callers of 0x5F0F10 are untouched (spells with save type 0 stay unsaveable).

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// The save's two `call 0x407ED2` (thunk of 0x5F0F10) in 0x5CD400.
const SAVE_CALLS: [(u32, [u8; 5]); 2] = [
    (0x005C_D513, [0xE8, 0xBA, 0xA9, 0xE3, 0xFF]),
    (0x005C_D55C, [0xE8, 0x71, 0xA9, 0xE3, 0xFF]),
];
/// The save's thunk, where other saves go on.
const SAVE: u32 = 0x0040_7ED2;
/// Random 1..100 (0x4FDFA0 through its thunk; thiscall, ECX unused).
const D100: u32 = 0x0040_2D8D;

static SAVE_VA: AtomicUsize = AtomicUsize::new(0);
static D100_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static TURNS_ON: AtomicBool = AtomicBool::new(false);

/// The save against "no resistance": passes (keeps the turn) when the d100 roll is above the percent.
fn keeps_turn(roll: i32, percent: i32) -> bool {
    roll > percent
}

/// Type-0 save for 0x5CD400: 1 = saved (acts), 0 = loses the turn.
extern "C" fn none_save(percent: i32) -> u32 {
    guard::call_or(
        ID,
        || {
            let roll = d100();
            let kept = keeps_turn(roll, percent);
            if LOGGED.fetch_add(1, Ordering::Relaxed) < 12 {
                grim_runtime::log(&format!(
                    "{ID}: turn-loss save without resistance: d100 {roll} vs {percent} % -> {}",
                    if kept { "acts" } else { "loses the turn" }
                ));
            }
            kept as u32
        },
        // On a fault, the game's own outcome (always lost).
        || 0,
    )
}

#[cfg(target_arch = "x86")]
fn d100() -> i32 {
    type D100Fn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    // SAFETY: the game's random 1..100; it keeps ECX but never reads through it.
    unsafe {
        let f: D100Fn = std::mem::transmute(D100_VA.load(Ordering::Relaxed));
        f(std::ptr::null_mut())
    }
}

#[cfg(not(target_arch = "x86"))]
fn d100() -> i32 {
    1
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// Replaces the save's `call` (thiscall: ECX character; stack: return, type, attack, bonus; `ret 0xC`).
    #[unsafe(naked)]
    pub extern "C" fn save_stub() {
        core::arch::naked_asm!(
            "cmp dword ptr [esp + 4], 0",
            "jne 2f",
            "push ecx",
            // The attack: above the saved ECX, the return address and the type.
            "push dword ptr [esp + 12]",
            "call {f}",
            "add esp, 4",
            "pop ecx",
            "ret 12",
            "2:",
            "jmp dword ptr [{s}]",
            f = sym none_save,
            s = sym SAVE_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    SAVE_VA.store(ctx.va(SAVE), Ordering::Relaxed);
    D100_VA.store(ctx.va(D100), Ordering::Relaxed);
    let stub = detours::save_stub as *const () as usize as u32;
    for (at, old) in SAVE_CALLS {
        let site = ctx.va(at) as u32;
        let mut new = [0xE8, 0, 0, 0, 0];
        new[1..].copy_from_slice(&stub.wrapping_sub(site.wrapping_add(5)).to_le_bytes());
        ctx.patch(at, &old, &new)?;
    }
    ctx.log("Curse and Encumbrance >= 60 % lose the turn with a chance of their percent (no resistance = 100)");
    TURNS_ON.store(true, Ordering::Relaxed);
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
    fn chance_is_the_percent() {
        for p in [0, 25, 60, 100] {
            let lost = (1..=100).filter(|&r| !keeps_turn(r, p)).count();
            assert_eq!(lost, p as usize);
        }
    }

    #[test]
    fn calls_reach_the_thunk() {
        for (at, old) in SAVE_CALLS {
            let rel = i32::from_le_bytes([old[1], old[2], old[3], old[4]]);
            assert_eq!((at as i64 + 5 + rel as i64) as u32, SAVE);
        }
    }
}
