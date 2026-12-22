//! casting-skill: a party member casts a spell with the skill of the book it is in (docs/re/skills.md "Which skill
//! casts a spell").
//!
//! The cast 0x5B97D0 (caster record at [ebp+8], spell id at [ebp−0x44]) asks 0x552750 for the class's casting skill
//! once, `call 0x402A86` at 0x5B9895. The index it returns gives the skill value (0x5F0020) and goes on to 0x5BA4D0,
//! so the fizzle, the strength and the training all follow it. So a Thaumaturge who becomes a Wizard casts Pagan
//! spells with Sorcery, however high the Alchemistry. The call is pointed at a stub here:
//! - `mode = "higher"`: the best of the class's casting skill and the known skills of the spell's books.
//! - `mode = "strict"`: the best of the known skills of the spell's books; the class's when none is known.
//!
//! The books are SPELLDAT.DBS bytes +2..+6 (circle in Sorcery, Holy, Unholy, Pagan, Sage; 0 = not in it). Which
//! skill goes with a book is this mod's choice (the game only ties a skill to a class): the skill the book's own
//! class casts with. Spells in no book (Arcanum, Eldritch, special ones) keep the class's skill.
//!
//! `train`: the learn routine 0x5F35E0 (record at [ebp−0x10], skill [ebp+8], reason [ebp+0xC], new total
//! [ebp−0x24]) asks 0x552B70 for the class's points per +1, `call 0x402586` at 0x5F36F4; a class that doesn't cast
//! with a skill has 0 there (never). For a cast (reasons 0x19, 0x1A) with a skill that isn't the class's own, the
//! stub gives the number of the class the skill belongs to (Wizard, Cleric, Necromancer, Thaumaturge), read through
//! the same routine; also this mod's choice, as the game doesn't store the old class. GPC.DBS isn't written (the
//! training mod overlays it). While the number was 0 up to 30 points can have piled up, so one cast raises by 1 at most.
//! In the shipped game only a fizzle (0x1A) gets here: the branch for a cast that worked (0x19) is never reached, and
//! Necromancy lists only that one, so casting never trains it, for a Necromancer either. The training mod sends 0x19
//! (its cast.rs; one setting per casting skill), with the skill picked here.
//!
//! Party members only: monsters, scripts, items and racial powers don't pass here or keep the game's answer.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard, toml};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

pub const ID: &str = "casting-skill";

pub static MOD: ModDef = ModDef {
    id: "casting-skill",
    about: "After a class change, cast a spell with the casting skill of the book it is in, not only the new class's.",
    enabled: false,
    defaults: "# Which skill the party casts a spell with. Sorcery and Sage spells go with Sorcery, Holy with Litany,\n\
               # Unholy with Necromancy, Pagan with Alchemistry.\n\
               # \"higher\": the better of your class's casting skill and the spell's own; never worse than the game.\n\
               # \"strict\": only the spell's own skill, even when your class's is better; the best of them for a\n\
               # spell in several books, and your class's when you know none of them.\n\
               mode = \"higher\"\n\
               # The game trains a casting skill only now and then, when a spell cast with it fizzles (never\n\
               # Necromancy); the training mod adds casts that work, Necromancy's too.\n\
               # true = that also works for a skill that isn't your class's own, at the rate of the class it\n\
               # belongs to. false = the game's own rule: only if your class can train that skill anyway.\n\
               train = true",
    init,
};

pub const ALCHEMISTRY: u8 = 1;
pub const NECROMANCY: u8 = 34;
pub const SORCERY: u8 = 43;
pub const LITANY: u8 = 46;

/// The skill of each book, in SPELLDAT order (+2..+6): Sorcery, Holy, Unholy, Pagan, Sage.
const BOOK_SKILL: [u8; 5] = [SORCERY, LITANY, NECROMANCY, ALCHEMISTRY, SORCERY];

/// Which skill casts a spell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    /// The game's: the class's casting skill.
    #[default]
    Class,
    Higher,
    Strict,
}

impl Rule {
    fn parse(s: Option<&str>) -> Result<Rule, String> {
        match s {
            None | Some("higher") => Ok(Rule::Higher),
            Some("strict") => Ok(Rule::Strict),
            Some(o) => Err(format!("mode: \"{o}\" is not \"higher\" or \"strict\"")),
        }
    }
}

static RULE: AtomicU8 = AtomicU8::new(0);
static TRAIN: AtomicBool = AtomicBool::new(false);

/// The rule in force (for the info texts).
pub fn rule() -> Rule {
    match RULE.load(Ordering::Relaxed) {
        1 => Rule::Higher,
        2 => Rule::Strict,
        _ => Rule::Class,
    }
}

/// Casts train a skill that isn't the class's own.
pub fn trains() -> bool {
    rule() != Rule::Class && TRAIN.load(Ordering::Relaxed)
}

/// The skill a spell is cast with. `circles` = the spell's circle in each book; `skill(n)` = the caster's value in
/// skill n, None when not known. Ties go to the class's skill.
pub fn pick(rule: Rule, class: u8, circles: [u8; 5], skill: impl Fn(u8) -> Option<i32>) -> u8 {
    let mut best = match rule {
        Rule::Class => return class,
        Rule::Higher => Some((class, skill(class).unwrap_or(0))),
        Rule::Strict => None,
    };
    for (n, circle) in BOOK_SKILL.into_iter().zip(circles) {
        let Some(v) = skill(n).filter(|_| circle != 0) else {
            continue;
        };
        if best.is_none_or(|(_, b)| v > b || (v == b && n == class)) {
            best = Some((n, v));
        }
    }
    best.map_or(class, |b| b.0)
}

/// The class a casting skill belongs to, whose points per +1 off-class casts use.
pub fn home_class(skill: u8) -> Option<u8> {
    match skill {
        SORCERY => Some(2),
        LITANY => Some(3),
        ALCHEMISTRY => Some(4),
        NECROMANCY => Some(5),
        _ => None,
    }
}

/// Points per +1 for a cast with a skill that isn't the class's own: the better of the class's number (`own`, 0 =
/// never) and the home class's.
pub fn cast_threshold(own: i32, home: i32) -> i32 {
    match (own, home) {
        (0, h) => h,
        (o, 0) => o,
        (o, h) => o.min(h),
    }
}

/// The number the learn routine gets: `total` itself when the points would raise the skill more than once.
fn one_raise(threshold: i32, total: i32) -> i32 {
    if threshold > 0 && total >= 2 * threshold {
        total
    } else {
        threshold
    }
}

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// `call 0x402A86` (thunk of 0x552750, class -> casting skill): `push class; lea ecx, [ebp-0x15]` before it.
const PICK_CALL: u32 = 0x005B_9895;
const PICK_OLD: [u8; 5] = [0xE8, 0xEC, 0x91, 0xE4, 0xFF];
const CLASS_SKILL: u32 = 0x0040_2A86;
/// `call 0x402586` (thunk of 0x552B70, points per +1): `push class; push skill; lea ecx, [ebp-0x15]` before it.
const LEARN_CALL: u32 = 0x005F_36F4;
const LEARN_OLD: [u8; 5] = [0xE8, 0x8D, 0xEE, 0xE0, 0xFF];
const THRESHOLD: u32 = 0x0040_2586;
/// Thunk of 0x5F0020, a skill's value (thiscall: ECX = the record; skill, 0).
const SKILL_VALUE: u32 = 0x0040_8396;
/// A data pack record (cdecl: type, entry, record size, id).
const PACK_RECORD: u32 = 0x0056_6340;
/// Character record: size, the party's slots, a skill's flags (known: bits 0..1).
const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
const SKILL_FLAGS: usize = 0x20C;
/// Learn reasons of a cast: it worked (never reported by the shipped game), it fizzled.
const CAST_REASONS: [i32; 2] = [0x19, 0x1A];

static CLASS_SKILL_VA: AtomicUsize = AtomicUsize::new(0);
static THRESHOLD_VA: AtomicUsize = AtomicUsize::new(0);

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let rule = Rule::parse(ctx.settings().get("mode").and_then(toml::Value::as_str))?;
    let train = ctx.bool("train");
    #[cfg(target_arch = "x86")]
    {
        CLASS_SKILL_VA.store(ctx.va(CLASS_SKILL), Ordering::Relaxed);
        THRESHOLD_VA.store(ctx.va(THRESHOLD), Ordering::Relaxed);
        let call = |at: u32, to: usize| {
            let mut b = [0xE8, 0, 0, 0, 0];
            let rel = (to as u32).wrapping_sub(ctx.va(at) as u32 + 5);
            b[1..].copy_from_slice(&rel.to_le_bytes());
            b
        };
        let pick = call(PICK_CALL, stubs::pick as *const () as usize);
        let learn = call(LEARN_CALL, stubs::threshold as *const () as usize);
        ctx.patch(PICK_CALL, &PICK_OLD, &pick)?;
        if train {
            ctx.patch(LEARN_CALL, &LEARN_OLD, &learn)?;
        }
        // Published once every patch is in (an error undoes them all), so the texts never describe what isn't.
        TRAIN.store(train, Ordering::Relaxed);
        RULE.store(rule as u8, Ordering::Relaxed);
    }
    ctx.log(&format!("mode {rule:?}, train {train}"));
    Ok(())
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;

    /// Replaces the call at 0x5B9895 (thiscall; stack: return, class; `ret 4`).
    #[unsafe(naked)]
    pub extern "C" fn pick() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x44]", // spell id
            "push dword ptr [ebp + 8]",    // caster
            "push dword ptr [esp + 12]",   // class: above caster, spell, return
            "call {f}",
            "add esp, 12",
            "ret 4",
            f = sym cast_skill,
        )
    }

    /// Replaces the call at 0x5F36F4 (thiscall; stack: return, skill, class; `ret 8`).
    #[unsafe(naked)]
    pub extern "C" fn threshold() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x24]", // points with this lesson's
            "push dword ptr [ebp + 0xC]",  // reason
            "push dword ptr [ebp - 0x10]", // character
            "push dword ptr [esp + 20]",   // class: above three pushes, return, skill
            "push dword ptr [esp + 20]",   // skill: above four pushes, return
            "call {f}",
            "add esp, 20",
            "ret 8",
            f = sym learn_threshold,
        )
    }

    fn class_skill(class: i32) -> i32 {
        // SAFETY: the game's lookup; it ignores ECX.
        unsafe {
            let f: extern "thiscall" fn(usize, i32) -> i32 =
                core::mem::transmute(CLASS_SKILL_VA.load(Ordering::Relaxed));
            f(0, class)
        }
    }

    fn game_threshold(skill: i32, class: i32) -> i32 {
        // SAFETY: the game's lookup; it ignores ECX.
        unsafe {
            let f: extern "thiscall" fn(usize, i32, i32) -> i32 =
                core::mem::transmute(THRESHOLD_VA.load(Ordering::Relaxed));
            f(0, skill, class)
        }
    }

    fn is_party(ch: usize) -> bool {
        // SAFETY: the party pointer global.
        let game =
            unsafe { *(grim_runtime::va(grim_runtime::addr::PARTY_PTR) as *const u32) } as usize;
        let off = ch.wrapping_sub(game);
        game != 0 && ch != 0 && off.is_multiple_of(CHAR_SIZE) && off / CHAR_SIZE < PARTY_SLOTS
    }

    extern "C" fn cast_skill(class: i32, ch: usize, spell: i32) -> i32 {
        let own = class_skill(class);
        guard::call_or(
            ID,
            || {
                if !is_party(ch) || !(1..256).contains(&spell) || !(0..50).contains(&own) {
                    return own;
                }
                // SAFETY: the pack's record lookup (16 bytes a spell) and a party record's skills.
                let circles = unsafe {
                    let f: extern "C" fn(u32, u32, u32, u32) -> usize =
                        core::mem::transmute(grim_runtime::va(PACK_RECORD));
                    let p = f(0xD, 4, 0x10, spell as u32);
                    if p == 0 {
                        return own;
                    }
                    *((p + 2) as *const [u8; 5])
                };
                let value = |n: u8| unsafe {
                    let known = *((ch + SKILL_FLAGS + 4 * usize::from(n)) as *const u8) & 3 != 0;
                    let f: extern "thiscall" fn(usize, i32, i32) -> i32 =
                        core::mem::transmute(grim_runtime::va(SKILL_VALUE));
                    known.then(|| f(ch, i32::from(n), 0))
                };
                i32::from(super::pick(rule(), own as u8, circles, value))
            },
            || own,
        )
    }

    extern "C" fn learn_threshold(
        skill: i32,
        class: i32,
        ch: usize,
        reason: i32,
        total: i32,
    ) -> i32 {
        let own = game_threshold(skill, class);
        guard::call_or(
            ID,
            || {
                let Some(home) = u8::try_from(skill).ok().and_then(home_class) else {
                    return own;
                };
                if !CAST_REASONS.contains(&reason) || !is_party(ch) || class_skill(class) == skill {
                    return own;
                }
                let home = game_threshold(skill, i32::from(home));
                one_raise(cast_threshold(own, home), total)
            },
            || own,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGAN: [u8; 5] = [0, 0, 0, 3, 0];
    const HOLY_PAGAN: [u8; 5] = [0, 2, 0, 3, 0];

    fn skills(list: &'static [(u8, i32)]) -> impl Fn(u8) -> Option<i32> {
        move |n| list.iter().find(|s| s.0 == n).map(|s| s.1)
    }

    #[test]
    fn off_by_default_with_both_modes() {
        assert!(!MOD.enabled);
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(Rule::parse(t["mode"].as_str()), Ok(Rule::Higher));
        assert_eq!(t["train"].as_bool(), Some(true));
        assert_eq!(Rule::parse(Some("strict")), Ok(Rule::Strict));
        assert!(Rule::parse(Some("best")).is_err());
    }

    #[test]
    fn a_new_wizard_keeps_the_old_alchemistry() {
        let s = skills(&[(SORCERY, 10), (ALCHEMISTRY, 80)]);
        assert_eq!(pick(Rule::Class, SORCERY, PAGAN, &s), SORCERY);
        assert_eq!(pick(Rule::Higher, SORCERY, PAGAN, &s), ALCHEMISTRY);
        assert_eq!(pick(Rule::Strict, SORCERY, PAGAN, &s), ALCHEMISTRY);
    }

    #[test]
    fn the_modes_differ_when_the_class_skill_is_better() {
        let s = skills(&[(SORCERY, 80), (ALCHEMISTRY, 10)]);
        assert_eq!(pick(Rule::Higher, SORCERY, PAGAN, &s), SORCERY);
        assert_eq!(pick(Rule::Strict, SORCERY, PAGAN, &s), ALCHEMISTRY);
    }

    #[test]
    fn several_books_take_the_best_and_ties_the_class() {
        let s = skills(&[(SORCERY, 90), (LITANY, 40), (ALCHEMISTRY, 30)]);
        assert_eq!(pick(Rule::Strict, SORCERY, HOLY_PAGAN, &s), LITANY);
        let s = skills(&[(LITANY, 40), (ALCHEMISTRY, 40)]);
        for class in [LITANY, ALCHEMISTRY] {
            assert_eq!(pick(Rule::Strict, class, HOLY_PAGAN, &s), class);
            assert_eq!(pick(Rule::Higher, class, HOLY_PAGAN, &s), class);
        }
    }

    #[test]
    fn no_known_skill_or_no_book_keeps_the_class() {
        let s = skills(&[(SORCERY, 20), (LITANY, 90)]);
        for r in [Rule::Higher, Rule::Strict] {
            assert_eq!(pick(r, SORCERY, PAGAN, &s), SORCERY);
            assert_eq!(pick(r, SORCERY, [0; 5], &s), SORCERY);
        }
    }

    #[test]
    fn off_class_casts_train_at_the_home_rate_one_step_at_a_time() {
        assert_eq!(cast_threshold(0, 6), 6);
        assert_eq!(cast_threshold(28, 6), 6);
        assert_eq!(cast_threshold(0, 0), 0);
        // The learn routine's loop.
        let raises = |thr: i32, mut total: i32| {
            let t = one_raise(thr, total);
            let mut n = 0;
            while t != 0 && t <= total {
                n += 1;
                total -= t;
            }
            (n, total)
        };
        assert_eq!(raises(6, 5), (0, 5));
        assert_eq!(raises(6, 11), (1, 5));
        assert_eq!(raises(6, 12), (1, 0));
        assert_eq!(raises(6, 32), (1, 0));
        assert_eq!(raises(10, 32), (1, 0));
        assert_eq!(raises(0, 32), (0, 32));
    }
}
