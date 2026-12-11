//! **Creation leftover bonus lost or cut** (s68, found by the wiki check; notes: docs/re/wiki-checks-chars.md,
//! "Creation"). The profession list 0x4EC850 offers each class whose minimums the multiplied roll can pay:
//! R1 = 0x550940(0x550D10(roll, race, class), class, ...) (roll × (100 + race/class percent) / 100, minus each
//! attribute's shortfall below the class minimum), and stores R1 for the leftover box. After the choice, the
//! creation routine 0x4EB450 pays the requirements a second time, out of R1, into a scratch copy (0x4EBB51):
//! - if R1 can't pay them again, it clears the box flag (`mov byte [ebp-0x629], 0` at 0x4EBB65) and the points
//!   are the multiplied roll paid once (= R1), but the box (0x4EBF19: points ≠ 0 and the flag) never opens, so
//!   the leftover is lost;
//! - otherwise (`jnz` at 0x4EBB63 skips the multiplier) the points are the raw roll paid once: the box shows R1
//!   but gives roll − cost, the race/class bonus lost (or more than shown, for a negative percent).
//!
//! The fix sends both cases down the first path without clearing the flag: the points are R1, the figure the box
//! shows, and the box opens whenever R1 is above 0. The scratch payment is left as it is (its result is unused).
//! Plain bug, fixed outright.

use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicBool, Ordering};

/// `jnz +0x2F` (skip the multiplier when R1 pays twice) → two `nop`s.
const SKIP_MULT: u32 = 0x004E_BB63;
const SKIP_MULT_OLD: [u8; 2] = [0x75, 0x2F];
const SKIP_MULT_NEW: [u8; 2] = [0x90, 0x90];
/// `mov byte [ebp-0x629], 0` (the box flag cleared) → `, 1` (the value it already holds, set at 0x4EB50C).
const BOX_FLAG: u32 = 0x004E_BB65;
const BOX_FLAG_OLD: [u8; 7] = [0xC6, 0x85, 0xD7, 0xF9, 0xFF, 0xFF, 0x00];
const BOX_FLAG_NEW: [u8; 7] = [0xC6, 0x85, 0xD7, 0xF9, 0xFF, 0xFF, 0x01];

/// Set once the fix is in.
pub static LEFTOVER_ON: AtomicBool = AtomicBool::new(false);

/// Always installed with game-fixes (no option).
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    ctx.patch(SKIP_MULT, &SKIP_MULT_OLD, &SKIP_MULT_NEW)?;
    ctx.patch(BOX_FLAG, &BOX_FLAG_OLD, &BOX_FLAG_NEW)?;
    ctx.log("character creation gives the leftover bonus the profession list shows (race/class percent kept)");
    LEFTOVER_ON.store(true, Ordering::Relaxed);
    Ok(())
}

/// What the game gave (bug) and what the box shows (= the fix), for a roll, the percent and the class cost:
/// (points given or None when the box never opens, R1). `None` overall when the class isn't offered.
#[cfg(test)]
fn model(roll: i32, pct: i32, cost: i32) -> Option<(Option<i32>, i32)> {
    let mult = roll + roll * pct / 100;
    let r1 = mult - cost;
    if r1 < 0 {
        return None;
    }
    let bug = if r1 - cost < 0 {
        None
    } else {
        Some(roll - cost)
    };
    Some((bug, r1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_line_up() {
        assert_eq!(SKIP_MULT + 2, BOX_FLAG);
        assert_eq!(BOX_FLAG_OLD[..6], BOX_FLAG_NEW[..6]);
        // The skipped block ends where the jnz went: the multiplier call is now always run.
        assert_eq!(SKIP_MULT + 2 + SKIP_MULT_OLD[1] as u32, 0x004E_BB94);
    }

    #[test]
    fn bug_model() {
        // Multiplied roll below twice the cost: the box never opened.
        assert_eq!(model(40, 10, 30), Some((None, 14)));
        // Enough to pay twice: roll − cost given, the percent lost.
        assert_eq!(model(80, 25, 20), Some((Some(60), 80)));
        // No requirement: the plain roll given, the percent lost.
        assert_eq!(model(50, 20, 0), Some((Some(50), 60)));
        assert_eq!(model(10, 0, 20), None);
    }
}
