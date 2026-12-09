//! **NPCs follow DIFFICULTY LEVEL** (`npc_difficulty`, an option, on by default; user decision s51: a change of
//! the level reaches NPCs whether or not the party has met them). Notes: docs/re/difficulty.md ("NPCs").
//!
//! The game rolls each NPC's stats once, when the world is made for a new game (0x5DBDC0): for NPC i (1..63) with
//! a type (NPC table byte +0 at world +0x222 + i × 0x94), five values from its `MONSTERS.DBS` record (0x566340(0x12,
//! 0, 0xAA, type)) by 0x569DE0(min, max, level × 20) = min + r × level × 20 / 100 (integer division), with
//! r = 0x496450(max − min) = 1 + rand() % (max − min), or 0 when max ≤ min. Into the NPC's live record (world
//! +0x22E + i × 0x1F0, saved with the game): hit points max +0x02 (type +0x22..+0x24), vitality max +0x06 (+0x2E..
//! +0x30), magic max +0x0A (+0x1E..+0x20), each current (+0x00, +0x04, +0x08) set equal; level byte +0x8E
//! (+0x2A..+0x2C) and INT byte +0x8F (+0x06..+0x08). They stay at the level the game began with.
//!
//! The level the stats were rolled at is stored nowhere, and DIFFICULTY LEVEL is a game.cfg setting, not saved: so
//! the option computes the stats statelessly from the type's range, the current level and a fixed roll per NPC and
//! value ([`roll`], a hash of the NPC's number and the value's slot, in the game's own 1..max − min), applied at
//! every game start (new game, Quick Start, a loaded save; 0x5A3E70) and when ACCEPT in Configuration stores the
//! setting (0x58E262, in a game only). The same level gives the same stats, so loading or accepting again changes
//! nothing; a level that went down and up again restores them. The cost: the game's own rolls are replaced once by
//! the fixed ones (same range).
//!
//! Current values keep their share of the maximum (an NPC hurt in a fight with the party stays as hurt; one at full
//! stays full). Left alone: NPCs in the party (flag bit 30: their stats are the party member's) and NPCs that have
//! ever joined (live record +0xA3, the character's id `[?]`, written by recruiting 0x5E52F0 and never cleared; a
//! dismissal 0x5DBC30 copies the character's stats back, 0x5DC5E0, so they are no longer the type's). Both markers
//! shown with a real recruit and dismissal (rig s52). Dead NPCs (flag bit 0 clear) are set like the others: the four
//! who start dead and are raised from their bones (Xerxes, Paladar, Mistral, Medea) hold full stats while dead, and a
//! current of 0 or less stays as it is. 0x5DBDC0 also adds each NPC's maximum hit points into its group's record
//! (world +0x242 + g × 0x4E, dwords +6 and +0xA, g = table byte +0x2C); no shipped NPC has a group and nothing else
//! reads those dwords, but they get the same change.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicU32, AtomicUsize};

/// DIFFICULTY LEVEL (game.cfg +0x0C): 0 NOVICE .. 4 SUPERHERO.
const SETTING: u32 = 0x006C_34CC;
/// The world object (NPC tables); set by 0x4CEA00 each time a world is made.
const WORLD_PTR: u32 = 0x006C_36B8;
/// Data-pack record lookup (cdecl: resource type, entry, record size, index); monster types are type 0x12, 0xAA.
const RECORD: u32 = 0x0056_6340;
const MONSTERS: u32 = 0x12;
const MONSTER_SIZE: u32 = 0xAA;

const WORLD_TABLE: usize = 0x222;
const WORLD_LIVE: usize = 0x22E;
const WORLD_GROUPS: usize = 0x242;
const TABLE_SIZE: usize = 0x94;
const LIVE_SIZE: usize = 0x1F0;
const GROUP_SIZE: usize = 0x4E;
const NPCS: usize = 64;
/// Table: flag dword +1 (bit 30 in the party), group byte +0x2C.
const FLAGS: usize = 1;
const IN_PARTY: u32 = 1 << 30;
const GROUP: usize = 0x2C;
/// Live record: the joined character's id (non-zero once the NPC has joined).
const JOINED: usize = 0xA3;

/// The five values: (type record offset of the minimum, the maximum's follows at +2; live offset of the
/// maximum; live offset of the current, or `None`; one byte wide).
const VALUES: [(usize, usize, Option<usize>, bool); 5] = [
    (0x22, 0x02, Some(0x00), false), // hit points
    (0x1E, 0x0A, Some(0x08), false), // magic
    (0x2E, 0x06, Some(0x04), false), // vitality
    (0x2A, 0x8E, None, true),        // level
    (0x06, 0x8F, None, true),        // INT
];

/// Game start 0x5A3E70 (no arguments; cells.rs and metabol.rs hook it too, hooks chain).
const GAME_START: u32 = 0x005A_3E70;
const GAME_START_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];
/// The world's destructor 0x56B520 (thiscall, ECX = the world): `push ebp; mov ebp, esp; push -1`.
const WORLD_FREE: u32 = 0x0056_B520;
const WORLD_FREE_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Configuration 0x58E170, ACCEPT: the call that writes game.cfg (thunk 0x403F49 of 0x4CA250), the setting already
/// in place.
const ACCEPT_CALL: u32 = 0x0058_E262;
const ACCEPT_CALL_OLD: [u8; 5] = [0xE8, 0xE2, 0x5C, 0xE7, 0xFF];
const WRITE_CFG: u32 = 0x0040_3F49;

static SETTING_VA: AtomicUsize = AtomicUsize::new(0);
static WORLD_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
/// The world of the game in progress (0 when none: at the main menu ACCEPT leaves NPCs alone).
static WORLD: AtomicUsize = AtomicUsize::new(0);
static START_TRAMP: AtomicUsize = AtomicUsize::new(0);
static FREE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WRITE_CFG_VA: AtomicUsize = AtomicUsize::new(0);
static AFTER_ACCEPT_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// The fixed roll of NPC `npc`'s value `slot`, as 0x496450(span) would give it: 1..=span, 0 when span < 1.
pub fn roll(npc: usize, slot: usize, span: i32) -> i32 {
    if span < 1 {
        return 0;
    }
    // splitmix32-style mix of the NPC's number and the slot: fixed for a given NPC and value.
    let mut h = (npc as u32).wrapping_mul(0x9E37_79B9)
        ^ (slot as u32).wrapping_mul(0x85EB_CA6B)
        ^ 0x4752_494D;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    1 + (h % span as u32) as i32
}

/// 0x569DE0 with the fixed roll: min + r × level × 20 / 100.
pub fn value(npc: usize, slot: usize, min: i32, max: i32, level: i32) -> i32 {
    min + roll(npc, slot, max - min) * (level * 20) / 100
}

/// The current value for a new maximum, keeping its share of the old one (full stays full, a living NPC is not
/// killed, a dead one is not raised).
pub fn current(cur: i32, old_max: i32, new_max: i32) -> i32 {
    if cur == old_max || old_max <= 0 {
        return if cur <= 0 && old_max > 0 {
            cur
        } else {
            new_max
        };
    }
    if cur <= 0 {
        return cur;
    }
    let v = (i64::from(cur) * i64::from(new_max) + i64::from(old_max) / 2) / i64::from(old_max);
    (v as i32).max(1)
}

/// Sets every NPC of `world` to `level`; returns how many NPCs changed.
///
/// # Safety
/// `world` must be the live world object with its tables allocated.
#[cfg(target_arch = "x86")]
unsafe fn apply(world: usize, level: i32) -> usize {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the caller's world; the tables it points at (64 records each, 16 groups); the game's own lookup.
    unsafe {
        let table = *((world + WORLD_TABLE) as *const usize) as *mut u8;
        let live = *((world + WORLD_LIVE) as *const usize) as *mut u8;
        let groups = *((world + WORLD_GROUPS) as *const usize) as *mut u8;
        if table.is_null() || live.is_null() {
            return 0;
        }
        let lookup: RecordFn = std::mem::transmute(RECORD_VA.load(Ordering::Relaxed));
        let mut changed = 0;
        for i in 1..NPCS {
            let t = table.add(i * TABLE_SIZE);
            let r = live.add(i * LIVE_SIZE);
            let kind = *t;
            let flags = (t.add(FLAGS) as *const u32).read_unaligned();
            if kind == 0
                || flags & IN_PARTY != 0
                || (r.add(JOINED) as *const u32).read_unaligned() != 0
            {
                continue;
            }
            let rec = lookup(MONSTERS, 0, MONSTER_SIZE, u32::from(kind));
            if rec.is_null() {
                continue;
            }
            let mut any = false;
            let mut hp_delta = (0i32, 0i32);
            for (slot, &(src, max_at, cur_at, byte)) in VALUES.iter().enumerate() {
                let lo = i32::from((rec.add(src) as *const i16).read_unaligned());
                let hi = i32::from((rec.add(src + 2) as *const i16).read_unaligned());
                let v = value(i, slot, lo, hi, level);
                if byte {
                    if *r.add(max_at) != v as u8 {
                        *r.add(max_at) = v as u8;
                        any = true;
                    }
                    continue;
                }
                let pm = r.add(max_at) as *mut i16;
                let old_max = i32::from(pm.read_unaligned());
                if old_max == v {
                    continue;
                }
                pm.write_unaligned(v as i16);
                any = true;
                let mut cur_delta = 0;
                if let Some(c) = cur_at {
                    let pc = r.add(c) as *mut i16;
                    let cur = i32::from(pc.read_unaligned());
                    let nc = current(cur, old_max, v);
                    pc.write_unaligned(nc as i16);
                    cur_delta = nc - cur;
                }
                if max_at == 0x02 {
                    hp_delta = (v - old_max, cur_delta);
                }
            }
            let g = *t.add(GROUP) as usize;
            if g != 0 && g < 16 && !groups.is_null() && hp_delta != (0, 0) {
                let gr = groups.add(g * GROUP_SIZE);
                let total = gr.add(6) as *mut i32;
                total.write_unaligned(total.read_unaligned() + hp_delta.0);
                let now = gr.add(10) as *mut i32;
                now.write_unaligned(now.read_unaligned() + hp_delta.1);
            }
            if any {
                changed += 1;
            }
        }
        changed
    }
}

/// Applies the current setting to the world of the game in progress.
#[cfg(target_arch = "x86")]
fn refresh(why: &str) {
    let world = WORLD.load(Ordering::Relaxed);
    let at = SETTING_VA.load(Ordering::Relaxed);
    if world == 0 || at == 0 {
        return;
    }
    // SAFETY: the exe's global, aligned.
    let level = unsafe { *(at as *const i32) }.clamp(0, 4);
    // SAFETY: the world recorded at this game's start; cleared by its destructor.
    let n = unsafe { apply(world, level) };
    if LOGGED.fetch_add(1, Ordering::Relaxed) < 32 {
        grim_runtime::log(&format!(
            "{ID}: NPC stats at DIFFICULTY LEVEL {level} ({why}): {n} NPC(s) changed"
        ));
    }
}

#[cfg(target_arch = "x86")]
extern "C" fn start() {
    guard::call_or(
        ID,
        || {
            // SAFETY: the exe's global (the world this game runs in).
            let w = unsafe { *(WORLD_PTR_VA.load(Ordering::Relaxed) as *const usize) };
            WORLD.store(w, Ordering::Relaxed);
            refresh("game start");
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
extern "C" fn world_freed(world: usize) {
    guard::call_or(
        ID,
        || {
            let _ = WORLD.compare_exchange(world, 0, Ordering::Relaxed, Ordering::Relaxed);
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
extern "C" fn accepted() {
    guard::call_or(ID, || refresh("SETTINGS accepted"), || ())
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x5A3E70: `start()`, every register and flag kept, then the game start.
    #[unsafe(naked)]
    pub extern "C" fn start_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym start,
            t = sym START_TRAMP,
        )
    }

    /// At 0x56B520 (ECX = the world): `world_freed(world)`, then the destructor.
    #[unsafe(naked)]
    pub extern "C" fn free_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push ecx",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym world_freed,
            t = sym FREE_TRAMP,
        )
    }

    /// Replaces ACCEPT's `call 0x403F49` (write game.cfg): `accepted()`, the call, then on after it.
    #[unsafe(naked)]
    pub extern "C" fn accept_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "call dword ptr [{w}]",
            "jmp dword ptr [{a}]",
            f = sym accepted,
            w = sym WRITE_CFG_VA,
            a = sym AFTER_ACCEPT_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    SETTING_VA.store(ctx.va(SETTING), Ordering::Relaxed);
    WORLD_PTR_VA.store(ctx.va(WORLD_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(RECORD), Ordering::Relaxed);
    WRITE_CFG_VA.store(ctx.va(WRITE_CFG), Ordering::Relaxed);
    AFTER_ACCEPT_VA.store(ctx.va(ACCEPT_CALL + 5), Ordering::Relaxed);
    // SAFETY: each stub keeps the registers, flags and stack the replaced code expects; trampolines and jump
    // targets are stored before the game runs.
    unsafe {
        let t = ctx.hook(
            GAME_START,
            &GAME_START_PROLOGUE,
            detours::start_stub as *const () as usize,
        )?;
        START_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            WORLD_FREE,
            &WORLD_FREE_PROLOGUE,
            detours::free_stub as *const () as usize,
        )?;
        FREE_TRAMP.store(t, Ordering::Relaxed);
        ctx.hook(
            ACCEPT_CALL,
            &ACCEPT_CALL_OLD,
            detours::accept_stub as *const () as usize,
        )?;
    }
    ctx.log("NPC stats follow DIFFICULTY LEVEL (at each game start and on ACCEPT)");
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
    fn rolls_in_the_games_range() {
        for npc in 1..64 {
            for slot in 0..5 {
                for span in [1, 2, 7, 100, 4000] {
                    let r = roll(npc, slot, span);
                    assert!((1..=span).contains(&r), "{npc} {slot} {span} {r}");
                    assert_eq!(r, roll(npc, slot, span));
                }
                assert_eq!(roll(npc, slot, 0), 0);
                assert_eq!(roll(npc, slot, -5), 0);
            }
        }
    }

    #[test]
    fn values_by_level() {
        // NOVICE gives the minimum, as the game does.
        assert_eq!(value(5, 0, 26, 40, 0), 26);
        // SUPERHERO at most min + 80 % of the spread; never below MASTER's.
        for npc in 1..64 {
            let (lo, hi) = (100, 300);
            let mut last = lo;
            for level in 0..5 {
                let v = value(npc, 0, lo, hi, level);
                assert!(v >= last && v <= lo + (hi - lo) * level * 20 / 100);
                last = v;
            }
        }
        // No spread: the minimum.
        assert_eq!(value(3, 1, 50, 50, 4), 50);
    }

    #[test]
    fn current_keeps_its_share() {
        assert_eq!(current(100, 100, 150), 150);
        assert_eq!(current(50, 100, 150), 75);
        assert_eq!(current(1, 100, 10), 1);
        assert_eq!(current(0, 100, 150), 0);
        assert_eq!(current(-3, 100, 150), -3);
        assert_eq!(current(0, 0, 40), 40);
        // Back to the old maximum: back to the old current (when the share rounds cleanly).
        assert_eq!(current(current(60, 120, 240), 240, 120), 60);
    }
}
