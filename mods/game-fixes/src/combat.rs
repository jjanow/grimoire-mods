//! Combat and workshop checks that read the wrong way round (notes: docs/re/combat.md, docs/re/skills.md).
//!
//! **Concealment works backwards** (`concealment`). Before an attack, 0x5C4B30 (thiscall on the combat object;
//! attacker, target) decides whether the attacker may strike a target that is invisible (condition 25), blinking
//! (23) or hidden (+0x3AD, set by HIDE). For each, the attacker tests IQ (Blink: Agility), plus its side's
//! TRUESEEING for Invisibility and Blink, against the value (0x5F1260: pass if rand(attribute + bonus) ≥ value). The game returns "not a
//! valid target" when the attacker *passes* (`je` at 0x5C4C72 skips the return on a fail), so whoever sees
//! through the concealment must pick someone else, whoever doesn't may strike, and TRUESEEING (and a high IQ)
//! made concealed foes harder to strike. The game's own texts say the opposite: Detect Invisible "disperses the
//! veil of invisibility around opponents so they can be seen and struck in combat" (SPELLTXT 32). The fix turns
//! the `je` into `jne`: a target stays valid only if the attacker sees through every concealment it has.
//!
//! **ENCHANT ignores its Devotion requirement** (`enchant_devotion`). The workshop's ENCHANT (0x61CD00) prints
//! "needs Devotion 32" (0x61BC60(4, 4, 9, 32), at 0x61CE78) when Devotion is below 32 and then goes on and
//! enchants; the Litany check after it prints the same kind of line and stops (0x61CED9: result 0, leave). The
//! fix sends the Devotion message's path to that same exit.

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicUsize, Ordering};

/// 0x5C4B30: `test eax, eax; je +4` (at 0x5C4C70) after the attacker's concealment check (0x5F1260); `jne` = fixed.
const CONCEAL_JE: u32 = 0x005C_4C70;
const CONCEAL_OLD: [u8; 4] = [0x85, 0xC0, 0x74, 0x04];
const CONCEAL_NEW: [u8; 4] = [0x85, 0xC0, 0x75, 0x04];

/// 0x61CD00, Devotion below 32: `call 0x4041FB` (thunk of the "needs ..." message 0x61BC60, thiscall, 4 stack
/// arguments, callee pops) at 0x61CE78, falling through to 0x61CE7D (the Litany check).
#[cfg(target_arch = "x86")]
const DEVOTION_MSG_CALL: u32 = 0x0061_CE78;
#[cfg(target_arch = "x86")]
const DEVOTION_MSG_CALL_OLD: [u8; 5] = [0xE8, 0x7E, 0x73, 0xDE, 0xFF];
#[cfg(target_arch = "x86")]
const NEEDS_MSG: u32 = 0x0040_41FB;
/// The Litany check's fail path after its message: `mov byte [ebp-0x4d], 0` ... `jmp 0x61CFF3`.
#[cfg(target_arch = "x86")]
const ENCHANT_FAIL: u32 = 0x0061_CED9;
#[cfg(target_arch = "x86")]
const ENCHANT_FAIL_OLD: [u8; 4] = [0xC6, 0x45, 0xB3, 0x00];

#[cfg(target_arch = "x86")]
static NEEDS_MSG_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static ENCHANT_FAIL_VA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// Replaces the Devotion message's `call` (ECX and the four arguments are already set): the message, then
    /// the Litany check's fail path (same frame, nothing else on the stack).
    #[unsafe(naked)]
    pub extern "C" fn devotion_stub() {
        core::arch::naked_asm!(
            "call dword ptr [{m}]",
            "jmp dword ptr [{x}]",
            m = sym NEEDS_MSG_VA,
            x = sym ENCHANT_FAIL_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
fn hook_enchant(ctx: &mut ModCtx) -> Result<(), String> {
    // The exit must hold what the stub jumps to.
    ctx.patch(ENCHANT_FAIL, &ENCHANT_FAIL_OLD, &ENCHANT_FAIL_OLD)?;
    NEEDS_MSG_VA.store(ctx.va(NEEDS_MSG), Ordering::Relaxed);
    ENCHANT_FAIL_VA.store(ctx.va(ENCHANT_FAIL), Ordering::Relaxed);
    // SAFETY: the stub makes the replaced call with the same registers and stack, then leaves through the
    // function's own fail path; the trampoline is not used.
    unsafe {
        ctx.hook(
            DEVOTION_MSG_CALL,
            &DEVOTION_MSG_CALL_OLD,
            detours::devotion_stub as *const () as usize,
        )?
    };
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_enchant(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

/// Installs the fixes whose option is on (each defaults to true).
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("concealment") {
        ctx.patch(CONCEAL_JE, &CONCEAL_OLD, &CONCEAL_NEW)?;
        ctx.log("concealment: a foe that sees through invisibility, blink or hiding may strike, one that doesn't may not");
    }
    if ctx.bool("enchant_devotion") {
        hook_enchant(ctx)?;
        ctx.log("ENCHANT needs Devotion 32, as its message says");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concealment_flips_one_jump() {
        let d: Vec<_> = CONCEAL_OLD
            .iter()
            .zip(&CONCEAL_NEW)
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(d.len(), 1);
        // je <-> jne, same displacement.
        assert_eq!(d[0].0 ^ d[0].1, 0x01);
    }
}
