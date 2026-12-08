//! **Time Stop, optionally longer** (community: "Time Stop does nothing"; notes: docs/re/spells.md, "Time Stop").
//! Not a bug: the spell works, it is only short. User s27: an option, off by default.
//!
//! `PERSIST(TIMESTOP, POWER*3)` puts POWER × 3 into entry 17 of the caster side's effect table (22 entries of 8
//! bytes behind the pointer at +0x20A + side × 4 of the object 0x5BDBB0 works on). In combat it counts down:
//! - 0x5BDBB0 (thiscall, the side) takes one off **every** running effect of that side. 0x59B160 calls it for
//!   both sides, and 0x59B160 runs after every attack step of every combatant (the round loop 0x5CCDF0 calls
//!   0x5A0E20 at 0x5CD22C), once at each round's end (0x5C5FB0 → 0x5A0E20 at 0x5C6155), at the cast itself
//!   (0x5BB090), at combat start and end (0x5C4FF0), and on the wait timer 0x5883A0 `[?]`.
//! - A combatant whose *other* side has Time Stop running skips its turn, and the skip takes one more off that
//!   Time Stop (0x5BDB40 at 0x5CCF6D).
//!
//! So a Time Stop of 3..21 ticks lasts a few actions. `time_stop` changes only entry 17, and only in combat
//! (inside the combat loop 0x5C5FB0); every other effect, and Time Stop outside combat, ticks as before:
//! - `"game"`: nothing changed (no hook installed).
//! - `"party_actions"`: a side's Time Stop counts down only on that side's own attack steps (the game's unit: a
//!   character with three attacks takes three). Skipped turns, the cast and the round end don't count, except
//!   that a round in which the side took no counted step (all asleep, say) takes one at its end, so it can't
//!   last for ever.
//! - `"rounds"`: it counts down once per round, at the round's end: POWER × 3 rounds (3..21).
//!
//! The rules look only at the table's side and the acting combatant's side (+0x18 bit 3), so a monster's Time
//! Stop gets the same treatment as the party's.
//!
//! How: a stub before 0x5BDBB0 adds one to entry 17 of the side when this tick must not count (the game's own
//! decrement then leaves it as it was); call-through stubs at the call sites say where a tick comes from; the
//! skip site's call is replaced by one that takes nothing off.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};

/// Tick every effect of a side (thiscall: effect object; stack: side; `ret 4`). `push ebp; mov ebp, esp; sub
/// esp, 0x10`.
const TICK_ALL: u32 = 0x005B_DBB0;
const TICK_ALL_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];
/// Effect object: per side a pointer to its table (22 entries of 8 bytes, the time left at +0).
const EFFECT_TABLES: usize = 0x20A;
const EFFECT_SIZE: usize = 8;
/// Persistent effect TIMESTOP.
const TIMESTOP: usize = 17;

/// The two calls of the combat loop 0x5C5FB0 (thunk 0x40914C; fastcall, no stack arguments).
const COMBAT_CALLS: [(u32, [u8; 5]); 2] = [
    (0x005C_57B8, [0xE8, 0x8F, 0x39, 0xE4, 0xFF]),
    (0x005C_622B, [0xE8, 0x1C, 0x2F, 0xE4, 0xFF]),
];
const COMBAT_THUNK: u32 = 0x0040_914C;
/// In the round loop 0x5CCDF0: the call to 0x5A0E20 (thunk 0x40501F) after each attack step.
const STEP_CALL: u32 = 0x005C_D22C;
const STEP_CALL_OLD: [u8; 5] = [0xE8, 0xEE, 0x7D, 0xE3, 0xFF];
/// In 0x5C5FB0: the call to 0x5A0E20 at the round's end.
const ROUND_END_CALL: u32 = 0x005C_6155;
const ROUND_END_CALL_OLD: [u8; 5] = [0xE8, 0xC5, 0xEE, 0xE3, 0xFF];
const TICK_THUNK: u32 = 0x0040_501F;
/// In 0x5CCDF0: the skipped turn's `call 0x4014C9` (thunk of 0x5BDB40, thiscall: effect, side; `ret 8`).
const SKIP_CALL: u32 = 0x005C_CF6D;
const SKIP_CALL_OLD: [u8; 5] = [0xE8, 0x57, 0x45, 0xE3, 0xFF];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Game,
    PartyActions,
    Rounds,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "game" => Some(Mode::Game),
            "party_actions" => Some(Mode::PartyActions),
            "rounds" => Some(Mode::Rounds),
            _ => None,
        }
    }
}

/// Where a tick comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Site {
    /// Inside the combat loop.
    pub combat: bool,
    /// After an attack step: the acting combatant's side.
    pub actor: Option<u32>,
    /// The round's end.
    pub round_end: bool,
}

/// Whether this tick takes one off `side`'s Time Stop. `counted`: the side already took a counted step this
/// round (`party_actions`).
pub fn counts(mode: Mode, site: Site, side: u32, counted: bool) -> bool {
    if !site.combat {
        return true;
    }
    match mode {
        Mode::Game => true,
        Mode::PartyActions => match site.actor {
            Some(a) => a == side,
            None => site.round_end && !counted,
        },
        Mode::Rounds => site.round_end && site.actor.is_none(),
    }
}

static MODE: AtomicU32 = AtomicU32::new(0);
/// Combat loop depth (0 = outside combat).
static COMBAT: AtomicI32 = AtomicI32::new(0);
/// Side of the combatant whose step is being ticked, -1 = none.
static ACTOR: AtomicI32 = AtomicI32::new(-1);
static ROUND_END: AtomicI32 = AtomicI32::new(0);
/// Per side: took a counted step this round.
static COUNTED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// Turns skipped under a Time Stop (the first few are logged).
static SKIPS: AtomicU32 = AtomicU32::new(0);
/// Time Stop ticks logged so far.
static LOGGED: AtomicU32 = AtomicU32::new(0);

static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static COMBAT_VA: AtomicUsize = AtomicUsize::new(0);
static TICK_THUNK_VA: AtomicUsize = AtomicUsize::new(0);

fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        1 => Mode::PartyActions,
        2 => Mode::Rounds,
        _ => Mode::Game,
    }
}

/// Before 0x5BDBB0 ticks `side`: keeps its Time Stop as it is if this tick doesn't count.
extern "C" fn before_tick(obj: *mut u8, side: u32) {
    guard::call_or(
        ID,
        || {
            if obj.is_null() || side > 1 {
                return;
            }
            let actor = ACTOR.load(Ordering::Relaxed);
            let site = Site {
                combat: COMBAT.load(Ordering::Relaxed) > 0,
                actor: (actor >= 0).then_some(actor as u32),
                round_end: ROUND_END.load(Ordering::Relaxed) != 0,
            };
            let counted = &COUNTED[side as usize];
            // SAFETY: the game's effect object as 0x5BDBB0 reads it: the side's table pointer, entry 17's time.
            let left = unsafe {
                let table = (obj.add(EFFECT_TABLES + side as usize * 4) as *const usize)
                    .read_unaligned() as *mut u8;
                if table.is_null() {
                    return;
                }
                table.add(TIMESTOP * EFFECT_SIZE) as *mut i32
            };
            let keep = counts(mode(), site, side, counted.load(Ordering::Relaxed) != 0);
            // SAFETY: as above.
            let now = unsafe { left.read_unaligned() };
            if now > 0 {
                if !keep {
                    unsafe { left.write_unaligned(now + 1) };
                } else if site.combat && LOGGED.fetch_add(1, Ordering::Relaxed) < 40 {
                    grim_runtime::log(&format!(
                        "{ID}: Time Stop of side {side}: {now} -> {} ({})",
                        now - 1,
                        if site.round_end {
                            "round end".to_string()
                        } else {
                            format!("step by side {actor}")
                        }
                    ));
                }
            }
            if site.actor == Some(side) && keep {
                counted.store(1, Ordering::Relaxed);
            }
            if site.round_end {
                counted.store(0, Ordering::Relaxed);
            }
        },
        || (),
    );
}

extern "C" fn combat_enter() {
    COMBAT.fetch_add(1, Ordering::Relaxed);
    ACTOR.store(-1, Ordering::Relaxed);
    ROUND_END.store(0, Ordering::Relaxed);
    for c in &COUNTED {
        c.store(0, Ordering::Relaxed);
    }
}

extern "C" fn skipped(side: u32) {
    let n = SKIPS.fetch_add(1, Ordering::Relaxed);
    if n < 40 {
        grim_runtime::log(&format!(
            "{ID}: turn skipped under side {side}'s Time Stop (not counted)"
        ));
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// Before 0x5BDBB0: `before_tick(ecx, side)`, then the original.
    #[unsafe(naked)]
    pub extern "C" fn tick_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [esp + 40]",
            "push ecx",
            "call {f}",
            "add esp, 8",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_tick,
            t = sym TICK_TRAMP,
        )
    }

    /// The combat loop, with the depth counted around it.
    #[unsafe(naked)]
    pub extern "C" fn combat_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "call {enter}",
            "pop ecx",
            "call dword ptr [{o}]",
            "lock dec dword ptr [{d}]",
            "ret",
            enter = sym combat_enter,
            o = sym COMBAT_VA,
            d = sym COMBAT,
        )
    }

    /// 0x5A0E20 after an attack step, with the actor's side (combatant at [ebp-0x14] of 0x5CCDF0, +0x18 bit 3).
    #[unsafe(naked)]
    pub extern "C" fn step_stub() {
        core::arch::naked_asm!(
            "mov eax, dword ptr [ebp - 0x14]",
            "mov eax, dword ptr [eax + 0x18]",
            "shr eax, 3",
            "and eax, 1",
            "mov dword ptr [{a}], eax",
            "call dword ptr [{o}]",
            "mov dword ptr [{a}], -1",
            "ret",
            a = sym ACTOR,
            o = sym TICK_THUNK_VA,
        )
    }

    /// 0x5A0E20 at the round's end.
    #[unsafe(naked)]
    pub extern "C" fn round_end_stub() {
        core::arch::naked_asm!(
            "mov dword ptr [{r}], 1",
            "call dword ptr [{o}]",
            "mov dword ptr [{r}], 0",
            "ret",
            r = sym ROUND_END,
            o = sym TICK_THUNK_VA,
        )
    }

    /// The skipped turn's 0x5BDB40(17, side): takes nothing off; returns 0 ("not ended").
    #[unsafe(naked)]
    pub extern "C" fn skip_stub() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]",
            "call {f}",
            "add esp, 4",
            "xor eax, eax",
            "ret 8",
            f = sym skipped,
        )
    }
}

/// The `call rel32` at `at` to `target` (both live).
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    let value = ctx
        .settings()
        .get("time_stop")
        .and_then(|v| v.as_str())
        .unwrap_or("game")
        .to_string();
    let m = match Mode::parse(&value) {
        Some(m) => m,
        None => {
            ctx.log(&format!(
                "time_stop = \"{value}\" is not one of \"game\", \"party_actions\", \"rounds\": the game's Time Stop"
            ));
            Mode::Game
        }
    };
    if m == Mode::Game {
        return Ok(());
    }
    MODE.store(
        if m == Mode::PartyActions { 1 } else { 2 },
        Ordering::Relaxed,
    );
    COMBAT_VA.store(ctx.va(COMBAT_THUNK), Ordering::Relaxed);
    TICK_THUNK_VA.store(ctx.va(TICK_THUNK), Ordering::Relaxed);
    // SAFETY: `tick_stub` preserves every register and the stack, then runs the original.
    let t = unsafe {
        ctx.hook(
            TICK_ALL,
            &TICK_ALL_PROLOGUE,
            detours::tick_stub as *const () as usize,
        )?
    };
    TICK_TRAMP.store(t, Ordering::Relaxed);
    let sites: [(u32, [u8; 5], usize); 5] = [
        (
            COMBAT_CALLS[0].0,
            COMBAT_CALLS[0].1,
            detours::combat_stub as *const () as usize,
        ),
        (
            COMBAT_CALLS[1].0,
            COMBAT_CALLS[1].1,
            detours::combat_stub as *const () as usize,
        ),
        (
            STEP_CALL,
            STEP_CALL_OLD,
            detours::step_stub as *const () as usize,
        ),
        (
            ROUND_END_CALL,
            ROUND_END_CALL_OLD,
            detours::round_end_stub as *const () as usize,
        ),
        (
            SKIP_CALL,
            SKIP_CALL_OLD,
            detours::skip_stub as *const () as usize,
        ),
    ];
    for (at, old, stub) in sites {
        ctx.patch(at, &old, &call_bytes(ctx.va(at), stub))?;
    }
    ctx.log(match m {
        Mode::PartyActions => "Time Stop counts down only on its own side's actions",
        _ => "Time Stop counts down once a round",
    });
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: Site = Site {
        combat: false,
        actor: None,
        round_end: false,
    };
    fn step(a: u32) -> Site {
        Site {
            combat: true,
            actor: Some(a),
            round_end: false,
        }
    }
    const END: Site = Site {
        combat: true,
        actor: None,
        round_end: true,
    };
    /// The cast's own tick, the timer, combat start: in combat, neither a step nor the round's end.
    const OTHER: Site = Site {
        combat: true,
        actor: None,
        round_end: false,
    };

    #[test]
    fn game_counts_everything() {
        for s in [OUT, step(0), step(1), END, OTHER] {
            for side in 0..2 {
                assert!(counts(Mode::Game, s, side, false));
            }
        }
    }

    #[test]
    fn outside_combat_unchanged() {
        for m in [Mode::PartyActions, Mode::Rounds] {
            assert!(counts(m, OUT, 0, false));
            assert!(counts(m, OUT, 1, true));
        }
    }

    #[test]
    fn party_actions() {
        let m = Mode::PartyActions;
        for side in 0..2 {
            assert!(counts(m, step(side), side, false));
            assert!(!counts(m, step(1 - side), side, false));
            assert!(!counts(m, OTHER, side, false));
            // Round end: only when the side took no counted step.
            assert!(counts(m, END, side, false));
            assert!(!counts(m, END, side, true));
        }
    }

    #[test]
    fn rounds() {
        let m = Mode::Rounds;
        for side in 0..2 {
            assert!(counts(m, END, side, false));
            assert!(counts(m, END, side, true));
            assert!(!counts(m, step(side), side, false));
            assert!(!counts(m, step(1 - side), side, false));
            assert!(!counts(m, OTHER, side, false));
        }
    }

    #[test]
    fn parse() {
        assert_eq!(Mode::parse("game"), Some(Mode::Game));
        assert_eq!(Mode::parse("party_actions"), Some(Mode::PartyActions));
        assert_eq!(Mode::parse("rounds"), Some(Mode::Rounds));
        assert_eq!(Mode::parse("Rounds"), None);
    }

    #[test]
    fn call_sites() {
        // The exe's own calls rebuild from their targets.
        assert_eq!(
            call_bytes(STEP_CALL as usize, TICK_THUNK as usize),
            STEP_CALL_OLD
        );
        assert_eq!(
            call_bytes(ROUND_END_CALL as usize, TICK_THUNK as usize),
            ROUND_END_CALL_OLD
        );
        assert_eq!(call_bytes(SKIP_CALL as usize, 0x0040_14C9), SKIP_CALL_OLD);
        for (at, old) in COMBAT_CALLS {
            assert_eq!(call_bytes(at as usize, COMBAT_THUNK as usize), old);
        }
    }
}
