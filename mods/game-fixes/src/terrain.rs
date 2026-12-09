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
//!
//! **Hurricane at sea** (`hurricane_at_sea`, user s47). Ship decks are ordinary ground in the map (environment 1
//! on every cell of the four ship areas, docs/re/spell-window.md), so the water test failed Hurricane in every
//! deck fight. The check's water test at 0x5BA1F0 (`mov edx, [0x6C34B0]; movzx eax, byte [edx+0xA39F]; cmp eax,
//! 2; jz 0x5BA220`, reached only for a bit-22 spell) is replaced: water as before, or Hurricane (spell 130) while
//! the party's area (game +0xA387) is one of the ships. Only this test changes: the environment byte stays 1, so
//! no swimming, no REVERSE CONDUCTED, and Aquagenesis and the ground spells keep the deck's own terrain.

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

/// The water test in the check 0x5BA190 and where it goes: water (0x5BA220, the next test) or result 2
/// (0x5BA202, `mov dword [ebp-0x2c], 2`).
const WATER_TEST: u32 = 0x005B_A1F0;
const WATER_TEST_OLD: [u8; 18] = [
    0x8B, 0x15, 0xB0, 0x34, 0x6C, 0x00, // mov edx, [0x6C34B0]
    0x0F, 0xB6, 0x82, 0x9F, 0xA3, 0x00, 0x00, // movzx eax, byte [edx+0xA39F]
    0x83, 0xF8, 0x02, // cmp eax, 2
    0x74, 0x1E, // jz 0x5BA220
];
const WATER: u32 = 0x005B_A220;
const WATER_BYTES: [u8; 3] = [0x8B, 0x4D, 0x0C];
const NOT_WATER: u32 = 0x005B_A202;
const NOT_WATER_BYTES: [u8; 7] = [0xC7, 0x45, 0xD4, 0x02, 0x00, 0x00, 0x00];
const GAME_PTR: u32 = 0x006C_34B0;
/// Game object: the party's environment (byte) and area (byte, set on each step by 0x585020).
const ENVIRONMENT: usize = 0xA39F;
const PARTY_AREA: usize = 0xA387;
const WATER_ENV: u8 = 2;
/// SPELLDAT / `@SPELLS` id.
pub const HURRICANE: u32 = 130;
/// `@CHKPOINTS` areas of the ships: Snark Mistress 46, Lower Berth of the Snark 47, H.M.S. Intrepid 48,
/// Intrepid Upper Deck 49 (not the Smuggler's Hideout 42 or the Kublai Axis vaults: on land).
pub const SHIP_AREAS: [u8; 4] = [46, 47, 48, 49];

/// Whether the water test passes: the party is in water, or casts Hurricane on a ship.
pub fn counts_as_water(spell: u32, environment: u8, area: u8) -> bool {
    environment == WATER_ENV || (spell == HURRICANE && SHIP_AREAS.contains(&area))
}

/// The check's result for a spell in the wrong terrain.
pub const NOTHING_HAPPENS: i32 = 2;

static FIZZLE_VA: AtomicUsize = AtomicUsize::new(0);
static RUN_VA: AtomicUsize = AtomicUsize::new(0);
static STOP_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static WATER_VA: AtomicUsize = AtomicUsize::new(0);
static NOT_WATER_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static SEA_LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static ON: AtomicBool = AtomicBool::new(false);
/// Set once `hurricane_at_sea` is in.
pub static SEA_ON: AtomicBool = AtomicBool::new(false);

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

/// The water test for `spell` (1 = passes); without a game object, the environment test alone (fails).
extern "C" fn water_test(spell: u32) -> u32 {
    let read = || {
        let at = GAME_PTR_VA.load(Ordering::Relaxed);
        if at == 0 {
            return None;
        }
        // SAFETY: the exe's game-object global; the game read the same field just before this test.
        unsafe {
            let g = (at as *const usize).read_unaligned() as *const u8;
            if g.is_null() {
                return None;
            }
            Some((g.add(ENVIRONMENT).read(), g.add(PARTY_AREA).read()))
        }
    };
    guard::call_or(
        ID,
        || {
            let Some((env, area)) = read() else { return 0 };
            let water = counts_as_water(spell, env, area);
            if water && env != WATER_ENV && SEA_LOGGED.fetch_add(1, Ordering::Relaxed) < 5 {
                grim_runtime::log(&format!(
                    "{ID}: Hurricane on a ship deck (area {area}) counts as water"
                ));
            }
            water as u32
        },
        || read().is_some_and(|(env, _)| env == WATER_ENV) as u32,
    )
}

#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn water_stub() {
    // EAX, ECX and EDX are free here: both targets load what they use (the game left EAX = environment and EDX =
    // the game object, read by neither path).
    core::arch::naked_asm!(
        "push dword ptr [ebp+0xc]",
        "call {test}",
        "add esp, 4",
        "test eax, eax",
        "jz 2f",
        "jmp dword ptr [{water}]",
        "2:",
        "jmp dword ptr [{not_water}]",
        test = sym water_test,
        water = sym WATER_VA,
        not_water = sym NOT_WATER_VA,
    )
}

/// Hurricane counts ship decks as water (`hurricane_at_sea`).
#[cfg(target_arch = "x86")]
pub fn install_sea(ctx: &mut ModCtx) -> Result<(), String> {
    // The hook states the first instruction; the rest of the test is checked here.
    ctx.patch(WATER_TEST + 6, &WATER_TEST_OLD[6..], &WATER_TEST_OLD[6..])?;
    ctx.patch(WATER, &WATER_BYTES, &WATER_BYTES)?;
    ctx.patch(NOT_WATER, &NOT_WATER_BYTES, &NOT_WATER_BYTES)?;
    WATER_VA.store(ctx.va(WATER), Ordering::Relaxed);
    NOT_WATER_VA.store(ctx.va(NOT_WATER), Ordering::Relaxed);
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    // SAFETY: the stub replaces the whole 18-byte test (checked above) and jumps where its jz would go; the
    // registers it changes are dead at both targets; the trampoline is not used.
    unsafe {
        ctx.hook(
            WATER_TEST,
            &WATER_TEST_OLD[..6],
            water_stub as *const () as usize,
        )?
    };
    SEA_ON.store(true, Ordering::Relaxed);
    ctx.log("Hurricane counts ship decks (areas 46..49) as water");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_sea(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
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
    fn hurricane_only_at_sea() {
        for a in SHIP_AREAS {
            assert!(counts_as_water(HURRICANE, 1, a));
            assert!(
                !counts_as_water(182, 1, a),
                "Aquagenesis keeps the deck's terrain"
            );
        }
        assert!(!counts_as_water(HURRICANE, 1, 42));
        assert!(!counts_as_water(HURRICANE, 1, 0));
        assert!(counts_as_water(HURRICANE, 2, 0));
        assert!(counts_as_water(182, 2, 7));
    }

    #[test]
    fn water_test_jumps() {
        // The jz at the end of the replaced test goes to WATER; the fall-through is NOT_WATER.
        assert_eq!(WATER_TEST + 18 + WATER_TEST_OLD[17] as u32, WATER);
        assert_eq!(WATER_TEST + 18, NOT_WATER);
    }

    #[test]
    fn jumps_stay_in_the_cast_routine() {
        // The original jz goes to the fizzle path; the run path follows the 6 replaced bytes.
        assert_eq!(RESULT_TEST + 6 + RESULT_TEST_OLD[5] as u32, FIZZLE);
        assert_eq!(RESULT_TEST + 6, RUN);
        const { assert!(STOP > FIZZLE && STOP < 0x005B_A737) };
    }
}
