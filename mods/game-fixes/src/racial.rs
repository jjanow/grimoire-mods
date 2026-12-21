//! **Racial powers of created characters at the race table's minimum** (community: the Aeorb's Mind Flay, the
//! Vamphyr's Charm, the Saurian's Stinking Bile "never work"; notes: docs/re/spells.md, "Racial powers").
//!
//! The race table is SPELLGRP.DBS group 0 (data type 0xD, entry 7; 0x50 bytes: 16 spell ids by race − 1, power
//! minimum at +0x30, maximum at +0x40). Character creation (0x4EB390) stores the **minimum** row as the power
//! (+0x3EF, 1 for every race), while NPCs who join (0x5E52F0) store the **maximum** (Mind Flay 7, Firebreath 7,
//! Stinking Bile 4, Dread 3, Charm 3). With power 1 the save gate's attack is 1 × 30 × skill / 100, so a Quick
//! Start Aeorb's Mind Flay can never land.
//!
//! The racial skill (skill slot 0: bytes +0x209..+0x20B, 4..24 at creation) never changes either: it is not on
//! the skill sheet, and the training table (GPC.DBS, read by the learn routine 0x5F35E0) lists no training
//! events and a threshold of 0 for it, so the learn call a cast makes (0x5BA4D0: on a fizzle whose Wisdom roll
//! passes; the one for a success is never reached) does nothing. A cast fizzles when a roll of 1..skill is below the spell's difficulty (SPELLDAT +10,
//! low nibble) + power + Fizzle Field (0x5BA190), so at the maximum power a low-skill character fizzles every
//! time (Quick Start's Galen, skill 5: Mind Flay at 7 on the rig), while at power 1 the attack can't beat a save.
//!
//! `racial_power` hooks the cast (0x5B9AA0; the USE POWER handler 0x593550 has copied the stored power into the order,
//! +0x3DD): for a party member casting their race's power with a stored power below the race's maximum (created
//! characters; NPCs who joined already have the maximum), the power becomes the one with the best chance to work
//! for that character's skill: the best expected effect, chance not to fizzle × chance to beat the save (against
//! a reference resistance of 25) × power, up to the race's maximum and what the vitality pays (SPELLDAT +7
//! × power, 0x5BA4D0). `racial_skill_training` lets the racial skill train as other skills do: the learn routine
//! gets, for skill 0, 1 point on a fizzle and 2 on a success (the order of the casting skills' entries; the game
//! never reports a success, so in play only fizzles count) and a level every 8 points.

use super::{ID, RECORD_VA, game};
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Learn routine (thiscall: character; stack: skill index, reason; `ret 8`) → 1 learned. Same prologue.
const LEARN: u32 = 0x005F_35E0;
/// Learn reasons the cast passes (0x5BA6DD, 0x5BA711): a fizzle and a success.
const REASON_FIZZLE: u32 = 0x1A;
const REASON_SUCCESS: u32 = 0x19;
/// Points per racial skill level (the casting skills' thresholds are 6..14).
const RACIAL_THRESHOLD: u32 = 8;
/// Character: class byte (the learn routine skips classes 16 and up), skill slot 0 bytes and flags.
const CLASS: usize = 0x2C;
const SKILL0: usize = 0x209;
const SKILL0_FLAGS: usize = 0x20C;
/// Character: Fizzle Field (condition 30) now.
const FIZZLE_FIELD: usize = 0x40 + 30 * 0xB;
/// Racial-power cast (thiscall: combat object; stack: the character; `ret 4`). Prologue `push ebp; mov ebp,
/// esp; push -1`.
const CAST_POWER: u32 = 0x005B_9AA0;
const CAST_POWER_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

/// Character record: size, and the slots the party has (game object + i × size, i = 0..7).
const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
/// Character: race byte (1 = Human … 16).
const RACE: usize = 0x2A;
/// Character: vitality now (condition 3: short at +0x40 + 3 × 0xB, as 0x5EFFF0 reads it).
const VITALITY: usize = 0x40 + 3 * 0xB;
/// Character: the order's spell id and power (dwords, written by the orders screen).
const ORDER_SPELL: usize = 0x3D9;
const ORDER_POWER: usize = 0x3DD;

/// Data type 0xD (the DBS tables): entry 7 SPELLGRP (0x50-byte groups, group 0 = races), entry 4 SPELLDAT (16
/// bytes per spell; byte +7 = vitality cost per power level).
const DBS: u32 = 0xD;
const SPELLGRP: u32 = 7;
const SPELLGRP_SIZE: u32 = 0x50;
const SPELLDAT: u32 = 4;
const SPELLDAT_SIZE: u32 = 0x10;
const RACE_MAX: usize = 0x40;
const SAVE_TYPE: usize = 1;
const COST_PER_POWER: usize = 7;
const DIFFICULTY: usize = 10;
const SAVE_BONUS: usize = 0xC;
/// Reference resistance for the save chance in the power choice.
const REF_RESISTANCE: u32 = 25;

static CAST_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LEARN_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Racial skill levels gained (the first few are logged).
static LEARNED: AtomicU32 = AtomicU32::new(0);
/// Raised casts logged so far (the first few, to show it working).
static LOGGED: AtomicU32 = AtomicU32::new(0);

fn record(entry: u32, size: u32, index: u32) -> *const u8 {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the game's own data-pack lookup (0x566340), as 0x4F0740 calls it for SPELLDAT.
    unsafe {
        let f: RecordFn = std::mem::transmute(RECORD_VA.load(Ordering::Relaxed));
        f(DBS, entry, size, index)
    }
}

/// What the power choice needs to know about a cast.
struct Cast {
    /// Stored power (created characters 1) and the race's maximum.
    power: u32,
    max: u32,
    /// Vitality now and the cost per power level.
    vitality: i32,
    cost: u32,
    /// Racial skill, the spell's difficulty (0 = never fizzles) and the caster's Fizzle Field.
    skill: u32,
    difficulty: u32,
    fizzle_field: u32,
    /// Save type (0 = no save) and the save bonus.
    save: bool,
    bonus: u32,
}

/// The save bonus 0x60D440 gives a spell: 25 for bit 24 of SPELLDAT dword +0xC, 50 for bit 25 … 150 for bit 29.
fn save_bonus(word: u32) -> u32 {
    (24..30)
        .filter(|b| word >> b & 1 != 0)
        .map(|b| 25 * (b - 23))
        .sum()
}

/// The power with the best expected effect (chance not to fizzle × chance to land × power; ties: the higher
/// one), from the stored power up to the race's
/// maximum and what the vitality pays. Never below the stored power.
fn chosen_power(c: &Cast) -> u32 {
    let mut best = (0u64, c.power);
    for p in c.power..=c.max {
        if c.cost * p > c.vitality.max(0) as u32 {
            break;
        }
        // Rolls of 1..skill that don't fizzle (0x5BA190: fizzle if roll < difficulty + power + Fizzle Field).
        let ok = if c.difficulty == 0 {
            c.skill.max(1) as u64
        } else {
            (c.skill + 1).saturating_sub(c.difficulty + p + c.fizzle_field) as u64
        };
        let lands = if c.save {
            // Attack (0x5BB750) against a roll of 1..(resistance + bonus): it lands when the roll is below it.
            let attack = p * 30 * c.skill / 100;
            attack.saturating_sub(1).min(REF_RESISTANCE + c.bonus) as u64
        } else {
            1
        };
        let score = ok * lands * p as u64;
        if score >= best.0 && score > 0 {
            best = (score, p);
        }
    }
    best.1
}

extern "C" fn before_cast(ch: *mut u8) {
    guard::call_or(
        ID,
        || {
            let g = game();
            if g.is_null() || ch.is_null() {
                return;
            }
            let off = (ch as usize).wrapping_sub(g as usize);
            if !off.is_multiple_of(CHAR_SIZE) || off / CHAR_SIZE >= PARTY_SLOTS {
                return; // not a party member
            }
            // SAFETY: `ch` is one of the party's character records in the live game object.
            unsafe {
                let race = *ch.add(RACE) as usize;
                if race == 0 || race > 16 {
                    return;
                }
                let races = record(SPELLGRP, SPELLGRP_SIZE, 0);
                if races.is_null() {
                    return;
                }
                let spell = *races.add(race - 1) as u32;
                let order = (ch.add(ORDER_SPELL) as *const u32).read_unaligned();
                if spell == 0 || order != spell {
                    return; // not this race's power (Berserk, a cast spell)
                }
                let power = (ch.add(ORDER_POWER) as *const u32).read_unaligned();
                let max = *races.add(RACE_MAX + race - 1) as u32;
                if power >= max {
                    return;
                }
                let dat = record(SPELLDAT, SPELLDAT_SIZE, spell);
                if dat.is_null() {
                    return;
                }
                let skill = if *ch.add(SKILL0_FLAGS) & 3 == 0 {
                    0
                } else {
                    (0..3)
                        .map(|k| *(ch.add(SKILL0 + k) as *const i8) as i32)
                        .sum::<i32>()
                        .clamp(0, 200) as u32
                };
                let c = Cast {
                    power,
                    max,
                    vitality: (ch.add(VITALITY) as *const i16).read_unaligned() as i32,
                    cost: *dat.add(COST_PER_POWER) as u32,
                    skill,
                    difficulty: (*dat.add(DIFFICULTY) & 0xF) as u32,
                    fizzle_field: (ch.add(FIZZLE_FIELD) as *const i16).read_unaligned().max(0)
                        as u32,
                    save: *dat.add(SAVE_TYPE) != 0,
                    bonus: save_bonus((dat.add(SAVE_BONUS) as *const u32).read_unaligned()),
                };
                let new = chosen_power(&c);
                let (vitality, cost) = (c.vitality, c.cost);
                if new != power {
                    (ch.add(ORDER_POWER) as *mut u32).write_unaligned(new);
                    if LOGGED.fetch_add(1, Ordering::Relaxed) < 5 {
                        grim_runtime::log(&format!(
                            "{ID}: racial power {spell} (race {race}) cast at power {new} (stored {power}, race maximum {max}, racial skill {skill}, vitality {vitality}, cost {cost} a level)"
                        ));
                    }
                }
            }
        },
        || (),
    );
}

/// The learn routine for skill 0 (the racial skill): points as for the casting skills, a level every
/// `RACIAL_THRESHOLD` points, up to 100. Returns what the routine returns (1 = learned).
extern "C" fn racial_learn(ch: *mut u8, reason: u32) -> u32 {
    guard::call_or(
        ID,
        || {
            let gain = match reason {
                REASON_FIZZLE => 1,
                REASON_SUCCESS => 2,
                _ => return 0,
            };
            if ch.is_null() {
                return 0;
            }
            // SAFETY: the character the game passed to its learn routine.
            unsafe {
                let flags = ch.add(SKILL0_FLAGS);
                if *ch.add(CLASS) >= 16 || *flags & 3 == 0 {
                    return 0;
                }
                let mut points = (*flags >> 2 & 0x1F) as u32 + gain;
                let level = ch.add(SKILL0) as *mut i8;
                while points >= RACIAL_THRESHOLD {
                    points -= RACIAL_THRESHOLD;
                    if *level < 100 {
                        *level += 1;
                        if LEARNED.fetch_add(1, Ordering::Relaxed) < 5 {
                            grim_runtime::log(&format!(
                                "{ID}: racial skill trained to {} (base)",
                                *level
                            ));
                        }
                    }
                }
                *flags = *flags & 0x83 | ((points.min(30) as u8) & 0x1F) << 2;
            }
            1
        },
        || 0,
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x5B9AA0 (stack: return, character): calls `before_cast(character)`, every register and flag kept.
    #[unsafe(naked)]
    pub extern "C" fn cast_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            // The character: above 32 bytes of pushad, 4 of pushfd and the return address.
            "push dword ptr [esp + 40]",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_cast,
            t = sym CAST_TRAMP,
        )
    }

    /// At 0x5F35E0 (thiscall: ECX character; stack: return, skill, reason; `ret 8`): skill 0 is handled by
    /// `racial_learn`, every other skill by the game.
    #[unsafe(naked)]
    pub extern "C" fn learn_stub() {
        core::arch::naked_asm!(
            "cmp dword ptr [esp + 4], 0",
            "jne 2f",
            "push ecx",
            // The reason: above the saved ECX, the return address and the skill.
            "push dword ptr [esp + 12]",
            "push ecx",
            "call {f}",
            "add esp, 8",
            "pop ecx",
            "ret 8",
            "2:",
            "jmp dword ptr [{t}]",
            f = sym racial_learn,
            t = sym LEARN_TRAMP,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn hook_training(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the stub either runs the game's routine through the trampoline with everything as it was, or
    // returns as the routine does (`ret 8`, result in EAX, ECX kept); stored before the game runs.
    let t = unsafe {
        ctx.hook(
            LEARN,
            &CAST_POWER_PROLOGUE,
            detours::learn_stub as *const () as usize,
        )?
    };
    LEARN_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("the racial skill trains when the racial power is used");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn hook_training(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(target_arch = "x86")]
pub fn hook(ctx: &mut ModCtx) -> Result<(), String> {
    super::GAME_PTR_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            CAST_POWER,
            &CAST_POWER_PROLOGUE,
            detours::cast_stub as *const () as usize,
        )?
    };
    CAST_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("racial powers are cast at the power that does the most for the racial skill (up to the race's maximum)");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn hook(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mind_flay(skill: u32, vitality: i32) -> Cast {
        Cast {
            power: 1,
            max: 7,
            vitality,
            cost: 6,
            skill,
            difficulty: 1,
            fizzle_field: 0,
            save: true,
            bonus: 25,
        }
    }

    #[test]
    fn bonus_bits() {
        assert_eq!(save_bonus(0x0110_5004), 25); // Mind Flay
        assert_eq!(save_bonus(0x0219_181C), 50); // Charm
        assert_eq!(save_bonus(0x0C00_0000), 175); // Suffocate: 75 + 100
    }

    #[test]
    fn best_odds() {
        // Galen, skill 5: rolls that don't fizzle × landing × power: 1 → 0, 2 → 3·2·2, 3 → 2·3·3, 4 → 1·5·4,
        // 5 and up always fizzle.
        assert_eq!(chosen_power(&mind_flay(5, 44)), 4);
        // Skill 24: the maximum (17 rolls of 24 don't fizzle, attack 50 always lands).
        assert_eq!(chosen_power(&mind_flay(24, 44)), 7);
        // Skill 100: no fizzle worry, the maximum.
        assert_eq!(chosen_power(&mind_flay(100, 44)), 7);
        // Vitality caps it: 13 pays for power 2 at most.
        assert!(chosen_power(&mind_flay(100, 13)) <= 2);
        // Nothing affordable, or no skill: the stored power, as the game had it.
        assert_eq!(chosen_power(&mind_flay(24, 3)), 1);
        assert_eq!(chosen_power(&mind_flay(0, 44)), 1);
        // No save (Firebreath, 12 a level): chance not to fizzle × power.
        let fire = Cast {
            cost: 12,
            save: false,
            bonus: 0,
            difficulty: 2,
            ..mind_flay(24, 100)
        };
        assert_eq!(chosen_power(&fire), 7);
    }
}
