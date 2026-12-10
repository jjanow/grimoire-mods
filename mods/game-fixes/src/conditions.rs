//! **Condition modifiers land on the wrong stats** (notes: docs/re/character.md, "Bug: condition modifiers land on
//! the wrong attributes"; docs/re/combat.md, "Conditions").
//!
//! 0x5F14F0 recomputes what the active conditions do to a character (party members and monsters alike) whenever a
//! condition's value changes. For each active condition n (5..30) it walks the CONDMODS row's attribute percents
//! (attributes 1..11) and resistance percents (resistances 1..16) and keeps the smallest non-zero one in the
//! attribute's condition-percent byte (+0x197 + 4·attribute) and the resistance's (+0x1C8 + 4·resistance). But
//! both the old-value read and the store index with the condition number ([ebp−0x20]) instead of the attribute
//! ([ebp−0x24]) or resistance ([ebp−0x28]) loop counter, so: Encumbrance halves Constitution (not Speed and
//! Agility), Fear and Confusion hit Metabolism and Destiny, conditions 12..28 add their percent to a resistance's
//! magic part (+0x1C7 + 4·(n − 12), e.g. Berserk: System +75; Irritation: resistance slot 0 +80, which nothing
//! ever decays), and conditions 17..30 overwrite skill flag bytes (+0x20C + 4·(n − 17): known bits 0–1,
//! training points 2–6, "improved" 7), which can make an unknown skill known (Disease: Ancient History,
//! Paralysis: Archery) or a known one with enough training points unknown (Charm: Alchemistry, Insanity:
//! Ninjitsu). Seen on the rig (s36).
//!
//! `condition_modifiers` changes the displacement of the four index loads (0x5F160F, 0x5F1634: `E0` → `DC`;
//! 0x5F167F, 0x5F16A4: `E0` → `D8`), so each percent lands on the attribute or resistance it is for and skill
//! bytes are never touched. Both readers (0x5F0280, 0x5F0DC0) read the bytes unsigned, so Berserk's 150 % works.
//!
//! Save games: the percent bytes are rebuilt from scratch at the next condition change; the stray magic parts of
//! resistances 1..16 decay by 10 % a pass (0x5F3080) and vanish; resistance slot 0's (left by a past Irritation)
//! never decays and is left as it is (it has no name and is only read by the Curse/Encumbrance turn-loss save).
//! Skill flag bytes the bug changed can't be told from real ones (training points use the same bits), so they
//! stay as they are.
//!
//! **Old age 90 for every race** (notes: docs/re/character.md, "Aging"). Character creation (0x4EB450) calls
//! 0x550ED0, which fills start age, a maximum and old age (+0x3FE, +0x400, +0x402) from a 15-row table built
//! on its stack (row 0: 20/100/90, then one row per race: Human 70, Drow 180, Barrower 500, Wolfin 60, Feyfolk
//! 800, Saurian 50, Naga 1200, Drake 2000, Rhattu 40, Leonar 80, Aeorb 9000, Durendil 10000, Vamphyr 16000,
//! Giant 900). The row test is `race < 1 or race < 14 → row 0` (`jl` at 0x55113A where `jg` was meant: with
//! it, races 15 and up would read past the table), so every race but the Giant gets old age 90. Only old age is
//! ever read (the yearly aging 0x59AD70: from that age STR, CON, SPE, AGI and MET lose 10 % of their base each
//! year); creation rolls the age 18..24 itself. `old_age` turns the `jl` into `jg`, and, for characters made
//! before (the Quick Start party and every saved one hold row 0), refreshes a party member whose three values
//! are still row 0's (and whose race is 1..13) from the fixed routine just before each yearly aging pass.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// 0x5F14F0's four index loads of the condition counter `[ebp-0x20]`, and the loop counter each should read:
/// `[ebp-0x24]` (attributes) for the first two, `[ebp-0x28]` (resistances) for the last two.
const MOD_LOADS: [(u32, [u8; 3], [u8; 3]); 4] = [
    // mov eax,[ebp-0x20] before movzx edx,byte [ecx+eax*4+0x197] (old value)
    (0x005F_160F, [0x8B, 0x45, 0xE0], [0x8B, 0x45, 0xDC]),
    // mov edx,[ebp-0x20] before mov [eax+edx*4+0x197],cl (store)
    (0x005F_1634, [0x8B, 0x55, 0xE0], [0x8B, 0x55, 0xDC]),
    // mov ecx,[ebp-0x20] before movzx eax,byte [edx+ecx*4+0x1C8] (old value)
    (0x005F_167F, [0x8B, 0x4D, 0xE0], [0x8B, 0x4D, 0xD8]),
    // mov eax,[ebp-0x20] before mov [ecx+eax*4+0x1C8],dl (store)
    (0x005F_16A4, [0x8B, 0x45, 0xE0], [0x8B, 0x45, 0xD8]),
];

/// 0x550ED0: `cmp eax, 0xE; jl` (race < 14 → row 0) after `race < 1 → row 0`; `jg` picks the race's row.
const OLD_AGE_TEST: u32 = 0x0055_113A;
const OLD_AGE_TEST_OLD: [u8; 2] = [0x7C, 0x0F];
const OLD_AGE_TEST_NEW: [u8; 2] = [0x7F, 0x0F];
/// 0x550ED0 (thiscall, ECX unused; stack: the character; `ret 4`): writes +0x3FE, +0x400, +0x402.
const SET_AGES: u32 = 0x0055_0ED0;
/// Yearly aging 0x59AD70 (no arguments): `push ebp; mov ebp, esp; sub esp, 0xC`.
const AGING: u32 = 0x0059_AD70;
const AGING_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];

/// Character record size, the party's slots, race byte and the three age words.
const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
const RACE: usize = 0x2A;
const AGES: usize = 0x3FE;
/// Row 0 of the table: what every race but the Giant got.
const ROW0: [u16; 3] = [20, 100, 90];
/// Races whose row differs from row 0 (Human 1 .. Vamphyr 13; Giants, 14, already get theirs).
const FIXED_RACES: std::ops::RangeInclusive<u8> = 1..=13;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static SET_AGES_VA: AtomicUsize = AtomicUsize::new(0);
static AGING_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Characters refreshed so far (each logged).
static REFRESHED: AtomicU32 = AtomicU32::new(0);

/// Set once each fix is in (the `info` mod describes the fixed game then).
pub static MODIFIERS_ON: AtomicBool = AtomicBool::new(false);
pub static OLD_AGE_ON: AtomicBool = AtomicBool::new(false);

/// Condition modifiers on the attribute or resistance they are for.
pub fn fix_modifiers(ctx: &mut ModCtx) -> Result<(), String> {
    for (at, old, new) in MOD_LOADS {
        ctx.patch(at, &old, &new)?;
    }
    ctx.log("condition modifiers land on the attribute or resistance they are for (skill flags untouched)");
    MODIFIERS_ON.store(true, Ordering::Relaxed);
    Ok(())
}

/// Whether a record's three age words are still row 0's for a race that has its own row.
fn needs_refresh(race: u8, ages: [u16; 3]) -> bool {
    FIXED_RACES.contains(&race) && ages == ROW0
}

/// Before the yearly aging pass: party members still holding row 0 get their race's row.
extern "C" fn before_aging() {
    guard::call_or(
        ID,
        || {
            let at = GAME_VA.load(Ordering::Relaxed);
            let set = SET_AGES_VA.load(Ordering::Relaxed);
            if at == 0 || set == 0 {
                return;
            }
            // SAFETY: the exe's game-object global; the party's eight records follow it (0x59AD70 walks them).
            let party = unsafe { *(at as *const usize) } as *mut u8;
            if party.is_null() {
                return;
            }
            for i in 0..PARTY_SLOTS {
                // SAFETY: a party record slot inside the live game object.
                unsafe {
                    let ch = party.add(i * CHAR_SIZE);
                    let w = ch.add(AGES) as *const u16;
                    let ages = [
                        w.read_unaligned(),
                        w.add(1).read_unaligned(),
                        w.add(2).read_unaligned(),
                    ];
                    let race = *ch.add(RACE);
                    if !needs_refresh(race, ages) {
                        continue;
                    }
                    call_set_ages(set, ch);
                    let old = w.add(2).read_unaligned();
                    if REFRESHED.fetch_add(1, Ordering::Relaxed) < 16 {
                        grim_runtime::log(&format!(
                            "{ID}: party slot {i} (race {race}): old age 90 -> {old}"
                        ));
                    }
                }
            }
        },
        || (),
    );
}

#[cfg(target_arch = "x86")]
unsafe fn call_set_ages(f: usize, ch: *mut u8) {
    type SetAges = unsafe extern "thiscall" fn(*mut u8, *mut u8);
    // SAFETY: the game's own routine (patched to read the race's row), called as creation calls it.
    unsafe {
        let f: SetAges = std::mem::transmute(f);
        f(std::ptr::null_mut(), ch);
    }
}

#[cfg(not(target_arch = "x86"))]
unsafe fn call_set_ages(_: usize, _: *mut u8) {}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x59AD70: `before_aging()`, every register and flag kept, then the aging pass.
    #[unsafe(naked)]
    pub extern "C" fn aging_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_aging,
            t = sym AGING_TRAMP,
        )
    }
}

/// Old age from the race table: new characters at creation, older ones before the next yearly aging pass.
#[cfg(target_arch = "x86")]
pub fn fix_old_age(ctx: &mut ModCtx) -> Result<(), String> {
    ctx.patch(OLD_AGE_TEST, &OLD_AGE_TEST_OLD, &OLD_AGE_TEST_NEW)?;
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    SET_AGES_VA.store(ctx.va(SET_AGES), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            AGING,
            &AGING_PROLOGUE,
            detours::aging_stub as *const () as usize,
        )?
    };
    AGING_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("old age comes from the race table (Human 70, Drow 180, ...), not 90 for every race");
    OLD_AGE_ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn fix_old_age(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_patches_change_one_displacement() {
        for (_, old, new) in MOD_LOADS {
            assert_eq!(old[..2], new[..2]);
            assert_eq!(old[2], 0xE0);
            assert!(new[2] == 0xDC || new[2] == 0xD8);
        }
    }

    #[test]
    fn refresh_only_row0_records() {
        assert!(needs_refresh(1, ROW0));
        assert!(needs_refresh(13, ROW0));
        assert!(!needs_refresh(14, [100, 1000, 900]));
        assert!(!needs_refresh(14, ROW0));
        assert!(!needs_refresh(0, ROW0));
        assert!(!needs_refresh(1, [20, 120, 70]));
    }
}
