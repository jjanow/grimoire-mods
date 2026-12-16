//! audio: how often idle sounds play, and whether music loops (docs/re/audio.md).
//!
//! **Idle sounds** (community R7: "idle sounds are too frequent", "they STACK"). Every animated object of the
//! animation engine (animeng.cpp; seen: monsters in combat) that has a sound plays it from its per-frame update
//! 0x41C3B0 whenever its own timer (+0x6F) has passed, then sets that timer to now + 2 s + rand % 3 s. Each object
//! has its own timer, so a group of monsters piles sounds up (the timer runs on the game clock, which fast-combat
//! ran four times as fast in fights before 2.7: each monster called every 0.5 to 1.25 s). Rig: every call came in
//! combat, about one a second from one group. The mod replaces the
//! `call` to the effects player 0x609710 at 0x41C483 with a gate shared by all objects: an idle sound plays only
//! once `idle_gap_min_secs`..`idle_gap_max_secs` (random in between) have passed since the last one. The objects'
//! own timers run as before. `idle_sounds = false` silences them; both gaps 0 leaves the game's timing.
//!
//! **Music looping** (R7: "get rid of most of music looping"). The per-frame sound update 0x609560 restarts the
//! current track whenever DirectMusic says it has stopped (0x490F10 → 0x490BB0). `loop_music = false` makes it
//! skip that restart (`jne` → `jmp` at 0x609604), so a track plays once and then it is quiet until the game starts
//! another one (a new area, combat, a menu: those go through 0x609A40, untouched).

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

pub static MOD: ModDef = ModDef {
    id: "audio",
    about: "Idle sounds of monsters play less often and never pile up; optionally music plays once instead of looping.",
    enabled: true,
    defaults: "# Idle sounds (monsters grunting and calling): false = none at all.\n\
               idle_sounds = true\n\
               # Seconds between two idle sounds, for all monsters together; each gap is picked at\n\
               # random between the two. Both 0 = the game's own timing (every 2 to 5 s for each monster, so\n\
               # groups pile up).\n\
               idle_gap_min_secs = 6\n\
               idle_gap_max_secs = 15\n\
               # false = each music track plays once, then it is quiet until the next track starts.\n\
               loop_music = true",
    init,
};

const ID: &str = "audio";

// ---- addresses (build 4388404, preferred base 0x400000; s23) ----

/// In the animated object's update 0x41C3B0: `call 0x402FEA` (the thunk of the effects player 0x609710; cdecl:
/// sound, flag), followed by `add esp, 8`.
const IDLE_CALL: u32 = 0x0041_C483;
const IDLE_CALL_OLD: [u8; 5] = [0xE8, 0x62, 0x6B, 0xFE, 0xFF];
/// The effects player (cdecl: sound number, flag; plays nothing if that sound is already playing).
const PLAY_SOUND: u32 = 0x0060_9710;
/// In the per-frame sound update 0x609560: `jne 0x60961E` after "is the track playing?"; falling through
/// restarts it.
const MUSIC_RESTART_JNE: u32 = 0x0060_9604;

static PLAY_SOUND_VA: AtomicUsize = AtomicUsize::new(0);
/// Global holding the game object; its word +0x4C10 is the play mode (2 = combat; fast-combat's note).
const GAME_PTR: u32 = 0x006C_34B0;
const PLAY_MODE: usize = 0x4C10;
static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
/// Calls logged with their sound and play mode (the first `DETAIL_LOGS`), for the rig.
static DETAILED: AtomicU32 = AtomicU32::new(0);
const DETAIL_LOGS: u32 = 10;
/// Gap bounds in ms (min, max); 0, 0 = no gate.
static GAP_MIN: AtomicU32 = AtomicU32::new(0);
static GAP_MAX: AtomicU32 = AtomicU32::new(0);
/// Milliseconds since `START` before which no idle sound plays.
static NEXT_MS: AtomicU32 = AtomicU32::new(0);
static RNG: AtomicU32 = AtomicU32::new(0x9E37_79B9);
static PLAYED: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicU32 = AtomicU32::new(0);
static START: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u32 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

/// xorshift32: cheap, good enough to spread gaps.
fn rand() -> u32 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    RNG.store(x, Ordering::Relaxed);
    x
}

/// The gap to wait after a sound, in ms.
fn gap(min: u32, max: u32) -> u32 {
    if max <= min {
        min
    } else {
        min + rand() % (max - min + 1)
    }
}

/// Whether an idle sound may play now (and if so, the gate closes for the next gap).
fn gate_open(now: u32) -> bool {
    let (min, max) = (
        GAP_MIN.load(Ordering::Relaxed),
        GAP_MAX.load(Ordering::Relaxed),
    );
    if max == 0 {
        return true;
    }
    if now < NEXT_MS.load(Ordering::Relaxed) {
        return false;
    }
    NEXT_MS.store(now.saturating_add(gap(min, max)), Ordering::Relaxed);
    true
}

/// The game's play mode word, or -1 before a game exists.
fn play_mode() -> i32 {
    let at = GAME_PTR_VA.load(Ordering::Relaxed);
    if at == 0 {
        return -1;
    }
    // SAFETY: the exe's global and, when set, the live game object (the word fast-combat reads too).
    unsafe {
        let g = *(at as *const *const u8);
        if g.is_null() {
            -1
        } else {
            (g.add(PLAY_MODE) as *const u16).read_unaligned() as i32
        }
    }
}

/// Replaces the idle sound's call to the effects player.
extern "C" fn idle_sound(sound: u32, flag: u32) {
    guard::call_or(
        ID,
        || {
            let open = gate_open(now_ms());
            if DETAILED.fetch_add(1, Ordering::Relaxed) < DETAIL_LOGS {
                grim_runtime::log(&format!(
                    "{ID}: idle sound {sound} {} (play mode {})",
                    if open { "played" } else { "held" },
                    play_mode()
                ));
            }
            if !open {
                HELD.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let n = PLAYED.fetch_add(1, Ordering::Relaxed) + 1;
            if n == 1 || n == 10 || n == 100 {
                grim_runtime::log(&format!(
                    "{ID}: idle sound {n} played ({} held back so far)",
                    HELD.load(Ordering::Relaxed)
                ));
            }
            type PlayFn = unsafe extern "C" fn(u32, u32);
            // SAFETY: the game's effects player with the arguments the replaced call passed.
            unsafe {
                let f: PlayFn = std::mem::transmute(PLAY_SOUND_VA.load(Ordering::Relaxed));
                f(sound, flag);
            }
        },
        || (),
    )
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    START.get_or_init(Instant::now);
    RNG.store(
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1))
            | 1,
        Ordering::Relaxed,
    );
    let on = ctx.bool("idle_sounds");
    let min = ctx.int("idle_gap_min_secs").unwrap_or(6).clamp(0, 600) as u32;
    let max = (ctx.int("idle_gap_max_secs").unwrap_or(15).clamp(0, 600) as u32).max(min);
    if !on || max > 0 {
        PLAY_SOUND_VA.store(ctx.va(PLAY_SOUND), Ordering::Relaxed);
        GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
        GAP_MIN.store(min * 1000, Ordering::Relaxed);
        GAP_MAX.store(max * 1000, Ordering::Relaxed);
        if on {
            let live = ctx.va(IDLE_CALL) as u32;
            let r = (idle_sound as *const () as u32)
                .wrapping_sub(live + 5)
                .to_le_bytes();
            ctx.patch(IDLE_CALL, &IDLE_CALL_OLD, &[0xE8, r[0], r[1], r[2], r[3]])?;
            ctx.log(&format!("idle sounds: one every {min} to {max} s"));
        } else {
            // The caller's `add esp, 8` still drops the two arguments.
            ctx.patch(IDLE_CALL, &IDLE_CALL_OLD, &[0x90; 5])?;
            ctx.log("idle sounds: off");
        }
    } else {
        ctx.log("idle sounds: the game's own timing");
    }
    if !ctx.bool("loop_music") {
        ctx.patch(MUSIC_RESTART_JNE, &[0x75, 0x18], &[0xEB, 0x18])?;
        ctx.log("music: each track plays once");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["idle_sounds"].as_bool(), Some(true));
        assert_eq!(t["idle_gap_min_secs"].as_integer(), Some(6));
        assert_eq!(t["idle_gap_max_secs"].as_integer(), Some(15));
        assert_eq!(t["loop_music"].as_bool(), Some(true));
    }

    #[test]
    fn gaps_stay_in_range() {
        for _ in 0..1000 {
            let g = gap(6000, 15000);
            assert!((6000..=15000).contains(&g));
        }
        assert_eq!(gap(5000, 5000), 5000);
    }

    #[test]
    fn gate_spaces_sounds() {
        GAP_MIN.store(1000, Ordering::Relaxed);
        GAP_MAX.store(1000, Ordering::Relaxed);
        NEXT_MS.store(0, Ordering::Relaxed);
        assert!(gate_open(10));
        assert!(!gate_open(500));
        assert!(gate_open(1010));
        GAP_MAX.store(0, Ordering::Relaxed);
        assert!(gate_open(1011));
    }
}
