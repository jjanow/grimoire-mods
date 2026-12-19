//! **Fountains fill in one drink** (`fountain_fill`, a change of taste; notes: docs/re/rig-queue-static.md,
//! FOUNTAIN). A helpful fountain or magic pool gives D2 d6 per drink, so filling up a character took dozens of
//! clicks, each with its message and a second's pause.
//!
//! 0x576EF0 (thiscall: screen; stack: character, `@WATEREFX` flags, D2, D3 word; `ret 0x10`) applies one drink:
//! for each flag bit a D2 d6 change through 0x5F17E0 (which clamps to the condition's maximum), then the word's
//! message and a 1000 ms pause when the word is not 0. With the option on and water that only helps (no bit of
//! 3..5 or 10..14, at least one of 0..2, 6..9), the drink repeats silently (word 0) until it changes no condition
//! (gains stop at the maximum, cures at 0), and then the word's message shows once. Harmful or mixed water acts once per
//! click as before.

use grim_runtime::ModCtx;

/// `@WATEREFX` bits that only take away: 3..5 (−HP, −Vitality, −Magic), 10..14 (+Disease, +Morphed, +Poison,
/// +Paralysis, +Petrification).
pub const HARMFUL: u32 = 0b111_1100_0011_1000;
/// Bits that help: 0 +HP, 1 +Vitality, 2 +Magic, 6 cures mind, 7 holy purify (+Spirit, cures), 8 cures light,
/// 9 −Poison.
pub const HELPS: u32 = 0b11_1100_0111;
/// Most drinks in one click (a D2 of 1 and hundreds of hit points to go still fill up).
pub const MAX_DRINKS: u32 = 1000;
/// Condition slots read to tell whether a drink changed anything: current value (short) at +0x40 + 0xB·n.
pub const CONDS: usize = 32;

/// True when this water is refilled until it stops helping.
pub fn fills(flags: u32) -> bool {
    flags & HARMFUL == 0 && flags & HELPS != 0
}

pub const fn cond_at(n: usize) -> usize {
    0x40 + 0xB * n
}

#[cfg(target_arch = "x86")]
mod hooks {
    use super::*;
    use crate::ID;
    use grim_runtime::guard;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// 0x576EF0: `push ebp; mov ebp, esp; push -1` (an exception frame follows; its handler address is relocated).
    const DRINK: u32 = 0x0057_6EF0;
    const DRINK_OLD: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

    static TRAMP: AtomicUsize = AtomicUsize::new(0);

    type DrinkFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, u32, u32, u32);

    fn conds(ch: *const u8) -> [i16; CONDS] {
        let mut v = [0i16; CONDS];
        for (n, x) in v.iter_mut().enumerate() {
            // SAFETY: the character record the game passed; its condition slots run to +0x40 + 0xB·31 + 2.
            *x = unsafe { (ch.add(cond_at(n)) as *const i16).read_unaligned() };
        }
        v
    }

    unsafe extern "thiscall" fn drink_detour(
        screen: *mut u8,
        ch: *mut u8,
        flags: u32,
        dice: u32,
        word: u32,
    ) {
        // SAFETY: the trampoline runs the next hook or the original with the same arguments.
        let f: DrinkFn = unsafe { std::mem::transmute(TRAMP.load(Ordering::Relaxed)) };
        if ch.is_null() || !guard::call_or(ID, || fills(flags), || false) {
            // SAFETY: as above.
            unsafe { f(screen, ch, flags, dice, word) };
            return;
        }
        let mut n = 0;
        loop {
            let before = conds(ch);
            // SAFETY: as above; word 0 = no message, no pause.
            unsafe { f(screen, ch, flags, dice, 0) };
            n += 1;
            if conds(ch) == before || n >= MAX_DRINKS {
                break;
            }
        }
        // The message once: no flag bits, so nothing more changes.
        // SAFETY: as above.
        unsafe { f(screen, ch, 0, dice, word) };
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        // SAFETY: the detour has 0x576EF0's convention (thiscall, four stack arguments, `ret 0x10`) and lets no
        // panic out; the trampoline is stored before the game runs.
        unsafe {
            let t = ctx.hook(DRINK, &DRINK_OLD, drink_detour as *const () as usize)?;
            TRAMP.store(t, Ordering::Relaxed);
        }
        ctx.log("helpful fountains and magic pools fill up in one drink");
        Ok(())
    }
}

#[cfg(target_arch = "x86")]
pub use hooks::install;

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_water_fills() {
        assert!(fills(1)); // REFRESHING! (+HP)
        assert!(fills(0b111)); // HP, Vitality, Magic
        assert!(fills(1 << 7)); // holy purify: Spirit
        assert!(fills(1 | 1 << 6 | 1 << 8 | 1 << 9)); // with cures
        assert!(fills(1 << 6)); // cures only: until cured
        assert!(fills(1 << 9));
        assert!(!fills(0));
        assert!(!fills(5120)); // Moravia VI: disease and poison
        assert!(!fills(1 | 1 << 3)); // mixed
        for b in [3, 4, 5, 10, 11, 12, 13, 14] {
            assert!(!fills(1 | 1 << b), "bit {b}");
        }
        assert_eq!(cond_at(CONDS - 1), 0x40 + 0xB * 31);
    }
}
