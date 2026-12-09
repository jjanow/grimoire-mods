//! **Unspent skill points lost at the next level-up** (community B14; notes: docs/re/skills.md, "Skill points
//! kept between level-ups"). A character's three skill-point pools (Martial +0x418, Physical +0x41A, Mental
//! +0x41C, shorts) are spent on the review screen; closing it any way (EXIT, Escape, another character) writes
//! what is left back to the record (0x4F2670), and the screen spends them again later. But the level-up step
//! that grants new skill points, 0x552EE0 (thiscall on a scratch object; stack: the character; `ret 4`; returns
//! the points granted), stores the new grant over each pool instead of adding it (the BONUS pool +0x414 and the
//! spells to scribe +0x3F8 are added to), so whatever was left from earlier levels is gone at the next one.
//!
//! `skill_points_kept` hooks 0x552EE0: the three pools are read before it runs and added back after, for each
//! category that still has a known skill below 100 (as the game itself grants a category only then; a pool for a
//! category with nothing left to raise stays as the game sets it). The return value grows by what was kept, so
//! the level-up's skill step (gated on it, right after the call at 0x5893DC) also runs for a character whose kept points are all it has.
//! The review screen the level-up shows then counts from the summed pool (0x4F34D0 reloads the totals from the
//! record after the call), so points spent on the old pool before the new grant came in are charged to it too.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// Skill points at level-up (thiscall: scratch object; stack: the character; `ret 4`). Prologue `push ebp; mov
/// ebp, esp; sub esp, 0x44`.
const GRANT: u32 = 0x0055_2EE0;
const GRANT_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x44];

/// Character: the three skill pools (shorts), Martial, Physical, Mental (categories 1..3).
const POOLS: [usize; 3] = [0x418, 0x41A, 0x41C];
/// Character: skill n's base byte at +0x209 + 4n, its flags at +0x20C + 4n (bits 0..1 = category).
const SKILL_BASE: usize = 0x209;
const SKILL_FLAGS: usize = 0x20C;
const SKILLS: std::ops::Range<usize> = 1..50;
/// A pool never goes past this (a short).
const POOL_MAX: i32 = 30_000;

static GRANT_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// Set once the fix is in.
pub static SKILL_POINTS_ON: AtomicBool = AtomicBool::new(false);

/// Whether category `cat` (1..3) has a known skill below 100 (0x552EE0's own test).
fn has_room(skill: impl Fn(usize) -> (i8, u8), cat: u8) -> bool {
    SKILLS.into_iter().any(|n| {
        let (base, flags) = skill(n);
        flags & 3 == cat && base < 100
    })
}

/// The pool after the grant: the kept points added back when the category can still use them.
fn kept(old: i16, new: i16, room: bool) -> i16 {
    if !room || old <= 0 {
        return new;
    }
    (old as i32 + new as i32).clamp(0, POOL_MAX) as i16
}

#[cfg(target_arch = "x86")]
mod detour {
    use super::*;

    type GrantFn = unsafe extern "thiscall" fn(*mut u8, *mut u8) -> i32;

    pub unsafe extern "thiscall" fn grant(this: *mut u8, ch: *mut u8) -> i32 {
        let old: Option<[i16; 3]> = guard::call(ID, || {
            // SAFETY: the character record the level-up passed; the pools are shorts inside it.
            POOLS.map(|o| unsafe { (ch.add(o) as *const i16).read_unaligned() })
        });
        // SAFETY: the trampoline runs the game's routine with its own arguments.
        let orig: GrantFn = unsafe { std::mem::transmute(GRANT_TRAMP.load(Ordering::Relaxed)) };
        let granted = unsafe { orig(this, ch) };
        let Some(old) = old else { return granted };
        guard::call_or(
            ID,
            || {
                // SAFETY: the same record; skill bytes 1..49 and the pools.
                let skill = |n: usize| unsafe {
                    (
                        *ch.add(SKILL_BASE + 4 * n) as i8,
                        *ch.add(SKILL_FLAGS + 4 * n),
                    )
                };
                let mut added = 0i32;
                let mut line = String::new();
                for (i, &o) in POOLS.iter().enumerate() {
                    // SAFETY: as above.
                    let at = unsafe { ch.add(o) as *mut i16 };
                    let new = unsafe { at.read_unaligned() };
                    let v = kept(old[i], new, has_room(skill, i as u8 + 1));
                    if v != new {
                        unsafe { at.write_unaligned(v) };
                        added += (v - new) as i32;
                    }
                    line += &format!(" {}+{}={}", old[i], new, v);
                }
                if added > 0 {
                    grim_runtime::log(&format!(
                        "{ID}: level-up skill points kept (old+new=pool, Martial/Physical/Mental):{line}"
                    ));
                }
                granted + added
            },
            || granted,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: thiscall detour with the routine's signature; trampoline stored before the game runs.
    let t = unsafe { ctx.hook(GRANT, &GRANT_PROLOGUE, detour::grant as *const () as usize)? };
    GRANT_TRAMP.store(t, Ordering::Relaxed);
    SKILL_POINTS_ON.store(true, Ordering::Relaxed);
    ctx.log("unspent skill points are kept at the next level-up (added to the new ones)");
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
    fn adds_only_with_room() {
        assert_eq!(kept(5, 7, true), 12);
        assert_eq!(kept(5, 0, false), 0);
        assert_eq!(kept(0, 7, true), 7);
        assert_eq!(kept(-3, 7, true), 7);
        assert_eq!(kept(30_000, 9, true), 30_000);
    }

    #[test]
    fn room_by_category() {
        let sheet = |n: usize| match n {
            3 => (100, 1u8),
            4 => (40, 2),
            5 => (0, 0),
            _ => (0, 0),
        };
        assert!(!has_room(sheet, 1));
        assert!(has_room(sheet, 2));
        assert!(!has_room(sheet, 3));
    }
}
