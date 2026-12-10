//! **Trap disarming** (`trap_disarm`; a new feature by user decision s37, not in the game). Notes:
//! docs/re/skills.md ("Inspection (18) and Lockpicking (28)").
//!
//! A lock is a map record (12 bytes at map +0x72B7C; kind 0xE, level +5, trap +6). Its trap byte, when not 0 or
//! 0xFF (0xFF = jammed), is the tag of the map's event records of kind 9 on the same cell: PICK LOCK (0x591FA0)
//! sets them off at once through 0x584E80(cell, tag, 9, -1), clears +6 and ends the action, with no roll of any
//! kind; the lock puzzle comes at the next PICK LOCK. The game has the parts for disarming (the learn reason
//! "Inspected Trap" 4, first in Inspection's GPC.DBS list; the text "TRAP DISARMED!", `@GENERAL` 0x47) but no
//! code uses them.
//!
//! With `trap_disarm` the acting character first tries to disarm the trap. **Our numbers, not the game's:**
//! inspect = Inspection + INT/4 (the value the game itself passes to the lock puzzle as "inspect"); the trap is
//! disarmed when random(1..inspect) > lock level × 5 (levels are 1..15, so a level-1 lock needs 6+, a level-8 one
//! 41+; level-0 locks, which can't be picked, keep their trap as the game has it). Disarmed: "TRAP DISARMED!",
//! Inspection learns "Inspected Trap" (1 point) and the trap is cleared; the action ends there, as it does after a trap goes off, and the next PICK LOCK opens the lock puzzle. (Going on
//! into the puzzle in the same action works too, but the puzzle covers the message line, so the message was only
//! seen after it closed: rig s38.) Failed: the trap goes off exactly as before.
//!
//! **The temple guardians always come (user decision s41).** The three chests of the Tabernacle temple, (68, 85),
//! (54, 88) and (57, 89), are a scripted scene, not a trap: their events prepare the guardian fight (action 61),
//! show a message and a text page ("None may take these treasures from the Tabernacle!"), then start it
//! (action 62). `trap_disarm` leaves those to the game: no roll, no message, the scene runs as in the game. They
//! are recognised by their events, not their position (`temple_guardian_scene`): the kind-9 records with the
//! trap's tag on the cell the game runs them on hold action 61, which no other trap in the world has (the plain
//! fights at (110, 55) and (2, 96) use action 2 and stay disarmable).
//!
//! **What a disarm skips (s40, docs/re/scene-script.md).** Every trapped lock in the world is a punishment, none
//! carries story: at the four Vanguard vaults Lieutenant Shrike is called in "VERY MAD" (his Enmity towards the
//! party +6, which makes his script refuse the Vanguard line while it is above 5), at Black Pierre's door the
//! same with +8, and the chest and door locks start a guardian fight (Spawn of Shelach, Naga Firstborn; ordinary
//! groups with the common treasure table 133; the temple chests' Warlocks are the scene above, never skipped). The meetings are the NPCs' ordinary
//! meetings (their scripts have no trap case) and the game has them elsewhere too (Shrike on stepping into
//! (156, 33), rig s40: met there after a disarm, Enmity untouched). So a disarm skips only the punishment and the
//! guardians' loot, and the s38 rule stays as it is.
//!
//! **The vault bump (s42, user decision s41).** A trapped vault also goes off when the party bumps into its door
//! three times (0x598350 → 0x573B40, which would otherwise offer FORCE OPEN): the same call, the same clear. It gets
//! the same roll (`bump_stub`); with no acting character there, the party member best at it rolls (see
//! [`bump_roller`]). Disarmed or not, the bump ends there as the game's trap does; the next three bumps reach
//! FORCE OPEN.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize};

/// 0x591FA0, trapped lock: `call 0x408F17` (thunk of 0x584E80, thiscall on the screen; cell, tag, 9, -1; callee
/// pops) at 0x59220E, then 0x592213 `mov ecx, [ebp-0x2c]; mov byte [ecx+6], 0` (clear the trap) and the exit.
const FIRE_CALL: u32 = 0x0059_220E;
const FIRE_CALL_OLD: [u8; 5] = [0xE8, 0x04, 0x6D, 0xE7, 0xFF];
const FIRE: u32 = 0x0040_8F17;
const AFTER_FIRE: u32 = 0x0059_2213;
const AFTER_FIRE_OLD: [u8; 7] = [0x8B, 0x4D, 0xD4, 0xC6, 0x41, 0x06, 0x00];

/// Party record i at [0x6C34B0] + i × 0x43C.
const GAME_PTR: u32 = 0x006C_34B0;
const CHAR_SIZE: usize = 0x43C;
/// Skill value (thiscall: character; skill, 0; `ret 8`), current attribute (same form).
const SKILL_VALUE: u32 = 0x005F_0020;
const ATTR_CUR: u32 = 0x005F_0280;
const INSPECTION: i32 = 18;
const INT: i32 = 1;
/// Learn (thiscall: character; skill, reason; `ret 8`); reason 4 = Inspected Trap.
const LEARN: u32 = 0x005F_35E0;
const INSPECTED_TRAP: i32 = 4;
/// random 1..n (0 if n < 1): thiscall, ECX ignored, `ret 4` (not cdecl).
const RANDOM: u32 = 0x0049_6450;
/// The exploring screen's message line, as 0x591FA0 prints "LOCK CANNOT BE PICKED!": sound (cdecl: id, 1), then
/// on the message object (screen +0x4FD) 0x610C90 and 0x6113B0 (thiscall, no arguments) and 0x6118B0 (thiscall:
/// text, 0x15, 1, 0, 0xC) with the text from 0x60E910 (thiscall on the text manager [0x6C34A8]: group, id).
const SOUND: u32 = 0x0060_9710;
const MSG_A: u32 = 0x0061_0C90;
const MSG_B: u32 = 0x0061_13B0;
const MSG_SHOW: u32 = 0x0061_18B0;
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_STR: u32 = 0x0060_E910;
const SCREEN_MSG: usize = 0x4FD;
/// `@GENERAL` 0x47 "TRAP DISARMED!".
const TRAP_DISARMED: i32 = 0x47;
/// The sound the game plays when a key opens a lock (0x59225B) `[?]` what id 0x16 is named.
const SOUND_UNLOCK: i32 = 0x16;
/// Lock record: level, trap.
const LOCK_LEVEL: usize = 5;
const LOCK_TRAP: usize = 6;
/// Our factor: disarmed when random(1..inspect) > level × this.
const LEVEL_FACTOR: i32 = 5;
/// The party's cell (y × 180 + x), the cell 0x591FA0 passes to 0x584E80: word at game +0xA37F.
const PARTY_CELL: usize = 0xA37F;
/// Map object at screen +0x4E9: per-cell first record index (i16) at +0x62E5C, 0x3000 records of 12 bytes at
/// +0x72B7C (+0 kind, +2 action, +7 tag & 0x7F, i16 +10 next). docs/re/scene-script.md.
const SCREEN_MAP: usize = 0x4E9;
const MAP_HEADS: usize = 0x6_2E5C;
const MAP_RECS: usize = 0x7_2B7C;
const MAP_CELLS: usize = 180 * 180;
const MAP_REC_COUNT: i16 = 0x3000;
const REC_SIZE: usize = 12;
const KIND_EVENT: u8 = 9;
/// Event action 61, "prepare a fight" (group, level), followed by the scene's message/speech and action 62.
const ACTION_PREPARE_FIGHT: u8 = 61;

static FIRE_VA: AtomicUsize = AtomicUsize::new(0);
static AFTER_FIRE_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static SKILL_VA: AtomicUsize = AtomicUsize::new(0);
static ATTR_VA: AtomicUsize = AtomicUsize::new(0);
static LEARN_VA: AtomicUsize = AtomicUsize::new(0);
static RANDOM_VA: AtomicUsize = AtomicUsize::new(0);
static SOUND_VA: AtomicUsize = AtomicUsize::new(0);
static MSG_A_VA: AtomicUsize = AtomicUsize::new(0);
static MSG_B_VA: AtomicUsize = AtomicUsize::new(0);
static MSG_SHOW_VA: AtomicUsize = AtomicUsize::new(0);
static TEXT_MGR_VA: AtomicUsize = AtomicUsize::new(0);
static TEXT_STR_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once trap disarming is installed (the `info` mod can tell).
pub static ON: AtomicBool = AtomicBool::new(false);

/// Our rule: disarmed when `roll` (random 1..inspect) is above level × 5.
pub fn disarmed(roll: i32, level: i32) -> bool {
    roll > level * LEVEL_FACTOR
}

/// Inspect value as the game computes it for the lock puzzle: Inspection + INT/4 (division toward zero).
pub fn inspect_value(inspection: i32, int: i32) -> i32 {
    inspection + int / 4
}

/// The temple guardians' scene: a trap whose events (the actions of the kind-9 records with its tag on the cell)
/// include "prepare a fight" (61). In the world map only the three temple chests have it (group 237, then a
/// message, a speech page and the fight, 62); the plain trap fights use action 2, the NPC traps 76/117/89.
pub fn is_guardian_scene(actions: impl IntoIterator<Item = u8>) -> bool {
    actions.into_iter().any(|a| a == ACTION_PREPARE_FIGHT)
}

/// Is the trap with this tag on this cell the temple guardians' scene ([`is_guardian_scene`])? Walks the cell's
/// map records as 0x55FCF0/0x55FDD0 do (kind 9, tag & 0x7F), bounded. Any doubt (no map, bad index) = false,
/// so the trap is treated as an ordinary one. `trap_disarm` leaves a scene to the game; any other route that
/// sets a lock's trap off (the vault bump, 0x573B40) should ask the same.
///
/// # Safety
/// `screen` must be the live exploring screen (the ECX of 0x591FA0).
#[cfg(target_arch = "x86")]
pub unsafe fn temple_guardian_scene(screen: usize, cell: usize, tag: u8) -> bool {
    if screen == 0 || cell >= MAP_CELLS || tag == 0 {
        return false;
    }
    // SAFETY: the map object the screen holds, read inside its fixed-size tables (indices checked).
    unsafe {
        let map = *((screen + SCREEN_MAP) as *const usize);
        if map == 0 {
            return false;
        }
        let rec = |i: i16| (map + MAP_RECS + i as usize * REC_SIZE) as *const u8;
        let mut i = *((map + MAP_HEADS + cell * 2) as *const i16);
        let mut actions = Vec::new();
        let mut n = 0;
        while i > 0 && i < MAP_REC_COUNT && n < 64 {
            let r = rec(i);
            if *r == KIND_EVENT && *r.add(7) & 0x7F == tag & 0x7F {
                actions.push(*r.add(2));
            }
            i = *(r.add(10) as *const i16);
            n += 1;
        }
        is_guardian_scene(actions)
    }
}

#[cfg(target_arch = "x86")]
fn va(s: &AtomicUsize) -> usize {
    s.load(Ordering::Relaxed)
}

/// Called by the stub instead of setting the trap off: 1 = disarmed (trap cleared, message shown, skill
/// learned; the stub skips the call), 0 = set it off as the game does.
#[cfg(target_arch = "x86")]
extern "C" fn try_disarm(screen: usize, who: u32, lock: *mut u8) -> u32 {
    guard::call_or(
        ID,
        || {
            if screen == 0 || lock.is_null() || who >= 8 {
                return 0;
            }
            type Get2 = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
            type Learn = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
            type Rand = unsafe extern "thiscall" fn(usize, i32) -> i32;
            type Sound = unsafe extern "C" fn(i32, i32) -> i32;
            type Void0 = unsafe extern "thiscall" fn(usize) -> i32;
            type Text = unsafe extern "thiscall" fn(usize, i32, i32) -> usize;
            type Show = unsafe extern "thiscall" fn(usize, usize, i32, i32, i32, i32) -> i32;
            // SAFETY: the game's own routines, called with the arguments and conventions 0x591FA0 uses; the
            // character and lock records are the live ones 0x591FA0 holds in its frame.
            unsafe {
                let party = *(va(&GAME_PTR_VA) as *const usize);
                if party == 0 {
                    return 0;
                }
                let ch = party + who as usize * CHAR_SIZE;
                let skill: Get2 = std::mem::transmute(va(&SKILL_VA));
                let attr: Get2 = std::mem::transmute(va(&ATTR_VA));
                let rand: Rand = std::mem::transmute(va(&RANDOM_VA));
                let inspect = inspect_value(skill(ch, INSPECTION, 0), attr(ch, INT, 0));
                let level = *lock.add(LOCK_LEVEL) as i32;
                let tag = *lock.add(LOCK_TRAP);
                if level == 0 {
                    // Level 0 can't be picked (the game says so after the trap); its trap stays the game's.
                    return 0;
                }
                let cell = *((party + PARTY_CELL) as *const u16) as usize;
                if temple_guardian_scene(screen, cell, tag) {
                    if LOGGED.fetch_add(1, Ordering::Relaxed) < 16 {
                        grim_runtime::log(&format!(
                            "{ID}: trap {tag} at cell ({}, {}) is the temple guardians' scene: left to the game",
                            cell % 180,
                            cell / 180
                        ));
                    }
                    return 0;
                }
                let roll = rand(0, inspect);
                let ok = disarmed(roll, level);
                if LOGGED.fetch_add(1, Ordering::Relaxed) < 16 {
                    grim_runtime::log(&format!(
                        "{ID}: trap {tag} on a level-{level} lock: party slot {who} inspect {inspect}, roll {roll} \
                         vs > {} -> {}",
                        level * LEVEL_FACTOR,
                        if ok { "disarmed" } else { "set off" }
                    ));
                }
                if !ok {
                    return 0;
                }
                *lock.add(LOCK_TRAP) = 0;
                let learn: Learn = std::mem::transmute(va(&LEARN_VA));
                learn(ch, INSPECTION, INSPECTED_TRAP);
                let msg = *((screen + SCREEN_MSG) as *const usize);
                let mgr = *(va(&TEXT_MGR_VA) as *const usize);
                if msg != 0 && mgr != 0 {
                    let sound: Sound = std::mem::transmute(va(&SOUND_VA));
                    let a: Void0 = std::mem::transmute(va(&MSG_A_VA));
                    let b: Void0 = std::mem::transmute(va(&MSG_B_VA));
                    let text: Text = std::mem::transmute(va(&TEXT_STR_VA));
                    let show: Show = std::mem::transmute(va(&MSG_SHOW_VA));
                    sound(SOUND_UNLOCK, 1);
                    a(msg);
                    b(msg);
                    let s = text(mgr, 1, TRAP_DISARMED);
                    show(msg, s, 0x15, 1, 0, 0xC);
                }
                1
            }
        },
        || 0,
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// Replaces the trap's `call` at 0x59220E. On entry: ECX the screen, the four arguments of 0x584E80 on the
    /// stack, EBP 0x591FA0's frame ([ebp+8] the acting party slot, [ebp-0x2c] the lock record). Either way it
    /// goes on at 0x592213 (clear the trap, end the action).
    #[unsafe(naked)]
    pub extern "C" fn trap_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [ebp-0x2c]",
            "push dword ptr [ebp+8]",
            "push ecx",
            "call {f}",
            "add esp, 12",
            "pop ecx",
            "test eax, eax",
            "jnz 2f",
            "call dword ptr [{fire}]",
            "jmp dword ptr [{after}]",
            "2:",
            "add esp, 16",
            "jmp dword ptr [{after}]",
            f = sym try_disarm,
            fire = sym FIRE_VA,
            after = sym AFTER_FIRE_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // The place the stub jumps to must hold what it expects.
    ctx.patch(AFTER_FIRE, &AFTER_FIRE_OLD, &AFTER_FIRE_OLD)?;
    for (s, a) in [
        (&FIRE_VA, FIRE),
        (&AFTER_FIRE_VA, AFTER_FIRE),
        (&GAME_PTR_VA, GAME_PTR),
        (&SKILL_VA, SKILL_VALUE),
        (&ATTR_VA, ATTR_CUR),
        (&LEARN_VA, LEARN),
        (&RANDOM_VA, RANDOM),
        (&SOUND_VA, SOUND),
        (&MSG_A_VA, MSG_A),
        (&MSG_B_VA, MSG_B),
        (&MSG_SHOW_VA, MSG_SHOW),
        (&TEXT_MGR_VA, TEXT_MGR),
        (&TEXT_STR_VA, TEXT_STR),
    ] {
        s.store(ctx.va(a), Ordering::Relaxed);
    }
    // SAFETY: the stub makes the replaced call with the same registers and stack, or drops its four arguments
    // (as the callee would have); both go on at the next instruction; the trampoline is not used.
    unsafe {
        ctx.hook(
            FIRE_CALL,
            &FIRE_CALL_OLD,
            detours::trap_stub as *const () as usize,
        )?
    };
    bump::install(ctx)?;
    ON.store(true, Ordering::Relaxed);
    ctx.log(
        "trap disarming: before a trapped lock goes off, random(1..Inspection + INT/4) > lock level x 5 disarms it \
         (the temple guardians' scene excepted)",
    );
    Ok(())
}

/// Who rolls at a vault bump: of the party slots that may (in the party and able to pick a lock), the one with the
/// highest inspect value; ties go to the lowest slot. `None`: nobody, the trap goes off as in the game.
pub fn bump_roller(candidates: &[(u32, i32)]) -> Option<u32> {
    candidates
        .iter()
        .fold(None, |best: Option<(u32, i32)>, &(slot, v)| match best {
            Some((_, b)) if b >= v => best,
            _ => Some((slot, v)),
        })
        .map(|(slot, _)| slot)
}

/// The vault bump: 0x573B40 (the third bump into a vault door, from the move handler 0x598350) sets a trapped
/// vault off with the same call as PICK LOCK and clears +6 the same way. No acting character there: the stub
/// picks one with [`bump_roller`] and hands it to [`try_disarm`], so the roll, the message and the learning are
/// PICK LOCK's.
#[cfg(target_arch = "x86")]
mod bump {
    use super::*;

    /// 0x573B40, trapped vault: `call 0x408F17` (cell, tag, 9, -1) at 0x573CFD with ECX the screen, then 0x573D02
    /// `mov ecx, [ebp-0x2c]; mov byte [ecx+6], 0` (the lock record; clear the trap) and the exit.
    const BUMP_CALL: u32 = 0x0057_3CFD;
    const BUMP_CALL_OLD: [u8; 5] = [0xE8, 0x15, 0x52, 0xE9, 0xFF];
    const AFTER_BUMP: u32 = 0x0057_3D02;
    /// Capability gate 0x5F3EC0 (thiscall: character; capability; `ret 4`); 0x13 is PICK LOCK's.
    const GATE: u32 = 0x005F_3EC0;
    const CAP_PICK_LOCK: u32 = 0x13;
    /// Character flags dword +0x18, bit 1 = in the party.
    const R_FLAGS: usize = 0x18;
    const IN_PARTY: u32 = 1 << 1;

    static AFTER_BUMP_VA: AtomicUsize = AtomicUsize::new(0);
    static GATE_VA: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn try_disarm_bump(screen: usize, lock: *mut u8) -> u32 {
        let who = guard::call_or(
            ID,
            || {
                type Get2 = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
                type Gate = unsafe extern "thiscall" fn(usize, u32) -> u32;
                // SAFETY: the live party block; the game's own skill, attribute and gate routines with their
                // conventions.
                unsafe {
                    let party = *(va(&GAME_PTR_VA) as *const usize);
                    if party == 0 {
                        return None;
                    }
                    let skill: Get2 = std::mem::transmute(va(&SKILL_VA));
                    let attr: Get2 = std::mem::transmute(va(&ATTR_VA));
                    let gate: Gate = std::mem::transmute(va(&GATE_VA));
                    let mut cands = Vec::with_capacity(8);
                    for slot in 0..8u32 {
                        let ch = party + slot as usize * CHAR_SIZE;
                        if *((ch + R_FLAGS) as *const u32) & IN_PARTY == 0
                            || gate(ch, CAP_PICK_LOCK) & 0xFF == 0
                        {
                            continue;
                        }
                        cands.push((
                            slot,
                            inspect_value(skill(ch, INSPECTION, 0), attr(ch, INT, 0)),
                        ));
                    }
                    let who = bump_roller(&cands);
                    grim_runtime::log(&format!(
                        "{ID}: vault bump on a trapped lock: roller {who:?} of (slot, inspect) {cands:?}"
                    ));
                    who
                }
            },
            || None,
        );
        match who {
            Some(w) => try_disarm(screen, w, lock),
            None => 0,
        }
    }

    /// Replaces the trap's `call` at 0x573CFD. On entry: ECX the screen, the four arguments of 0x584E80 on the
    /// stack, EBP 0x573B40's frame ([ebp-0x2c] the lock record). Either way it goes on at 0x573D02.
    #[unsafe(naked)]
    extern "C" fn bump_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [ebp-0x2c]",
            "push ecx",
            "call {f}",
            "add esp, 8",
            "pop ecx",
            "test eax, eax",
            "jnz 2f",
            "call dword ptr [{fire}]",
            "jmp dword ptr [{after}]",
            "2:",
            "add esp, 16",
            "jmp dword ptr [{after}]",
            f = sym try_disarm_bump,
            fire = sym FIRE_VA,
            after = sym AFTER_BUMP_VA,
        )
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        // The place the stub jumps to must hold what it expects (the same bytes as after PICK LOCK's call).
        ctx.patch(AFTER_BUMP, &AFTER_FIRE_OLD, &AFTER_FIRE_OLD)?;
        AFTER_BUMP_VA.store(ctx.va(AFTER_BUMP), Ordering::Relaxed);
        GATE_VA.store(ctx.va(GATE), Ordering::Relaxed);
        // SAFETY: as for PICK LOCK's stub: the replaced call is made with the same registers and stack, or its
        // four arguments are dropped as the callee would have; both go on at the next instruction.
        unsafe { ctx.hook(BUMP_CALL, &BUMP_CALL_OLD, bump_stub as *const () as usize)? };
        Ok(())
    }
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_numbers() {
        assert_eq!(inspect_value(20, 15), 23);
        assert!(!disarmed(5, 1));
        assert!(disarmed(6, 1));
        assert!(!disarmed(40, 8));
        assert!(disarmed(41, 8));
        // No skill and a low roll never disarm.
        assert!(!disarmed(0, 1));
    }

    #[test]
    fn bump_roller_picks_best() {
        assert_eq!(bump_roller(&[]), None);
        assert_eq!(bump_roller(&[(0, 5), (2, 40), (3, 12)]), Some(2));
        // Ties go to the lowest slot.
        assert_eq!(bump_roller(&[(1, 30), (4, 30)]), Some(1));
    }

    #[test]
    fn guardian_scene_sets() {
        // The world's trap event sets (docs/re/scene-script.md): only the temple chests' is the scene.
        assert!(is_guardian_scene([61, 1, 50, 62]));
        assert!(!is_guardian_scene([2])); // (110, 55), (2, 96)
        assert!(!is_guardian_scene([76, 117, 89])); // Shrike
        assert!(!is_guardian_scene([117, 76, 89])); // Black Pierre
        assert!(!is_guardian_scene([40])); // level 0
        assert!(!is_guardian_scene([]));
    }
}
