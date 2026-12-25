//! fix: FIX heals the party in one command, as the Gold Box games' FIX did (PLAN 2.85, user s88: "more
//! efficient ways to automatically heal while resting"; "Use curing spells, yes, but never consumables. do not
//! keep a magic reserve as the goal is to recover all stats as quickly as possible").
//!
//! **FIX** (key-map's `fix` key, F; or a right-click on the moon, REST PARTY, while exploring): every member who
//! can cast casts curing and healing spells ([`plan`]: cures first, then hitpoints, then vitality; each cast the
//! cheapest spell and power that covers the need, else the one that restores most) until no more can be cast,
//! with no magic kept back and never an item. Then the party rests (the moon's own rest 0x589D60: its refusals,
//! encounters and timed events) only until the casters' magic is full again or everyone is restored, and that
//! repeats. It stops when everyone is restored, when the rest is interrupted (a key, a click, an encounter, a
//! timed event) or refused, or after 24 rounds. The rest only stops for the casters if they weren't ready when it
//! began (a round that ended with their magic full had nothing they could cast, so another round wouldn't either),
//! or if a healer was asleep: ending the rest wakes them.
//!
//! **Waking up** (PLAN 2.138): a rest fills everyone's Sleep to its maximum, and after a short one most fail the
//! wake-up save. A rest this mod ends clears that Sleep first ([`game::wake`]), so the healers can cast and no
//! Sound Mind is spent on it.
//!
//! **`rest_until_restored`**: a rest that starts with someone hurt ends once every living member is restored
//! ([`plan::restored`]): the rest loop 0x5883A0 asks the living count 0x5F6200 at the end of every pass (the call
//! at 0x5886BF, the last test of its exit condition); that call answers 0 then, so the rest ends as an Escape
//! ends it (wake-up checks, "... AWAKE ...", the cell's after-rest event). A rest started with everyone restored
//! runs as before, to pass time.
//!
//! **`fast_rest`** (PLAN 2.123, user s108: "All rests, near-instant"): the rest loop takes one clock step (one
//! game minute) per >= 15 ms of real time, so a full rest of 1280 steps took ~22 s. With this on, the loop's step
//! (at 0x5885AD: the deadline test and the step) calls [`rest_steps`] on every pass, which runs up to
//! [`STEPS_PER_PASS`] steps exactly as the game's own (steps left - 1, +0x2E5 = 1, the clock 0x5A0E20, every
//! 10th step the wandering-monster check 0x587F30) and stops the batch at the minute a step ends the rest (a timed
//! event +0x2EA, an encounter, no steps left) and before a step once nobody lives or this mod's early end (above)
//! says so. The pass then draws, reads the keys and runs the loop's own exit tests as before.
//!
//! The casting is AUTOHEAL's (0x58F500): the target's id into the caster's +0x39D, the spell and power into the
//! last-spell fields +0x3CD / +0x3D1 (put back afterwards, for key-map's `cast_last_spell`), the normal cast
//! 0x5B97D0 (magic, fizzle, the spell's text) and 0x5A1D70. Notes: docs/re/explore-screen.md "Resting", "FIX".

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod plan;

use grim_runtime::{ModCtx, ModDef, guard};
use plan::RestStart;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

pub const ID: &str = "fix";

pub static MOD: ModDef = ModDef {
    id: "fix",
    about: "FIX: one command heals the party. Every healer casts curing and healing spells until its magic runs out (never potions or other items), the party rests only until the casters' magic is back, and that repeats until everyone is restored. Key F (key-map's `fix`) or a right-click on the moon icon. A rest started with someone hurt ends once everyone is restored.",
    enabled: true,
    defaults: "# FIX while exploring: every member who can cast casts curing and healing spells (never potions or\n\
               # other items) until no more can be cast, no magic kept back; then the party rests until the casters'\n\
               # magic is full again, and that repeats until everyone is restored or the rest is interrupted.\n\
               # Start it with key-map's `fix` key (F) or, with this on, a right-click on the moon (REST PARTY).\n\
               right_click_rest = true\n\
               # A rest that starts with someone hurt ends once every living member is restored: hitpoints,\n\
               # vitality and magic full, no condition left that a rest wears off (Disease, Curse, Petrification\n\
               # and Lycanthropy it can't), Spirit too on a safe haven. A rest started with everyone restored runs\n\
               # its full length, to pass time.\n\
               rest_until_restored = true\n\
               # Rests (the moon, F2, key-map's R and FIX's own) pass many game minutes per frame instead of one\n\
               # minute every 15 ms: a full rest of 21 h 20 min takes under a second instead of ~22 s. Every minute\n\
               # still counts (healing, timed events, the wandering-monster check every 10 minutes); an encounter\n\
               # or event stops the rest at the minute it happens, and a key or click ends it at once.\n\
               fast_rest = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

const PARTY_PTR: u32 = 0x006C_34B0;
const RECORD_SIZE: usize = 0x43C;
const REC_FLAGS: usize = 0x18;
const REC_CONDS: usize = 0x40;
const COND_SIZE: usize = 0xB;
const REC_KNOWN: usize = 0x35D;
const REC_TARGET: usize = 0x39D;
const REC_SPELL: usize = 0x3CD;
const REC_POWER: usize = 0x3D1;
/// Party block: play mode (0 exploring), "standing on a detected safe haven" (Spirit comes back there).
const PLAY_MODE: usize = 0x4C10;
const SAFE_HAVEN: usize = 0xA39E;
/// Exploring screen: 1 while it takes input; the moon icon's widget; the message box.
const SCR_READY: usize = 0x2E2;
const SCR_MOON: usize = 0x198;
const SCR_BOX: usize = 0x4FD;
const WIDGET_RECT: usize = 0x1C;
/// The exploring pass (thiscall: screen; several mods hook it, chained).
const EXPLORE_PASS: u32 = 0x005A_3900;
const EXPLORE_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x30];
/// Mouse event of this pass (5 = right button released) and its position, game pixels.
const MOUSE_EVENT: u32 = 0x006C_3428;
const MOUSE_X: u32 = 0x006C_342C;
const MOUSE_Y: u32 = 0x006C_3430;
const MOUSE_RIGHT_UP: i32 = 5;
/// The rest loop's last exit test: `call 0x40846D` (the living count 0x5F6200, fastcall: party) at 0x5886BF.
const REST_LIVING_CALL: u32 = 0x0058_86BF;
const LIVING: u32 = 0x0040_846D;
/// The rest loop's step: `mov edx,[ebp-0xc]; cmp edx,[ebp-8]; jb 0x5885F7` (no step before the 15 ms deadline),
/// then `[ebp-0x14]` (steps left) - 1 and `mov byte [screen+0x2E5], 1`; the rest of the step runs to 0x5885F7.
const REST_STEP: u32 = 0x0058_85AD;
const REST_STEP_BYTES: [u8; 27] = [
    0x8B, 0x55, 0xF4, 0x3B, 0x55, 0xF8, 0x72, 0x42, 0x8B, 0x45, 0xEC, 0x83, 0xE8, 0x01, 0x89, 0x45,
    0xEC, 0x8B, 0x4D, 0xFC, 0xC6, 0x81, 0xE5, 0x02, 0x00, 0x00, 0x01,
];
/// Where the step ends (the pass's message pump, drawing and exit tests).
const REST_PASS: u32 = 0x0058_85F7;
/// The clock step (thiscall: screen; thunk of 0x5A0E20; runs when screen +0x2E5 is set) and the wandering-monster
/// check (thiscall: screen, 1; thunk of 0x587F30; nonzero = an encounter).
const CLOCK_STEP: u32 = 0x0040_501F;
const WANDER: u32 = 0x0040_2090;
/// The rest loop's "... RESTING ..." fade-in (up to 16 blend steps, as the message box's, docs/re/message-box.md):
/// `add eax, 41` after the clock, the spin's deadline (spin at 0x588517). Fast rests make it 0, as quick-text's
/// `instant_messages` does for the message box: the steps run back to back.
const REST_FADE_WAIT: u32 = 0x0058_8511;
const FADE_WAIT_OLD: [u8; 3] = [0x83, 0xC0, 0x29];
const FADE_WAIT_NEW: [u8; 3] = [0x83, 0xC0, 0x00];
const SCR_ADVANCE: usize = 0x2E5;
const SCR_EVENT: usize = 0x2EA;
/// The moon's rest (fastcall: screen): refuses in water or where sleeping is barred, else 0x5888D0(0, 0x80).
const REST: u32 = 0x0058_9D60;
/// Capability gate (thiscall: record, capability; `ret 4`; AL): AUTOHEAL's icon gate is 10.
const GATE: u32 = 0x005F_3EC0;
const CAP_AUTOHEAL: u32 = 10;
/// The normal cast (thiscall: screen, caster record; `ret 4`) and what AUTOHEAL calls after it (thiscall: screen).
const CAST: u32 = 0x005B_97D0;
const AFTER_CAST: u32 = 0x005A_1D70;
/// Data pack record (cdecl: type, entry, size, id): SPELLDAT is type 0xD, entry 4, 16 bytes; +7 cost per power.
const PACK_RECORD: u32 = 0x0056_6340;
const SPELLDAT_COST: usize = 7;
/// Panels redraw (thiscall: screen); message box: clear, clear, show (box, text, 0x15, 1, 1, 0xC); text lookup
/// (manager, group, id).
const PANELS: u32 = 0x0056_C4F0;
const BOX_CLEAR1: u32 = 0x0061_0C90;
const BOX_CLEAR2: u32 = 0x0061_13B0;
const BOX_SHOW: u32 = 0x0061_18B0;
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_PTR: u32 = 0x0060_E910;
/// `@GENERAL` 16 "NOBODY REQUIRES HEALING".
const T_NOBODY: u32 = 16;

const ROUNDS: usize = 24;
/// Fast rests: at most this many steps per pass of the rest loop, and no new step after this much real time in
/// one pass, so the screen and the keys stay live.
pub const STEPS_PER_PASS: u32 = 128;
const PASS_BUDGET_MS: u64 = 8;
const CASTS_PER_ROUND: usize = 200;

static ON_RIGHT_CLICK: AtomicBool = AtomicBool::new(false);
static ON_REST_STOP: AtomicBool = AtomicBool::new(false);
static ON_FAST_REST: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static RIGHT_DONE: AtomicBool = AtomicBool::new(false);
/// FIX's rest is running (its own stop rule).
static FIX_REST: AtomicBool = AtomicBool::new(false);
/// The rest of this pass: 0 none seen yet, 1 started with someone to restore, 2 started restored, 3 started with
/// someone to restore and the casters ready (they couldn't help: only "everyone restored" ends it).
static REST_STATE: AtomicU8 = AtomicU8::new(0);
/// A healer slept when FIX's rest was asked for (the rest itself puts everyone to sleep).
static HEALER_ASLEEP: AtomicBool = AtomicBool::new(false);
/// Why the mod ended the rest: 0 it didn't, 1 restored, 2 casters ready.
static ENDED: AtomicU8 = AtomicU8::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

fn va(addr: u32) -> usize {
    grim_runtime::va(addr)
}

fn party() -> usize {
    // SAFETY: the global pointer to the party block.
    unsafe { *(va(PARTY_PTR) as *const usize) }
}

/// Party record `i` (0..8).
pub fn record(i: usize) -> usize {
    party() + i * RECORD_SIZE
}

/// The game's own calls, also for the buffs mod (its casts go the same way).
#[cfg(target_arch = "x86")]
pub mod game {
    use super::*;

    type GateFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type CastFn = unsafe extern "thiscall" fn(usize, usize);
    type ThisFn = unsafe extern "thiscall" fn(usize);
    type PackFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    type RestFn = unsafe extern "fastcall" fn(usize);
    type TextPtrFn = unsafe extern "thiscall" fn(usize, u32, u32) -> usize;
    type BoxShowFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32);

    fn f<T: Copy>(addr: u32) -> T {
        let a = va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&a) }
    }

    /// SPELLDAT +7: the magic one power of `spell` costs.
    pub fn cost(spell: u8) -> i32 {
        // SAFETY: the data pack's record lookup.
        let p = unsafe { f::<PackFn>(PACK_RECORD)(0xD, 4, 16, u32::from(spell)) };
        if p.is_null() {
            return 0;
        }
        // SAFETY: a 16-byte SPELLDAT record.
        i32::from(unsafe { *p.add(SPELLDAT_COST) })
    }

    /// The game's own gate for casting while exploring (alive, awake, not silenced, ...).
    pub fn can_cast(rec: usize) -> bool {
        // SAFETY: the game's capability test on a party record.
        unsafe { f::<GateFn>(GATE)(rec, CAP_AUTOHEAL) & 0xFF != 0 }
    }

    /// The party as FIX sees it; `gate`: ask the cast gate (not during a rest, where everyone sleeps).
    pub fn snapshot(gate: bool) -> Vec<plan::Member> {
        let p = party();
        if p == 0 {
            return Vec::new();
        }
        (0..8)
            .map(|i| {
                let rec = record(i);
                // SAFETY: a party record's flags, conditions and known-spells bitset.
                unsafe {
                    let flags = *((rec + REC_FLAGS) as *const u32);
                    let alive = flags & 3 == 3;
                    let mut m = plan::Member {
                        alive,
                        ..Default::default()
                    };
                    if !alive {
                        return m;
                    }
                    for (n, c) in m.cond.iter_mut().enumerate().skip(1) {
                        let s = rec + REC_CONDS + COND_SIZE * n;
                        *c = (
                            i32::from(*(s as *const i16)),
                            i32::from(*((s + 4) as *const i16)),
                        );
                    }
                    m.knows = plan::SPELLS
                        .iter()
                        .map(|s| s.id)
                        .filter(|&id| {
                            *((rec + REC_KNOWN + usize::from(id >> 3)) as *const u8) >> (id & 7) & 1
                                == 1
                        })
                        .collect();
                    m.can_cast = gate && can_cast(rec);
                    m
                }
            })
            .collect()
    }

    pub fn spirit_counts() -> bool {
        // SAFETY: a byte of the party block.
        party() != 0 && unsafe { *((party() + SAFE_HAVEN) as *const u8) } != 0
    }

    /// One cast, as AUTOHEAL makes it.
    pub fn cast(screen: usize, c: plan::Cast) {
        let rec = record(c.caster);
        // SAFETY: the caster's and target's records; the game's cast with AUTOHEAL's fields.
        unsafe {
            let target_id = *(record(c.target) as *const u32);
            let (spell, power) = (
                *((rec + REC_SPELL) as *const u32),
                *((rec + REC_POWER) as *const u32),
            );
            *((rec + REC_TARGET) as *mut u32) = target_id;
            *((rec + REC_SPELL) as *mut u32) = u32::from(c.spell);
            *((rec + REC_POWER) as *mut u32) = c.power as u32;
            f::<CastFn>(CAST)(screen, rec);
            f::<ThisFn>(AFTER_CAST)(screen);
            *((rec + REC_TARGET) as *mut u32) = 0;
            *((rec + REC_SPELL) as *mut u32) = spell;
            *((rec + REC_POWER) as *mut u32) = power;
        }
    }

    pub fn rest(screen: usize) {
        // SAFETY: the moon's own rest, from the exploring pass as its click calls it.
        unsafe { f::<RestFn>(REST)(screen) }
    }

    /// Clears the living members' Sleep, as the game's wake-up check 0x5F2FF0 does when its save succeeds; the
    /// check that follows the rest then finds them awake and refreshes them.
    pub fn wake() {
        for i in 0..8 {
            let rec = record(i);
            // SAFETY: a party record's flags and its Sleep value (+0x98).
            unsafe {
                if *((rec + REC_FLAGS) as *const u32) & 3 == 3 {
                    *((rec + REC_CONDS + COND_SIZE * plan::SLEEP) as *mut i16) = 0;
                }
            }
        }
    }

    pub fn panels(screen: usize) {
        // SAFETY: redraws the eight panels.
        unsafe { f::<ThisFn>(PANELS)(screen) }
    }

    /// Shows `text` (a C string that stays alive) in the exploring screen's message box.
    fn show(screen: usize, text: usize) {
        // SAFETY: the screen's message box and the game's calls, as quick-equip's refusals make them.
        unsafe {
            let bx = *((screen + SCR_BOX) as *const usize);
            if bx == 0 || text == 0 {
                return;
            }
            f::<ThisFn>(BOX_CLEAR1)(bx);
            f::<ThisFn>(BOX_CLEAR2)(bx);
            f::<BoxShowFn>(BOX_SHOW)(bx, text, 0x15, 1, 1, 0xC);
        }
    }

    pub fn say(screen: usize, msg: &str) {
        static TEXT: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
        let Ok(mut t) = TEXT.lock() else { return };
        *t = msg.bytes().filter(|&b| b != 0).collect();
        t.push(0);
        show(screen, t.as_ptr() as usize);
    }

    pub fn say_text(screen: usize, group: u32, id: u32) {
        // SAFETY: the text manager's global and its lookup.
        let t = unsafe {
            let tm = *(va(TEXT_MGR) as *const usize);
            if tm == 0 {
                return;
            }
            f::<TextPtrFn>(TEXT_PTR)(tm, group, id)
        };
        show(screen, t);
    }

    pub fn exploring(screen: usize) -> bool {
        // SAFETY: the screen's input byte and the party block's play mode.
        party() != 0
            && unsafe { *((screen + SCR_READY) as *const u8) } == 1
            && unsafe { *((party() + PLAY_MODE) as *const i16) } == 0
    }
}

/// For the info mod's REST PARTY text: rests end once everyone is restored.
pub fn rest_stops() -> bool {
    ACTIVE.load(Ordering::Relaxed) && ON_REST_STOP.load(Ordering::Relaxed)
}

/// For the info mod's REST PARTY text: a right-click on the moon runs FIX.
pub fn moon_runs_fix() -> bool {
    ACTIVE.load(Ordering::Relaxed) && ON_RIGHT_CLICK.load(Ordering::Relaxed)
}

/// For the info mod's REST PARTY text: rests pass many minutes per frame.
pub fn fast_rests() -> bool {
    ACTIVE.load(Ordering::Relaxed) && ON_FAST_REST.load(Ordering::Relaxed)
}

/// How a FIX ended.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Restored,
    NothingToDo,
    CantRest,
    Interrupted,
    Rounds,
}

/// Runs FIX from the exploring pass (key-map's `fix` key or the moon's right-click). Does nothing with the mod
/// off or outside exploring.
#[cfg(target_arch = "x86")]
pub fn run(screen: usize) {
    if !ACTIVE.load(Ordering::Relaxed)
        || screen == 0
        || !game::exploring(screen)
        || RUNNING.swap(true, Ordering::Relaxed)
    {
        return;
    }
    guard::call_or(ID, || fix(screen), || ());
    FIX_REST.store(false, Ordering::Relaxed);
    RUNNING.store(false, Ordering::Relaxed);
}

#[cfg(not(target_arch = "x86"))]
pub fn run(_: usize) {}

#[cfg(target_arch = "x86")]
fn fix(screen: usize) {
    let (mut casts, mut rests) = (0usize, 0usize);
    let mut outcome = Outcome::Rounds;
    for _ in 0..ROUNDS {
        let mut n = 0;
        while n < CASTS_PER_ROUND {
            let party = game::snapshot(true);
            let Some(c) = plan::next_cast(&party, &game::cost) else {
                break;
            };
            let before = party[c.caster].cond[plan::MAGIC].0;
            game::cast(screen, c);
            n += 1;
            grim_runtime::log(&format!(
                "{ID}: member {} cast spell {} power {} on member {}",
                c.caster, c.spell, c.power, c.target
            ));
            // A cast that took no magic (refused somewhere) would come back forever.
            let after = game::snapshot(false)
                .get(c.caster)
                .map_or(before, |m| m.cond[plan::MAGIC].0);
            if after >= before || !game::exploring(screen) {
                break;
            }
        }
        casts += n;
        if !game::exploring(screen) {
            outcome = Outcome::Interrupted;
            break;
        }
        if plan::restored(&game::snapshot(false), game::spirit_counts()) {
            outcome = if casts == 0 && rests == 0 {
                Outcome::NothingToDo
            } else {
                Outcome::Restored
            };
            break;
        }
        ENDED.store(0, Ordering::Relaxed);
        REST_STATE.store(0, Ordering::Relaxed);
        HEALER_ASLEEP.store(
            plan::healer_asleep(&game::snapshot(false)),
            Ordering::Relaxed,
        );
        FIX_REST.store(true, Ordering::Relaxed);
        game::rest(screen);
        FIX_REST.store(false, Ordering::Relaxed);
        if REST_STATE.swap(0, Ordering::Relaxed) == 0 {
            outcome = Outcome::CantRest;
            break;
        }
        rests += 1;
        let why = ENDED.swap(0, Ordering::Relaxed);
        if why == 0 || !game::exploring(screen) {
            outcome = Outcome::Interrupted;
            break;
        }
        if why == 1 {
            outcome = Outcome::Restored;
            break;
        }
    }
    grim_runtime::log(&format!(
        "{ID}: FIX: {casts} cast(s), {rests} rest(s), {outcome:?}"
    ));
    if !game::exploring(screen) {
        return;
    }
    game::panels(screen);
    let did = format!(
        "{casts} SPELL{} CAST, {rests} REST{}",
        if casts == 1 { "" } else { "S" },
        if rests == 1 { "" } else { "S" }
    );
    match outcome {
        Outcome::NothingToDo => game::say_text(screen, 1, T_NOBODY),
        Outcome::Restored => game::say(screen, &format!("FIX: {did}. ALL RESTORED.")),
        Outcome::CantRest => game::say(screen, &format!("FIX: {did}. NO REST HERE.")),
        Outcome::Interrupted => game::say(screen, &format!("FIX: {did}. INTERRUPTED.")),
        Outcome::Rounds => game::say(screen, &format!("FIX: {did}. STOPPED.")),
    }
}

/// The game's living count (fastcall: party).
#[cfg(target_arch = "x86")]
fn living(p: usize) -> i32 {
    // SAFETY: the game's living count with its own argument.
    unsafe {
        std::mem::transmute::<usize, unsafe extern "fastcall" fn(usize) -> i32>(va(LIVING))(p)
    }
}

/// Whether this mod ends the rest now (the party lives): 0 no, 1 everyone restored, 2 the casters' magic is back
/// (FIX's rest). The first call of a rest records how it started ([`REST_STATE`]); nothing else changes.
#[cfg(target_arch = "x86")]
fn end_now() -> u8 {
    let fix = FIX_REST.load(Ordering::Relaxed);
    if !fix && !ON_REST_STOP.load(Ordering::Relaxed) {
        return 0;
    }
    guard::call_or(
        ID,
        || {
            let party = game::snapshot(false);
            let done = plan::restored(&party, game::spirit_counts());
            let ready = fix && !done && plan::casters_ready(&party, &game::cost);
            let start = match REST_STATE.load(Ordering::Relaxed) {
                1 => RestStart::Hurt,
                2 => RestStart::Restored,
                3 => RestStart::CastersStuck,
                _ => {
                    let start =
                        plan::rest_start(done, ready, HEALER_ASLEEP.load(Ordering::Relaxed));
                    let (state, how) = match start {
                        RestStart::Hurt => (1, ""),
                        RestStart::Restored => (2, " with everyone restored"),
                        RestStart::CastersStuck => {
                            (3, ", the casters can't help: until everyone is restored")
                        }
                    };
                    REST_STATE.store(state, Ordering::Relaxed);
                    grim_runtime::log(&format!("{ID}: rest started{how}"));
                    start
                }
            };
            plan::rest_end(start, fix, done, ready)
        },
        || 0,
    )
}

/// The rest loop's living count: 0 ends the rest.
#[cfg(target_arch = "x86")]
unsafe extern "fastcall" fn rest_living(p: usize) -> i32 {
    let living = living(p);
    if living <= 0 {
        return living;
    }
    match end_now() {
        0 => living,
        why => {
            ENDED.store(why, Ordering::Relaxed);
            game::wake();
            grim_runtime::log(&if why == 1 {
                format!("{ID}: everyone restored: the rest ends")
            } else {
                format!("{ID}: the casters' magic is back: the rest ends")
            });
            0
        }
    }
}

/// Fast rests: the rest loop's step, on every pass (cdecl: screen, steps left `[ebp-0x14]`, the encounter result
/// `[ebp-0x1c]`). Each step is the game's own; the batch stops after a step that ends the rest (timed event,
/// encounter, no steps left) and before a step once nobody lives or [`end_now`] would end it, so the loop's exit
/// tests see the same state at the same minute as without the mod.
#[cfg(target_arch = "x86")]
unsafe extern "C" fn rest_steps(screen: usize, left: *mut i32, encounter: *mut i32) {
    let start = std::time::Instant::now();
    // SAFETY: the rest loop's screen object and two of its locals, alive during this call.
    unsafe {
        for n in 0..STEPS_PER_PASS {
            if n > 0 {
                let event = ((screen + SCR_EVENT) as *const i32).read_unaligned() != 0;
                if event || *encounter != 0 {
                    grim_runtime::log(&format!(
                        "{ID}: fast rest: {} with {} step(s) left",
                        if event {
                            "a timed event"
                        } else {
                            "an encounter"
                        },
                        *left
                    ));
                    return;
                }
                if start.elapsed().as_millis() as u64 >= PASS_BUDGET_MS {
                    return;
                }
            }
            if *left <= 0 || living(party()) <= 0 || end_now() != 0 {
                return;
            }
            *left -= 1;
            *((screen + SCR_ADVANCE) as *mut u8) = 1;
            std::mem::transmute::<usize, unsafe extern "thiscall" fn(usize)>(va(CLOCK_STEP))(
                screen,
            );
            if *left % 10 == 0 {
                *encounter = std::mem::transmute::<
                    usize,
                    unsafe extern "thiscall" fn(usize, i32) -> i32,
                >(va(WANDER))(screen, 1);
            }
        }
    }
}

/// The 27 bytes at [`REST_STEP`] with fast rests: push the step's arguments, call `target`, jump to the pass.
fn rest_step_bytes(at: usize, target: usize) -> [u8; 27] {
    let mut b = [0x90u8; 27];
    // lea eax,[ebp-0x1c]; push eax; lea eax,[ebp-0x14]; push eax; push dword [ebp-4]
    b[..11].copy_from_slice(&[
        0x8D, 0x45, 0xE4, 0x50, 0x8D, 0x45, 0xEC, 0x50, 0xFF, 0x75, 0xFC,
    ]);
    b[11..16].copy_from_slice(&call_bytes(at + 11, target));
    // add esp, 12; jmp short REST_PASS
    let jmp_end = REST_STEP as usize + 21;
    b[16..21].copy_from_slice(&[0x83, 0xC4, 0x0C, 0xEB, (REST_PASS as usize - jmp_end) as u8]);
    b
}

/// A fresh right release over the moon icon.
#[cfg(target_arch = "x86")]
fn right_click_moon(screen: usize) -> bool {
    // SAFETY: the mouse event globals and the moon widget's rectangle.
    unsafe {
        if *(va(MOUSE_EVENT) as *const i32) != MOUSE_RIGHT_UP {
            RIGHT_DONE.store(false, Ordering::Relaxed);
            return false;
        }
        if RIGHT_DONE.load(Ordering::Relaxed) {
            return false;
        }
        let w = *((screen + SCR_MOON) as *const usize);
        if w == 0 {
            return false;
        }
        let r = (w + WIDGET_RECT) as *const i32;
        let (x, y) = (*(va(MOUSE_X) as *const i32), *(va(MOUSE_Y) as *const i32));
        x >= *r && x < *r + *r.add(2) && y >= *r.add(1) && y < *r.add(1) + *r.add(3)
    }
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn explore_pass(screen: usize) -> u64 {
    // A rest begins inside a pass; the next pass starts with no rest seen.
    if !RUNNING.load(Ordering::Relaxed) {
        REST_STATE.store(0, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the next hook or the pass.
    let r = unsafe {
        std::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u64>(
            EXPLORE_TRAMP.load(Ordering::Relaxed),
        )(screen)
    };
    if ON_RIGHT_CLICK.load(Ordering::Relaxed) {
        let hit = guard::call_or(
            ID,
            || game::exploring(screen) && right_click_moon(screen),
            || false,
        );
        if hit {
            RIGHT_DONE.store(true, Ordering::Relaxed);
            run(screen);
        }
    }
    r
}

/// The `call rel32` at `at` to `target`.
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

#[cfg(target_arch = "x86")]
fn init(ctx: &mut ModCtx) -> Result<(), String> {
    ON_RIGHT_CLICK.store(ctx.bool("right_click_rest"), Ordering::Relaxed);
    ON_REST_STOP.store(ctx.bool("rest_until_restored"), Ordering::Relaxed);
    ON_FAST_REST.store(ctx.bool("fast_rest"), Ordering::Relaxed);
    ctx.patch(
        REST_LIVING_CALL,
        &call_bytes(REST_LIVING_CALL as usize, LIVING as usize),
        &call_bytes(ctx.va(REST_LIVING_CALL), rest_living as *const () as usize),
    )?;
    if ON_FAST_REST.load(Ordering::Relaxed) {
        ctx.patch(
            REST_STEP,
            &REST_STEP_BYTES,
            &rest_step_bytes(ctx.va(REST_STEP), rest_steps as *const () as usize),
        )?;
        ctx.patch(REST_FADE_WAIT, &FADE_WAIT_OLD, &FADE_WAIT_NEW)?;
    }
    // SAFETY: a thiscall detour with the pass's own argument; the trampoline is stored before the game runs.
    unsafe {
        let t = ctx.hook(
            EXPLORE_PASS,
            &EXPLORE_PASS_PROLOGUE,
            explore_pass as *const () as usize,
        )?;
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
    }
    ACTIVE.store(true, Ordering::Relaxed);
    ctx.log(&format!(
        "on: FIX (key-map's fix key{}){}{}",
        if ON_RIGHT_CLICK.load(Ordering::Relaxed) {
            ", right-click on the moon"
        } else {
            ""
        },
        if ON_REST_STOP.load(Ordering::Relaxed) {
            "; a rest ends once everyone is restored"
        } else {
            ""
        },
        if ON_FAST_REST.load(Ordering::Relaxed) {
            "; fast rests"
        } else {
            ""
        }
    ));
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
        assert_eq!(t["right_click_rest"].as_bool(), Some(true));
        assert_eq!(t["rest_until_restored"].as_bool(), Some(true));
        assert_eq!(t["fast_rest"].as_bool(), Some(true));
    }

    #[test]
    fn rest_step_stub() {
        let at = REST_STEP as usize;
        let b = rest_step_bytes(at, 0x1000_0000);
        assert_eq!(
            &b[..11],
            &[
                0x8D, 0x45, 0xE4, 0x50, 0x8D, 0x45, 0xEC, 0x50, 0xFF, 0x75, 0xFC
            ]
        );
        assert_eq!(b[11], 0xE8);
        let rel = i32::from_le_bytes(b[12..16].try_into().unwrap());
        assert_eq!((at as i64 + 16 + rel as i64) as usize, 0x1000_0000);
        assert_eq!(&b[16..19], &[0x83, 0xC4, 0x0C]);
        assert_eq!(b[19], 0xEB);
        // The short jump lands on the pass, 0x5885F7.
        assert_eq!(at + 21 + b[20] as usize, REST_PASS as usize);
        assert!(b[21..].iter().all(|&x| x == 0x90));
    }
}
