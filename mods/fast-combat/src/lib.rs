//! fast-combat: combat plays out faster (community R6: faster spell and attack animations, a way to skip spell
//! animations). Notes: docs/re/combat-timing.md.
//!
//! A combat round's time is spent in waits on the game clock 0x60D770 (a `GetTickCount` wrapper): the ~1 s pause
//! after each combat line (0x5A2340, Enter skips it), animation frames and missile steps (one per 62 ms redraw
//! tick, frame lengths in multiples of 62 ms), the wait for an animation to finish (0x58BCA0, no key skips it)
//! and the screen shake (62 ms steps). `speed_percent` runs that clock faster while the game is in combat mode
//! (game object +0x4C10 = 2), so all of these shrink together; outside combat the clock runs as before and never
//! jumps or goes back.
//!
//! `skip_spell_animations` skips the visual of a cast (0x5BC530: the effect's sprite and its flight; its sound
//! and screen shake stay). The caller applies the spell afterwards, so nothing else changes. This also applies to
//! spells cast outside combat.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const ID: &str = "fast-combat";

pub static MOD: ModDef = ModDef {
    id: "fast-combat",
    about: "Combat plays out faster (pauses after combat messages, animations, missiles); spell animations can be skipped.",
    enabled: true,
    defaults: "# How fast combat plays out, in percent of the game's pace: 100 = as the game has it, 400 = four\n\
               # times as fast, the most (the pause after each combat message, animations, missiles and screen\n\
               # shakes all shrink). 100 to 400. Enter still skips a message pause at once.\n\
               speed_percent = 400\n\
               # Skip the animation of a spell being cast (its sound and the screen shake stay). Also outside combat.\n\
               skip_spell_animations = false",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The game's clock, `GetTickCount` through the import table; prologue `push ebp; mov ebp,esp; push esi;
/// mov esi,esp`.
const CLOCK: u32 = 0x0060_D770;
const CLOCK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x56, 0x8B, 0xF4];
/// Global holding the game object; its word +0x4C10 is the play mode (2 = combat, set by 0x5C4FF0).
const GAME_PTR: u32 = 0x006C_34B0;
const MODE: usize = 0x4C10;
const MODE_COMBAT: i16 = 2;
/// Spell visual 0x5BC530: `je` past the sprite and its wait when the spell has no graphic (`cmp [ebp-0x1c],0`
/// before it). Made unconditional.
const SPELL_GFX_TEST: u32 = 0x005B_C625;
const SPELL_GFX_OLD: [u8; 6] = [0x0F, 0x84, 0x64, 0x01, 0x00, 0x00];
const SPELL_GFX_SKIP: [u8; 6] = [0xE9, 0x65, 0x01, 0x00, 0x00, 0x90];

static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static CLOCK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SPEED: AtomicU32 = AtomicU32::new(100);

/// The clock the game sees: real milliseconds outside combat, `speed`% of them in combat.
struct Clock {
    started: bool,
    last_real: u32,
    now: u32,
    /// Hundredths of a millisecond not yet added.
    rest: u32,
}

static STATE: Mutex<Clock> = Mutex::new(Clock {
    started: false,
    last_real: 0,
    now: 0,
    rest: 0,
});

impl Clock {
    /// Advances to the real time `real` at `pct`% and returns the game's time.
    fn tick(&mut self, real: u32, pct: u32) -> u32 {
        if !self.started {
            self.started = true;
            self.last_real = real;
            self.now = real;
            return real;
        }
        let d = real.wrapping_sub(self.last_real);
        self.last_real = real;
        // A step back (another thread's older reading) or a huge one: let the time stand.
        if d > 0x4000_0000 {
            return self.now;
        }
        let scaled = d as u64 * pct as u64 + self.rest as u64;
        self.now = self.now.wrapping_add((scaled / 100) as u32);
        self.rest = (scaled % 100) as u32;
        self.now
    }
}

fn in_combat() -> bool {
    let at = GAME_PTR_VA.load(Ordering::Relaxed);
    if at == 0 {
        return false;
    }
    // SAFETY: the exe's global; the game object, once it exists, holds the mode word.
    unsafe {
        let g = *(at as *const usize);
        g != 0 && *((g + MODE) as *const i16) == MODE_COMBAT
    }
}

/// Replaces the game's clock.
extern "C" fn clock_detour() -> u32 {
    type ClockFn = unsafe extern "C" fn() -> u32;
    // SAFETY: the trampoline runs the original wrapper.
    let real = unsafe {
        let orig: ClockFn = std::mem::transmute(CLOCK_TRAMP.load(Ordering::Relaxed));
        orig()
    };
    guard::call_or(
        ID,
        || {
            let pct = if in_combat() {
                SPEED.load(Ordering::Relaxed)
            } else {
                100
            };
            match STATE.lock() {
                Ok(mut c) => c.tick(real, pct),
                Err(_) => real,
            }
        },
        || real,
    )
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let pct = ctx.int("speed_percent").unwrap_or(400).clamp(100, 400) as u32;
    if pct != 100 {
        SPEED.store(pct, Ordering::Relaxed);
        GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
        // SAFETY: a cdecl function without arguments returning EAX, like the wrapper; the trampoline is stored
        // before the game runs.
        let t = unsafe { ctx.hook(CLOCK, &CLOCK_PROLOGUE, clock_detour as *const () as usize)? };
        CLOCK_TRAMP.store(t, Ordering::Relaxed);
        ctx.log(&format!("combat at {pct}% speed"));
    } else {
        ctx.log("speed_percent = 100: combat at the game's pace");
    }
    if ctx.bool("skip_spell_animations") {
        ctx.patch(SPELL_GFX_TEST, &SPELL_GFX_OLD, &SPELL_GFX_SKIP)?;
        ctx.log("spell animations skipped");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["speed_percent"].as_integer(), Some(400));
        assert_eq!(t["skip_spell_animations"].as_bool(), Some(false));
    }

    #[test]
    fn clock_runs_faster_and_never_back() {
        let mut c = Clock {
            started: false,
            last_real: 0,
            now: 0,
            rest: 0,
        };
        assert_eq!(c.tick(1000, 100), 1000);
        assert_eq!(c.tick(1100, 100), 1100);
        assert_eq!(c.tick(1200, 200), 1300);
        assert_eq!(c.tick(1201, 150), 1301);
        assert_eq!(c.tick(1202, 150), 1303);
        // An older reading: time stands.
        assert_eq!(c.tick(1100, 100), 1303);
        assert_eq!(c.tick(1150, 100), 1353);
        // Wraps like GetTickCount.
        let mut w = Clock {
            started: true,
            last_real: u32::MAX - 10,
            now: u32::MAX - 10,
            rest: 0,
        };
        assert_eq!(w.tick(9, 100), 9);
    }
}
