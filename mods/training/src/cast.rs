//! A cast that works trains the casting skill (item 2.128). The game means it to: the cast 0x5BA4D0(caster [ebp+8],
//! spell, power, skill, stat, skill index [ebp+0x1C], backfire) has a branch for it at 0x5BA6ED (result 0, a party
//! member, a roll of 1..Intelligence reaching 1..100, learn reason 0x19), but only a fizzle ever gets that far; every
//! other result ([ebp-0x54]) runs the spell and leaves. docs/re/skills.md "A cast that works never trains".
//!
//! The call of the target list 0x402239 (thunk of 0x5BA900) at 0x5BA658 is on the way of every cast that didn't
//! fizzle: the event is sent there, before the spell's effect, while the caster's record is certainly live. The
//! cast's skill value was read before, so a raise counts from the next cast on. Points and gate: rules.rs.
//! Scripts cast with skill index -1 and racial powers with 0: neither is a casting skill, so neither trains here.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use crate::rules::{self, Rule};
use grim_runtime::ModCtx;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

const TARGETS_CALL: u32 = 0x005B_A658;
const TARGETS_OLD: [u8; 5] = [0xE8, 0xDC, 0x7B, 0xE4, 0xFF];
const TARGETS: u32 = 0x0040_2239;
/// Character flags: bit 3 = the foes' side.
const FLAGS: usize = 0x18;

static TARGETS_VA: AtomicUsize = AtomicUsize::new(0);
/// The casting skills whose setting is on.
static SKILLS: OnceLock<Vec<u8>> = OnceLock::new();

/// The casting skills the settings let a cast that works train.
fn skills(on: impl Fn(&str) -> bool) -> Vec<u8> {
    rules::RULES
        .iter()
        .filter(|r: &&Rule| r.reason == rules::R_CAST && on(r.setting))
        .map(|r| r.skill)
        .collect()
}

/// The casting skill the cast teaches: only result 0 (not a backfire, a reflected or a stopped spell).
fn taught(on: &[u8], result: i32, skill: i32) -> Option<u8> {
    let skill = u8::try_from(skill).ok()?;
    (result == 0 && on.contains(&skill)).then_some(skill)
}

extern "C" fn cast(caster: usize, skill: i32, result: i32) {
    grim_runtime::guard::call_or(
        crate::ID,
        || {
            let Some(skill) = SKILLS.get().and_then(|on| taught(on, result, skill)) else {
                return;
            };
            // SAFETY: the caster the game is casting for, a live character record; learn checks party and skill.
            unsafe {
                if caster != 0 && *((caster + FLAGS) as *const u8) & 8 == 0 {
                    rules::learn(caster, skill, rules::R_CAST);
                }
            }
        },
        || (),
    );
}

/// Replaces `call 0x402239` at 0x5BA658 (thiscall, four arguments): the event, then the game's routine with its
/// ECX and stack untouched. EBP is the cast's frame.
#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn stub() {
    core::arch::naked_asm!(
        "push ecx",
        "push dword ptr [ebp - 0x54]",
        "push dword ptr [ebp + 0x1C]",
        "push dword ptr [ebp + 8]",
        "call {f}",
        "add esp, 12",
        "pop ecx",
        "jmp dword ptr [{t}]",
        f = sym cast,
        t = sym TARGETS_VA,
    )
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    let on = skills(|k| ctx.bool(k));
    if on.is_empty() {
        return Ok(());
    }
    ctx.log(&format!("casts that work train skills {on:?}"));
    TARGETS_VA.store(ctx.va(TARGETS), Ordering::Relaxed);
    let _ = SKILLS.set(on);
    crate::core::call_to(ctx, TARGETS_CALL, &TARGETS_OLD, stub as *const () as usize)
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{ALCHEMISTRY, LITANY, NECROMANCY, SORCERY};

    #[test]
    fn each_switch_covers_its_own_skill_only() {
        for (setting, skill) in [
            ("train_sorcery", SORCERY),
            ("train_litany", LITANY),
            ("train_alchemistry", ALCHEMISTRY),
            ("train_necromancy", NECROMANCY),
        ] {
            assert_eq!(skills(|k| k == setting), [skill]);
            assert!(!skills(|k| k != setting).contains(&skill));
        }
        assert!(skills(|_| false).is_empty());
    }

    #[test]
    fn only_a_cast_that_works_with_a_casting_skill_teaches() {
        let on = skills(|_| true);
        assert_eq!(taught(&on, 0, 43), Some(SORCERY));
        for result in [-1, 1, 2, 3, 4, 5] {
            assert_eq!(taught(&on, result, 43), None);
        }
        // Scripts, racial powers, item skills.
        for skill in [-1, 0, 23, 32, 299] {
            assert_eq!(taught(&on, 0, skill), None);
        }
    }
}
