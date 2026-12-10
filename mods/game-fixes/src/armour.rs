//! **Armour that wraps around in a signed byte** (community B17; notes: docs/re/combat.md, "Armour values").
//! TAC (0x5F0870) is clamp(−125, 125) of five signed bytes: NAC +0x37, BAC +0x38, CAC +0x39, IAC +0x3A, MAC +0x3B.
//! The items' part (IAC, 0x5F3B40) is clamped at every step since the 2018 patch, so the reported "IAC above 127
//! turns negative" no longer happens. Two other parts still wrap:
//!
//! - **Monster NAC.** A monster's natural armour is the sum of its body parts' armour (`MONSTERS.DBS` bytes
//!   +0x5B, +0x5D, … +0x63 into the slot bytes +0x2DC + 0xC·slot, summed by 0x5F0810), stored as a byte at
//!   0x54A226 with no clamp. 14 of the 256 records sum above 127: Minotaur 170 is kept as −86, Leviathan 154
//!   as −102, Dragon Tyrant 132 as −124, Astral Stalker 308 as +52. The penetration roll's rand(R) gives 0
//!   for R < 1, so armour never stopped a blow on the 13 that came out negative. The fix hooks 0x5F0810 (its
//!   only caller is that store) and caps the sum at 127.
//! - **MAC and MTHAC from Bless.** The script keywords `MAC(t, n)` (0x5148A0) and `MTHAC(t, n)` (0x514880) store
//!   the low byte of n. Bless sets both to max(power × 14 × spell skill / 100, 100), which passes 127 at power 7
//!   with skill 131 and more (power 6: 153, power 5: 183; Litany 100 + Holy Heater + Psi Garland is 135);
//!   skill 196 would store MAC −60 and lose the to-hit bonus. The fix saturates n to −127..127 before the
//!   store.

use grim_runtime::ModCtx;
use std::sync::atomic::AtomicBool;

/// Set once the fix is in.
pub static ARMOUR_ON: AtomicBool = AtomicBool::new(false);

/// What the NAC byte may hold: the sum, at most 127 (the parts are unsigned, so it is never negative).
pub fn nac_byte(sum: i32) -> i32 {
    sum.min(127)
}

/// What a signed armour or to-hit byte may hold.
pub fn signed_byte(n: i32) -> i32 {
    n.clamp(-127, 127)
}

#[cfg(target_arch = "x86")]
mod hooks {
    use super::*;
    use crate::ID;
    use grim_runtime::guard;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// 0x5F0810 (thiscall on a monster record): sum of the body-part armour bytes; `push ebp; mov ebp, esp;
    /// sub esp, 0xC`.
    const NAC_SUM: u32 = 0x005F_0810;
    const NAC_SUM_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
    /// The keyword handlers (cdecl (target, n)): `push ebp; mov ebp, esp; mov eax, [ebp+8]`.
    const MTHAC: u32 = 0x0051_4880;
    const MAC: u32 = 0x0051_48A0;
    const HANDLER_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x8B, 0x45, 0x08];

    static NAC_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static MTHAC_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static MAC_TRAMP: AtomicUsize = AtomicUsize::new(0);

    type SumFn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    type HandlerFn = unsafe extern "C" fn(i32, i32) -> i32;

    unsafe extern "thiscall" fn nac_detour(rec: *mut u8) -> i32 {
        // SAFETY: the trampoline runs the next hook or the original with the same argument.
        let sum = unsafe {
            let f: SumFn = std::mem::transmute(NAC_TRAMP.load(Ordering::Relaxed));
            f(rec)
        };
        guard::call_or(ID, || nac_byte(sum), || sum)
    }

    unsafe extern "C" fn mthac_detour(target: i32, n: i32) -> i32 {
        let n = guard::call_or(ID, || signed_byte(n), || n);
        // SAFETY: as above.
        unsafe {
            let f: HandlerFn = std::mem::transmute(MTHAC_TRAMP.load(Ordering::Relaxed));
            f(target, n)
        }
    }

    unsafe extern "C" fn mac_detour(target: i32, n: i32) -> i32 {
        let n = guard::call_or(ID, || signed_byte(n), || n);
        // SAFETY: as above.
        unsafe {
            let f: HandlerFn = std::mem::transmute(MAC_TRAMP.load(Ordering::Relaxed));
            f(target, n)
        }
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        // SAFETY: each detour has the hooked function's convention and arguments and calls on through its trampoline.
        unsafe {
            let t = ctx.hook(NAC_SUM, &NAC_SUM_OLD, nac_detour as *const () as usize)?;
            NAC_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(MTHAC, &HANDLER_OLD, mthac_detour as *const () as usize)?;
            MTHAC_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(MAC, &HANDLER_OLD, mac_detour as *const () as usize)?;
            MAC_TRAMP.store(t, Ordering::Relaxed);
        }
        ctx.log("armour: a monster's natural armour stops at 127, MAC and MTHAC at -127..127 (no wrap-around)");
        ARMOUR_ON.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(target_arch = "x86")]
pub use hooks::install;

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_wrap() {
        // Minotaur, Leviathan, Dragon Tyrant, Astral Stalker; a plain one.
        assert_eq!(nac_byte(170), 127);
        assert_eq!(nac_byte(154), 127);
        assert_eq!(nac_byte(132), 127);
        assert_eq!(nac_byte(308), 127);
        assert_eq!(nac_byte(25), 25);
        // Bless at power 7, skill 196; Chilling Touch's negative value; in range.
        assert_eq!(signed_byte(196), 127);
        assert_eq!(signed_byte(-140), -127);
        assert_eq!(signed_byte(100), 100);
        assert_eq!(signed_byte(-98), -98);
    }
}
