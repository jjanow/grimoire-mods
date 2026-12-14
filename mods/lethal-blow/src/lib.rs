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

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

pub const ID: &str = "lethal-blow";

pub static MOD: ModDef = ModDef {
    id: "lethal-blow",
    about: "Lethal Blow balance: harder to land at higher DIFFICULTY LEVEL (and two optional limits).",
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
               once_per_round = false",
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
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Which options are in (read by the `info` mod to describe the game as it plays).
pub static DIFFICULTY_ON: AtomicBool = AtomicBool::new(false);
pub static PRE_HIT_ON: AtomicBool = AtomicBool::new(false);
pub static ONCE_ON: AtomicBool = AtomicBool::new(false);
/// `save_per_level` as in force.
pub fn per_level() -> i32 {
    PER_LEVEL.load(Ordering::Relaxed)
}

/// Attackers who have had their roll this round.
struct Rolled {
    round: i32,
    who: Vec<usize>,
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

/// True when `who` may roll in `round`; marks it.
fn first_roll(r: &mut Rolled, round: i32, who: usize) -> bool {
    if r.round != round {
        r.round = round;
        r.who.clear();
    }
    if r.who.contains(&who) {
        return false;
    }
    r.who.push(who);
    true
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
            let ok = first_roll(
                &mut ROLLED.lock().unwrap_or_else(|e| e.into_inner()),
                round,
                a,
            );
            if !ok {
                log_some(|| format!("round {round}: attacker {a:#x} had its roll"));
            }
            ok as u32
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
    DIFF_VA.store(ctx.va(DIFFICULTY), Ordering::Relaxed);
    COMBAT_VA.store(ctx.va(COMBAT), Ordering::Relaxed);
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
        // SAFETY: reset_detour is fastcall with the reset's one argument and calls on through the trampoline.
        let t = unsafe { ctx.hook(RESET, &RESET_OLD, reset_detour as *const () as usize)? };
        RESET_TRAMP.store(t, Ordering::Relaxed);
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
        assert!(first_roll(&mut r, 0, 1));
        assert!(!first_roll(&mut r, 0, 1));
        assert!(first_roll(&mut r, 0, 2));
        assert!(first_roll(&mut r, 1, 1));
        assert!(!first_roll(&mut r, 1, 1));
    }
}
