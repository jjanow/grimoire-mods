//! fast-combat: combat plays out faster, up to instant (community R6: faster spell and attack animations, a way
//! to skip spell animations), and the notices after a won fight come without their pauses. Notes:
//! docs/re/combat-timing.md.
//!
//! A combat round's time is spent in waits on the game clock 0x60D770 (a `GetTickCount` wrapper): the ~1 s pause
//! after each combat line (0x5A2340, Enter skips it), animation frames and missile steps (one per 62 ms redraw
//! tick, frame lengths in multiples of 62 ms), the wait for an animation to finish (0x58BCA0, no key skips it)
//! and the screen shake (62 ms steps).
//!
//! `speed_percent` runs that clock faster while the game is in combat mode (game object +0x4C10 = 2), so all of
//! these shrink together; outside combat the clock runs as before and never jumps or goes back.
//!
//! `instant` (on top of that) works on the waits themselves while a round plays out (inside the round routine
//! 0x5CCDF0, after BATTLE): a message pause is a single pass (the line is drawn once; the log panel keeps it), an
//! animation wait runs one animation step per pass with the clock standing still in between (each pass moves it
//! 63 ms, so every sprite steps a frame or a missile step each pass and ends where the game's own pace would have
//! left it; the wait's 10 s cap counts the same steps), screen shakes are left out, and music-fix's frame pace is
//! off meanwhile (`grim_runtime::pace`), so a round takes as long as drawing its steps does.
//!
//! `message_pause_ms` (instant only) keeps each combat line on screen that long (real milliseconds, never longer
//! than the game's own pause; Enter still ends it): the pause then runs with the clock at the real rate and the
//! frame pace on, and only the animations stay instant.
//!
//! `fast_rewards`: after a won fight the game shows VICTORY, the experience and the gold with a 1 s pause after
//! each, then a 0.25 s + 1 s pause for each character with a new spell or skill (0x5789F0) or a level to gain
//! (0x578DC0); the experience (0x576A30) and gold (0x576D40) routines pause another 1000 ms each themselves.
//! Combat mode is already over then, so the faster clock doesn't reach them: the three pauses' lengths are
//! patched (0 with `instant`, else 1000 × 100 / `speed_percent`) and the four routines are called through
//! wrappers that shorten their own pauses the same way. The item window and the level-up screens wait
//! for the player as before.
//!
//! `skip_spell_animations` skips the visual of a cast (0x5BC530: the effect's sprite and its flight; its sound
//! and screen shake stay). The caller applies the spell afterwards, so nothing else changes. This also applies to
//! spells cast outside combat.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "fast-combat";

pub static MOD: ModDef = ModDef {
    id: "fast-combat",
    about: "Combat plays out faster, up to instant (pauses after combat messages, animations, missiles, shakes), and the notices after a won fight come without their pauses; spell animations can be skipped.",
    enabled: true,
    defaults: "# Rounds play out as fast as the computer draws them: no pause after a combat message (the log\n\
               # panel keeps every line), animations run a step per frame without waiting, no screen shakes.\n\
               # Overrides speed_percent while a round plays out. false = rounds at speed_percent.\n\
               instant = true\n\
               # With instant: how long each combat message stays on screen, in milliseconds (0 to 1000). 0 = no\n\
               # pause at all. Animations stay instant either way. A round has about 25 to 35 messages, so 300\n\
               # makes a round take about 7 to 11 seconds (the game's own pace: about 38). Enter skips a pause.\n\
               message_pause_ms = 0\n\
               # How fast combat plays out otherwise, in percent of the game's pace: 100 = as the game has it,\n\
               # 400 = four times as fast, the most (the pause after each combat message, animations, missiles and\n\
               # screen shakes all shrink). 100 to 400. Enter still skips a message pause at once.\n\
               speed_percent = 400\n\
               # After a won fight: VICTORY, experience, gold and the new spell/skill and level notices without\n\
               # their pauses (with instant) or at speed_percent. The item window waits for you as before.\n\
               fast_rewards = true\n\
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

/// `push ebp; mov ebp,esp; sub esp,imm8`.
const fn frame_prologue(n: u8) -> [u8; 6] {
    [0x55, 0x8B, 0xEC, 0x83, 0xEC, n]
}
/// `push ebp; mov ebp,esp; push -1` (an exception frame follows; its handler address is relocated).
const SEH_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

/// One round played out (thiscall, no arguments): every combatant's action, from BATTLE back to the orders.
const ROUND: u32 = 0x005C_CDF0;
/// Timed message pause (thiscall, ms; `ret 4`): pump and redraw until the clock passes now + ms; Enter ends it.
const PAUSE: u32 = 0x005A_2340;
/// WaitActiveAnimation (thiscall, sprite id; `ret 4`): pump and redraw until the sprite is idle, 10 s cap.
const ANIM_WAIT: u32 = 0x0058_BCA0;
/// The redraw tick (thiscall, no arguments): redraws when the clock has passed the last redraw + 62 ms; called
/// once per pass by the waits.
const TICK: u32 = 0x005A_1D70;
/// Screen shake (thiscall, step count or -1 for 6..10; `ret 4`).
const SHAKE: u32 = 0x0057_8440;
/// The victory branch of the fight routine 0x5C4FF0: `push 1000` before each of its three pauses (after
/// VICTORY, the experience, the gold).
const VICTORY_PAUSES: [u32; 3] = [0x005C_5412, 0x005C_5459, 0x005C_5478];
const PUSH_1000: [u8; 5] = [0x68, 0xE8, 0x03, 0x00, 0x00];
/// Its calls of the notices: new spells or skills (thunk 0x40907F → 0x5789F0, thiscall (-1, 0), `ret 8`) and
/// levels to gain (thunk 0x4023D8 → 0x578DC0, thiscall (0), `ret 4`).
const NOTICE_SKILLS_CALL: u32 = 0x005C_548C;
const NOTICE_SKILLS: u32 = 0x0040_907F;
const NOTICE_LEVELS_CALL: u32 = 0x005C_5496;
const NOTICE_LEVELS: u32 = 0x0040_23D8;
/// And of the experience (thunk 0x404110 → 0x576A30, thiscall (party, 0x1D, 0x23), `ret 0xC`) and gold (thunk
/// 0x4088DC → 0x576D40, thiscall (gold), `ret 4`) lines, which pause 1000 ms each themselves.
const NOTICE_EXP_CALL: u32 = 0x005C_543F;
const NOTICE_EXP: u32 = 0x0040_4110;
const NOTICE_GOLD_CALL: u32 = 0x005C_5473;
const NOTICE_GOLD: u32 = 0x0040_88DC;
/// How far the clock moves per pass inside an instant animation wait: just past one 62 ms step (the sprite
/// timers compare with `<`).
const STEP_MS: u32 = 63;

static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static CLOCK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ROUND_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PAUSE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ANIM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SHAKE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static NOTICE_SKILLS_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_LEVELS_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_EXP_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_GOLD_VA: AtomicUsize = AtomicUsize::new(0);
static SPEED: AtomicU32 = AtomicU32::new(100);
static INSTANT: AtomicBool = AtomicBool::new(false);
/// `message_pause_ms`: an instant round's message pause, real milliseconds.
static MSG_MS: AtomicU32 = AtomicU32::new(0);
/// Inside an instant round's message pause of more than 0 ms (the clock runs at the real rate).
static IN_MSG: AtomicU32 = AtomicU32::new(0);
/// Inside the round routine.
static IN_ROUND: AtomicU32 = AtomicU32::new(0);
/// Inside an instant animation wait.
static IN_ANIM: AtomicU32 = AtomicU32::new(0);
/// Inside one of the after-fight notices.
static IN_NOTICE: AtomicU32 = AtomicU32::new(0);
/// Instant animation waits so far, rounds logged so far, and when the last round ended (for the log lines).
static N_ANIM_WAITS: AtomicU32 = AtomicU32::new(0);
static N_ROUND_LINES: AtomicU32 = AtomicU32::new(0);
static ROUND_END: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// At most this many round lines a run.
const ROUND_LINES: u32 = 40;

/// The clock the game sees: real milliseconds outside combat, `speed`% of them in combat; inside an instant
/// animation wait it stands still except for one step per pass.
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
    /// Advances to the real time `real` at `pct`% (0: the time stands) and returns the game's time.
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

    /// Moves the game's time on by `ms` (never back).
    fn step(&mut self, ms: u32) {
        if self.started {
            self.now = self.now.wrapping_add(ms);
        }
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

fn instant_round() -> bool {
    INSTANT.load(Ordering::Relaxed) && IN_ROUND.load(Ordering::Relaxed) != 0
}

/// An instant round's message pause in place of the game's `ms`: the setting, never longer than the game's own.
fn round_pause_ms(ms: u32, setting: u32) -> u32 {
    ms.min(setting)
}

/// A pause of `ms` after a won fight: none with `instant`, else at `speed_percent`.
fn reward_ms(ms: u32) -> u32 {
    if INSTANT.load(Ordering::Relaxed) {
        0
    } else {
        (ms as u64 * 100 / SPEED.load(Ordering::Relaxed).max(100) as u64) as u32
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
            let pct = if IN_ANIM.load(Ordering::Relaxed) != 0 {
                0
            } else if IN_MSG.load(Ordering::Relaxed) != 0 {
                100
            } else if in_combat() {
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

/// The round routine: marks the round for the instant waits.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn round_detour(this: usize) -> u64 {
    type F = unsafe extern "thiscall" fn(usize) -> u64;
    IN_ROUND.fetch_add(1, Ordering::Relaxed);
    let t0 = std::time::Instant::now();
    let waits0 = N_ANIM_WAITS.load(Ordering::Relaxed);
    // SAFETY: the trampoline runs the original routine with its own argument.
    let r = unsafe { std::mem::transmute::<usize, F>(ROUND_TRAMP.load(Ordering::Relaxed))(this) };
    IN_ROUND.fetch_sub(1, Ordering::Relaxed);
    guard::call(ID, || {
        if let Ok(mut t) = ROUND_END.lock() {
            *t = Some(std::time::Instant::now());
        }
        // A line per round for the first few rounds of a run (bounded log).
        if N_ROUND_LINES.fetch_add(1, Ordering::Relaxed) < ROUND_LINES {
            grim_runtime::log(&format!(
                "{ID}: round played out in {} ms ({} animation waits)",
                t0.elapsed().as_millis(),
                N_ANIM_WAITS.load(Ordering::Relaxed) - waits0
            ));
        }
    });
    r
}

/// The message pause: a single pass in an instant round; shortened in the after-fight notices.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn pause_detour(this: usize, ms: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let (ms, fast) = guard::call_or(
        ID,
        || {
            if instant_round() {
                let p = round_pause_ms(ms, MSG_MS.load(Ordering::Relaxed));
                (p, p == 0)
            } else if IN_NOTICE.load(Ordering::Relaxed) != 0 {
                (reward_ms(ms), INSTANT.load(Ordering::Relaxed))
            } else {
                (ms, false)
            }
        },
        || (ms, false),
    );
    let _unpaced = fast.then(grim_runtime::pace::unpace);
    // A held message in an instant round: the clock at the real rate meanwhile, so `ms` is real time.
    let held = ms != 0 && guard::call_or(ID, instant_round, || false);
    if held {
        IN_MSG.fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the original pause.
    let r =
        unsafe { std::mem::transmute::<usize, F>(PAUSE_TRAMP.load(Ordering::Relaxed))(this, ms) };
    if held {
        IN_MSG.fetch_sub(1, Ordering::Relaxed);
    }
    r
}

/// WaitActiveAnimation: in an instant round the clock steps once per pass, unpaced.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn anim_detour(this: usize, id: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let fast = guard::call_or(ID, instant_round, || false);
    let _unpaced = fast.then(grim_runtime::pace::unpace);
    if fast {
        IN_ANIM.fetch_add(1, Ordering::Relaxed);
        N_ANIM_WAITS.fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the original wait.
    let r =
        unsafe { std::mem::transmute::<usize, F>(ANIM_TRAMP.load(Ordering::Relaxed))(this, id) };
    if fast {
        IN_ANIM.fetch_sub(1, Ordering::Relaxed);
    }
    r
}

/// The redraw tick: inside an instant animation wait, one step of the clock first (so it redraws, and the
/// sprites take their next step).
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn tick_detour(this: usize) {
    type F = unsafe extern "thiscall" fn(usize);
    if IN_ANIM.load(Ordering::Relaxed) != 0 {
        guard::call(ID, || {
            if let Ok(mut c) = STATE.lock() {
                c.step(STEP_MS);
            }
        });
    }
    // SAFETY: the trampoline runs the original tick.
    unsafe { std::mem::transmute::<usize, F>(TICK_TRAMP.load(Ordering::Relaxed))(this) }
}

/// Screen shake: left out in an instant round.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn shake_detour(this: usize, steps: i32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, i32) -> u64;
    if guard::call_or(ID, instant_round, || false) {
        return 0;
    }
    // SAFETY: the trampoline runs the original shake.
    unsafe { std::mem::transmute::<usize, F>(SHAKE_TRAMP.load(Ordering::Relaxed))(this, steps) }
}

/// The victory branch's call of the new spell/skill notices.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_skills(this: usize, which: i32, clear: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, i32, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_SKILLS_VA.load(Ordering::Relaxed))(
            this, which, clear,
        )
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the experience line.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_exp(this: usize, party: u32, a: u32, b: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32, u32, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_EXP_VA.load(Ordering::Relaxed))(this, party, a, b)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the gold line.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_gold(this: usize, gold: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same argument.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_GOLD_VA.load(Ordering::Relaxed))(this, gold)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the level notices.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_levels(this: usize, clear: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same argument.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_LEVELS_VA.load(Ordering::Relaxed))(this, clear)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    // The last step of the victory branch before the item window: how long the notices took since the round.
    guard::call(ID, || {
        let since = ROUND_END
            .lock()
            .ok()
            .and_then(|t| *t)
            .map(|t| t.elapsed().as_millis());
        if let Some(ms) = since
            && N_ROUND_LINES.load(Ordering::Relaxed) <= ROUND_LINES
        {
            grim_runtime::log(&format!(
                "{ID}: victory notices done {ms} ms after the last round"
            ));
        }
    });
    r
}

/// `call rel32` at `site` (preferred base) to `to` (live address).
fn call_bytes(ctx: &ModCtx, site: u32, to: usize) -> [u8; 5] {
    let rel = (to as u32).wrapping_sub(ctx.va(site) as u32 + 5);
    let r = rel.to_le_bytes();
    [0xE8, r[0], r[1], r[2], r[3]]
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let pct = ctx.int("speed_percent").unwrap_or(400).clamp(100, 400) as u32;
    let instant = ctx.bool("instant");
    let msg_ms = ctx.int("message_pause_ms").unwrap_or(0).clamp(0, 1000) as u32;
    MSG_MS.store(msg_ms, Ordering::Relaxed);
    SPEED.store(pct, Ordering::Relaxed);
    INSTANT.store(instant, Ordering::Relaxed);
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    if pct != 100 || instant {
        // SAFETY: a cdecl function without arguments returning EAX, like the wrapper; the trampoline is stored
        // before the game runs.
        let t = unsafe { ctx.hook(CLOCK, &CLOCK_PROLOGUE, clock_detour as *const () as usize)? };
        CLOCK_TRAMP.store(t, Ordering::Relaxed);
        // The round routine: marks rounds for the instant waits, and logs the first rounds' lengths.
        // SAFETY: the detour has the routine's thiscall signature (no arguments, plain `ret`).
        #[cfg(target_arch = "x86")]
        unsafe {
            let t = ctx.hook(ROUND, &SEH_PROLOGUE, round_detour as *const () as usize)?;
            ROUND_TRAMP.store(t, Ordering::Relaxed);
        }
    }
    #[cfg(target_arch = "x86")]
    if instant {
        // SAFETY: each detour has the hooked routine's thiscall signature (arguments and `ret n` as listed at the
        // addresses); trampolines are stored before the game runs.
        unsafe {
            let t = ctx.hook(
                ANIM_WAIT,
                &frame_prologue(0x24),
                anim_detour as *const () as usize,
            )?;
            ANIM_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                TICK,
                &frame_prologue(0x08),
                tick_detour as *const () as usize,
            )?;
            TICK_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(SHAKE, &SEH_PROLOGUE, shake_detour as *const () as usize)?;
            SHAKE_TRAMP.store(t, Ordering::Relaxed);
        }
    }
    if instant {
        ctx.log(&format!(
            "rounds play out instantly ({msg_ms} ms per combat message); {pct}% speed elsewhere in combat"
        ));
    } else if pct != 100 {
        ctx.log(&format!("combat at {pct}% speed"));
    } else {
        ctx.log("speed_percent = 100: combat at the game's pace");
    }
    #[cfg_attr(not(target_arch = "x86"), allow(unused_variables))]
    let rewards = ctx.bool("fast_rewards") && (instant || pct != 100);
    #[cfg(target_arch = "x86")]
    if instant || rewards {
        // SAFETY: as above.
        let t = unsafe {
            ctx.hook(
                PAUSE,
                &frame_prologue(0x24),
                pause_detour as *const () as usize,
            )?
        };
        PAUSE_TRAMP.store(t, Ordering::Relaxed);
    }
    #[cfg(target_arch = "x86")]
    if rewards {
        let ms = reward_ms(1000).to_le_bytes();
        for at in VICTORY_PAUSES {
            ctx.patch(at, &PUSH_1000, &[0x68, ms[0], ms[1], ms[2], ms[3]])?;
        }
        let sites: [(u32, u32, &AtomicUsize, usize); 4] = [
            (
                NOTICE_EXP_CALL,
                NOTICE_EXP,
                &NOTICE_EXP_VA,
                notice_exp as *const () as usize,
            ),
            (
                NOTICE_GOLD_CALL,
                NOTICE_GOLD,
                &NOTICE_GOLD_VA,
                notice_gold as *const () as usize,
            ),
            (
                NOTICE_SKILLS_CALL,
                NOTICE_SKILLS,
                &NOTICE_SKILLS_VA,
                notice_skills as *const () as usize,
            ),
            (
                NOTICE_LEVELS_CALL,
                NOTICE_LEVELS,
                &NOTICE_LEVELS_VA,
                notice_levels as *const () as usize,
            ),
        ];
        for (site, target, slot, wrapper) in sites {
            slot.store(ctx.va(target), Ordering::Relaxed);
            let old = call_bytes(ctx, site, ctx.va(target));
            let new = call_bytes(ctx, site, wrapper);
            ctx.patch(site, &old, &new)?;
        }
        ctx.log(&format!(
            "after a won fight: notices with {} ms pauses",
            u32::from_le_bytes(ms)
        ));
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
        assert_eq!(t["instant"].as_bool(), Some(true));
        assert_eq!(t["fast_rewards"].as_bool(), Some(true));
        assert_eq!(t["message_pause_ms"].as_integer(), Some(0));
    }

    #[test]
    fn round_pauses_never_longer() {
        assert_eq!(round_pause_ms(1000, 0), 0);
        assert_eq!(round_pause_ms(1000, 300), 300);
        assert_eq!(round_pause_ms(0, 300), 0);
        assert_eq!(round_pause_ms(200, 300), 200);
    }

    #[test]
    fn clock_stands_in_animation_waits_but_steps() {
        let mut c = Clock {
            started: false,
            last_real: 0,
            now: 0,
            rest: 0,
        };
        assert_eq!(c.tick(1000, 400), 1000);
        // Standing: real time passes, the game's doesn't; steps move it on.
        assert_eq!(c.tick(1500, 0), 1000);
        c.step(STEP_MS);
        assert_eq!(c.tick(1600, 0), 1063);
        // Afterwards it runs on from where it stood, without a jump.
        assert_eq!(c.tick(1610, 100), 1073);
    }

    #[test]
    fn reward_pauses() {
        INSTANT.store(false, Ordering::Relaxed);
        SPEED.store(400, Ordering::Relaxed);
        assert_eq!(reward_ms(1000), 250);
        assert_eq!(reward_ms(250), 62);
        INSTANT.store(true, Ordering::Relaxed);
        assert_eq!(reward_ms(1000), 0);
        INSTANT.store(false, Ordering::Relaxed);
        SPEED.store(100, Ordering::Relaxed);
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
