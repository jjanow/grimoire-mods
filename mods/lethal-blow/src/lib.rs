//! lethal-blow: balance options for Lethal Blow (docs/re/lethal-blow.md; combat.md step 14).
//!
//! The attack routine 0x5CF0F0 (attacker A = [ebp+8], target T = [ebp−0x3C]) checks Lethal Blow after every hit
//! that did damage (0x5D1E40..0x5D1F74): L = A's Lethal Blow (0x5F0020(27)), h = T's hit point % **after** the
//! hit (0x5F13F0(1): clamp(0, max, cur) × 100 / max, cur at +0x4B, max at +0x4F). With a lethal weapon (or an
//! Assassin or Jester bare-handed at 75+), T alive and L > 0: if random 1..L > h (0x496450 through 0x4016F9) and
//! T fails the System save 0x5F0F10(1, L, h) (saved unless random 1..(System + h) < L; System ≥ 240 always
//! saves), T loses its pre-hit hit points ([ebp−0x134], read by 0x5EFFF0(1) before the damage) and dies. A
//! success trains Lethal Blow by 1 point (reason "Critical Hit"; 6 to 12 points per +1 by class). Nothing in this
//! depends on DIFFICULTY LEVEL, and with high Speed every one of several hits a round is another try.
//!
//! Three options, each a `call` in that block pointed at a stub here:
//! - `difficulty_save` (on): when T is not a party member, the save's bonus (h) gets `save_per_level` × DIFFICULTY
//!   LEVEL (game.cfg +0x0C, 0x6C34CC, read live: NOVICE 0 .. SUPERHERO 4). NOVICE plays as the game does; the
//!   party's own saves against monsters' Lethal Blow are left alone.
//! - `pre_hit_percent` (off): h is T's hit point % before the hit (from [ebp−0x134]), for both the roll and the
//!   save, so a foe at full health can't be killed outright by one blow.
//! - `once_per_round` (off): each attacker gets one Lethal Blow roll per combat round, however many hits land.
//!   The round is the combat object's counter +0x262 (object at 0x6C36B8; 0x5C5FB0 counts it up, 0x5C4DB0 sets
//!   it to 0 at each fight's set-up, which is hooked here so a new fight starts clean).
//!
//! Tuning mode (`tuning`, off; 2.126): the `tuning_` settings plug into the same three calls, the same for both
//! sides, and with all of them at their defaults Lethal Blow plays as the game has it (no call is redirected for a
//! setting at its default). `tuning_targets` picks the side being hit that they apply to; blows on the other side
//! go to the game's own calls unchanged. Skill % scales L for both the roll and the save; the save bonus and the
//! difficulty share add to the save's bonus; the chance cap thins out kills the game's two rolls let through (keep
//! with probability cap / P, P the exact chance of those rolls: P(1..L' > h) x P(1..(R + bonus) < L'), R the
//! System save 0x5F0DC0(1) through 0x401014, rand(n < 1) = 0 always kills); tries per round generalises
//! `once_per_round`. A save forced by the cap skips the game's save routine's side effect (a party member's
//! chance at +1 System), which only a real save grants. Tuning can't run with the three options above: the
//! loader refuses it then (one log line) and the manager turns the others off when tuning is turned on.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard, toml};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub const ID: &str = "lethal-blow";

pub static MOD: ModDef = ModDef {
    id: "lethal-blow",
    about: "Lethal Blow balance: harder to land at higher DIFFICULTY LEVEL, two optional limits, or a tuning mode.",
    enabled: true,
    defaults: "# Each DIFFICULTY LEVEL above NOVICE adds save_per_level to a foe's System save against your Lethal\n\
               # Blow (SUPERHERO: 4 x). NOVICE plays as the game does. Monsters' Lethal Blow on you is unchanged.\n\
               difficulty_save = true\n\
               # 0 to 100.\n\
               save_per_level = 25\n\
               # Judge Lethal Blow on the foe's hit point % before the hit, not after it (no one-blow kills from\n\
               # full health). Both sides.\n\
               pre_hit_percent = false\n\
               # One Lethal Blow roll per attacker per combat round, however many hits land. Both sides.\n\
               once_per_round = false\n\
               # Tuning mode: set Lethal Blow to your taste with the tuning_ settings below. They treat both sides\n\
               # alike, and with every one at its default Lethal Blow plays as the game has it. Can't be on with\n\
               # difficulty_save, pre_hit_percent or once_per_round: turning it on turns those off.\n\
               tuning = false\n\
               # Which blows the tuning changes, by who is hit: \"both\", \"foes\" (your Lethal Blow on monsters)\n\
               # or \"party\" (monsters' Lethal Blow on you). Blows on the other side play as the game has them.\n\
               tuning_targets = \"both\"\n\
               # How much of the attacker's Lethal Blow skill counts, in % (50 halves it, 0 turns it off). (0 to 200)\n\
               tuning_skill_percent = 100\n\
               # Judge the kill on the target's hit point % \"after\" the hit (as the game) or \"before\" it (nothing\n\
               # at full health dies in one blow).\n\
               tuning_health = \"after\"\n\
               # Added to the target's System save against Lethal Blow; higher means fewer kills. (0 to 200)\n\
               tuning_save_bonus = 0\n\
               # Highest kill chance one hit can have, in % (100 = no cap). (0 to 100)\n\
               tuning_max_chance = 100\n\
               # Lethal Blow tries per attacker per combat round; 0 = no limit, as the game. (0 to 10)\n\
               tuning_tries_per_round = 0\n\
               # Added to the save per DIFFICULTY LEVEL above NOVICE (SUPERHERO: 4 x). (0 to 100)\n\
               tuning_difficulty_bonus = 0\n\
               # Whose save gets tuning_difficulty_bonus, by who is hit: \"foes\", \"party\" or \"both\". Only blows\n\
               # tuning_targets covers get it.\n\
               tuning_difficulty_side = \"foes\"",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// `call 0x408D41` (thunk of 0x5F13F0, hit point %): `push 1; mov ecx, [ebp-0x3C]` before it.
const PCT_CALL: u32 = 0x005D_1E57;
const PCT_OLD: [u8; 5] = [0xE8, 0xE5, 0x6E, 0xE3, 0xFF];
const PCT: u32 = 0x0040_8D41;
/// `call 0x4016F9` (thunk of 0x496450, random 1..n): `push L; lea ecx, [ebp-0x31]` before it.
const ROLL_CALL: u32 = 0x005D_1E98;
const ROLL_OLD: [u8; 5] = [0xE8, 0x5C, 0xF8, 0xE2, 0xFF];
const ROLL: u32 = 0x0040_16F9;
/// `call 0x407ED2` (thunk of 0x5F0F10, the save): `push h; push L; push 1; mov ecx, [ebp-0x3C]` before it.
const SAVE_CALL: u32 = 0x005D_1EBC;
const SAVE_OLD: [u8; 5] = [0xE8, 0x11, 0x60, 0xE3, 0xFF];
const SAVE: u32 = 0x0040_7ED2;
/// Thunk of 0x5F0DC0, a resistance's save value (thiscall: ECX = the record, argument n; `ret 4`).
const RESIST: u32 = 0x0040_1014;
/// The fight reset 0x5C4DB0 (fastcall, ECX = combat object): `push ebp; mov ebp, esp; sub esp, 8`.
const RESET: u32 = 0x005C_4DB0;
const RESET_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
/// DIFFICULTY LEVEL (game.cfg +0x0C), 0..4.
const DIFFICULTY: u32 = 0x006C_34CC;
/// The combat object's pointer; its round counter is at +0x262.
const COMBAT: u32 = 0x006C_36B8;
const ROUND_OFF: usize = 0x262;

static PCT_VA: AtomicUsize = AtomicUsize::new(0);
static ROLL_VA: AtomicUsize = AtomicUsize::new(0);
static SAVE_VA: AtomicUsize = AtomicUsize::new(0);
static RESET_TRAMP: AtomicUsize = AtomicUsize::new(0);
static DIFF_VA: AtomicUsize = AtomicUsize::new(0);
static COMBAT_VA: AtomicUsize = AtomicUsize::new(0);
static PER_LEVEL: AtomicI32 = AtomicI32::new(25);
static RESIST_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
/// Tries per attacker per round: once_per_round is 1, tuning its own count.
static TRIES: AtomicU32 = AtomicU32::new(0);
static RNG: AtomicU32 = AtomicU32::new(0x9E37_79B9);

/// Which options are in (read by the `info` mod to describe the game as it plays).
pub static DIFFICULTY_ON: AtomicBool = AtomicBool::new(false);
pub static PRE_HIT_ON: AtomicBool = AtomicBool::new(false);
pub static ONCE_ON: AtomicBool = AtomicBool::new(false);
/// Tuning mode in force (only when the loader applied it); its values in [`tuning`].
pub static TUNING_ON: AtomicBool = AtomicBool::new(false);
static TUNING: OnceLock<Tuning> = OnceLock::new();

/// Who is hit: the side a tuning setting covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Both,
    Foes,
    Party,
}

impl Side {
    fn parse(s: Option<&str>, default: Side) -> Result<Side, String> {
        match s {
            None => Ok(default),
            Some("both") => Ok(Side::Both),
            Some("foes") => Ok(Side::Foes),
            Some("party") => Ok(Side::Party),
            Some(o) => Err(o.to_string()),
        }
    }

    /// Whether a target (`party`: a party member) is on this side.
    pub fn covers(self, party: bool) -> bool {
        match self {
            Side::Both => true,
            Side::Foes => !party,
            Side::Party => party,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Side::Both => "both",
            Side::Foes => "foes",
            Side::Party => "party",
        }
    }
}

/// The tuning settings as in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub targets: Side,
    pub skill_percent: i32,
    pub before: bool,
    pub save_bonus: i32,
    pub max_chance: i32,
    pub tries: u32,
    pub difficulty_bonus: i32,
    pub difficulty_side: Side,
}

impl Tuning {
    pub const DEFAULT: Tuning = Tuning {
        targets: Side::Both,
        skill_percent: 100,
        before: false,
        save_bonus: 0,
        max_chance: 100,
        tries: 0,
        difficulty_bonus: 0,
        difficulty_side: Side::Foes,
    };

    /// The attack value L' for skill L.
    pub fn skill(&self, l: i32) -> i32 {
        scaled(l, self.skill_percent)
    }

    /// The save's bonus for a target: the game's (h) plus the flat bonus and the difficulty share.
    pub fn bonus(&self, h: i32, party: bool, level: i32) -> i32 {
        let diff = if self.difficulty_side.covers(party) {
            save_bonus(0, level, self.difficulty_bonus)
        } else {
            0
        };
        h + self.save_bonus + diff
    }

    fn patches_roll(&self) -> bool {
        self.skill_percent != 100 || self.tries > 0
    }

    fn patches_save(&self) -> bool {
        self.skill_percent != 100
            || self.save_bonus > 0
            || self.difficulty_bonus > 0
            || self.max_chance < 100
    }
}

/// The tuning in force, if the loader applied it.
pub fn tuning() -> Option<&'static Tuning> {
    if TUNING_ON.load(Ordering::Relaxed) {
        TUNING.get()
    } else {
        None
    }
}
/// `save_per_level` as in force.
pub fn per_level() -> i32 {
    PER_LEVEL.load(Ordering::Relaxed)
}

/// Attackers' Lethal Blow tries this round.
struct Rolled {
    round: i32,
    who: Vec<(usize, u32)>,
}
static ROLLED: Mutex<Rolled> = Mutex::new(Rolled {
    round: i32::MIN,
    who: Vec::new(),
});

fn log_some(msg: impl FnOnce() -> String) {
    if LOGGED.fetch_add(1, Ordering::Relaxed) < 24 {
        grim_runtime::log(&format!("{ID}: {}", msg()));
    }
}

// ---- the rules, kept free of game memory for the tests ----

/// The save's bonus with the difficulty share added.
fn save_bonus(h: i32, level: i32, per_level: i32) -> i32 {
    h + level.clamp(0, 4) * per_level
}

/// The game's hit point %: clamp(0, max, cur) × 100 / max (0 when either is 0).
fn percent(cur: i32, max: i32) -> i32 {
    if cur == 0 || max == 0 {
        return 0;
    }
    cur.clamp(0, max.max(0)) * 100 / max
}

/// True when `who` may roll in `round` with `limit` tries a round; counts the try.
fn take_try(r: &mut Rolled, round: i32, who: usize, limit: u32) -> bool {
    if r.round != round {
        r.round = round;
        r.who.clear();
    }
    match r.who.iter_mut().find(|(w, _)| *w == who) {
        Some((_, n)) if *n >= limit => false,
        Some((_, n)) => {
            *n += 1;
            true
        }
        None => {
            r.who.push((who, 1));
            true
        }
    }
}

/// L × percent / 100.
fn scaled(l: i32, percent: i32) -> i32 {
    (l as i64 * percent as i64 / 100) as i32
}

/// When the game's two rolls have let a kill through: the odds (keep, out of) of keeping it so that the kill
/// chance of a hit is at most `cap` %. `l` = L', `h` = the hit point % the roll had to beat, `r` = the System save
/// value, `bonus` = the save's bonus. The chance is P(1..l > h) × P(1..(r + bonus) < l), with rand(n < 1) = 0.
fn cap_odds(l: i32, h: i32, r: i32, bonus: i32, cap: i32) -> (u64, u64) {
    if cap >= 100 || l < 1 {
        return (1, 1);
    }
    let cap = cap.max(0) as u64;
    let p1 = ((l - h.max(0)).max(0) as u64, l as u64);
    let n = r as i64 + bonus as i64;
    let p2 = if n < 1 {
        (1, 1)
    } else {
        ((l as i64 - 1).clamp(0, n) as u64, n as u64)
    };
    let (num, den) = (p1.0 * p2.0, p1.1 * p2.1);
    if num == 0 || 100 * num <= cap * den {
        return (1, 1);
    }
    (cap * den, 100 * num)
}

/// A uniform draw in 0..n (xorshift; n > 0).
fn draw(n: u64) -> u64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    RNG.store(x, Ordering::Relaxed);
    x as u64 % n
}

// ---- game reads ----

#[cfg(target_arch = "x86")]
fn read_i32(at: usize) -> i32 {
    // SAFETY: callers pass live game addresses (a global, or a field of a record the game is working on).
    unsafe { std::ptr::read_unaligned(at as *const i32) }
}

#[cfg(target_arch = "x86")]
fn read_i16(at: usize) -> i32 {
    // SAFETY: as read_i32.
    unsafe { std::ptr::read_unaligned(at as *const i16) as i32 }
}

#[cfg(target_arch = "x86")]
fn round_now() -> i32 {
    let obj = read_i32(COMBAT_VA.load(Ordering::Relaxed)) as usize;
    if obj == 0 {
        -1
    } else {
        read_i32(obj + ROUND_OFF)
    }
}

// ---- the stubs' Rust halves (cdecl; return the value the game's call would) ----

/// The save's bonus for target `t`: `h` plus the difficulty share when `t` is not a party member (+0x18 bit 1).
#[cfg(target_arch = "x86")]
extern "C" fn bonus_for(t: usize, h: i32) -> i32 {
    guard::call_or(
        ID,
        || {
            if read_i32(t + 0x18) & 2 != 0 {
                return h;
            }
            let level = read_i32(DIFF_VA.load(Ordering::Relaxed));
            let b = save_bonus(h, level, per_level());
            log_some(|| {
                format!(
                    "save bonus {h} + difficulty {level} x {} = {b}",
                    per_level()
                )
            });
            b
        },
        || h,
    )
}

/// T's hit point % before the hit: the pre-hit hit points against T's maximum (+0x4F).
#[cfg(target_arch = "x86")]
extern "C" fn pre_hit_pct(t: usize, pre: i32) -> i32 {
    guard::call_or(
        ID,
        || {
            let max = read_i16(t + 0x4F);
            let p = percent(pre, max);
            log_some(|| {
                format!(
                    "hit point % before the hit {p} (after {})",
                    percent(read_i16(t + 0x4B), max)
                )
            });
            p
        },
        || 100,
    )
}

/// 1 when attacker `a` may roll this round (and marks it), else 0.
#[cfg(target_arch = "x86")]
extern "C" fn may_roll(a: usize) -> u32 {
    guard::call_or(
        ID,
        || {
            let round = round_now();
            let ok = take_try(
                &mut ROLLED.lock().unwrap_or_else(|e| e.into_inner()),
                round,
                a,
                TRIES.load(Ordering::Relaxed),
            );
            if !ok {
                log_some(|| format!("round {round}: attacker {a:#x} had its roll"));
            }
            ok as u32
        },
        || 1,
    )
}

// ---- tuning mode: the game's own calls, and the halves that wrap them ----

#[cfg(target_arch = "x86")]
fn game<T: Copy>(slot: &AtomicUsize) -> T {
    let va = slot.load(Ordering::Relaxed);
    // SAFETY: T is the fn pointer type of the thunk stored in `slot` (stated at each use).
    unsafe { std::mem::transmute_copy(&va) }
}

#[cfg(target_arch = "x86")]
fn is_party(t: usize) -> bool {
    read_i32(t + 0x18) & 2 != 0
}

#[cfg(target_arch = "x86")]
fn tuned_for(t: usize) -> Option<&'static Tuning> {
    TUNING.get().filter(|tu| tu.targets.covers(is_party(t)))
}

/// The hit point % for target `t`: before the hit when tuning covers `t`, else the game's.
#[cfg(target_arch = "x86")]
extern "C" fn tuned_pct(t: usize, pre: i32) -> i32 {
    type PctFn = unsafe extern "thiscall" fn(usize, i32) -> i32;
    let theirs = || {
        // SAFETY: PCT_VA is 0x408D41, thiscall (record, 1) -> %.
        unsafe { game::<PctFn>(&PCT_VA)(t, 1) }
    };
    guard::call_or(
        ID,
        || {
            if tuned_for(t).is_none() {
                return theirs();
            }
            let p = percent(pre, read_i16(t + 0x4F));
            log_some(|| format!("tuning: hit point % before the hit {p}"));
            p
        },
        theirs,
    )
}

/// The roll 1..L for attacker `a` on target `t` (`scratch` is the game's ECX): with tuning covering `t`, 0 when
/// `a` has used its tries this round, else 1..L'.
#[cfg(target_arch = "x86")]
extern "C" fn tuned_roll(a: usize, t: usize, l: i32, scratch: usize) -> i32 {
    type RollFn = unsafe extern "thiscall" fn(usize, i32) -> i32;
    // SAFETY: ROLL_VA is 0x4016F9, thiscall (scratch object, n) -> 1..n.
    let roll = |n: i32| unsafe { game::<RollFn>(&ROLL_VA)(scratch, n) };
    guard::call_or(
        ID,
        || {
            let Some(tu) = tuned_for(t) else {
                return roll(l);
            };
            if tu.tries > 0 {
                let round = round_now();
                let ok = take_try(
                    &mut ROLLED.lock().unwrap_or_else(|e| e.into_inner()),
                    round,
                    a,
                    tu.tries,
                );
                if !ok {
                    log_some(|| {
                        format!(
                            "tuning: round {round}: attacker {a:#x} used its {} tries",
                            tu.tries
                        )
                    });
                    return 0;
                }
            }
            let lp = tu.skill(l);
            if lp < 1 {
                log_some(|| format!("tuning: skill {l} counts as {lp}: no blow"));
                return 0;
            }
            let x = roll(lp);
            log_some(|| format!("tuning: roll 1..{lp} (skill {l}) = {x}"));
            x
        },
        || 0,
    )
}

/// The System save of target `t` against attack `l` with the game's bonus `h`: 1 saved, 0 dies.
#[cfg(target_arch = "x86")]
extern "C" fn tuned_save(t: usize, l: i32, h: i32) -> u32 {
    type SaveFn = unsafe extern "thiscall" fn(usize, i32, i32, i32) -> u8;
    type ResistFn = unsafe extern "thiscall" fn(usize, i32) -> i32;
    // SAFETY: SAVE_VA is 0x407ED2, thiscall (record, type, attack, bonus) -> AL 1 saved.
    let save = |a: i32, b: i32| unsafe { game::<SaveFn>(&SAVE_VA)(t, 1, a, b) } as u32;
    guard::call_or(
        ID,
        || {
            let Some(tu) = tuned_for(t) else {
                return save(l, h);
            };
            let lp = tu.skill(l);
            if lp < 1 {
                return 1;
            }
            let level = read_i32(DIFF_VA.load(Ordering::Relaxed));
            let b = tu.bonus(h, is_party(t), level);
            let saved = save(lp, b);
            if saved != 0 || tu.max_chance >= 100 {
                log_some(|| format!("tuning: save (attack {lp}, bonus {b}) = {saved}"));
                return saved;
            }
            // SAFETY: RESIST_VA is 0x401014, thiscall (record, 1) -> the System save value.
            let r = unsafe { game::<ResistFn>(&RESIST_VA)(t, 1) };
            let (keep, of) = cap_odds(lp, h, r, b, tu.max_chance);
            let kill = keep >= of || draw(of) < keep;
            log_some(|| {
                format!(
                    "tuning: kill through (attack {lp}, % {h}, System {r}, bonus {b}); cap {}%: keep {keep}/{of} -> {}",
                    tu.max_chance,
                    if kill { "dies" } else { "saved" }
                )
            });
            (!kill) as u32
        },
        || 1,
    )
}

#[cfg(target_arch = "x86")]
extern "fastcall" fn reset_detour(obj: usize) {
    if let Ok(mut r) = ROLLED.lock() {
        r.round = i32::MIN;
        r.who.clear();
    }
    type ResetFn = unsafe extern "fastcall" fn(usize);
    // SAFETY: the trampoline runs the game's own reset with its own argument.
    unsafe {
        let f: ResetFn = std::mem::transmute(RESET_TRAMP.load(Ordering::Relaxed));
        f(obj)
    }
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;

    /// Replaces the save's `call` (thiscall: ECX = T; stack: return, type, attack, bonus; `ret 0xC`): the bonus
    /// gets the difficulty share, then the game's save runs.
    #[unsafe(naked)]
    pub extern "C" fn save() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp + 16]", // the bonus: above ECX, return, type, attack
            "push ecx",
            "call {f}",
            "add esp, 8",
            "pop ecx",
            "mov dword ptr [esp + 12], eax",
            "jmp dword ptr [{s}]",
            f = sym bonus_for,
            s = sym SAVE_VA,
        )
    }

    /// Replaces the hit point % `call` (thiscall: ECX = T; stack: return, 1; `ret 4`). The caller's frame is
    /// 0x5CF0F0's, so [ebp−0x134] is T's hit points before the hit.
    #[unsafe(naked)]
    pub extern "C" fn pct() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x134]",
            "push ecx",
            "call {f}",
            "add esp, 8",
            "ret 4",
            f = sym pre_hit_pct,
        )
    }

    /// Replaces the roll's `call` (thiscall: ECX = a scratch object; stack: return, L; `ret 4`): 0 (no Lethal
    /// Blow: the % is never below 0) when the attacker [ebp+8] had its roll this round, else the game's roll.
    #[unsafe(naked)]
    pub extern "C" fn roll() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [ebp + 8]",
            "call {f}",
            "add esp, 4",
            "pop ecx",
            "test eax, eax",
            "jz 2f",
            "jmp dword ptr [{r}]",
            "2:",
            "ret 4",
            f = sym may_roll,
            r = sym ROLL_VA,
        )
    }

    /// Tuning's hit point % `call` (as `pct`): T's % before the hit when tuning covers T, else the game's.
    #[unsafe(naked)]
    pub extern "C" fn t_pct() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x134]",
            "push ecx",
            "call {f}",
            "add esp, 8",
            "ret 4",
            f = sym tuned_pct,
        )
    }

    /// Tuning's roll `call` (ECX = scratch; stack: return, L; `ret 4`): tuned_roll(A [ebp+8], T [ebp−0x3C], L,
    /// scratch).
    #[unsafe(naked)]
    pub extern "C" fn t_roll() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp + 8]", // L: above ECX and the return
            "push dword ptr [ebp - 0x3C]",
            "push dword ptr [ebp + 8]",
            "call {f}",
            "add esp, 16",
            "ret 4",
            f = sym tuned_roll,
        )
    }

    /// Tuning's save `call` (ECX = T; stack: return, type, attack, bonus; `ret 0xC`): tuned_save(T, attack, bonus).
    #[unsafe(naked)]
    pub extern "C" fn t_save() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 12]", // the bonus: above the return, type, attack
            "push dword ptr [esp + 12]", // the attack (one push further down)
            "push ecx",
            "call {f}",
            "add esp, 12",
            "ret 12",
            f = sym tuned_save,
        )
    }
}

#[cfg(target_arch = "x86")]
fn call_to(ctx: &mut ModCtx, at: u32, old: &[u8; 5], stub: usize) -> Result<(), String> {
    let site = ctx.va(at) as u32;
    let mut new = [0xE8, 0, 0, 0, 0];
    new[1..].copy_from_slice(
        &(stub as u32)
            .wrapping_sub(site.wrapping_add(5))
            .to_le_bytes(),
    );
    ctx.patch(at, old, &new)
}

/// The tuning settings from the mod's table; errors name a setting with a value it can't take.
fn read_tuning(t: &toml::Table) -> Result<Tuning, String> {
    let d = Tuning::DEFAULT;
    let int = |k: &str, def: i32, hi: i32| {
        t.get(k)
            .and_then(toml::Value::as_integer)
            .map_or(def, |v| v.clamp(0, hi as i64) as i32)
    };
    let text = |k: &str| t.get(k).and_then(toml::Value::as_str);
    let side = |k: &str, def: Side| {
        Side::parse(text(k), def)
            .map_err(|v| format!("{k} = \"{v}\" (\"both\", \"foes\" or \"party\")"))
    };
    let before = match text("tuning_health") {
        None | Some("after") => false,
        Some("before") => true,
        Some(v) => return Err(format!("tuning_health = \"{v}\" (\"after\" or \"before\")")),
    };
    Ok(Tuning {
        targets: side("tuning_targets", d.targets)?,
        skill_percent: int("tuning_skill_percent", d.skill_percent, 200),
        before,
        save_bonus: int("tuning_save_bonus", d.save_bonus, 200),
        max_chance: int("tuning_max_chance", d.max_chance, 100),
        tries: int("tuning_tries_per_round", 0, 10) as u32,
        difficulty_bonus: int("tuning_difficulty_bonus", d.difficulty_bonus, 100),
        difficulty_side: side("tuning_difficulty_side", d.difficulty_side)?,
    })
}

/// The options tuning can't run with, among those on.
fn conflicts(diff: bool, pre: bool, once: bool) -> Vec<&'static str> {
    [
        (diff, "difficulty_save"),
        (pre, "pre_hit_percent"),
        (once, "once_per_round"),
    ]
    .into_iter()
    .filter_map(|(on, k)| on.then_some(k))
    .collect()
}

#[cfg(target_arch = "x86")]
fn hook_reset(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: reset_detour is fastcall with the reset's one argument and calls on through the trampoline.
    let t = unsafe { ctx.hook(RESET, &RESET_OLD, reset_detour as *const () as usize)? };
    RESET_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(target_arch = "x86")]
fn init_tuning(ctx: &mut ModCtx, tu: Tuning) -> Result<(), String> {
    let _ = TUNING.set(tu);
    RNG.store(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos())
            | 1,
        Ordering::Relaxed,
    );
    if tu.before {
        call_to(ctx, PCT_CALL, &PCT_OLD, stubs::t_pct as *const () as usize)?;
    }
    if tu.patches_roll() {
        if tu.tries > 0 {
            hook_reset(ctx)?;
        }
        call_to(
            ctx,
            ROLL_CALL,
            &ROLL_OLD,
            stubs::t_roll as *const () as usize,
        )?;
    }
    if tu.patches_save() {
        call_to(
            ctx,
            SAVE_CALL,
            &SAVE_OLD,
            stubs::t_save as *const () as usize,
        )?;
    }
    TUNING_ON.store(true, Ordering::Relaxed);
    ctx.log(&format!(
        "tuning: targets {}, skill {}%, health {}, save bonus +{}, max chance {}%, tries a round {}, \
         difficulty +{} per level ({})",
        tu.targets.word(),
        tu.skill_percent,
        if tu.before { "before the hit" } else { "after the hit" },
        tu.save_bonus,
        tu.max_chance,
        if tu.tries == 0 { "no limit".to_string() } else { tu.tries.to_string() },
        tu.difficulty_bonus,
        tu.difficulty_side.word()
    ));
    if tu.difficulty_bonus > 0
        && !(tu.targets == Side::Both
            || tu.difficulty_side == Side::Both
            || tu.targets == tu.difficulty_side)
    {
        ctx.log("tuning: tuning_difficulty_side names only the side tuning_targets leaves out: no difficulty bonus applies");
    }
    if !(tu.before || tu.patches_roll() || tu.patches_save()) {
        ctx.log("tuning: every tuning setting at its default: Lethal Blow as the game has it");
    }
    Ok(())
}

#[cfg(target_arch = "x86")]
fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let diff = ctx.bool("difficulty_save");
    let pre = ctx.bool("pre_hit_percent");
    let once = ctx.bool("once_per_round");
    PER_LEVEL.store(
        ctx.int("save_per_level").unwrap_or(25).clamp(0, 100) as i32,
        Ordering::Relaxed,
    );
    PCT_VA.store(ctx.va(PCT), Ordering::Relaxed);
    ROLL_VA.store(ctx.va(ROLL), Ordering::Relaxed);
    SAVE_VA.store(ctx.va(SAVE), Ordering::Relaxed);
    RESIST_VA.store(ctx.va(RESIST), Ordering::Relaxed);
    DIFF_VA.store(ctx.va(DIFFICULTY), Ordering::Relaxed);
    COMBAT_VA.store(ctx.va(COMBAT), Ordering::Relaxed);
    if ctx.bool("tuning") {
        let clash = conflicts(diff, pre, once);
        if clash.is_empty() {
            match read_tuning(ctx.settings()) {
                Ok(tu) => return init_tuning(ctx, tu),
                Err(e) => ctx.log(&format!("tuning not applied: {e}; the other options apply")),
            }
        } else {
            ctx.log(&format!(
                "tuning not applied: it can't be on with {} (turn those off to use it); those apply instead",
                clash.join(", ")
            ));
        }
    }
    let diff = diff && per_level() > 0;
    if diff {
        call_to(ctx, SAVE_CALL, &SAVE_OLD, stubs::save as *const () as usize)?;
        DIFFICULTY_ON.store(true, Ordering::Relaxed);
        ctx.log(&format!(
            "foes' System save against Lethal Blow: + {} per DIFFICULTY LEVEL above NOVICE",
            per_level()
        ));
    }
    if pre {
        call_to(ctx, PCT_CALL, &PCT_OLD, stubs::pct as *const () as usize)?;
        PRE_HIT_ON.store(true, Ordering::Relaxed);
        ctx.log("Lethal Blow judged on the hit point % before the hit");
    }
    if once {
        hook_reset(ctx)?;
        TRIES.store(1, Ordering::Relaxed);
        call_to(ctx, ROLL_CALL, &ROLL_OLD, stubs::roll as *const () as usize)?;
        ONCE_ON.store(true, Ordering::Relaxed);
        ctx.log("one Lethal Blow roll per attacker per round");
    }
    if !(diff || pre || once) {
        ctx.log("every option off: Lethal Blow as the game has it");
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn init(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["difficulty_save"].as_bool(), Some(true));
        assert_eq!(t["save_per_level"].as_integer(), Some(25));
        assert_eq!(t["pre_hit_percent"].as_bool(), Some(false));
        assert_eq!(t["once_per_round"].as_bool(), Some(false));
    }

    #[test]
    fn calls_reach_their_thunks() {
        for (at, old, to) in [
            (PCT_CALL, PCT_OLD, PCT),
            (ROLL_CALL, ROLL_OLD, ROLL),
            (SAVE_CALL, SAVE_OLD, SAVE),
        ] {
            let rel = i32::from_le_bytes([old[1], old[2], old[3], old[4]]);
            assert_eq!((at as i64 + 5 + rel as i64) as u32, to);
        }
    }

    #[test]
    fn novice_is_the_game() {
        assert_eq!(save_bonus(30, 0, 25), 30);
        assert_eq!(save_bonus(30, 4, 25), 130);
        assert_eq!(save_bonus(30, 9, 25), 130);
    }

    #[test]
    fn percent_as_the_game() {
        assert_eq!(percent(50, 200), 25);
        assert_eq!(percent(250, 200), 100);
        assert_eq!(percent(-5, 200), 0);
        assert_eq!(percent(0, 200), 0);
        assert_eq!(percent(10, 0), 0);
    }

    #[test]
    fn one_roll_a_round() {
        let mut r = Rolled {
            round: i32::MIN,
            who: Vec::new(),
        };
        assert!(take_try(&mut r, 0, 1, 1));
        assert!(!take_try(&mut r, 0, 1, 1));
        assert!(take_try(&mut r, 0, 2, 1));
        assert!(take_try(&mut r, 1, 1, 1));
        assert!(!take_try(&mut r, 1, 1, 1));
    }

    #[test]
    fn tries_a_round() {
        let mut r = Rolled {
            round: i32::MIN,
            who: Vec::new(),
        };
        assert!(take_try(&mut r, 0, 7, 2));
        assert!(take_try(&mut r, 0, 7, 2));
        assert!(!take_try(&mut r, 0, 7, 2));
        assert!(take_try(&mut r, 0, 8, 2));
        assert!(take_try(&mut r, 1, 7, 2));
    }

    #[test]
    fn tuning_defaults_are_the_game() {
        let d: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(d["tuning"].as_bool(), Some(false));
        let tu = read_tuning(&d).unwrap();
        assert_eq!(tu, Tuning::DEFAULT);
        assert!(!tu.before && !tu.patches_roll() && !tu.patches_save());
        for l in [1, 27, 100, 250] {
            assert_eq!(tu.skill(l), l);
        }
        for level in 0..5 {
            assert_eq!(tu.bonus(30, false, level), 30);
            assert_eq!(tu.bonus(30, true, level), 30);
        }
    }

    #[test]
    fn tuning_reads_its_settings() {
        let t: toml::Table = "tuning_targets = \"party\"\ntuning_skill_percent = 50\ntuning_health = \"before\"\n\
                              tuning_save_bonus = 10\ntuning_max_chance = 20\ntuning_tries_per_round = 2\n\
                              tuning_difficulty_bonus = 5\ntuning_difficulty_side = \"both\""
            .parse()
            .unwrap();
        let tu = read_tuning(&t).unwrap();
        assert_eq!(tu.targets, Side::Party);
        assert_eq!(tu.skill(51), 25);
        assert!(tu.before && tu.patches_roll() && tu.patches_save());
        assert_eq!(tu.tries, 2);
        // h 30 + 10 + 4 levels x 5, on either side.
        assert_eq!(tu.bonus(30, false, 4), 60);
        assert_eq!(tu.bonus(30, true, 4), 60);
        assert!(read_tuning(&"tuning_health = \"during\"".parse().unwrap()).is_err());
        assert!(read_tuning(&"tuning_targets = \"all\"".parse().unwrap()).is_err());
        // Out-of-range numbers are clamped.
        let tu = read_tuning(
            &"tuning_skill_percent = 900\ntuning_max_chance = -5"
                .parse()
                .unwrap(),
        )
        .unwrap();
        assert_eq!((tu.skill_percent, tu.max_chance), (200, 0));
    }

    #[test]
    fn difficulty_share_by_side() {
        let tu = Tuning {
            difficulty_bonus: 25,
            ..Tuning::DEFAULT
        };
        assert_eq!(tu.bonus(30, false, 4), 130);
        assert_eq!(tu.bonus(30, true, 4), 30);
        assert_eq!(tu.bonus(30, false, 0), 30);
        let party = Tuning {
            difficulty_side: Side::Party,
            ..tu
        };
        assert_eq!(party.bonus(30, false, 4), 30);
        assert_eq!(party.bonus(30, true, 2), 80);
    }

    #[test]
    fn sides() {
        assert!(Side::Both.covers(true) && Side::Both.covers(false));
        assert!(Side::Foes.covers(false) && !Side::Foes.covers(true));
        assert!(Side::Party.covers(true) && !Side::Party.covers(false));
    }

    #[test]
    fn conflicts_named() {
        assert!(conflicts(false, false, false).is_empty());
        assert_eq!(
            conflicts(true, false, true),
            vec!["difficulty_save", "once_per_round"]
        );
    }

    /// The exact kill chance (num, den) of the game's two rolls.
    fn chance(l: i32, h: i32, r: i32, b: i32) -> (u64, u64) {
        let hits = (1..=l).filter(|x| *x > h).count() as u64;
        let n = r + b;
        let (k, d) = if n < 1 {
            (1, 1)
        } else {
            ((1..=n).filter(|x| *x < l).count() as u64, n as u64)
        };
        (hits * k, l as u64 * d)
    }

    #[test]
    fn cap_keeps_the_chance_at_most_cap() {
        for (l, h, r, b) in [
            (50, 30, 70, 30),
            (100, 0, 40, 0),
            (200, 10, 20, 5),
            (1, 0, 50, 0),
            (60, 59, 1, 0),
        ] {
            let (num, den) = chance(l, h, r, b);
            for cap in [0, 1, 10, 20, 50, 99] {
                let (k, of) = cap_odds(l, h, r, b, cap);
                // P × keep ≤ cap %, and equal when P was above the cap.
                let lhs = num as u128 * k as u128 * 100;
                let rhs = den as u128 * of as u128 * cap as u128;
                assert!(lhs <= rhs, "{l} {h} {r} {b} cap {cap}");
                if num * 100 > den * cap as u64 {
                    assert_eq!(lhs, rhs);
                } else {
                    assert_eq!((k, of), (1, 1));
                }
            }
            assert_eq!(cap_odds(l, h, r, b, 100), (1, 1));
        }
    }

    #[test]
    fn cap_edges() {
        // A save range below 1 always kills: P = P(roll > h) alone.
        assert_eq!(cap_odds(50, 0, -10, 5, 10), (10 * 50, 100 * 50));
        assert_eq!(cap_odds(50, 0, 0, 0, 0), (0, 100 * 50));
        // L' = 1 never gets through the save (1 < 1 is false): nothing to thin.
        assert_eq!(cap_odds(1, 0, 50, 0, 10), (1, 1));
        // h ≥ L': the roll can't beat it.
        assert_eq!(cap_odds(40, 40, 50, 0, 10), (1, 1));
        assert_eq!(cap_odds(0, 0, 50, 0, 10), (1, 1));
    }

    #[test]
    fn draws_in_range() {
        for _ in 0..1000 {
            assert!(draw(7) < 7);
        }
    }
}
