//! **Terrain spells work anywhere** (notes: docs/re/spell-window.md, "Casting"). SPELLDAT flag bit 22 (Hurricane,
//! Aquagenesis) means "only in water", bit 23 (Earthquake, Dimension Door, Spiking Earth, VivoGenesis, Summon
//! Undead, Teleport, Create Golem, Pentagram, Water Walking, Feather Fall, Divination, Fire Walking) "only on
//! ordinary ground". The check 0x5BA190 tests them against the party's environment ([0x6C34B0] + 0xA39F, set on
//! each step: 0 no floor, 1 ordinary ground, 2 water, 3 the hazard floor Fire Walking protects from) and returns
//! 2, "NOTHING HAPPENS". The cast 0x5BA4D0 prints that and then goes on to pick targets and run the spell like a
//! success: the restriction was only a message (rig s44: a monster cast Aquagenesis on land, the line said
//! NOTHING HAPPENS and the summons came).
//!
//! `terrain_spells` replaces the result test at 0x5BA63E (`cmp dword [ebp-0x54], -1; jz 0x5BA69A`): -1 goes to
//! the fizzle path as before, 2 to the fizzle path's end (0x5BA71F) past its Fizzled training, so the spell stops
//! after the message and 0x5BA4D0 still returns 2. Result 2 comes only from those two terrain tests. The cost is
//! paid before the check, so a blocked cast costs its points as a fizzle does. Monsters cast through the same
//! routine (and the environment is the party's), so the rule holds for them too.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// `cmp dword [ebp-0x54], -1; jz 0x5BA69A` in 0x5BA4D0, after the check's message.
const RESULT_TEST: u32 = 0x005B_A63E;
const RESULT_TEST_OLD: [u8; 6] = [0x83, 0x7D, 0xAC, 0xFF, 0x74, 0x56];
/// The fizzle path (`mov ecx, [ebp+8]`), the path that runs the spell (`movzx edx, byte [ebp-0x55]`) and the
/// fizzle path's end after the training (`mov edx, [ebp-0x54]`: the result becomes the return value).
const FIZZLE: u32 = 0x005B_A69A;
const FIZZLE_BYTES: [u8; 3] = [0x8B, 0x4D, 0x08];
const RUN: u32 = 0x005B_A644;
const RUN_BYTES: [u8; 4] = [0x0F, 0xB6, 0x55, 0xAB];
const STOP: u32 = 0x005B_A71F;
const STOP_BYTES: [u8; 3] = [0x8B, 0x55, 0xAC];

/// The check's result for a spell in the wrong terrain.
pub const NOTHING_HAPPENS: i32 = 2;

static FIZZLE_VA: AtomicUsize = AtomicUsize::new(0);
static RUN_VA: AtomicUsize = AtomicUsize::new(0);
static STOP_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static ON: AtomicBool = AtomicBool::new(false);

/// Where the cast goes on after the check's message: the fizzle path, its end (stopped), or the spell.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Fizzle,
    Stop,
    Run,
}

pub fn next(result: i32) -> Next {
    match result {
        -1 => Next::Fizzle,
        NOTHING_HAPPENS => Next::Stop,
        _ => Next::Run,
    }
}

/// Logs the first few stopped casts (spell id), so a run's log shows the fix at work.
extern "C" fn stopped(spell: u32) {
    guard::call_or(
        ID,
        || {
            if LOGGED.fetch_add(1, Ordering::Relaxed) < 5 {
                grim_runtime::log(&format!(
                    "{ID}: spell {spell} stopped: wrong terrain (NOTHING HAPPENS)"
                ));
            }
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn result_stub() {
    core::arch::naked_asm!(
        "cmp dword ptr [ebp-0x54], -1",
        "jne 2f",
        "jmp dword ptr [{fizzle}]",
        "2:",
        "cmp dword ptr [ebp-0x54], 2",
        "jne 3f",
        "pushad",
        "push dword ptr [ebp+0xc]",
        "call {stopped}",
        "add esp, 4",
        "popad",
        "jmp dword ptr [{stop}]",
        "3:",
        "jmp dword ptr [{run}]",
        fizzle = sym FIZZLE_VA,
        stop = sym STOP_VA,
        run = sym RUN_VA,
        stopped = sym stopped,
    )
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // The stub jumps to these three places: check they hold the instructions it expects.
    ctx.patch(FIZZLE, &FIZZLE_BYTES, &FIZZLE_BYTES)?;
    ctx.patch(RUN, &RUN_BYTES, &RUN_BYTES)?;
    ctx.patch(STOP, &STOP_BYTES, &STOP_BYTES)?;
    FIZZLE_VA.store(ctx.va(FIZZLE), Ordering::Relaxed);
    RUN_VA.store(ctx.va(RUN), Ordering::Relaxed);
    STOP_VA.store(ctx.va(STOP), Ordering::Relaxed);
    // SAFETY: the stub does the replaced test (flags only, no register changed) and jumps to the same places the
    // game would, plus the end of the fizzle path for result 2; the trampoline is not used.
    unsafe {
        ctx.hook(
            RESULT_TEST,
            &RESULT_TEST_OLD,
            result_stub as *const () as usize,
        )?
    };
    ON.store(true, Ordering::Relaxed);
    ctx.log("terrain spells (Aquagenesis, Hurricane only in water; Teleport, Earthquake ... only on ordinary ground) stop after \"NOTHING HAPPENS\"");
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
    fn only_terrain_result_stops() {
        assert_eq!(next(-1), Next::Fizzle);
        assert_eq!(next(2), Next::Stop);
        for r in [0, 1, 3, 4, 5] {
            assert_eq!(next(r), Next::Run);
        }
    }

    #[test]
    fn jumps_stay_in_the_cast_routine() {
        // The original jz goes to the fizzle path; the run path follows the 6 replaced bytes.
        assert_eq!(RESULT_TEST + 6 + RESULT_TEST_OLD[5] as u32, FIZZLE);
        assert_eq!(RESULT_TEST + 6, RUN);
        const { assert!(STOP > FIZZLE && STOP < 0x005B_A737) };
    }
}
