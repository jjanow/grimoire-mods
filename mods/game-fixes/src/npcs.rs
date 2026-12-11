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

//!
//! **The Codex Troll lost after a dismissal** (s68, found by the wiki check, outright; notes:
//! docs/re/wiki-checks-followup.md). The Codex Troll (59, 0x0E00039A) is raised from the Codexian Bones in the
//! Dominion Caverns (the bones meeting 0x5BF290 puts him in the party's area and uses the bones up), wakes (bit
//! 8), roams (bit 9) and comes back by himself (bit 26), but his area, second area and home are all 0, the only
//! joinable NPC with home 0. Dismissing him (0x5DBC30) sets his area to his home, 0: an area with no spot cells and
//! no links, which no event or script names, so he could never be met again. Fix: while his NPCDAT.DBS record
//! still holds the shipped flags and home 0, his live home is the Dominion Caverns (97, where his bones lie; as
//! Xerxes's home is the Haunted Wastes where his bones lie; 14 spot cells), so a dismissal sends him there and
//! says so; one already left in area 0 (alive, not in the party) is moved there. He then comes back after his
//! period (1500 turns) as before.
//!
//! **Q'Orl pulled back into the Bestiary after he was freed** (s70, found on the rig, outright; notes:
//! docs/re/quest-slips.md). Freed with the Dragon Key, Q'Orl (18) leaves at the meeting's end: his script sets its
//! flag 3 ("resides on the Astral Plane") and moves him home, once. His old cell stays live: the doorway (169, 54)
//! clears his away bit (map action 76) and the cell (168, 54) meets him (action 89, repeatable), and the 89 case
//! (0x581F4B) writes the party's area into his record (+0x58 at 0x582043) before the meeting opens, so after such
//! a meeting he stayed in the Bestiary Underground for good. Fix: while his NPCDAT.DBS record holds the shipped
//! flags and home (111, the Astral Plane), a Q'Orl whose flag 3 is set, alive and found in another area is put
//! back in 111 at the next step. This also brings home one already stuck in a saved game, and one an unfixed game
//! sent to the Outworld Realms (112, quests.rs). The cell can still call him into a meeting there.
//!
//! **Mr. Zyrinx and Mr. Nebulon never met** (s70, outright; notes: docs/re/npcs.md). The two Reality Hijinx agents
//! (53, 54; flags 0x07008535, kind 0 roaming with bit 5, home the Mountain Plateau 121) carry ending 3: met with the
//! Havoc Seed, either asks for it (25,000 gold, 8,000 experience, the end). Their area +0x58 is 0, and the roam step
//! 0x5DD670 -> 0x5DD150 does nothing for an NPC whose area is below 1; no map event, script or item places them,
//! so they stay nowhere and the ending can't be reached. Fix: while their NPCDAT.DBS records still hold the shipped
//! flags, area 0 and home 121, one alive, not dormant, not in the party and in area 0 is put in its home, the
//! Mountain Plateau (23 spot cells); the game's own roaming takes over from there (bit 15 lets them walk into any
//! area, as The Entity, flags 0x0700803D, does). Saved games included. The hand-over retires the agent with
//! `SetActive(SELF, false)` (dormant) and `MoveNPCTo(0, SELF)` before the end, so a retired or dead agent stays put.
//! In a real area they also trade news with the NPCs there (0x5E7C60, the tick's NPC-to-NPC step): no fights.
//!
//! **NPCs forgot what they learned when dismissed** (s66, player report "her spellbook was reset"). Dismissing an
//! NPC (0x5DBC30) copies only level, HP, magic, vitality and INT back into its live record (0x5DC5E0); a rejoin
//! (0x5E52F0) builds a fresh character from the NPC's type. Spells scribed, skills trained, attributes raised,
//! experience and unspent points were lost. `npc_keeps_learning`: at the dismissal the whole character is copied
//! into a free slot of the game's own roster of dismissed characters (world +0x21E, 8 × 0x43C, saved and loaded
//! as one block; read only by the free-slot finder 0x57A5C0, the tomb pick-up 0x57A7C0 through a map record that
//! names the slot, and the dismissal 0x595B70), taken from the last slot down and left marked free (flag bit 1
//! clear), with a marker. A created character dismissed later may take that slot: the NPC then rejoins as the
//! game has it. At the rejoin (0x5E5FFD) what it learned is put back (`LEARNED`), the slot is cleared.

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
/// The Codex Troll and his shipped NPCDAT flags; his new home, the Dominion Caverns (`@CHKPOINTS` 97).
const TROLL: (usize, &str, u32) = (59, "Codex Troll", 0x0E00_039A);
const TROLL_HOME: u8 = 97;
/// (NPC, name) of the two agents; their shipped NPCDAT flags, area and home (the Mountain Plateau).
const AGENTS: [(usize, &str); 2] = [(53, "Mr. Zyrinx"), (54, "Mr. Nebulon")];
const AGENT_DATA: (u32, u8, u8) = (0x0700_8535, 0, 121);
/// NPC record: home area (byte).
const HOME: usize = 0x5A;
/// Q'Orl, his shipped NPCDAT flags and home (the Astral Plane, `@CHKPOINTS` 111).
const QORL: (usize, &str, u32) = (18, "Q'Orl", 0x0700_0085);
const QORL_HOME: u8 = 111;
/// World object: the NPCs' extension table (0x1F0 bytes each; their script flags at +0x90, `Set`/`Get` 0x5DA290).
const WORLD_NPCX: usize = 0x22E;
const NPCX_SIZE: usize = 0x1F0;
const NPCX_FLAGS: usize = 0x90;
/// NPC18.CS `Flag_Resides_On_Astral_Plane`: set when he leaves for home after being freed.
const QORL_RESIDES: usize = 3;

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

/// The dismissal of an NPC 0x5DBC30 (thiscall: ECX = the world object; the character record, the NPC):
/// `push ebp; mov ebp, esp; push ecx; push esi`.
const DISMISS: u32 = 0x005D_BC30;
const DISMISS_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x51, 0x56];
/// World object: the roster of dismissed characters (8 records of 0x43C bytes).
const WORLD_ROSTER: usize = 0x21E;
const ROSTER_SLOTS: usize = 8;
const CHAR_SIZE: usize = 0x43C;
/// Character record: flags (bit 1 in use, bits 4..5 = 3 an NPC, bits 24..29 crafts known), the NPC number, the
/// version string the join writes ("GRIMOIRE 1.0"), here the stash marker.
const CHAR_FLAGS: usize = 0x18;
const IN_USE: u32 = 1 << 1;
const KIND_NPC: u32 = 3 << 4;
const CRAFTS: u32 = 0x3F << 24;
const CHAR_NPC: usize = 0x3F7;
const CHAR_MARK: usize = 0x41E;
const MARK: &[u8; 18] = b"grimoire-mods NPC\0";
/// What an NPC learned, put back at a rejoin: (offset, length) copied as stored. Attribute bases (+0x195 + 4n,
/// n 0..11), skill bases and flags (+0x209 + 4n byte 0 and 3, n 0..49), spells left to scribe (+0x3F8), experience,
/// next level, kills (+0x404..+0x40F), BONUS and the three skill pools (+0x414..+0x41D), the class (+0x2C). Item bonuses, conditions
/// and equipment are rebuilt or given by the game; level, HP, magic, vitality and INT it carries itself.
const SPELLS: (usize, usize) = (0x35D, 0x20);
const PREV_CLASSES: usize = 0x3FC;
/// The class (+0x2C): a class change (0x5F5020) sets it, level 1 and the next threshold; the dismissal keeps the
/// level, so the class comes back with it.
const CLASS: usize = 0x2C;
fn learned() -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = (0..12).map(|n| (0x195 + 4 * n, 1)).collect();
    for n in 0..50 {
        v.push((0x209 + 4 * n, 1));
        v.push((0x20C + 4 * n, 1));
    }
    v.extend([(CLASS, 1), (0x3F8, 2), (0x404, 0xC), (0x414, 0xA)]);
    v
}

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// The tick hook is in (shared by `npc_return` and the Codex Troll fix).
static TICK_IN: AtomicU32 = AtomicU32::new(0);
/// `npc_return` is on.
static RETURN_ON: AtomicU32 = AtomicU32::new(0);
/// The Codex Troll and Q'Orl fixes are in (always, with game-fixes).
static TROLL_ON: AtomicU32 = AtomicU32::new(0);
/// The agents' fix is in (always, with game-fixes).
static AGENTS_ON: AtomicU32 = AtomicU32::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static JOIN_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Bit i: `JOINS[i]` is switched on.
static JOIN_ON: AtomicU32 = AtomicU32::new(0);
static FILLED_TRAMP: AtomicUsize = AtomicUsize::new(0);
static DISMISS_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// `npc_keeps_learning` is on.
static KEEP_ON: AtomicU32 = AtomicU32::new(0);
/// The 0x5E5FFD hook is in (shared by the joins and `npc_keeps_learning`).
static FILLED_IN: AtomicU32 = AtomicU32::new(0);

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

/// The Codex Troll: (area, home) once fixed, from his live flags, area and home and his data's flags and home.
/// None when nothing changes.
fn troll(live: u32, area: u8, home: u8, data: Option<(u32, u8)>) -> Option<(u8, u8)> {
    if data != Some((TROLL.2, 0)) {
        return None;
    }
    let h = if home == 0 { TROLL_HOME } else { home };
    let a = if area == 0 && live & ALIVE != 0 && live & JOINED == 0 {
        h
    } else {
        area
    };
    ((a, h) != (area, home)).then_some((a, h))
}

/// Q'Orl: his area once fixed (the Astral Plane), from his live flags and area, his script's "resides on the Astral
/// Plane" flag and his data's flags and home. None when nothing changes.
fn qorl(live: u32, area: u8, resides: bool, data: Option<(u32, u8)>) -> Option<u8> {
    (data == Some((QORL.2, QORL_HOME))
        && resides
        && live & ALIVE != 0
        && live & JOINED == 0
        && area != QORL_HOME)
        .then_some(QORL_HOME)
}

/// An agent's new area: its home when it still stands in area 0, alive, awake and not in the party, and its data
/// (flags, area, home) is as shipped. None when nothing changes.
fn agent(live: u32, area: u8, data: Option<(u32, u8, u8)>) -> Option<u8> {
    let placed = area == 0 && live & (ALIVE | DORMANT | JOINED) == ALIVE;
    (data == Some(AGENT_DATA) && placed).then_some(AGENT_DATA.2)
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

fn flags_of(r: &[u8]) -> u32 {
    u32::from_le_bytes(r[CHAR_FLAGS..CHAR_FLAGS + 4].try_into().unwrap())
}

/// Whether roster record `r` is a stash of NPC `npc` (any NPC when None).
fn is_stash(r: &[u8], npc: Option<u8>) -> bool {
    flags_of(r) & IN_USE == 0
        && &r[CHAR_MARK..CHAR_MARK + MARK.len()] == MARK
        && npc.is_none_or(|n| r[CHAR_NPC] == n)
}

/// The roster slot for NPC `npc`'s stash: its old stash, else the last free slot that isn't another NPC's
/// stash, else the last free one (an older stash gives way). None when every slot holds a dismissed character.
fn stash_slot(roster: &[u8], npc: u8) -> Option<usize> {
    let rec = |i: usize| &roster[i * CHAR_SIZE..(i + 1) * CHAR_SIZE];
    let free = |i: usize| flags_of(rec(i)) & IN_USE == 0;
    (0..ROSTER_SLOTS)
        .rev()
        .find(|&i| is_stash(rec(i), Some(npc)))
        .or_else(|| {
            (0..ROSTER_SLOTS)
                .rev()
                .find(|&i| free(i) && !is_stash(rec(i), None))
        })
        .or_else(|| (0..ROSTER_SLOTS).rev().find(|&i| free(i)))
}

/// The stash of a dismissed NPC's character: the whole record, marked, and free for the game.
fn make_stash(ch: &[u8]) -> Vec<u8> {
    let mut s = ch.to_vec();
    let f = flags_of(&s) & !IN_USE;
    s[CHAR_FLAGS..CHAR_FLAGS + 4].copy_from_slice(&f.to_le_bytes());
    s[CHAR_MARK..CHAR_MARK + MARK.len()].copy_from_slice(MARK);
    s
}

/// Put back into the fresh character `ch` what the NPC had learned (`stash`): the `learned` fields, the spells
/// and crafts and former classes added to what the type gives.
fn restore(ch: &mut [u8], stash: &[u8]) {
    for (o, n) in learned() {
        ch[o..o + n].copy_from_slice(&stash[o..o + n]);
    }
    for i in SPELLS.0..SPELLS.0 + SPELLS.1 {
        ch[i] |= stash[i];
    }
    let f = flags_of(ch) | (flags_of(stash) & CRAFTS);
    ch[CHAR_FLAGS..CHAR_FLAGS + 4].copy_from_slice(&f.to_le_bytes());
    for i in PREV_CLASSES..PREV_CLASSES + 2 {
        ch[i] |= stash[i];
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
            if TROLL_ON.load(Ordering::Relaxed) != 0 {
                let (npc, name, _) = TROLL;
                let data = data_record(rec, npc).map(|p| {
                    // SAFETY: the NPC's NPCDAT.DBS record (0x94 bytes).
                    unsafe { ((p.add(FLAGS) as *const u32).read_unaligned(), *p.add(HOME)) }
                });
                // SAFETY: record npc (< 64) of the live NPC table.
                unsafe {
                    let r = table.add(npc * NPC_SIZE);
                    let live = (r.add(FLAGS) as *const u32).read_unaligned();
                    if let Some((a, h)) = troll(live, *r.add(AREA), *r.add(HOME), data) {
                        if a != *r.add(AREA) {
                            note(format!(
                                "{name} (NPC {npc}) was left in area {}; now in area {a}",
                                *r.add(AREA)
                            ));
                        }
                        *r.add(AREA) = a;
                        *r.add(HOME) = h;
                    }
                }
                let (npc, name, _) = QORL;
                let data = data_record(rec, npc).map(|p| {
                    // SAFETY: the NPC's NPCDAT.DBS record (0x94 bytes).
                    unsafe { ((p.add(FLAGS) as *const u32).read_unaligned(), *p.add(HOME)) }
                });
                // SAFETY: the world's NPC extension table pointer; record npc (< 64) of it and of the NPC table.
                unsafe {
                    let npcx = *((world + WORLD_NPCX) as *const usize) as *const u8;
                    if !npcx.is_null() {
                        let sf = *npcx.add(npc * NPCX_SIZE + NPCX_FLAGS + QORL_RESIDES / 8);
                        let resides = sf & (1 << (QORL_RESIDES % 8)) != 0;
                        let r = table.add(npc * NPC_SIZE);
                        let live = (r.add(FLAGS) as *const u32).read_unaligned();
                        if let Some(a) = qorl(live, *r.add(AREA), resides, data) {
                            note(format!(
                                "{name} (NPC {npc}) was back in area {} after leaving for home; now in area {a}",
                                *r.add(AREA)
                            ));
                            *r.add(AREA) = a;
                        }
                    }
                }
            }
            if AGENTS_ON.load(Ordering::Relaxed) != 0 {
                for (npc, name) in AGENTS {
                    let data = data_record(rec, npc).map(|p| {
                        // SAFETY: the NPC's NPCDAT.DBS record (0x94 bytes).
                        unsafe {
                            (
                                (p.add(FLAGS) as *const u32).read_unaligned(),
                                *p.add(AREA),
                                *p.add(HOME),
                            )
                        }
                    });
                    // SAFETY: record npc (< 64) of the live NPC table.
                    unsafe {
                        let r = table.add(npc * NPC_SIZE);
                        let live = (r.add(FLAGS) as *const u32).read_unaligned();
                        if let Some(a) = agent(live, *r.add(AREA), data) {
                            *r.add(AREA) = a;
                            note(format!(
                                "{name} (NPC {npc}) stood in no area; now in area {a}"
                            ));
                        }
                    }
                }
            }
            if RETURN_ON.load(Ordering::Relaxed) == 0 {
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
            if KEEP_ON.load(Ordering::Relaxed) != 0 {
                put_back(world, ch, npc);
            }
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

/// The world's roster of dismissed characters (8 × 0x43C bytes), if made.
#[cfg(target_arch = "x86")]
fn roster(world: usize) -> Option<&'static mut [u8]> {
    // SAFETY: the world object's roster pointer, allocated with the world (0x56A390) and kept for its life.
    unsafe {
        let p = *((world + WORLD_ROSTER) as *const usize) as *mut u8;
        (!p.is_null()).then(|| std::slice::from_raw_parts_mut(p, ROSTER_SLOTS * CHAR_SIZE))
    }
}

/// At a rejoin: what NPC `npc` learned before its dismissal, from its stash, into its new character `ch`.
#[cfg(target_arch = "x86")]
fn put_back(world: usize, ch: usize, npc: usize) {
    let Some(r) = roster(world) else { return };
    let Some(i) = (0..ROSTER_SLOTS)
        .find(|&i| is_stash(&r[i * CHAR_SIZE..(i + 1) * CHAR_SIZE], Some(npc as u8)))
    else {
        return;
    };
    // SAFETY: the new character record (0x43C bytes) 0x5E52F0 allocated and filled in.
    let c = unsafe { std::slice::from_raw_parts_mut(ch as *mut u8, CHAR_SIZE) };
    let slot = &mut r[i * CHAR_SIZE..(i + 1) * CHAR_SIZE];
    restore(c, slot);
    slot.fill(0);
    note(format!(
        "NPC {npc} rejoins with what it had learned (roster slot {i})"
    ));
}

/// At a dismissal of an NPC: its whole character into the roster.
#[cfg(target_arch = "x86")]
extern "C" fn before_dismiss(world: usize, ch: usize, npc: u32) {
    guard::call_or(
        ID,
        || {
            if world == 0 || ch == 0 || npc == 0 || npc >= 64 {
                return;
            }
            // SAFETY: the party member's character record (0x43C bytes) the dismissal is given.
            let c = unsafe { std::slice::from_raw_parts(ch as *const u8, CHAR_SIZE) };
            if flags_of(c) & KIND_NPC != KIND_NPC || u32::from(c[CHAR_NPC]) != npc {
                return;
            }
            let Some(r) = roster(world) else { return };
            match stash_slot(r, npc as u8) {
                Some(i) => {
                    r[i * CHAR_SIZE..(i + 1) * CHAR_SIZE].copy_from_slice(&make_stash(c));
                    note(format!(
                        "NPC {npc} dismissed: what it learned is kept (roster slot {i})"
                    ));
                }
                None => note(format!(
                    "NPC {npc} dismissed: every roster slot holds a dismissed character, nothing kept"
                )),
            }
        },
        || (),
    );
}

/// NPC n's record in the game's NPCDAT.DBS.
#[cfg(target_arch = "x86")]
fn data_record(rec: usize, npc: usize) -> Option<*const u8> {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the game's data-pack lookup 0x566340 (cdecl: type, entry, record size, index) on NPCDAT.DBS.
    unsafe {
        let f: RecordFn = std::mem::transmute(rec);
        let p = f(DBS, NPCDAT, NPC_SIZE as u32, npc as u32);
        (!p.is_null()).then_some(p)
    }
}

/// The flag dword of NPC n in the game's NPCDAT.DBS.
#[cfg(target_arch = "x86")]
fn data_flags(rec: usize, npc: usize) -> Option<u32> {
    // SAFETY: a 0x94-byte record; the flags at +1.
    data_record(rec, npc).map(|p| unsafe { (p.add(FLAGS) as *const u32).read_unaligned() })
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

    /// At 0x5DBC30: `before_dismiss(ECX, [esp+4], [esp+8])`, every register and flag kept, then the dismissal.
    #[unsafe(naked)]
    pub extern "C" fn dismiss_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [esp+44]",
            "push dword ptr [esp+44]",
            "push ecx",
            "call {f}",
            "add esp, 12",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_dismiss,
            t = sym DISMISS_TRAMP,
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

/// The NPC tick hook, once for `npc_return` and the Codex Troll fix.
#[cfg(target_arch = "x86")]
fn install_tick(ctx: &mut ModCtx) -> Result<(), String> {
    if TICK_IN.load(Ordering::Relaxed) != 0 {
        return Ok(());
    }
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
    TICK_IN.store(1, Ordering::Relaxed);
    Ok(())
}

/// `npc_return`: Mistral, Medea, Kroondergraf.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    install_tick(ctx)?;
    RETURN_ON.store(1, Ordering::Relaxed);
    ctx.log(
        "Mistral, Medea and Kroondergraf can be met again after leaving a meeting or the party",
    );
    Ok(())
}

/// The Codex Troll's home (always installed with game-fixes, no option).
#[cfg(target_arch = "x86")]
pub fn install_troll(ctx: &mut ModCtx) -> Result<(), String> {
    install_tick(ctx)?;
    TROLL_ON.store(1, Ordering::Relaxed);
    ctx.log("the Codex Troll goes to the Dominion Caverns when dismissed (he had no home) and can be met again");
    ctx.log(
        "Q'Orl, once freed, goes back to the Astral Plane if his old cell calls him into a meeting",
    );
    Ok(())
}

/// Mr. Zyrinx and Mr. Nebulon placed in their home (always installed with game-fixes, no option).
#[cfg(target_arch = "x86")]
pub fn install_agents(ctx: &mut ModCtx) -> Result<(), String> {
    install_tick(ctx)?;
    AGENTS_ON.store(1, Ordering::Relaxed);
    ctx.log("Mr. Zyrinx and Mr. Nebulon start on the Mountain Plateau and roam from there (they stood in no area)");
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
    install_filled(ctx)?;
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

/// The hook at 0x5E5FFD, once for both users.
#[cfg(target_arch = "x86")]
fn install_filled(ctx: &mut ModCtx) -> Result<(), String> {
    if FILLED_IN.swap(1, Ordering::Relaxed) != 0 {
        return Ok(());
    }
    // SAFETY: the stub keeps every register, flag and the stack; `push imm32` moves to the trampoline unchanged
    // (relocated by the loader if need be); the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            FILLED,
            &FILLED_OLD,
            detours::filled_stub as *const () as usize,
        )?
    };
    FILLED_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

/// `npc_keeps_learning`: a dismissed NPC's character kept in the roster, put back at its rejoin.
#[cfg(target_arch = "x86")]
pub fn install_keeps(ctx: &mut ModCtx) -> Result<(), String> {
    KEEP_ON.store(1, Ordering::Relaxed);
    RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            DISMISS,
            &DISMISS_PROLOGUE,
            detours::dismiss_stub as *const () as usize,
        )?
    };
    DISMISS_TRAMP.store(t, Ordering::Relaxed);
    install_filled(ctx)?;
    ctx.log("dismissed NPCs keep their spells, skills, attributes and experience when they rejoin");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_keeps(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_troll(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_agents(_: &mut ModCtx) -> Result<(), String> {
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
    fn codex_troll_gets_a_home() {
        let data = Some((TROLL.2, 0));
        // Still bones: only the home.
        assert_eq!(troll(TROLL.2, 0, 0, data), Some((0, TROLL_HOME)));
        // Raised, met somewhere: home set, area kept.
        let met = TROLL.2 | ALIVE | AWAY;
        assert_eq!(troll(met, 40, 0, data), Some((40, TROLL_HOME)));
        // Left in area 0 by a dismissal before the fix: moved home.
        assert_eq!(troll(met, 0, 0, data), Some((TROLL_HOME, TROLL_HOME)));
        // In the party: area untouched.
        assert_eq!(troll(met | JOINED, 0, TROLL_HOME, data), None);
        // Already fixed; changed data.
        assert_eq!(troll(met, TROLL_HOME, TROLL_HOME, data), None);
        assert_eq!(troll(met, 0, 0, Some((TROLL.2, 5))), None);
        assert_eq!(troll(met, 0, 0, Some((TROLL.2 ^ WAKES, 0))), None);
        assert_eq!(troll(met, 0, 0, None), None);
    }

    #[test]
    fn qorl_goes_back_home() {
        let data = Some((QORL.2, QORL_HOME));
        // As he left: alive, away, no longer dormant.
        let left = 0x8700_0005;
        // Pulled into the Bestiary Underground (129) or sent to the Outworld Realms (112): home again.
        assert_eq!(qorl(left, 129, true, data), Some(QORL_HOME));
        assert_eq!(qorl(left & !AWAY, 112, true, data), Some(QORL_HOME));
        // Already home, still chained (flag 3 clear), dead, or odd data: left alone.
        assert_eq!(qorl(left, QORL_HOME, true, data), None);
        assert_eq!(qorl(QORL.2, 129, false, data), None);
        assert_eq!(qorl(left & !ALIVE, 129, true, data), None);
        assert_eq!(qorl(left, 129, true, Some((QORL.2, 112))), None);
        assert_eq!(
            qorl(left, 129, true, Some((QORL.2 | WAKES, QORL_HOME))),
            None
        );
        assert_eq!(qorl(left, 129, true, None), None);
    }

    #[test]
    fn agents_get_their_home() {
        let data = Some(AGENT_DATA);
        let shipped = AGENT_DATA.0;
        // A new game (away until the first tick) or an old save: moved home.
        assert_eq!(agent(shipped | AWAY, 0, data), Some(121));
        assert_eq!(agent(shipped, 0, data), Some(121));
        // Already somewhere: left alone.
        assert_eq!(agent(shipped, 121, data), None);
        assert_eq!(agent(shipped, 120, data), None);
        // Retired by the hand-over (dormant, area 0), dead, or in the party: left alone.
        assert_eq!(agent(shipped | DORMANT | AWAY, 0, data), None);
        assert_eq!(agent(shipped & !ALIVE, 0, data), None);
        assert_eq!(agent(shipped | JOINED, 0, data), None);
        // Changed data.
        assert_eq!(agent(shipped, 0, Some((shipped, 0, 120))), None);
        assert_eq!(agent(shipped, 0, Some((shipped, 5, 121))), None);
        assert_eq!(agent(shipped, 0, Some((shipped ^ WAKES, 0, 121))), None);
        assert_eq!(agent(shipped, 0, None), None);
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

    fn npc_char(npc: u8, flags: u32) -> Vec<u8> {
        let mut c = vec![0u8; CHAR_SIZE];
        c[CHAR_FLAGS..CHAR_FLAGS + 4].copy_from_slice(&flags.to_le_bytes());
        c[CHAR_NPC] = npc;
        c
    }

    #[test]
    fn stash_is_free_marked_and_whole() {
        let mut c = npc_char(51, IN_USE | KIND_NPC | (1 << 25));
        c[0x35D] = 0x81;
        let s = make_stash(&c);
        assert_eq!(flags_of(&s), KIND_NPC | (1 << 25));
        assert!(is_stash(&s, Some(51)) && is_stash(&s, None) && !is_stash(&s, Some(52)));
        assert_eq!(s[0x35D], 0x81);
        assert!(!is_stash(&c, Some(51)));
    }

    #[test]
    fn slots_from_the_end_and_never_a_used_one() {
        let mut r = vec![0u8; ROSTER_SLOTS * CHAR_SIZE];
        let put = |r: &mut Vec<u8>, i: usize, rec: &[u8]| {
            r[i * CHAR_SIZE..(i + 1) * CHAR_SIZE].copy_from_slice(rec)
        };
        assert_eq!(stash_slot(&r, 51), Some(7));
        put(&mut r, 7, &make_stash(&npc_char(51, KIND_NPC)));
        assert_eq!(stash_slot(&r, 51), Some(7), "its own stash is reused");
        assert_eq!(stash_slot(&r, 2), Some(6), "another NPC's stash is kept");
        for i in 0..7 {
            put(&mut r, i, &npc_char(0, IN_USE));
        }
        assert_eq!(
            stash_slot(&r, 2),
            Some(7),
            "the last free slot, an old stash giving way"
        );
        put(&mut r, 7, &npc_char(0, IN_USE));
        assert_eq!(
            stash_slot(&r, 2),
            None,
            "every slot holds a dismissed character"
        );
    }

    #[test]
    fn restore_puts_back_what_was_learned_only() {
        let mut old = npc_char(51, IN_USE | KIND_NPC | (1 << 24) | (1 << 27));
        old[0x195 + 4 * 3] = 77; // an attribute base
        old[0x195 + 4 * 3 + 3] = 9; // its item bonus: rebuilt by the game, not restored
        old[0x209 + 4 * 20] = 55; // a skill base
        old[0x20C + 4 * 20] = 0x0D; // its flags
        old[0x35D] = 0b1010_0000;
        old[0x404..0x408].copy_from_slice(&123_456u32.to_le_bytes());
        old[0x41C] = 7; // Mental pool
        old[0x3FC] = 0b100;
        old[0x2DD] = 0x42; // equipment: never restored
        old[0x2E] = 12; // level: the game carries it
        old[CLASS] = 9; // a class changed in the party
        let mut new = npc_char(51, IN_USE | KIND_NPC | (1 << 30));
        new[0x35D] = 0b0000_0011; // the type's own spells
        new[0x2E] = 13;
        new[0x0..4].copy_from_slice(&9u32.to_le_bytes());
        restore(&mut new, &old);
        assert_eq!(new[0x195 + 12], 77);
        assert_eq!(new[0x195 + 15], 0);
        assert_eq!((new[0x209 + 80], new[0x20C + 80]), (55, 0x0D));
        assert_eq!(new[0x35D], 0b1010_0011);
        assert_eq!(&new[0x404..0x408], &123_456u32.to_le_bytes());
        assert_eq!(new[0x41C], 7);
        assert_eq!(new[0x3FC], 0b100);
        assert_eq!(new[0x2DD], 0);
        assert_eq!(new[0x2E], 13);
        assert_eq!(new[CLASS], 9);
        assert_eq!(&new[0..4], &9u32.to_le_bytes());
        assert_eq!(
            flags_of(&new),
            IN_USE | KIND_NPC | (1 << 30) | (1 << 24) | (1 << 27)
        );
    }

    #[test]
    fn learned_fields_stay_clear_of_what_the_game_sets() {
        // id, flags, level, HP/vitality/magic conditions, equipment, portrait, NPC number, retainer, mark.
        let kept = [
            0usize..4,
            0x18..0x1C,
            0x2E..0x2F,
            0x40..0x90,
            0x2D9..0x35D,
            0x3EC..0x3F8,
            0x3FA..0x3FC,
            0x410..0x414,
            0x41E..0x43C,
        ];
        for (o, n) in learned() {
            for k in &kept {
                assert!(o + n <= k.start || o >= k.end, "{o:#x}+{n} overlaps {k:?}");
            }
        }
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
