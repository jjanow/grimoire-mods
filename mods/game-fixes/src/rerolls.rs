//! **Unlimited BONUS re-rolls at character creation** (`unlimited_bonus_rolls`, community R12; not a bug: a
//! matter of taste, off by default). Notes: docs/re/character.md ("Character creation: the BONUS roll").
//!
//! The creation routine 0x4EB450 (LIBRARY → CREATE, command 0x2F in 0x4E9A20, its only caller) rolls the BONUS
//! points in a loop of at most three rolls (counter [ebp-0x5FC], `cmp …, 3; jl 0x4EB8B0` at 0x4EBA4C): each
//! pass asks ROLL BONUS (0x4ECFA0: 6D8, 8D6 or CANCEL) and shows the result (0x4ECCF0(roll, n): "BONUS POINTS =
//! r (n/3)" with ACCEPT and ROLL AGAIN, ROLL AGAIN greyed when n = 3, `cmp [ebp+0xC], 3` at 0x4ECE62). The third
//! roll is kept. So a re-roll costs two clicks (ROLL AGAIN, then the dice again) and there are two of them.
//!
//! With the option on:
//! - the loop has no end but ACCEPT (the `jl` at 0x4EBA53 becomes `jmp`), ROLL AGAIN is never greyed (the compare
//!   is with 0, which the roll number never is) and the box reads "(n)" (the "/3" is jumped over at 0x4ECDA3);
//! - ROLL AGAIN rolls the dice chosen for the first roll at once (0x4ECFA0 is hooked: after ROLL AGAIN it
//!   returns the earlier choice without showing ROLL BONUS), so a re-roll is one click. Each new character asks
//!   for the dice again on its first roll.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize};

/// ROLL BONUS dialog (thiscall on the creation screen, no arguments, plain `ret`): 0x19 = 6D8, 0x1A = 8D6, 0 =
/// CANCEL (creation ends). Prologue `push ebp; mov ebp, esp; push -1`.
const DICE: u32 = 0x004E_CFA0;
/// The roll's result box (thiscall; stack: the roll, the roll number 1..; `ret 8`): 1 = ACCEPT, 2 = ROLL AGAIN,
/// -1 = creation ends. Same prologue.
const RESULT: u32 = 0x004E_CCF0;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// 0x4EB450: `jl 0x4EB8B0` after `cmp dword [ebp-0x5FC], 3` (the third roll ends the loop) → `jmp 0x4EB8B0; nop`.
const LOOP_JL: u32 = 0x004E_BA53;
const LOOP_JL_OLD: [u8; 6] = [0x0F, 0x8C, 0x57, 0xFE, 0xFF, 0xFF];
const LOOP_JL_NEW: [u8; 6] = [0xE9, 0x58, 0xFE, 0xFF, 0xFF, 0x90];
/// 0x4ECCF0: `cmp dword [ebp+0xC], 3` (ROLL AGAIN live unless this is roll 3) → `, 0`.
const AGAIN_CMP: u32 = 0x004E_CE62;
const AGAIN_CMP_OLD: [u8; 4] = [0x83, 0x7D, 0x0C, 0x03];
const AGAIN_CMP_NEW: [u8; 4] = [0x83, 0x7D, 0x0C, 0x00];
/// 0x4ECCF0: `push 0x67D9EC` ("/") at the start of the "/3" append (0x4ECDA3..0x4ECDC8) → `jmp short 0x4ECDC8`.
const SLASH3: u32 = 0x004E_CDA3;
const SLASH3_OLD: [u8; 5] = [0x68, 0xEC, 0xD9, 0x67, 0x00];
const SLASH3_NEW: [u8; 5] = [0xEB, 0x23, 0x90, 0x90, 0x90];
/// The end of that append: `push 0x67AD70` (")"). Claimed with its own bytes so no other mod moves the jump's
/// landing spot. Until 3.12.1 the claim wrote 0x67AD70 back unrelocated: on Windows, with the exe loaded away from
/// 0x400000, the box then read ")" from unmapped memory and the game crashed on a roll (issue 4).
const CLOSE: u32 = 0x004E_CDC8;
const CLOSE_OLD: [u8; 5] = [0x68, 0x70, 0xAD, 0x67, 0x00];

/// The result box's answers.
const ROLL_AGAIN: i32 = 2;
/// ROLL BONUS's dice answers.
const DICE_6D8: u32 = 0x19;
const DICE_8D6: u32 = 0x1A;

static DICE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static RESULT_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// The dice chosen for this character's first roll (0 = none yet).
static CHOSEN: AtomicU32 = AtomicU32::new(0);
/// The last result box answered ROLL AGAIN.
static AGAIN: AtomicBool = AtomicBool::new(false);

/// What ROLL BONUS answers: the earlier dice after a ROLL AGAIN, else `None` (show the dialog).
fn reuse(again: bool, chosen: u32) -> Option<u32> {
    (again && (chosen == DICE_6D8 || chosen == DICE_8D6)).then_some(chosen)
}

#[cfg(target_arch = "x86")]
mod detour {
    use super::*;

    type DiceFn = unsafe extern "thiscall" fn(*mut u8) -> u32;
    type ResultFn = unsafe extern "thiscall" fn(*mut u8, i32, i32) -> i32;

    pub unsafe extern "thiscall" fn dice(this: *mut u8) -> u32 {
        if let Some(d) = reuse(
            AGAIN.swap(false, Ordering::Relaxed),
            CHOSEN.load(Ordering::Relaxed),
        ) {
            return d;
        }
        // SAFETY: the trampoline runs the game's dialog with its own `this`.
        let orig: DiceFn = unsafe { std::mem::transmute(DICE_TRAMP.load(Ordering::Relaxed)) };
        let d = unsafe { orig(this) };
        CHOSEN.store(d, Ordering::Relaxed);
        d
    }

    pub unsafe extern "thiscall" fn result(this: *mut u8, roll: i32, n: i32) -> i32 {
        // SAFETY: as above, with the box's two arguments.
        let orig: ResultFn = unsafe { std::mem::transmute(RESULT_TRAMP.load(Ordering::Relaxed)) };
        let r = unsafe { orig(this, roll, n) };
        AGAIN.store(r == ROLL_AGAIN, Ordering::Relaxed);
        if r != ROLL_AGAIN {
            CHOSEN.store(0, Ordering::Relaxed);
        }
        if n <= 64 || n % 64 == 0 {
            grim_runtime::log(&format!(
                "{ID}: BONUS roll {n}: {roll} -> {}",
                match r {
                    1 => "accepted",
                    ROLL_AGAIN => "roll again",
                    _ => "creation left",
                }
            ));
        }
        r
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // The append's end must be where the short jump lands.
    ctx.patch(CLOSE, &CLOSE_OLD, &CLOSE_OLD)?;
    ctx.patch(LOOP_JL, &LOOP_JL_OLD, &LOOP_JL_NEW)?;
    ctx.patch(AGAIN_CMP, &AGAIN_CMP_OLD, &AGAIN_CMP_NEW)?;
    ctx.patch(SLASH3, &SLASH3_OLD, &SLASH3_NEW)?;
    // SAFETY: thiscall detours with the routines' signatures; trampolines stored before the game runs.
    let t = unsafe { ctx.hook(DICE, &PROLOGUE, detour::dice as *const () as usize)? };
    DICE_TRAMP.store(t, Ordering::Relaxed);
    let t = unsafe { ctx.hook(RESULT, &PROLOGUE, detour::result as *const () as usize)? };
    RESULT_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("character creation: BONUS re-rolls unlimited, ROLL AGAIN keeps the dice (one click a roll)");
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
    fn dice_reused_only_after_roll_again() {
        assert_eq!(reuse(true, DICE_6D8), Some(DICE_6D8));
        assert_eq!(reuse(true, DICE_8D6), Some(DICE_8D6));
        assert_eq!(reuse(false, DICE_6D8), None);
        // No choice yet, or CANCEL: the dialog.
        assert_eq!(reuse(true, 0), None);
        assert_eq!(reuse(true, 3), None);
    }

    #[test]
    fn short_jump_lands_on_the_close() {
        assert_eq!(SLASH3 + 2 + SLASH3_NEW[1] as u32, CLOSE);
        let rel = i32::from_le_bytes(LOOP_JL_NEW[1..5].try_into().unwrap());
        assert_eq!((LOOP_JL as i64 + 5 + rel as i64) as u32, 0x004E_B8B0);
        let old = i32::from_le_bytes(LOOP_JL_OLD[2..6].try_into().unwrap());
        assert_eq!((LOOP_JL as i64 + 6 + old as i64) as u32, 0x004E_B8B0);
    }
}
