//! **NPCs lost for good after a meeting or a dismissal** (community B25; notes: docs/re/npcs.md).
//!
//! The NPC table (64 records of 0x94 bytes, NPCDAT.DBS, saved with the game at world +0x222) has a flag dword
//! at +1. Every meeting sets bit 31 "away" (0x5DF470), and so does dismissing an NPC (0x5DBC30, which also puts
//! it in its home area +0x5A and says "[sub] LEAVES PARTY AND GOES TO <home>"). An away NPC comes back in one of
//! two ways: the NPC tick (0x5E5000, each turn) clears bit 31 when its countdown runs out, but only for NPCs that
//! are not dormant (bit 7) and have bit 26; or a map event (scene-script action 76) clears it, before the
//! meeting event 89 on the next cell. A meeting wakes a dormant NPC (clears bit 7) only if it has bit 8.
//!
//! Three NPCs who can join have neither way back, so after the first Exit or Dismiss they can never be met
//! again:
//! - **Mistral** (48) and **Medea** (19), raised from their bones like Xerxes and Paladar, lack bit 8 that those
//!   two have (0x06000286 and 0x06000282 against 0x06000386): they stay dormant, the tick never reaches them,
//!   and they have no map events. Fix: bit 8 in the live table, as the data should have it. NPCs already left
//!   behind in a saved game (met, alive, not in the party, dormant and away) are woken as a meeting with bit 8
//!   would have done, and their countdown restarted if it stood at 0, as the game's own save refresh 0x5DE8B0
//!   does when the data gains bit 8. They then come back after their period (2000 turns) and roam, as Xerxes.
//! - **Kroondergraf** (51) is met by a repeatable event 89 in his Hollow (94, 147), but is the only NPC with a
//!   repeatable 89 and no 76 to enable him again (every shopkeeper has one next to the 89); his script trains
//!   skills and expects return visits. Fix: what a 76 on the way in would do: while he is alive, not in the
//!   party and away, and the party is not in his area, bit 31 is cleared. He stays dormant (no roaming, not met
//!   on the area's spot cells): only his own cell meets him, as before.
//!
//! Each fix runs only while the NPC's record in the game's NPCDAT.DBS still holds the shipped flags.

use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// The NPC tick 0x5E5000 (fastcall: ECX = the world object): `push ebp; mov ebp, esp; sub esp, 0xC`.
const TICK: u32 = 0x005E_5000;
const TICK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];

/// World object: the NPC table pointer.
const WORLD_NPCS: usize = 0x222;
const NPC_SIZE: usize = 0x94;
const FLAGS: usize = 1;
const AREA: usize = 0x58;
const COUNTDOWN: usize = 0x5C;
const PERIOD: usize = 0x5E;
/// Game object ([0x6C34B0]): the party's area (byte), the bitset of NPCs met (0x5DF470 sets bit n).
const GAME_AREA: usize = 0xA387;
const GAME_MET: usize = 0x8C82;
/// NPCDAT.DBS: data type 0xD, entry 9 (0x56A390 copies it into the world; 0x5DE8B0 reads it on loading).
const DBS: u32 = 0xD;
const NPCDAT: u32 = 9;

const ALIVE: u32 = 1;
const DORMANT: u32 = 1 << 7;
const WAKES: u32 = 1 << 8;
const JOINED: u32 = 1 << 30;
const AWAY: u32 = 1 << 31;

/// (NPC, name, shipped NPCDAT flags) of the NPCs missing bit 8.
const WAKE: [(usize, &str, u32); 2] = [(48, "Mistral", 0x0600_0286), (19, "Medea", 0x0600_0282)];
/// Kroondergraf and his shipped NPCDAT flags.
const RETURNS: (usize, &str, u32) = (51, "Kroondergraf", 0x0300_009F);

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Mistral and Medea: the flags with bit 8, and whether the countdown is to be restarted (woken here).
fn wake(live: u32, met: bool) -> (u32, bool) {
    let mut f = live | WAKES;
    let left_behind = met && f & ALIVE != 0 && f & JOINED == 0 && f & DORMANT != 0 && f & AWAY != 0;
    if left_behind {
        f &= !DORMANT;
    }
    (f, left_behind)
}

/// Kroondergraf: away cleared while he is alive, not in the party, and the party is elsewhere.
fn returns(live: u32, party_area: u8, npc_area: u8) -> u32 {
    if live & ALIVE != 0 && live & JOINED == 0 && live & AWAY != 0 && party_area != npc_area {
        live & !AWAY
    } else {
        live
    }
}

fn note(msg: String) {
    if LOGGED.fetch_add(1, Ordering::Relaxed) < 24 {
        grim_runtime::log(&format!("{ID}: {msg}"));
    }
}

/// At every NPC tick, before the game's own pass over the table.
#[cfg(target_arch = "x86")]
extern "C" fn before_tick(world: usize) {
    guard::call_or(
        ID,
        || {
            let (gp, rec) = (
                GAME_VA.load(Ordering::Relaxed),
                RECORD_VA.load(Ordering::Relaxed),
            );
            if world == 0 || gp == 0 || rec == 0 {
                return;
            }
            // SAFETY: the world object the game passes in ECX; its NPC table pointer; the game-object global.
            let (table, game) = unsafe {
                (
                    *((world + WORLD_NPCS) as *const usize) as *mut u8,
                    *(gp as *const usize) as *const u8,
                )
            };
            if table.is_null() || game.is_null() {
                return;
            }
            for (npc, name, shipped) in WAKE {
                if data_flags(rec, npc) != Some(shipped) {
                    continue;
                }
                // SAFETY: record npc (< 64) of the live NPC table; the met bitset in the game object.
                unsafe {
                    let r = table.add(npc * NPC_SIZE);
                    let fp = r.add(FLAGS) as *mut u32;
                    let live = fp.read_unaligned();
                    let met = *game.add(GAME_MET + npc / 8) & (1 << (npc % 8)) != 0;
                    let (new, woke) = wake(live, met);
                    if new != live {
                        fp.write_unaligned(new);
                    }
                    if woke {
                        let cd = r.add(COUNTDOWN) as *mut u16;
                        if cd.read_unaligned() == 0 {
                            cd.write_unaligned((r.add(PERIOD) as *const u16).read_unaligned());
                        }
                        note(format!(
                            "{name} (NPC {npc}) was left dormant and away; woken, back in {} turns",
                            cd.read_unaligned()
                        ));
                    }
                }
            }
            let (npc, name, shipped) = RETURNS;
            if data_flags(rec, npc) == Some(shipped) {
                // SAFETY: as above.
                unsafe {
                    let r = table.add(npc * NPC_SIZE);
                    let fp = r.add(FLAGS) as *mut u32;
                    let live = fp.read_unaligned();
                    let new = returns(live, *game.add(GAME_AREA), *r.add(AREA));
                    if new != live {
                        fp.write_unaligned(new);
                        note(format!(
                            "{name} (NPC {npc}) can be met again in his area {}",
                            *r.add(AREA)
                        ));
                    }
                }
            }
        },
        || (),
    );
}

/// The flag dword of NPC n in the game's NPCDAT.DBS.
#[cfg(target_arch = "x86")]
fn data_flags(rec: usize, npc: usize) -> Option<u32> {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the game's data-pack lookup 0x566340 (cdecl: type, entry, record size, index) on NPCDAT.DBS.
    unsafe {
        let f: RecordFn = std::mem::transmute(rec);
        let p = f(DBS, NPCDAT, NPC_SIZE as u32, npc as u32);
        (!p.is_null()).then(|| (p.add(FLAGS) as *const u32).read_unaligned())
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x5E5000: `before_tick(ECX)`, every register and flag kept, then the tick.
    #[unsafe(naked)]
    pub extern "C" fn tick_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push ecx",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_tick,
            t = sym TICK_TRAMP,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            TICK,
            &TICK_PROLOGUE,
            detours::tick_stub as *const () as usize,
        )?
    };
    TICK_TRAMP.store(t, Ordering::Relaxed);
    ctx.log(
        "Mistral, Medea and Kroondergraf can be met again after leaving a meeting or the party",
    );
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mistral as the bones leave her (alive), after a meeting (away, bit 5 roaming) and after a dismissal.
    const MET: u32 = 0x0600_0286 | ALIVE | AWAY | 0x20;

    #[test]
    fn left_behind_npcs_wake() {
        let (f, woke) = wake(MET, true);
        assert!(woke);
        assert_eq!(f, (MET | WAKES) & !DORMANT);
    }

    #[test]
    fn others_only_gain_bit_8() {
        // Still bones (not alive), never met, in the party, or not away: nothing but bit 8.
        for (live, met) in [
            (0x0600_0286, false),
            (MET, false),
            (MET | JOINED, true),
            (MET & !AWAY, true),
        ] {
            assert_eq!(wake(live, met), (live | WAKES, false), "{live:#x} {met}");
        }
        // Already awake: unchanged apart from bit 8.
        assert_eq!(
            wake(MET & !DORMANT, true),
            ((MET & !DORMANT) | WAKES, false)
        );
    }

    #[test]
    fn kroondergraf_returns_when_the_party_is_elsewhere() {
        let away = 0x0300_009F | AWAY;
        assert_eq!(returns(away, 6, 136), 0x0300_009F);
        assert_eq!(returns(away, 136, 136), away);
        assert_eq!(returns(away | JOINED, 6, 136), away | JOINED);
        assert_eq!(returns(away & !ALIVE, 6, 136), away & !ALIVE);
        assert_eq!(returns(0x0300_009F, 6, 136), 0x0300_009F);
    }
}
