//! Loader self-test (off by default; for developers). Proves each runtime mechanism in the real game and reports
//! numbers in `mods\loader.log`:
//! - import hook: counts the game's `Sleep` calls, `Sleep(200)` (the music restart's wait) apart;
//! - function hook: counts calls of the "is the music playing?" check at 0x490F10 (a naked stub, so the hooked
//!   function's calling convention doesn't matter);
//! - byte patch, with `skip_music_restart = true`: the `jne` at 0x609604 becomes `jmp`, so the per-frame sound
//!   update never restarts the music (docs: the music stall). Sleep(200) should then drop to zero.
//!
//! - import hooks on gdi32 `SetDIBitsToDevice` and `StretchDIBits` (the game's screen blits): calls, time spent
//!   in them (total and longest) and the last call's sizes, to see what limits the frame rate under Wine;
//!   `Sleep` time is summed too.
//!
//! Every `report_secs` / 24 seconds it logs the counts since the last line, for `report_secs` seconds.
//!
//! - `shop_npc = N` (-1 = off): Ctrl + left-click on a character's action icon opens NPC N's shop (BUY ITEM /
//!   IDENTIFY / EXIT BUY) through the game's own shop entry 0x5E0FF0, for that character, instead of the action.
//!   Shopkeepers are only met through story scripts, so this is how the shop code (and game-fixes' shop hooks) is
//!   reached on a test party. Spellbook sellers: NPC 4 (Crowl Archives), NPC 6 (Crusader Temple); more in
//!   docs/re/items.md. Without Ctrl the action runs as usual.
//! - `sell_test = true` (s101, with `shop_npc`): Ctrl + Shift + left-click on an action icon runs the meeting's
//!   SELL action 0x591240 for that character, with NPC `shop_npc` as the met NPC and the play mode (game +0x4C10)
//!   set to 3 (a meeting) for the call, both restored after: SELL and the character mod's SELL JUNK on a test
//!   party (it takes Ctrl + Shift from `leave_test`).
//! - `levelup_test = true`: Shift + left-click on a character's action icon sets that character's experience to
//!   its Next Level and runs the game's level check 0x589C10 (thiscall: exploring screen), so the level-up (the
//!   review screen in level-up mode, BONUS and skill points, SCRIBE) is reached on a test party; game-fixes
//!   `skill_points_kept` (docs/re/skills.md) is checked this way. With game-fixes `levelup_on_demand` on (the
//!   exploring pass's call 0x5A12E8 no longer goes to 0x589C10) it only sets the experience: the level is then
//!   due and a portrait click takes it.
//! - `leave_test = true`: Ctrl + Shift + left-click on an action icon moves the item in party slot 0 (game
//!   +0x48F0) into the TAKE/LEAVE window 0x5720C0 through the game's hand-over 0x5715F0, with LEAVE live (its
//!   count patched from 1 to −1, so every hand-over in the game has LEAVE while this is on), so LEAVE of a quest item (game-fixes `leave_follows_lock`, docs/re/critical-items.md) can be checked on a test party.
//!   `leave_test_items = N` (s54, 1..20): party slots 0..N−1 go into that window (empty slots skipped), for
//!   game-fixes `leave_all`: the hand-over's call of the window (0x571796) adds slots 1..N−1 to its list first.
//! - `crash_test = "game" | "mod" | "panic" | "abort" | "other"` (1.10, for the crash logger; `"off"` by default): after
//!   `crash_test_secs` seconds a crash is set off on purpose, from a thread of this mod ("abort": in the game's
//!   next `Sleep` or screen blit, on its own thread). "game": the `jne`
//!   at 0x609604 (the per-frame sound update) becomes `ud2`, an illegal instruction in Grimoire.exe's own code;
//!   "mod": a read of address 0x10 inside this mod's guarded code (an access violation in version.dll); "panic": a
//!   panic inside guarded code (logged, caught, this mod switched off, the game goes on); "abort": a panic
//!   outside it (logged, then the process aborts); "other": a filter of this mod set through kernel32 at once,
//!   as an overlay would, then the "game" crash (the logger's watcher moves it behind its own; the log shows
//!   the chain's result).
//! - `encounter_every_step = true` (s56, for rig checks): the random-encounter roll 0x587F30 skips its two tests,
//!   the step counter (game +0xA3A2 against the area's steps, `jbe` at 0x5880A7) and the chance roll (`jg` at
//!   0x5880DD), so every step in an area that has random encounters rolls one from the area's table (0x587D30).
//!   A fight then starts at the first step, and the next one a step after it ends. Spot cells and the water
//!   branch are untouched.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "selftest",
    about: "Loader self-test for developers: logs music checks, Sleep calls and screen blits. Leave it off.",
    enabled: false,
    defaults: "skip_music_restart = false\nreport_secs = 120\n\
               # Ctrl + left-click on an action icon opens this NPC's shop (-1 = off).\n\
               shop_npc = -1\n\
               # Ctrl + Shift + left-click on an action icon: party slot 0 into the TAKE/LEAVE window.\n\
               leave_test = false\n\
               # How many party slots (0..N-1) the Ctrl + Shift + click puts into that window.\n\
               leave_test_items = 1\n\
               # Ctrl + Shift + left-click on an action icon: the meeting's SELL with the shop_npc NPC (play mode 3).\n\
               sell_test = false\n\
               # Shift + left-click on an action icon: that character levels up (experience set to Next Level).\n\
               levelup_test = false\n\
               # Every step in an area with random encounters starts one (rig checks only).\n\
               encounter_every_step = false\n\
               # Crash on purpose to test the crash logger: \"off\", \"game\", \"mod\", \"panic\" or \"abort\".\n\
               crash_test = \"off\"\n\
               crash_test_secs = 15",
    init,
};

static SLEEP_ORIG: AtomicUsize = AtomicUsize::new(0);
static SLEEP_200: AtomicU32 = AtomicU32::new(0);
static SLEEP_OTHER: AtomicU32 = AtomicU32::new(0);
static CHECKS: AtomicU32 = AtomicU32::new(0);
static CHECK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SLEEP_MS: AtomicU64 = AtomicU64::new(0);

/// Tallies for one blit function.
struct Blit {
    orig: AtomicUsize,
    calls: AtomicU32,
    us: AtomicU64,
    max_us: AtomicU64,
    /// Last call: destination w, h and source w, h (each clamped to 16 bits).
    sizes: AtomicU64,
}
#[allow(clippy::declare_interior_mutable_const)]
const BLIT0: Blit = Blit {
    orig: AtomicUsize::new(0),
    calls: AtomicU32::new(0),
    us: AtomicU64::new(0),
    max_us: AtomicU64::new(0),
    sizes: AtomicU64::new(0),
};
static SET_DIB: Blit = BLIT0;
static STRETCH_DIB: Blit = BLIT0;
static T0: OnceLock<Instant> = OnceLock::new();

fn now_us() -> u64 {
    T0.get_or_init(Instant::now).elapsed().as_micros() as u64
}

fn tally(b: &Blit, t: u64, dw: i32, dh: i32, sw: i32, sh: i32) {
    let us = now_us() - t;
    b.calls.fetch_add(1, Ordering::Relaxed);
    b.us.fetch_add(us, Ordering::Relaxed);
    b.max_us.fetch_max(us, Ordering::Relaxed);
    let c = |v: i32| (v.unsigned_abs() as u64) & 0xFFFF;
    b.sizes.store(
        c(dw) << 48 | c(dh) << 32 | c(sw) << 16 | c(sh),
        Ordering::Relaxed,
    );
}

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;
type StretchDibFn = extern "system" fn(
    isize,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    usize,
    usize,
    u32,
    u32,
) -> i32;

#[allow(clippy::too_many_arguments)]
extern "system" fn set_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> i32 {
    if CRASH.load(Ordering::Relaxed) == 4 && CRASH.swap(0, Ordering::Relaxed) == 4 {
        crash_now(4);
    }
    // SAFETY: the original, stored before the import slot was swapped; same signature.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB.orig.load(Ordering::Relaxed)) };
    let t = now_us();
    let r = orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage);
    tally(&SET_DIB, t, w as i32, h as i32, w as i32, lines as i32);
    r
}

#[allow(clippy::too_many_arguments)]
extern "system" fn stretch_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    dw: i32,
    dh: i32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    bits: usize,
    bmi: usize,
    usage: u32,
    rop: u32,
) -> i32 {
    // SAFETY: the original, stored before the import slot was swapped; same signature.
    let orig: StretchDibFn =
        unsafe { std::mem::transmute(STRETCH_DIB.orig.load(Ordering::Relaxed)) };
    let t = now_us();
    let r = orig(dc, x, y, dw, dh, sx, sy, sw, sh, bits, bmi, usage, rop);
    tally(&STRETCH_DIB, t, dw, dh, sw, sh);
    r
}

/// One log fragment for a blit function, with the counts since `last` (calls, us).
fn blit_report(name: &str, b: &Blit, last: &mut (u32, u64), secs: u64) -> String {
    let (c, us) = (
        b.calls.load(Ordering::Relaxed),
        b.us.load(Ordering::Relaxed),
    );
    let (dc, dus) = (c - last.0, us - last.1);
    *last = (c, us);
    let max = b.max_us.swap(0, Ordering::Relaxed);
    let s = b.sizes.load(Ordering::Relaxed);
    format!(
        "{name} {dc} ({:.1}/s, {:.2} ms avg, {:.1} ms max, {:.0}% of the time, last {}x{} from {}x{})",
        dc as f64 / secs as f64,
        if dc > 0 {
            dus as f64 / dc as f64 / 1000.0
        } else {
            0.0
        },
        max as f64 / 1000.0,
        dus as f64 / (secs as f64 * 10_000.0),
        s >> 48,
        (s >> 32) & 0xFFFF,
        (s >> 16) & 0xFFFF,
        s & 0xFFFF
    )
}

/// 0 off, 1 game, 2 mod, 3 panic, 4 abort: the crash test armed for the next `Sleep` call.
static CRASH: AtomicU32 = AtomicU32::new(0);

fn crash_now(kind: u32) {
    match kind {
        1 => {
            // ud2 over the per-frame sound update's jne: the game's own code faults when it gets there.
            let at = grim_runtime::va(0x0060_9604);
            // SAFETY: two code bytes of the exe, checked first.
            if unsafe { std::slice::from_raw_parts(at as *const u8, 2) } == [0x75, 0x18] {
                grim_runtime::log("selftest: crash_test game: ud2 at 0x609604");
                // SAFETY: as above; the main thread is in Sleep, not in these bytes.
                let _ = unsafe { grim_runtime::mem::write(at, &[0x0F, 0x0B]) };
            } else {
                grim_runtime::log(
                    "selftest: crash_test game: unexpected bytes at 0x609604, not armed",
                );
            }
        }
        2 => {
            grim_runtime::log("selftest: crash_test mod: reading address 0x10");
            grim_runtime::guard::call(MOD.id, || {
                // SAFETY: not safe at all: the point is the access violation.
                unsafe { std::ptr::read_volatile(std::hint::black_box(0x10usize) as *const u32) }
            });
        }
        3 => {
            grim_runtime::guard::call(MOD.id, || panic!("selftest crash_test panic"));
        }
        4 => panic!("selftest crash_test abort"),
        _ => {}
    }
}

/// The filter that was in front when [`other_filter`] was set (the crash logger's).
static OTHER_PREV: AtomicUsize = AtomicUsize::new(0);

/// crash_test "other": a filter set straight through kernel32, as an overlay would, that chains to the one it
/// replaced and logs what came back (the game's filter returns 1, "handled", when it ran).
#[cfg(windows)]
extern "system" fn other_filter(ptrs: *const std::ffi::c_void) -> i32 {
    let prev = OTHER_PREV.load(Ordering::Relaxed);
    grim_runtime::log("selftest: crash_test other: its filter called, chaining on");
    let r = if prev == 0 {
        0
    } else {
        // SAFETY: the filter SetUnhandledExceptionFilter returned.
        unsafe {
            std::mem::transmute::<usize, extern "system" fn(*const std::ffi::c_void) -> i32>(prev)(
                ptrs,
            )
        }
    };
    grim_runtime::log(&format!(
        "selftest: crash_test other: the chain behind it returned {r}"
    ));
    r
}

#[cfg(windows)]
fn set_other_filter() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(f: usize) -> usize;
    }
    // SAFETY: `other_filter` has the filter signature.
    let prev = unsafe { SetUnhandledExceptionFilter(other_filter as *const () as usize) };
    OTHER_PREV.store(prev, Ordering::Relaxed);
    grim_runtime::log("selftest: crash_test other: own filter set through kernel32");
}
#[cfg(not(windows))]
fn set_other_filter() {}

extern "system" fn sleep_detour(ms: u32) {
    let kind = CRASH.load(Ordering::Relaxed);
    if kind != 0 && CRASH.swap(0, Ordering::Relaxed) == kind {
        crash_now(kind);
    }
    if ms == 200 { &SLEEP_200 } else { &SLEEP_OTHER }.fetch_add(1, Ordering::Relaxed);
    SLEEP_MS.fetch_add(ms.into(), Ordering::Relaxed);
    // SAFETY: the original `Sleep`, stored before the import slot was swapped.
    let orig: extern "system" fn(u32) =
        unsafe { std::mem::transmute(SLEEP_ORIG.load(Ordering::Relaxed)) };
    orig(ms)
}

/// Counts, then continues in the original function with every register and the stack untouched.
#[unsafe(naked)]
extern "C" fn check_detour() {
    core::arch::naked_asm!(
        "lock inc dword ptr [{n}]",
        "jmp dword ptr [{t}]",
        n = sym CHECKS,
        t = sym CHECK_TRAMP,
    )
}

// ---- shop shortcut (addresses at 0x400000, build 4388404) ----

/// Runs a character's selected action (thiscall: exploring screen object, character; `ret 4`). The screen object
/// is the one the shop code reads the NPC from (+0x27E) and the NPC table (+0x222).
const DO_ACTION: u32 = 0x0059_4370;
/// `push ebp; mov ebp, esp; sub esp, 0xC`
const DO_ACTION_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
/// The shop entry (thiscall: screen object, character; `ret 4`), as the meeting's trade action 0x58EFA0 calls it.
const SHOP_ENTRY: u32 = 0x005E_0FF0;
/// Screen object: the NPC met (dword).
const MET_NPC: usize = 0x27E;

static SHOP_NPC: AtomicU32 = AtomicU32::new(u32::MAX);
static LEAVE_TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SELL_TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SELL_ACTION_VA: AtomicUsize = AtomicUsize::new(0);
/// The meeting's SELL action (thiscall: exploring screen, party index; `ret 4`).
const SELL_ACTION: u32 = 0x0059_1240;
static LEVELUP_TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The level check (thiscall: exploring screen; no stack arguments): every party member whose experience (+0x404)
/// reached Next Level (+0x408) levels up (0x588920), as after a fight (0x5C5620) or in exploring (0x5A12E8).
const LEVEL_CHECK: u32 = 0x0058_9C10;
/// The exploring pass's call of it (`call 0x404449`); game-fixes `levelup_on_demand` points it elsewhere.
const EXPLORE_LEVEL_CALL: u32 = 0x005A_12E8;
const EXPLORE_LEVEL_CALL_REL: [u8; 4] = [0x5C, 0x31, 0xE6, 0xFF];
static LEVEL_CHECK_VA: AtomicUsize = AtomicUsize::new(0);
const CHAR_SIZE: usize = 0x43C;
const EXPERIENCE: usize = 0x404;
const NEXT_LEVEL: usize = 0x408;
/// One item handed over into the TAKE/LEAVE window (thiscall: exploring screen; five values; `ret 0x14`).
const TAKE_LEAVE: u32 = 0x0057_15F0;
/// Its `push 1` (count) for the window 0x5720C0; −1 makes LEAVE and TAKE ALL live.
const HAND_COUNT: u32 = 0x0057_1783;
/// The exploring screen (0x4CEA00 stores it); the window's `this`.
const SCREEN_PTR: u32 = 0x006C_36B8;
static SCREEN_PTR_VA: AtomicUsize = AtomicUsize::new(0);
/// Party item slot 0 in the game object ([0x6C34B0]).
const GAME_PTR: u32 = 0x006C_34B0;
const SLOT0: usize = 0x48F0;
static TAKE_LEAVE_VA: AtomicUsize = AtomicUsize::new(0);
/// In the hand-over: `call 0x40219E` (the thunk of the window 0x5720C0; stack: caption, list, count).
const HAND_WINDOW_CALL: u32 = 0x0057_1796;
const HAND_WINDOW_OLD: [u8; 5] = [0xE8, 0x03, 0x0A, 0xE9, 0xFF];
const WINDOW_THUNK: u32 = 0x0040_219E;
static WINDOW_VA: AtomicUsize = AtomicUsize::new(0);
static LEAVE_ITEMS: AtomicUsize = AtomicUsize::new(1);
static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static DO_ACTION_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SHOP_ENTRY_VA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
mod shop {
    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    const VK_CONTROL: i32 = 0x11;
    const VK_SHIFT: i32 = 0x10;

    type ActionFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type HandFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, u32, u32, u32);

    /// Party slot 0 into the TAKE/LEAVE window through the game's "item handed over" 0x5715F0 (thiscall:
    /// screen; item id, 1, [game +0xA387], 0, 0; `ret 0x14`), as map events call it, with its count patched to
    /// −1 so LEAVE and TAKE ALL are live. The slot is emptied first (the item is now only in the window).
    unsafe fn leave_window() {
        // SAFETY: the game object and the exploring screen pointers; slot 0 (8 bytes); the hand-over with its
        // own signature and the arguments a map event passes (0x580DA0).
        unsafe {
            let screen = *(SCREEN_PTR_VA.load(Ordering::Relaxed) as *const *mut u8);
            let game = *(GAME_PTR_VA.load(Ordering::Relaxed) as *const usize);
            let slot = (game + SLOT0) as *mut u8;
            let id = (slot as *const u16).read_unaligned();
            let flags = (slot.add(4) as *const u32).read_unaligned();
            let who = *((game + 0xA387) as *const u8);
            grim_runtime::log(&format!(
                "selftest: slot 0 (item {id}, flags {flags:#010x}) into the TAKE/LEAVE window"
            ));
            std::ptr::write_bytes(slot, 0, 8);
            let f: HandFn = std::mem::transmute(TAKE_LEAVE_VA.load(Ordering::Relaxed));
            f(screen, id.into(), 1, who.into(), 0, 0);
            grim_runtime::log("selftest: TAKE/LEAVE window closed");
        }
    }

    /// Character `who` (party index 0..7, or its record) to its Next Level, then the game's level check.
    unsafe fn level_up(screen: *mut u8, who: u32) {
        // SAFETY: the game object's party records (8 × 0x43C); the level check with its own convention.
        unsafe {
            let game = *(GAME_PTR_VA.load(Ordering::Relaxed) as *const usize);
            let i = if who < 8 {
                who as usize
            } else {
                (who as usize).wrapping_sub(game) / CHAR_SIZE
            };
            if i >= 8 {
                grim_runtime::log(&format!(
                    "selftest: level-up: character {who:#x} not in the party"
                ));
                return;
            }
            let ch = (game + i * CHAR_SIZE) as *mut u8;
            let next = (ch.add(NEXT_LEVEL) as *const u32).read_unaligned();
            (ch.add(EXPERIENCE) as *mut u32).write_unaligned(next);
            if *(grim_runtime::va(EXPLORE_LEVEL_CALL) as *const u8) != 0xE8
                || *(grim_runtime::va(EXPLORE_LEVEL_CALL + 1) as *const [u8; 4])
                    != EXPLORE_LEVEL_CALL_REL
            {
                // game-fixes `levelup_on_demand` took the exploring pass's call: the level waits for the
                // player (portrait click), as after a fight.
                grim_runtime::log(&format!(
                    "selftest: party member {i}: experience set to {next}; level-up on demand"
                ));
                return;
            }
            grim_runtime::log(&format!(
                "selftest: party member {i}: experience set to {next}, level check"
            ));
            type CheckFn = unsafe extern "thiscall" fn(*mut u8);
            let f: CheckFn = std::mem::transmute(LEVEL_CHECK_VA.load(Ordering::Relaxed));
            f(screen);
            grim_runtime::log("selftest: level check done");
        }
    }

    /// Party slots 1..N−1 into the window's list (first empty records), each slot then emptied. Flags keep their
    /// high 16 bits (critical bit 24, identified bit 25); the low ones are the slot's own (a record the game
    /// builds for the window has them 0).
    extern "C" fn fill(list: *mut u8) {
        let n = LEAVE_ITEMS.load(Ordering::Relaxed).clamp(1, 20);
        // SAFETY: the game object's item slots and the hand-over's list of 20 8-byte records on its stack.
        unsafe {
            let game = *(GAME_PTR_VA.load(Ordering::Relaxed) as *const usize);
            for k in 1..n {
                let slot = (game + SLOT0 + 8 * k) as *mut u8;
                let id = (slot as *const u16).read_unaligned();
                if id == 0 {
                    continue;
                }
                let Some(i) =
                    (0..20).find(|&i| (list.add(i * 8) as *const u16).read_unaligned() == 0)
                else {
                    break;
                };
                let r = list.add(i * 8);
                std::ptr::copy_nonoverlapping(slot, r, 8);
                let flags = (r.add(4) as *const u32).read_unaligned() & 0xFFFF_0000;
                (r.add(4) as *mut u32).write_unaligned(flags);
                std::ptr::write_bytes(slot, 0, 8);
                grim_runtime::log(&format!(
                    "selftest: slot {k} (item {id}, flags {flags:#010x}) added as record {i}"
                ));
            }
        }
    }

    /// In place of the hand-over's call of the window: fill the list, then the window as called.
    #[unsafe(naked)]
    pub extern "C" fn window_call() {
        core::arch::naked_asm!(
            "pushad",
            "push dword ptr [esp + 40]",
            "call {fill}",
            "add esp, 4",
            "popad",
            "jmp dword ptr [{win}]",
            fill = sym fill,
            win = sym WINDOW_VA,
        )
    }

    pub unsafe extern "thiscall" fn do_action_detour(screen: *mut u8, character: u32) {
        let npc = SHOP_NPC.load(Ordering::Relaxed);
        // SAFETY: a plain Win32 call.
        let ctrl = grim_runtime::guard::call_or(
            "selftest",
            || unsafe { GetAsyncKeyState(VK_CONTROL) } < 0,
            || false,
        );
        // SAFETY: the screen object the game passed; +0x27E is a dword field of it. The shop entry has the
        // action's own signature and is called as the meeting's trade action calls it.
        let shift = grim_runtime::guard::call_or(
            "selftest",
            || unsafe { GetAsyncKeyState(VK_SHIFT) } < 0,
            || false,
        );
        unsafe {
            if !ctrl && shift && LEVELUP_TEST.load(Ordering::Relaxed) {
                level_up(screen, character);
            } else if ctrl && shift && SELL_TEST.load(Ordering::Relaxed) && npc != u32::MAX {
                let at = screen.add(MET_NPC) as *mut u32;
                let was = at.read_unaligned();
                at.write_unaligned(npc);
                let game = (GAME_PTR_VA.load(Ordering::Relaxed) as *const usize).read_unaligned();
                let mode = (game + 0x4C10) as *mut i16;
                let was_mode = mode.read_unaligned();
                mode.write_unaligned(3);
                grim_runtime::log(&format!(
                    "selftest: SELL with NPC {npc} for character {character}"
                ));
                let f: ActionFn = std::mem::transmute(SELL_ACTION_VA.load(Ordering::Relaxed));
                f(screen, character);
                mode.write_unaligned(was_mode);
                at.write_unaligned(was);
            } else if ctrl && shift && LEAVE_TEST.load(Ordering::Relaxed) {
                leave_window();
            } else if ctrl && npc != u32::MAX {
                let at = screen.add(MET_NPC) as *mut u32;
                let was = at.read_unaligned();
                at.write_unaligned(npc);
                grim_runtime::log(&format!(
                    "selftest: shop of NPC {npc} for character {character}"
                ));
                let f: ActionFn = std::mem::transmute(SHOP_ENTRY_VA.load(Ordering::Relaxed));
                f(screen, character);
                at.write_unaligned(was);
            } else {
                let f: ActionFn = std::mem::transmute(DO_ACTION_TRAMP.load(Ordering::Relaxed));
                f(screen, character);
            }
        }
    }
}

#[cfg(target_arch = "x86")]
fn hook_shop(ctx: &mut ModCtx, npc: Option<u32>, leave: bool, levelup: bool) -> Result<(), String> {
    LEVELUP_TEST.store(levelup, Ordering::Relaxed);
    LEVEL_CHECK_VA.store(ctx.va(LEVEL_CHECK), Ordering::Relaxed);
    SHOP_NPC.store(npc.unwrap_or(u32::MAX), Ordering::Relaxed);
    LEAVE_TEST.store(leave, Ordering::Relaxed);
    SHOP_ENTRY_VA.store(ctx.va(SHOP_ENTRY), Ordering::Relaxed);
    SELL_TEST.store(ctx.bool("sell_test"), Ordering::Relaxed);
    SELL_ACTION_VA.store(ctx.va(SELL_ACTION), Ordering::Relaxed);
    TAKE_LEAVE_VA.store(ctx.va(TAKE_LEAVE), Ordering::Relaxed);
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    SCREEN_PTR_VA.store(ctx.va(SCREEN_PTR), Ordering::Relaxed);
    if leave {
        ctx.patch(HAND_COUNT, &[0x6A, 0x01], &[0x6A, 0xFF])?;
        let n = ctx.int("leave_test_items").unwrap_or(1).clamp(1, 20) as usize;
        LEAVE_ITEMS.store(n, Ordering::Relaxed);
        if n > 1 {
            WINDOW_VA.store(ctx.va(WINDOW_THUNK), Ordering::Relaxed);
            let at = ctx.va(HAND_WINDOW_CALL) as u32;
            let rel = (shop::window_call as *const () as usize as u32)
                .wrapping_sub(at + 5)
                .to_le_bytes();
            ctx.patch(
                HAND_WINDOW_CALL,
                &HAND_WINDOW_OLD,
                &[0xE8, rel[0], rel[1], rel[2], rel[3]],
            )?;
        }
    }
    // SAFETY: thiscall detour with the action's signature; trampoline stored before the game runs.
    let t = unsafe {
        ctx.hook(
            DO_ACTION,
            &DO_ACTION_PROLOGUE,
            shop::do_action_detour as *const () as usize,
        )?
    };
    DO_ACTION_TRAMP.store(t, Ordering::Relaxed);
    if let Some(npc) = npc {
        ctx.log(&format!(
            "Ctrl + click on an action icon opens the shop of NPC {npc}"
        ));
    }
    if leave {
        ctx.log("Ctrl + Shift + click on an action icon: party slot 0 into the TAKE/LEAVE window");
    }
    if levelup {
        ctx.log("Shift + click on an action icon: that character levels up");
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_shop(_: &mut ModCtx, _: Option<u32>, _: bool, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let npc = ctx
        .int("shop_npc")
        .filter(|n| (0..1000).contains(n))
        .map(|n| n as u32);
    let leave = ctx.bool("leave_test");
    let levelup = ctx.bool("levelup_test");
    if npc.is_some() || leave || levelup {
        hook_shop(ctx, npc, leave, levelup)?;
    }
    // SAFETY: `Sleep` is `void WINAPI Sleep(DWORD)`, matched by `sleep_detour`.
    let orig =
        unsafe { ctx.hook_import("KERNEL32.dll", "Sleep", sleep_detour as *const () as usize)? };
    SLEEP_ORIG.store(orig, Ordering::Relaxed);
    T0.get_or_init(Instant::now);
    // SAFETY: the detours have the exact signatures of the gdi32 functions they replace.
    unsafe {
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?;
        SET_DIB.orig.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "GDI32.dll",
            "StretchDIBits",
            stretch_dib_detour as *const () as usize,
        )?;
        STRETCH_DIB.orig.store(o, Ordering::Relaxed);
    }
    // push ebp; mov ebp, esp; sub esp, 8
    // SAFETY: the naked stub preserves every register and the stack. The trampoline is stored before the game runs.
    let tramp = unsafe {
        ctx.hook(
            0x0049_0F10,
            &[0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08],
            check_detour as *const () as usize,
        )?
    };
    CHECK_TRAMP.store(tramp, Ordering::Relaxed);
    if ctx.bool("skip_music_restart") {
        // jne 0x60961E -> jmp: skip the restart branch of the per-frame sound update.
        ctx.patch(0x0060_9604, &[0x75, 0x18], &[0xEB, 0x18])?;
        ctx.log("music restart skipped (0x609604 jne -> jmp)");
    }
    if ctx.bool("encounter_every_step") {
        // jbe (step counter not yet past the area's steps) and jg (chance roll failed) -> nops.
        ctx.patch(0x0058_80A7, &[0x76, 0x09], &[0x90, 0x90])?;
        ctx.patch(0x0058_80DD, &[0x7F, 0x18], &[0x90, 0x90])?;
        ctx.log("encounter every step (0x5880A7 jbe, 0x5880DD jg -> nop)");
    }
    let crash = match ctx.settings().get("crash_test").and_then(|v| v.as_str()) {
        Some("game") => 1,
        Some("mod") => 2,
        Some("panic") => 3,
        Some("abort") => 4,
        Some("other") => 5,
        _ => 0,
    };
    if crash != 0 {
        let after = ctx.int("crash_test_secs").unwrap_or(15).clamp(1, 3600) as u64;
        ctx.log(&format!("crash_test armed: kind {crash} in {after} s"));
        std::thread::Builder::new()
            .name("grim-crash-test".into())
            .spawn(move || {
                if crash == 5 {
                    set_other_filter();
                }
                std::thread::sleep(Duration::from_secs(after));
                // "abort" needs a panic outside the guard on the game's thread; the others go off here.
                if crash == 4 {
                    CRASH.store(crash, Ordering::Relaxed);
                } else {
                    crash_now(if crash == 5 { 1 } else { crash });
                }
            })
            .map_err(|e| e.to_string())?;
    }
    let secs = ctx.int("report_secs").unwrap_or(120).clamp(10, 3600) as u64;
    let id = ctx.id();
    // The thread starts once the loader lock is released, after DllMain.
    std::thread::Builder::new()
        .name("grim-selftest".into())
        .spawn(move || {
            let step = Duration::from_secs((secs / 24).max(5));
            let mut last = [0u32; 3];
            let (mut last_set, mut last_stretch, mut last_sleep) = ((0, 0), (0, 0), 0u64);
            let mut t = Duration::ZERO;
            while t.as_secs() < secs {
                std::thread::sleep(step);
                t += step;
                let now = [
                    CHECKS.load(Ordering::Relaxed),
                    SLEEP_200.load(Ordering::Relaxed),
                    SLEEP_OTHER.load(Ordering::Relaxed),
                ];
                let d: Vec<u32> = now.iter().zip(last).map(|(a, b)| a - b).collect();
                last = now;
                let sleep_ms = SLEEP_MS.load(Ordering::Relaxed);
                let secs = step.as_secs();
                grim_runtime::log(&format!(
                    "{id}: last {secs} s: music checks {}, Sleep(200) {}, other Sleep {} ({} ms); {}; {}",
                    d[0],
                    d[1],
                    d[2],
                    sleep_ms - last_sleep,
                    blit_report("SetDIBitsToDevice", &SET_DIB, &mut last_set, secs),
                    blit_report("StretchDIBits", &STRETCH_DIB, &mut last_stretch, secs),
                ));
                last_sleep = sleep_ms;
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
