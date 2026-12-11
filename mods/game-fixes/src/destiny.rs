//! **Destiny reset by the race's System resistance** (s68, found by the wiki check; notes:
//! docs/re/wiki-checks-chars.md, "Class change"). A character's eleven attributes sit at +0x199 + 4i (i 0..9 INT
//! to MET, 10 Destiny). The race record (0x5F bytes) holds the ten attribute bases at +2..+0xB, followed by the
//! resistances (+0xC, the System resistance's low byte); the class record holds the ten minimums at +0x75..+0x7E,
//! followed by the hit dice (+0x7F). Creation sets the ten from the race and Destiny apart (0x550790: 10, +10 for
//! three races), and the class minimum check 0x550940 runs over ten. Three loops run over eleven:
//! - the class change 0x5F5020: each attribute above the race base drops to it (`cmp [ebp-0x20], 0xB` at
//!   0x5F50CB), then rises to the new class minimum (0x5F5125). Destiny was cut to the System resistance (Human
//!   10, Drow, Feyfolk and Aeorb 0, Drake 30) and then raised to the new class's hit-dice count (1..5);
//! - the level-up 0x588920: each attribute below the race base rises to it (0x588E3E), so every level-up lifted
//!   Destiny to the System resistance (Giant 50, Drake 30, Saurian 20).
//!
//! The fix makes all three loops stop at ten: Destiny is left as it is by a class change and a level-up. Plain
//! bug, fixed outright.

use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicBool, Ordering};

/// The three loop bounds: (address, old bytes, new bytes). Only the last byte (11 → 10) changes.
const BOUNDS: [(u32, &[u8], &[u8]); 3] = [
    // Class change, cap at the race base: `cmp dword [ebp-0x20], 0xB`.
    (
        0x005F_50CB,
        &[0x83, 0x7D, 0xE0, 0x0B],
        &[0x83, 0x7D, 0xE0, 0x0A],
    ),
    // Class change, raise to the new class minimum: same.
    (
        0x005F_5125,
        &[0x83, 0x7D, 0xE0, 0x0B],
        &[0x83, 0x7D, 0xE0, 0x0A],
    ),
    // Level-up, raise to the race base: `cmp dword [ebp-0xC4], 0xB`.
    (
        0x0058_8E3E,
        &[0x83, 0xBD, 0x3C, 0xFF, 0xFF, 0xFF, 0x0B],
        &[0x83, 0xBD, 0x3C, 0xFF, 0xFF, 0xFF, 0x0A],
    ),
];

/// Set once the fix is in.
pub static DESTINY_ON: AtomicBool = AtomicBool::new(false);

/// Always installed with game-fixes (no option).
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    for (at, old, new) in BOUNDS {
        ctx.patch(at, old, new)?;
    }
    ctx.log("a class change or a level-up leaves Destiny as it is (no longer set from the race's System resistance)");
    DESTINY_ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bound_changes() {
        for (_, old, new) in BOUNDS {
            let n = old.len();
            assert_eq!(n, new.len());
            assert_eq!(old[..n - 1], new[..n - 1]);
            assert_eq!((old[n - 1], new[n - 1]), (11, 10));
        }
    }
}
