//! **Vitality collapse only at 0** (notes: docs/re/character.md, "CON"). 0x5F17E0 sets condition n's value and
//! reacts to the change; for Vitality (case 3) it makes a Constitution check against d100 (0x5F1260(5, …)) and
//! on a fail adds Sleep 26..50 when the new value is 0, or when it fell and is below 10 % of … the value just
//! stored (`movsx eax, word [edx+ecx+0x40]` at 0x5F1CEA, then 0x41DD50(v, 10) = v·10/100). A positive value is
//! never below a tenth of itself, so only 0 ever triggered it. The fix reads the condition's maximum (+0x44, the
//! clamp's upper bound at 0x5F1924) instead: a fall below 10 % of the maximum Vitality also makes the check.
//! Plain bug, fixed outright (user decision, s37).

use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicBool, Ordering};

/// 0x5F17E0, case 3: `movsx eax, word [edx+ecx+0x40]` (the value just stored) → `+0x44` (the maximum).
const TENTH_OF: u32 = 0x005F_1CEA;
const TENTH_OF_OLD: [u8; 5] = [0x0F, 0xBF, 0x44, 0x0A, 0x40];
const TENTH_OF_NEW: [u8; 5] = [0x0F, 0xBF, 0x44, 0x0A, 0x44];

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static COLLAPSE_ON: AtomicBool = AtomicBool::new(false);

/// Always installed with game-fixes (no option).
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    ctx.patch(TENTH_OF, &TENTH_OF_OLD, &TENTH_OF_NEW)?;
    ctx.log("Vitality falling below 10 % of its maximum makes the Constitution check against collapse (not only at 0)");
    COLLAPSE_ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_displacement() {
        assert_eq!(TENTH_OF_OLD[..4], TENTH_OF_NEW[..4]);
        assert_eq!(TENTH_OF_NEW[4] - TENTH_OF_OLD[4], 4);
    }
}
