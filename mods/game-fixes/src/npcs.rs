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
//!
//! **Two NPCs can't join** (B25). Recruiting (0x5E52F0, the meeting's RECRUIT action) refuses an NPC without
//! flag bit 1, saying "NO ROOM IN PARTY FOR <npc>" whatever the party's size:
//! - **Admiral Boondoggle** (33, 0x02000085), shipwrecked on the H.M.S. Intrepid, begs to be rescued, and his
//!   script's recruit handler has his join lines ("Providence be praised! I'm saved!! Let's get out of here!",
//!   "At least I will die on dry land ..." the next time); only bit 1 is missing (a player remembers him joining
//!   before v3.0). `boondoggle_joins`: bit 1 is added when he is recruited.
//! - **Jaqque Nefarge** (23, 0x0A0404C5), Black Pierre's man in the Smuggler's Hideout: no bit 1 and no recruit
//!   handler. `nefarge_joins` (the user's decision, s45: his stats are in line with the NPCs who join): bit 1 is
//!   added when he is recruited; he joins as the game joins an NPC without a handler (Little Rosy): no line.
//!
//! The bit is added at the start of 0x5E52F0 for the NPC being recruited, so it works in every saved game, and
//! stays in the save (the load refresh 0x5DE8B0 only adds bit 1). Dismissed, both go home and are met again by
//! their cells' enable (76) and meeting (89) events, as before.
//!
//! Their data has no FEL or DEV for the join (NPC bytes +0x1C, +0x11 are 0, every other NPC who joins has them),
//! and Nefarge has no portrait (+5 = 0: an empty frame, and CHANGE PORTRAIT is greyed for NPCs). User decision
//! s46: FEL and DEV are raised to the game's floor of 10 and Nefarge gets a stock portrait. Both are set on the
//! new character record itself, right after the game filled it in (0x5E5FFD), so the NPC table, which some 20
//! routines read through 0x5DA890, stays as shipped; only values still 0 are changed.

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

/// Recruiting 0x5E52F0 (thiscall: ECX = the world object, the NPC at world +0x27E): `push ebp; mov ebp, esp;
/// push -1`.
const JOIN: u32 = 0x005E_52F0;
const JOIN_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// World object: the NPC being met.
const WORLD_NPC: usize = 0x27E;
/// Flag bit 1: can join (0x5E52F0 refuses without it).
const CAN_JOIN: u32 = 1 << 1;
/// (NPC, name, shipped NPCDAT flags) of the NPCs who can't join.
const JOINS: [(usize, &str, u32); 2] = [
    (33, "Admiral Boondoggle", 0x0200_0085),
    (23, "Jaqque Nefarge", 0x0A04_04C5),
];

/// 0x5E52F0 after the new character record (heap, [ebp-0x428]) got FEL +0x1B5, DEV +0x1B9 and the portrait
/// +0x3EC, before "GRIMOIRE 1.0" is copied into it: `push 0x6872D8` (the string). [ebp-0x14] = the world object.
const FILLED: u32 = 0x005E_5FFD;
const FILLED_OLD: [u8; 5] = [0x68, 0xD8, 0x72, 0x68, 0x00];
/// Character record: FEL, DEV, portrait.
const CHAR_FEL: usize = 0x1B5;
const CHAR_DEV: usize = 0x1B9;
const CHAR_PORTRAIT: usize = 0x3EC;
/// The game's floor for FEL and DEV (user decision s46).
const FLOOR: u8 = 10;
/// Nefarge's stock portrait: NP027.BMP, the bearded swashbuckler (also the Sword Ego's face; every NPC portrait
/// belongs to one NPC). A joined NPC's +0x3EC indexes NP001..NP033 (rig s46).
const NEFARGE_PORTRAIT: u8 = 27;
const NEFARGE: usize = 23;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static JOIN_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Bit i: `JOINS[i]` is switched on.
static JOIN_ON: AtomicU32 = AtomicU32::new(0);
static FILLED_TRAMP: AtomicUsize = AtomicUsize::new(0);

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

/// The flags with bit 1 when `npc` is one of the switched-on `JOINS` and its data still holds the shipped flags.
fn join_flags(npc: usize, on: u32, data: Option<u32>, live: u32) -> Option<(u32, &'static str)> {
    let (i, &(_, name, shipped)) = JOINS.iter().enumerate().find(|(_, j)| j.0 == npc)?;
    (on & (1 << i) != 0 && data == Some(shipped) && live & CAN_JOIN == 0)
        .then_some((live | CAN_JOIN, name))
}

/// FEL, DEV and portrait of a character `npc` just joined as: values still 0 raised for the switched-on `JOINS`
/// whose data still holds the shipped flags. None when nothing changes.
fn filled(
    npc: usize,
    on: u32,
    data: Option<u32>,
    fel: u8,
    dev: u8,
    portrait: u8,
) -> Option<(u8, u8, u8)> {
    let (i, j) = JOINS.iter().enumerate().find(|(_, j)| j.0 == npc)?;
    if on & (1 << i) == 0 || data != Some(j.2) {
        return None;
    }
    let up = |v: u8| if v == 0 { FLOOR } else { v };
    let p = if npc == NEFARGE && portrait == 0 {
        NEFARGE_PORTRAIT
    } else {
        portrait
    };
    let new = (up(fel), up(dev), p);
    (new != (fel, dev, portrait)).then_some(new)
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

/// At the start of recruiting: bit 1 for Boondoggle or Nefarge.
#[cfg(target_arch = "x86")]
extern "C" fn before_join(world: usize) {
    guard::call_or(
        ID,
        || {
            let rec = RECORD_VA.load(Ordering::Relaxed);
            if world == 0 || rec == 0 {
                return;
            }
            // SAFETY: the world object the game passes in ECX: the NPC being met and the NPC table pointer.
            let (npc, table) = unsafe {
                (
                    ((world + WORLD_NPC) as *const u32).read_unaligned() as usize,
                    *((world + WORLD_NPCS) as *const usize) as *mut u8,
                )
            };
            if table.is_null() || !JOINS.iter().any(|j| j.0 == npc) {
                return;
            }
            // SAFETY: record npc (33 or 23) of the live NPC table.
            let fp = unsafe { table.add(npc * NPC_SIZE + FLAGS) } as *mut u32;
            // SAFETY: as above.
            let live = unsafe { fp.read_unaligned() };
            let on = JOIN_ON.load(Ordering::Relaxed);
            if let Some((new, name)) = join_flags(npc, on, data_flags(rec, npc), live) {
                // SAFETY: as above.
                unsafe { fp.write_unaligned(new) };
                note(format!("{name} (NPC {npc}) can join"));
            }
        },
        || (),
    );
}

/// After the game filled in the character of a joining NPC: FEL, DEV (and Nefarge's portrait) if still 0.
#[cfg(target_arch = "x86")]
extern "C" fn after_fill(world: usize, ch: usize) {
    guard::call_or(
        ID,
        || {
            let rec = RECORD_VA.load(Ordering::Relaxed);
            if world == 0 || ch == 0 || rec == 0 {
                return;
            }
            // SAFETY: the world object from the routine's frame: the NPC being recruited.
            let npc = unsafe { ((world + WORLD_NPC) as *const u32).read_unaligned() } as usize;
            if !JOINS.iter().any(|j| j.0 == npc) {
                return;
            }
            let c = ch as *mut u8;
            // SAFETY: the new character record (0x43C bytes) the routine allocated and filled in.
            let (fel, dev, portrait) =
                unsafe { (*c.add(CHAR_FEL), *c.add(CHAR_DEV), *c.add(CHAR_PORTRAIT)) };
            let on = JOIN_ON.load(Ordering::Relaxed);
            if let Some((f, d, p)) = filled(npc, on, data_flags(rec, npc), fel, dev, portrait) {
                // SAFETY: as above.
                unsafe {
                    *c.add(CHAR_FEL) = f;
                    *c.add(CHAR_DEV) = d;
                    *c.add(CHAR_PORTRAIT) = p;
                }
                note(format!(
                    "NPC {npc} joins with FEL {f}, DEV {d}, portrait {p}"
                ));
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

    /// At 0x5E5FFD: `after_fill([ebp-0x14], [ebp-0x428])`, every register and flag kept, then the `push`.
    #[unsafe(naked)]
    pub extern "C" fn filled_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp-0x428]",
            "push dword ptr [ebp-0x14]",
            "call {f}",
            "add esp, 8",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym after_fill,
            t = sym FILLED_TRAMP,
        )
    }

    /// At 0x5E52F0: `before_join(ECX)`, every register and flag kept, then recruiting.
    #[unsafe(naked)]
    pub extern "C" fn join_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push ecx",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_join,
            t = sym JOIN_TRAMP,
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

/// `boondoggle_joins`, `nefarge_joins`: bit 1 for the NPC being recruited.
#[cfg(target_arch = "x86")]
pub fn install_joins(ctx: &mut ModCtx, boondoggle: bool, nefarge: bool) -> Result<(), String> {
    JOIN_ON.store(
        u32::from(boondoggle) | u32::from(nefarge) << 1,
        Ordering::Relaxed,
    );
    RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            JOIN,
            &JOIN_PROLOGUE,
            detours::join_stub as *const () as usize,
        )?
    };
    JOIN_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: as above; `push imm32` moves to the trampoline unchanged (relocated by the loader if need be).
    let t = unsafe {
        ctx.hook(
            FILLED,
            &FILLED_OLD,
            detours::filled_stub as *const () as usize,
        )?
    };
    FILLED_TRAMP.store(t, Ordering::Relaxed);
    let who: Vec<&str> = JOINS
        .iter()
        .zip([boondoggle, nefarge])
        .filter_map(|(j, on)| on.then_some(j.1))
        .collect();
    ctx.log(&format!(
        "{} can join the party (FEL and DEV at least {FLOOR}{})",
        who.join(" and "),
        if nefarge {
            ", Nefarge with a portrait"
        } else {
            ""
        }
    ));
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_joins(_: &mut ModCtx, _: bool, _: bool) -> Result<(), String> {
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
    fn boondoggle_and_nefarge_gain_bit_1() {
        let boon = 0x8200_0085;
        assert_eq!(
            join_flags(33, 1, Some(0x0200_0085), boon),
            Some((boon | CAN_JOIN, "Admiral Boondoggle"))
        );
        // Switched off, changed data, already set, another NPC.
        assert_eq!(join_flags(33, 2, Some(0x0200_0085), boon), None);
        assert_eq!(join_flags(33, 1, Some(0x0200_0087), boon), None);
        assert_eq!(join_flags(33, 1, Some(0x0200_0085), boon | CAN_JOIN), None);
        assert_eq!(join_flags(2, 3, Some(0x0600_8247), 0x0600_8247), None);
        let jaq = 0x8A04_04C5;
        assert_eq!(
            join_flags(23, 2, Some(0x0A04_04C5), jaq),
            Some((jaq | CAN_JOIN, "Jaqque Nefarge"))
        );
        assert_eq!(join_flags(23, 1, Some(0x0A04_04C5), jaq), None);
    }

    #[test]
    fn joiners_get_fel_dev_and_a_portrait() {
        let (b, n) = (Some(0x0200_0085), Some(0x0A04_04C5));
        assert_eq!(filled(33, 1, b, 0, 0, 7), Some((FLOOR, FLOOR, 7)));
        assert_eq!(
            filled(23, 2, n, 0, 0, 0),
            Some((FLOOR, FLOOR, NEFARGE_PORTRAIT))
        );
        // Values already there are kept; nothing to change gives None.
        assert_eq!(filled(33, 1, b, 14, 0, 7), Some((14, FLOOR, 7)));
        assert_eq!(filled(33, 1, b, 14, 12, 7), None);
        // Boondoggle's portrait is left alone even at 0; switched off; changed data; another NPC.
        assert_eq!(filled(33, 1, b, 10, 10, 0), None);
        assert_eq!(filled(23, 1, n, 0, 0, 0), None);
        assert_eq!(filled(23, 2, Some(0x0A04_04C7), 0, 0, 0), None);
        assert_eq!(filled(2, 3, Some(0x0600_8247), 0, 0, 0), None);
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
