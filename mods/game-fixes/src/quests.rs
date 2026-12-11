//! **Quest flags and NPC script slips** (s69, found by the guide lanes; notes: docs/re/quest-slips.md). Outright,
//! no setting: each is a plain bug (a wrong number, a wrong `true`/`false`, a reward paid again, a key never given).
//!
//! The NPC scripts are AngelScript source in the data pack (type 0x2D, one entry per NPC number). Every meeting
//! compiles its NPC's script afresh: the talk set-up 0x5DF470 asks the pack for the entry's length
//! (`call` 0x406A32 → 0x41DC70 at 0x5DF5A2) and its text (`call` 0x40575E → 0x4195C0 at 0x5DF5EF), copies the text
//! after a header of constants and compiles it as "NPCSECTION". Both calls are redirected here: for an NPC with a
//! fix, the length and text of a corrected copy (built once, kept for the run); every other entry as stored. A
//! fragment that is not found exactly once leaves that NPC's script as stored (logged).
//!
//! Script fixes:
//! - **Elias Conachur handed over** (NPC20, Shrike): `SetGlobal(cGLOBAL_CONACHUR_WAS_IMPRISONED,false)` where
//!   `true` is meant; nothing else sets the global, so Lord Ahriman's lines on the hand-over never came.
//! - **Pagoda Key** (NPC20): Shrike hands the key over at the end of a meeting only once he has *told* task 3;
//!   when the task is finished another way first (the Mandarin rumoured dead or killed), it is never told and the
//!   key never given. He now also gives it once task 3 is solved.
//! - **Q'Orl** (NPC18): `Checkpoint_Astral_Plane = 112` is the Outworld Realms; the Astral Plane is 111 (his
//!   NPCDAT home, the Bottle Djinn's script). He now goes to the Astral Plane, as his invitation says.
//! - **Knok-Knok** (NPC15): the hive reward's gold and experience were paid on every talk until the fruit hand-out
//!   took something (a full pack: nothing taken, the done flag never set). Gold and experience now come once
//!   (flag 10, unused by the script); the fruit is still offered until taken.
//! - **Black Pierre's contests** (NPC32): the skill bonus added the skill's *number* (14, 31, 35) instead of the
//!   speaker's skill, and no win was ever recorded, so a won level could be repeated for gold and the
//!   "you have won all our games" lines never came. A win now records its level (flags 10..18) and, with all
//!   three levels, the contest (7..9); the bonus is the speaker's Deflection, Meditation or Accuracy.
//! - **The Entity** (NPC55): `Item_World_Manager_Monthly = 390` is the Bones Of Xerxes; the magazine is 690, so
//!   showing him the bones got the magazine's lines (and identified them) and the magazine got nothing.
//!
//! Quest globals (bitset at `*(screen + 0x226)`, one bit per `@GLOBALS` number) put right at the start of every
//! meeting, before the script runs (all their readers are NPC scripts):
//! - **38 RESTORED_CRAB_TO_TIDAL_POOL** follows the deed: set once the Hermit Crab's reward events at Quiddick
//!   Harbor (38, 176) have run, clear otherwise. The pool's record sets 35 (RODE_SUNDIAL) and the Sacred Pools'
//!   far gate (131, 138) sets 38, so Neriad's Shellhorn came from walking through a gate.
//! - **18 KILLED_KRAKEN** is cleared while the Kraken (NPC 30) is alive: its script sets it right after `Fight()`,
//!   which only flags the fight to come, so fleeing set it too (Nefarge and Pierre then attack on sight).
//! - **42 CONACHUR_WAS_IMPRISONED** is set when Shrike's "imprisoned Conachur" flag (his bit 8) is, for games
//!   where the hand-over happened before the fix.

use super::ID;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// One script correction: NPC number, what it fixes (for the log), the stored fragment, its replacement.
pub struct Fix {
    pub npc: u32,
    pub what: &'static str,
    pub old: &'static str,
    pub new: &'static str,
}

pub const FIXES: [Fix; 8] = [
    Fix {
        npc: 20,
        what: "Shrike records Elias Conachur as imprisoned",
        old: "SetGlobal(cGLOBAL_CONACHUR_WAS_IMPRISONED,false);",
        new: "SetGlobal(cGLOBAL_CONACHUR_WAS_IMPRISONED,true);",
    },
    Fix {
        npc: 20,
        what: "Shrike gives the Pagoda Key once task 3 is solved",
        old: "if(Get(Flag_Told_About_Mission_3) == true &&",
        new: "if((Get(Flag_Told_About_Mission_3) == true || Get(Flag_Solved_Mission_3) == true) &&",
    },
    Fix {
        npc: 18,
        what: "Q'Orl goes to the Astral Plane (111)",
        old: "const int Checkpoint_Astral_Plane = 112;",
        new: "const int Checkpoint_Astral_Plane = 111;",
    },
    Fix {
        npc: 15,
        what: "Knok-Knok pays the hive gold and experience once",
        old: "GiveGold(GOLD_WIPING_OUT_HIVE_QUEST);",
        new: "if(Get(10) == false) { Set(10); GiveGold(GOLD_WIPING_OUT_HIVE_QUEST);",
    },
    Fix {
        npc: 15,
        what: "Knok-Knok pays the hive gold and experience once",
        old: "Experience(EXP_WIPING_OUT_HIVE_QUEST);",
        new: "Experience(EXP_WIPING_OUT_HIVE_QUEST); }",
    },
    Fix {
        npc: 32,
        what: "Black Pierre's contests use the speaker's skill",
        old: "bonushelp += tblContests[tindex + LUT_SKILLAID];",
        new: "bonushelp += GetTalkerSkill(tblContests[tindex + LUT_SKILLAID]);",
    },
    Fix {
        npc: 32,
        what: "Black Pierre's contests record their wins",
        old: "result = contest;",
        new: "result = contest; Set(contestbase + level - 1); \
              if(Get(contestbase) == true and Get(contestbase + 1) == true and Get(contestbase + 2) == true) \
              Set(Flag_Won_Contest_PimpSlapping + contest - 1);",
    },
    Fix {
        npc: 55,
        what: "The Entity knows the World Mgr. Monthly (690), not the Bones Of Xerxes",
        old: "const int Item_World_Manager_Monthly = 390;",
        new: "const int Item_World_Manager_Monthly = 690;",
    },
];

/// The corrected script of `npc`, or `Ok(None)` when it has no fixes. `Err` names the first fragment not found
/// exactly once (the script is then left as stored).
pub fn corrected(npc: u32, text: &[u8]) -> Result<Option<Vec<u8>>, &'static str> {
    let mut out = text.to_vec();
    let mut any = false;
    for f in FIXES.iter().filter(|f| f.npc == npc) {
        let old = f.old.as_bytes();
        let hits: Vec<usize> = out
            .windows(old.len())
            .enumerate()
            .filter(|(_, w)| *w == old)
            .map(|(i, _)| i)
            .collect();
        if hits.len() != 1 {
            return Err(f.old);
        }
        out.splice(hits[0]..hits[0] + old.len(), f.new.bytes());
        any = true;
    }
    Ok(any.then_some(out))
}

/// Pack type of the NPC scripts (the talk set-up's `push 0x2D`).
const SCRIPT_TYPE: u32 = 0x2D;

/// The two calls in the talk set-up and the thunks they reach.
const LEN_CALL: u32 = 0x005D_F5A2;
const LEN_CALL_OLD: [u8; 5] = [0xE8, 0x8B, 0x74, 0xE2, 0xFF];
const LEN_THUNK: u32 = 0x0040_6A32;
const TEXT_CALL: u32 = 0x005D_F5EF;
const TEXT_CALL_OLD: [u8; 5] = [0xE8, 0x6A, 0x61, 0xE2, 0xFF];
const TEXT_THUNK: u32 = 0x0040_575E;

static LEN_VA: AtomicUsize = AtomicUsize::new(0);
static TEXT_VA: AtomicUsize = AtomicUsize::new(0);
static SCREEN_VA: AtomicUsize = AtomicUsize::new(0);

/// Pointer to the screen (world) object.
const SCREEN_PTR: u32 = 0x006C_36B8;
/// Screen: NPC table (0x94 bytes each, flags dword at +1), the globals bitset, the NPCs' extension table
/// (0x1F0 each; their script flags at +0x90), the map object.
const SCREEN_NPCS: usize = 0x222;
const SCREEN_GLOBALS: usize = 0x226;
const SCREEN_NPCX: usize = 0x22E;
const SCREEN_MAP: usize = 0x4E9;
const NPC_SIZE: usize = 0x94;
const NPCX_SIZE: usize = 0x1F0;
const NPCX_FLAGS: usize = 0x90;
/// Map object: per-cell first record (i16, 180 × 180), records of 12 bytes (0x3000).
const MAP_HEADS: usize = 0x62E5C;
const MAP_RECS: usize = 0x72B7C;
const MAP_RECORDS: i32 = 0x3000;
const MAP_W: usize = 180;

const G_KILLED_KRAKEN: usize = 18;
const G_CONACHUR_IMPRISONED: usize = 42;
const G_CRAB_RESTORED: usize = 38;
const NPC_KRAKEN: usize = 30;
const NPC_SHRIKE: usize = 20;
/// Shrike's `Flag_Imprisoned_Conachur`.
const SHRIKE_IMPRISONED: usize = 8;

/// The crab's cell and the records read there: the tidal pool's description (QUESTLOG 2161, tag 48, kept) and
/// the reward's SETGLOBAL (one-shot, tag 65; unlinked once the reward has run).
const CRAB_CELL: (usize, usize) = (38, 176);
/// (kind, action, word +3, byte +5, tag & 0x7F)
const CRAB_ANCHOR: (u8, u8, u16, u8, u8) = (9, 66, 2161, 0, 48);
const CRAB_REWARD: (u8, u8, u16, u8, u8) = (9, 70, 0, 35, 65);

/// Logged once each: bit per FIXES entry (applied), bits 60.. the globals put right.
static LOGGED: AtomicU64 = AtomicU64::new(0);
/// Corrected scripts built this run: (npc, pointer, length); 0 pointer = none.
static CACHE: std::sync::Mutex<Vec<(u32, usize, usize)>> = std::sync::Mutex::new(Vec::new());

fn log_once(bit: u32, msg: &str) {
    if LOGGED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: {msg}"));
    }
}

/// The records on a map cell as (kind, action, word +3, byte +5, tag) (live map bytes).
fn cell_records(map: &[u8], cell: usize) -> Vec<(u8, u8, u16, u8, u8)> {
    let mut out = Vec::new();
    let h = MAP_HEADS + cell * 2;
    let mut i = i16::from_le_bytes([map[h], map[h + 1]]) as i32;
    while 0 < i && i < MAP_RECORDS && out.len() < 500 {
        let r = &map[MAP_RECS + i as usize * 12..][..12];
        out.push((
            r[0],
            r[2],
            u16::from_le_bytes([r[3], r[4]]),
            r[5],
            r[7] & 0x7F,
        ));
        i = i16::from_le_bytes([r[10], r[11]]) as i32;
    }
    out
}

/// Whether the crab was restored, from the records left on its cell; `None` when the cell is not as shipped.
pub fn crab_restored(recs: &[(u8, u8, u16, u8, u8)]) -> Option<bool> {
    if !recs.contains(&CRAB_ANCHOR) {
        return None;
    }
    Some(!recs.contains(&CRAB_REWARD))
}

/// What the three globals should be, given their current values and the facts: (18, 38, 42).
pub fn reconciled(
    globals: (bool, bool, bool),
    kraken_alive: bool,
    crab: Option<bool>,
    shrike_imprisoned: bool,
) -> (bool, bool, bool) {
    (
        globals.0 && !kraken_alive,
        crab.unwrap_or(globals.1),
        globals.2 || shrike_imprisoned,
    )
}

fn bit(base: *mut u8, n: usize) -> bool {
    // SAFETY: callers pass the game's own bitsets with n inside them.
    unsafe { *base.add(n >> 3) & (1 << (n & 7)) != 0 }
}

fn set_bit(base: *mut u8, n: usize, on: bool) {
    // SAFETY: as `bit`.
    unsafe {
        let p = base.add(n >> 3);
        if on {
            *p |= 1 << (n & 7);
        } else {
            *p &= !(1 << (n & 7));
        }
    }
}

/// Puts globals 18, 38 and 42 right (start of a meeting).
fn reconcile() {
    let sv = SCREEN_VA.load(Ordering::Relaxed);
    if sv == 0 {
        return;
    }
    // SAFETY: the game's screen object and its tables, as the talk set-up itself reads them.
    unsafe {
        let screen = *(sv as *const usize);
        if screen == 0 {
            return;
        }
        let rd = |off: usize| ((screen + off) as *const u32).read_unaligned() as usize;
        let (globals, npcs, npcx, map) = (
            rd(SCREEN_GLOBALS) as *mut u8,
            rd(SCREEN_NPCS),
            rd(SCREEN_NPCX),
            rd(SCREEN_MAP),
        );
        if globals.is_null() || npcs == 0 || npcx == 0 || map == 0 {
            return;
        }
        let kraken = ((npcs + NPC_KRAKEN * NPC_SIZE + 1) as *const u32).read_unaligned();
        let shrike = (npcx + NPC_SHRIKE * NPCX_SIZE + NPCX_FLAGS) as *mut u8;
        let map =
            std::slice::from_raw_parts(map as *const u8, MAP_RECS + MAP_RECORDS as usize * 12);
        let crab = crab_restored(&cell_records(map, CRAB_CELL.1 * MAP_W + CRAB_CELL.0));
        let now = (
            bit(globals, G_KILLED_KRAKEN),
            bit(globals, G_CRAB_RESTORED),
            bit(globals, G_CONACHUR_IMPRISONED),
        );
        let want = reconciled(now, kraken & 1 != 0, crab, bit(shrike, SHRIKE_IMPRISONED));
        for (n, (had, should), b, msg) in [
            (
                G_KILLED_KRAKEN,
                (now.0, want.0),
                60,
                "KILLED_KRAKEN cleared: the Kraken is alive",
            ),
            (
                G_CRAB_RESTORED,
                (now.1, want.1),
                61,
                "RESTORED_CRAB_TO_TIDAL_POOL set to the crab's deed",
            ),
            (
                G_CONACHUR_IMPRISONED,
                (now.2, want.2),
                62,
                "CONACHUR_WAS_IMPRISONED set: Shrike has him",
            ),
        ] {
            if had != should {
                set_bit(globals, n, should);
                log_once(b, &format!("{msg} (now {should})"));
            }
        }
    }
}

/// The cached corrected script of `npc`: (pointer, length), building it on first use. `None`: use the stored one.
fn script_for(npc: u32, stored: *const u8, len: usize) -> Option<(usize, usize)> {
    if !FIXES.iter().any(|f| f.npc == npc) || stored.is_null() {
        return None;
    }
    let mut cache = CACHE.lock().ok()?;
    if let Some(&(_, p, l)) = cache.iter().find(|c| c.0 == npc) {
        return (p != 0).then_some((p, l));
    }
    // SAFETY: the pack entry the game itself copies with this length.
    let text = unsafe { std::slice::from_raw_parts(stored, len) };
    let entry = match corrected(npc, text) {
        Ok(Some(v)) => {
            for (i, f) in FIXES.iter().enumerate().filter(|(_, f)| f.npc == npc) {
                log_once(i as u32, &format!("NPC{npc:02}.CS: {}", f.what));
            }
            let b: &'static mut [u8] = Vec::leak(v);
            (npc, b.as_ptr() as usize, b.len())
        }
        Ok(None) => (npc, 0, 0),
        Err(frag) => {
            // Built once per NPC, so logged once.
            grim_runtime::log(&format!(
                "{ID}: NPC{npc:02}.CS not as expected (\"{frag}\"): left as stored"
            ));
            (npc, 0, 0)
        }
    };
    cache.push(entry);
    (entry.1 != 0).then_some((entry.1, entry.2))
}

type EntryFn = unsafe extern "C" fn(u32, u32) -> usize;

fn original(va: &AtomicUsize, kind: u32, idx: u32) -> usize {
    // SAFETY: the game's own cdecl pack getter, through its thunk.
    unsafe {
        let f: EntryFn = std::mem::transmute(va.load(Ordering::Relaxed));
        f(kind, idx)
    }
}

/// In place of the length call: the corrected script's length; reconciles the globals first.
extern "C" fn entry_len(kind: u32, idx: u32) -> usize {
    let len = original(&LEN_VA, kind, idx);
    if kind != SCRIPT_TYPE {
        return len;
    }
    grim_runtime::guard::call_or(
        ID,
        || {
            reconcile();
            let ptr = original(&TEXT_VA, kind, idx) as *const u8;
            script_for(idx, ptr, len).map_or(len, |(_, l)| l)
        },
        || len,
    )
}

/// In place of the text call: the corrected script's text.
extern "C" fn entry_text(kind: u32, idx: u32) -> usize {
    let ptr = original(&TEXT_VA, kind, idx);
    if kind != SCRIPT_TYPE {
        return ptr;
    }
    grim_runtime::guard::call_or(
        ID,
        || {
            let cache = CACHE.lock().ok();
            cache
                .and_then(|c| c.iter().find(|e| e.0 == idx && e.1 != 0).map(|e| e.1))
                .unwrap_or(ptr)
        },
        || ptr,
    )
}

fn call_to(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

/// Always installed with game-fixes (no option).
pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    LEN_VA.store(ctx.va(LEN_THUNK), Ordering::Relaxed);
    TEXT_VA.store(ctx.va(TEXT_THUNK), Ordering::Relaxed);
    SCREEN_VA.store(ctx.va(SCREEN_PTR), Ordering::Relaxed);
    let len_new = call_to(ctx.va(LEN_CALL), entry_len as *const () as usize);
    let text_new = call_to(ctx.va(TEXT_CALL), entry_text as *const () as usize);
    ctx.patch(LEN_CALL, &LEN_CALL_OLD, &len_new)?;
    ctx.patch(TEXT_CALL, &TEXT_CALL_OLD, &text_new)?;
    ctx.log(
        "quest slips: NPC script fixes (Shrike, Q'Orl, Knok-Knok, Black Pierre, the Entity) and the Kraken, \
         crab and Conachur flags",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_line_up() {
        // The stored calls reach the thunks named.
        let rel = |b: [u8; 5]| i32::from_le_bytes([b[1], b[2], b[3], b[4]]) as u32;
        assert_eq!(
            LEN_CALL.wrapping_add(5).wrapping_add(rel(LEN_CALL_OLD)),
            LEN_THUNK
        );
        assert_eq!(
            TEXT_CALL.wrapping_add(5).wrapping_add(rel(TEXT_CALL_OLD)),
            TEXT_THUNK
        );
        assert_eq!(call_to(0x1000, 0x2000), [0xE8, 0xFB, 0x0F, 0, 0]);
    }

    #[test]
    fn fixes_apply_once() {
        let s = b"a\r\n  SetGlobal(cGLOBAL_CONACHUR_WAS_IMPRISONED,false);\r\n if(Get(Flag_Told_About_Mission_3) == true &&\r\n";
        let out = String::from_utf8(corrected(20, s).unwrap().unwrap()).unwrap();
        assert!(out.contains("IMPRISONED,true);"));
        assert!(out.contains("|| Get(Flag_Solved_Mission_3) == true) &&\r\n"));
        // A fragment missing or doubled leaves the script alone.
        assert_eq!(corrected(20, b"nothing here"), Err(FIXES[0].old));
        let twice = [FIXES[5].old, FIXES[5].old, FIXES[6].old].join("\n");
        assert!(corrected(32, twice.as_bytes()).is_err());
        assert_eq!(corrected(7, b"x"), Ok(None));
        // Knok-Knok's braces balance.
        let k =
            "{ GiveGold(GOLD_WIPING_OUT_HIVE_QUEST);\n Experience(EXP_WIPING_OUT_HIVE_QUEST);\n }";
        let out = String::from_utf8(corrected(15, k.as_bytes()).unwrap().unwrap()).unwrap();
        assert_eq!(out.matches('{').count(), out.matches('}').count());
    }

    #[test]
    fn crab_and_flags() {
        let anchor = CRAB_ANCHOR;
        let reward = CRAB_REWARD;
        assert_eq!(crab_restored(&[anchor, reward]), Some(false));
        assert_eq!(crab_restored(&[anchor]), Some(true));
        assert_eq!(crab_restored(&[reward]), None);
        // Fled from the Kraken: cleared; killed: kept.
        let none = (false, false, false);
        let kraken = (true, false, false);
        let crab = (false, true, false);
        let conachur = (false, false, true);
        assert_eq!(reconciled(kraken, true, Some(false), false), none);
        assert_eq!(reconciled(kraken, false, Some(false), false), kraken);
        // The gate's 38 without the crab is cleared; the crab sets it; an odd cell leaves it.
        assert_eq!(reconciled(crab, true, Some(false), false), none);
        assert_eq!(reconciled(none, true, Some(true), false), crab);
        assert_eq!(reconciled(crab, true, None, false), crab);
        // Conachur: set from Shrike's flag, never cleared.
        assert_eq!(reconciled(none, true, None, true), conachur);
        assert_eq!(reconciled(conachur, true, None, false), conachur);
    }

    #[test]
    fn cell_walk() {
        let mut map = vec![0u8; MAP_RECS + MAP_RECORDS as usize * 12];
        let cell = CRAB_CELL.1 * MAP_W + CRAB_CELL.0;
        map[MAP_HEADS + cell * 2..][..2].copy_from_slice(&5i16.to_le_bytes());
        let put = |m: &mut Vec<u8>, i: usize, r: (u8, u8, u16, u8, u8), next: i16| {
            let o = MAP_RECS + i * 12;
            m[o] = r.0;
            m[o + 2] = r.1;
            m[o + 3..o + 5].copy_from_slice(&r.2.to_le_bytes());
            m[o + 5] = r.3;
            m[o + 7] = r.4 | 0x80;
            m[o + 10..o + 12].copy_from_slice(&next.to_le_bytes());
        };
        put(&mut map, 5, CRAB_ANCHOR, 9);
        put(&mut map, 9, CRAB_REWARD, -1);
        assert_eq!(cell_records(&map, cell), vec![CRAB_ANCHOR, CRAB_REWARD]);
    }
}
