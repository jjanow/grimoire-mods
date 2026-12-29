//! astral-vision: the Astral Vision skill sees what is hidden (docs/re/skills.md "The astral-vision mod"). In the game
//! it only raises Luma resistance. New behaviour, so the mod is off by default.
//!
//! **Foes** (`unseen_foes`). Before an attack 0x5C4B30 (attacker, target) tests the attacker against the target's
//! Invisibility (round 0 of its loop at [ebp-8]), Blink (round 1) and hiding (round 2) with 0x5F1260, called at
//! 0x5C4C68. For a party member and the first two (what True Seeing helps against), the stub first rolls 1..100
//! against Astral Vision: a success sees through it, otherwise the game's own roll decides. The game reads the
//! result the wrong way round (a pass = "no valid target") unless game-fixes `concealment` turned the jump at
//! 0x5C4C72, so the answer that means "may strike" is taken from that jump.
//!
//! **Illusory walls** (`illusory_walls`). A wall definition with flag 0x40 is drawn see-through while the view's
//! byte +0x11A4 is set, and only 0x5B43B0 sets it, from the party's True Seeing (0x59B160). The wall routine
//! 0x539AA0 reads it twice, for the near and the far side (0x539BFC, 0x539C33), only when that side has the flag.
//! Both reads go to a stub that also says yes when the party sees through this wall. 0x58A070, which lays the
//! clickable spot of the wall ahead, leaves an illusory wall's out under True Seeing (0x58A358); that call too.
//!
//! Each wall has a fixed difficulty 1..100, made from its place on the map, and is seen through when the best
//! Astral Vision among the members who can look (capability 1) reaches it. A roll per step or frame would make
//! walls flicker. Nothing is stored and nothing in the map or the save changes.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicBool, Ordering};

pub const ID: &str = "astral-vision";

pub static MOD: ModDef = ModDef {
    id: "astral-vision",
    about: "The Astral Vision skill sees through Invisibility and Blink in fights, and through illusory walls. In the game it only raises Luma resistance.",
    enabled: false,
    defaults: "# In a fight, a party member's Astral Vision is the chance in percent to see through a foe's\n\
               # Invisibility or Blink and strike it (100 always does). If that fails, the game's own roll follows.\n\
               # Foes that hide are not covered, as with True Seeing.\n\
               unseen_foes = true\n\
               # Illusory walls turn see-through, as under True Seeing. Each wall has its own fixed difficulty from\n\
               # 1 to 100, and the best Astral Vision in the party must reach it (100 sees through all of them).\n\
               illusory_walls = true",
    init,
};

/// Astral Vision (`@SKILLS`).
pub const SKILL: i32 = 7;
/// Cells to a side of the map.
const MAP: i32 = 180;

static FOES: AtomicBool = AtomicBool::new(false);
static WALLS: AtomicBool = AtomicBool::new(false);

/// Astral Vision sees through Invisibility and Blink (for the info texts).
pub fn foes_on() -> bool {
    FOES.load(Ordering::Relaxed)
}

/// Astral Vision sees through illusory walls (for the info texts).
pub fn walls_on() -> bool {
    WALLS.load(Ordering::Relaxed)
}

// ---- the rules, free of game memory ----

/// The wall on side `dir` (0 N, 1 E, 2 S, 3 W) of cell (x, y), the same number from either cell; None off the map.
fn wall(x: i32, y: i32, dir: i32) -> Option<u32> {
    let on_map = |x, y| (0..MAP).contains(&x) && (0..MAP).contains(&y);
    // The south side of the northern cell, or the east side of the western one.
    let (x, y, south) = match dir & 3 {
        0 => (x, y - 1, 1),
        1 => (x, y, 0),
        2 => (x, y, 1),
        _ => (x - 1, y, 0),
    };
    // Walls on the map's own north and west edge have no cell behind them.
    on_map(x, y).then(|| ((y * MAP + x) * 2 + south) as u32)
}

/// A wall's difficulty, 1..100: a fixed scramble of its number.
fn difficulty(wall: u32) -> i32 {
    let mut h = (wall + 1).wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h % 100) as i32 + 1
}

/// Whether the wall routine's step looks ahead (0), left (1) or right (2): the direction it faces on the map.
fn step_dir(facing: i32, step: u8) -> Option<i32> {
    match step {
        0 => Some(facing & 3),
        1 => Some((facing + 3) & 3),
        2 => Some((facing + 1) & 3),
        _ => None,
    }
}

/// The map cell at (side, depth) of the view from (x, y) (docs/re/maze-view.md "Coordinates").
fn view_cell(x: i32, y: i32, facing: i32, side: i32, depth: i32) -> (i32, i32) {
    match facing & 3 {
        0 => (x + side, y - depth),
        1 => (x + depth, y + side),
        2 => (x - side, y + depth),
        _ => (x - depth, y - side),
    }
}

/// The wall between the cell at (side, depth) and the one the step came from, i.e. its side facing back.
fn wall_behind(x: i32, y: i32, facing: i32, side: i32, depth: i32, step: u8) -> Option<u32> {
    let (cx, cy) = view_cell(x, y, facing, side, depth);
    wall(cx, cy, step_dir(facing, step)? + 2)
}

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// `call 0x403CD8` (thunk of 0x5F1260, thiscall on the attacker; attribute, value, bonus; `ret 0xC`).
const CHECK_CALL: u32 = 0x005C_4C68;
const CHECK_OLD: [u8; 5] = [0xE8, 0x6B, 0xF0, 0xE3, 0xFF];
const CHECK: u32 = 0x0040_3CD8;
/// The jump over "not a valid target": `je` (0x74) as shipped, `jne` (0x75) with game-fixes `concealment`.
const RESULT_JUMP: u32 = 0x005C_4C72;
/// `movzx eax, byte [edx+0x11A4]` and `movzx edx, byte [ecx+0x11A4]`; EDX / ECX = the view.
const NEAR_READ: u32 = 0x0053_9BFC;
const NEAR_OLD: [u8; 7] = [0x0F, 0xB6, 0x82, 0xA4, 0x11, 0x00, 0x00];
const FAR_READ: u32 = 0x0053_9C33;
const FAR_OLD: [u8; 7] = [0x0F, 0xB6, 0x91, 0xA4, 0x11, 0x00, 0x00];
/// `call 0x4045ED` (thunk of 0x5BD9E0, thiscall; effect 2, side 0; `ret 8`).
const SPOT_CALL: u32 = 0x0058_A358;
const SPOT_OLD: [u8; 5] = [0xE8, 0x90, 0xA2, 0xE7, 0xFF];
const EFFECT: u32 = 0x0040_45ED;
/// Random 1..n (thiscall, ECX ignored), a skill's value (thiscall: skill, 0), the capability gate (thiscall).
const RANDOM: u32 = 0x0049_6450;
const SKILL_VALUE: u32 = 0x005F_0020;
const GATE: u32 = 0x005F_3EC0;
/// Capability 1: may LOOK (not blind, asleep, unconscious, petrified, paralysed or insane).
const CAN_LOOK: i32 = 1;

/// The `call` at `at` (live) to `to`, padded with `nop` to the length of what it replaces.
fn call<const N: usize>(at: u32, to: u32) -> [u8; N] {
    let mut b = [0x90; N];
    b[0] = 0xE8;
    b[1..5].copy_from_slice(&to.wrapping_sub(at.wrapping_add(5)).to_le_bytes());
    b
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let (foes, walls) = (ctx.bool("unseen_foes"), ctx.bool("illusory_walls"));
    #[cfg(target_arch = "x86")]
    {
        let va = |a: u32| ctx.va(a) as u32;
        let check: [u8; 5] = call(va(CHECK_CALL), stubs::check as *const () as u32);
        let near: [u8; 7] = call(va(NEAR_READ), stubs::near as *const () as u32);
        let far: [u8; 7] = call(va(FAR_READ), stubs::far as *const () as u32);
        let spot: [u8; 5] = call(va(SPOT_CALL), stubs::spot as *const () as u32);
        if foes {
            ctx.patch(CHECK_CALL, &CHECK_OLD, &check)?;
        }
        if walls {
            ctx.patch(NEAR_READ, &NEAR_OLD, &near)?;
            ctx.patch(FAR_READ, &FAR_OLD, &far)?;
            ctx.patch(SPOT_CALL, &SPOT_OLD, &spot)?;
        }
        // Published once every patch is in (an error undoes them all), so the texts never describe what isn't.
        FOES.store(foes, Ordering::Relaxed);
        WALLS.store(walls, Ordering::Relaxed);
    }
    ctx.log(&format!("unseen foes {foes}, illusory walls {walls}"));
    Ok(())
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;
    use grim_runtime::{addr, va};

    /// Replaces the call at 0x5C4C68 (ECX = attacker; stack: return, attribute, value, bonus). EBP = the frame of
    /// 0x5C4B30.
    #[unsafe(naked)]
    pub extern "C" fn check() {
        core::arch::naked_asm!(
            "push ebp",
            "push dword ptr [esp + 16]", // bonus
            "push dword ptr [esp + 16]", // value
            "push dword ptr [esp + 16]", // attribute
            "push ecx",
            "call {f}",
            "add esp, 20",
            "ret 12",
            f = sym sees_foe,
        )
    }

    /// Replaces the read at 0x539BFC (result in EAX; ECX and EDX are loaded anew after it). EBP = the frame of
    /// 0x539AA0.
    #[unsafe(naked)]
    pub extern "C" fn near() {
        core::arch::naked_asm!(
            "push ebp",
            "call {f}",
            "add esp, 4",
            "ret",
            f = sym sees_wall,
        )
    }

    /// Replaces the read at 0x539C33 (result in EDX; EAX and ECX are loaded anew after it).
    #[unsafe(naked)]
    pub extern "C" fn far() {
        core::arch::naked_asm!(
            "push ebp",
            "call {f}",
            "add esp, 4",
            "mov edx, eax",
            "ret",
            f = sym sees_wall,
        )
    }

    /// # Safety
    /// `rec` is a character record.
    unsafe fn skill(rec: usize) -> i32 {
        unsafe {
            let f: extern "thiscall" fn(usize, i32, i32) -> i32 =
                core::mem::transmute(va(SKILL_VALUE));
            f(rec, SKILL, 0)
        }
    }

    fn roll(n: i32) -> i32 {
        // SAFETY: the game's random routine; it ignores ECX.
        unsafe {
            let f: extern "thiscall" fn(usize, i32) -> i32 = core::mem::transmute(va(RANDOM));
            f(0, n)
        }
    }

    fn party() -> usize {
        // SAFETY: the party pointer global.
        unsafe { *(va(addr::PARTY_PTR) as *const u32) as usize }
    }

    extern "C" fn sees_foe(rec: usize, attr: i32, value: i32, bonus: i32, frame: usize) -> i32 {
        let seen = guard::call_or(
            ID,
            // SAFETY: the attacker's record and the loop counter in the caller's frame.
            || unsafe {
                let round = *((frame - 8) as *const i32);
                let monster = *((rec + addr::RECORD_FLAGS) as *const u32) >> 3 & 1 != 0;
                if monster || round > 1 {
                    return false;
                }
                let v = skill(rec);
                v > 0 && roll(100) <= v
            },
            || false,
        );
        // SAFETY: the jump's opcode; the game's own check with the call's arguments.
        unsafe {
            if seen {
                return i32::from(*(va(RESULT_JUMP) as *const u8) == 0x75);
            }
            let f: extern "thiscall" fn(usize, i32, i32, i32) -> i32 =
                core::mem::transmute(va(CHECK));
            f(rec, attr, value, bonus)
        }
    }

    /// The best Astral Vision among the members who can look.
    fn best() -> i32 {
        let party = party();
        if party == 0 {
            return 0;
        }
        (0..8)
            .map(|i| party + i * addr::RECORD_SIZE)
            // SAFETY: the party's eight records; the gate reads only the record. AL holds its answer.
            .filter(|&r| unsafe {
                let gate: extern "thiscall" fn(usize, i32) -> u8 = core::mem::transmute(va(GATE));
                *((r + addr::RECORD_FLAGS) as *const u32) & 2 != 0 && gate(r, CAN_LOOK) != 0
            })
            // SAFETY: a member's record.
            .map(|r| unsafe { skill(r) })
            .max()
            .unwrap_or(0)
    }

    extern "C" fn sees_wall(frame: usize) -> i32 {
        // SAFETY: the frame of 0x539AA0: the view at [ebp-4], the step at [ebp+0xC], the far cell's side and depth
        // at [ebp+0x28] and [ebp+0x2C]. The view's +4 is its camera: map origin +0, +4, facing +0x1C, cell +0x24,
        // +0x2C.
        unsafe {
            let view = *((frame - 4) as *const u32) as usize;
            if *((view + 0x11A4) as *const u8) != 0 {
                return 1;
            }
            let seen = guard::call_or(
                ID,
                || {
                    let cam = *((view + 4) as *const u32) as usize;
                    let at = |o: usize| *((cam + o) as *const i32);
                    let arg = |o: usize| *((frame + o) as *const i32);
                    wall_behind(
                        at(0x24) - at(0),
                        at(0x2C) - at(4),
                        at(0x1C),
                        arg(0x28),
                        arg(0x2C),
                        arg(0xC) as u8,
                    )
                    .is_some_and(|w| best() >= difficulty(w))
                },
                || false,
            );
            i32::from(seen)
        }
    }

    /// Replaces the call at 0x58A358: True Seeing, or the illusory wall ahead of the party is seen through.
    pub extern "thiscall" fn spot(this: usize, effect: i32, side: i32) -> i32 {
        // SAFETY: the game's effect reader with the call's own arguments.
        let on = unsafe {
            let f: extern "thiscall" fn(usize, i32, i32) -> i32 = core::mem::transmute(va(EFFECT));
            f(this, effect, side)
        };
        if on != 0 {
            return on;
        }
        let seen = guard::call_or(
            ID,
            || {
                let p = party();
                // SAFETY: the party's cell (y * 180 + x) and facing.
                let (cell, facing) = unsafe {
                    (
                        i32::from(((p + 0xA37F) as *const u16).read_unaligned()),
                        i32::from(*((p + 0xA37D) as *const u8)),
                    )
                };
                wall(cell % MAP, cell / MAP, facing).is_some_and(|w| best() >= difficulty(w))
            },
            || false,
        );
        i32::from(seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_with_both_parts_on() {
        assert!(!MOD.enabled);
        let t: grim_runtime::toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["unseen_foes"].as_bool(), Some(true));
        assert_eq!(t["illusory_walls"].as_bool(), Some(true));
    }

    #[test]
    fn a_wall_is_the_same_from_both_cells() {
        for (dir, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
            let dir = dir as i32;
            assert_eq!(wall(50, 60, dir), wall(50 + dx, 60 + dy, dir + 2));
            assert!(wall(50, 60, dir).is_some());
        }
        let four: std::collections::HashSet<_> = (0..4).map(|d| wall(50, 60, d)).collect();
        assert_eq!(four.len(), 4);
        assert_eq!(wall(0, 5, 3), None);
        assert_eq!(wall(5, 0, 0), None);
    }

    /// The view's step to a wall gives the same wall as the party's own cell and facing.
    #[test]
    fn the_view_and_the_party_agree_on_the_wall() {
        for f in 0..4 {
            // Ahead of the party: the far cell is (0, 1). Left and right of it: (-1, 0) and (1, 0).
            assert_eq!(wall_behind(50, 60, f, 0, 1, 0), wall(50, 60, f));
            assert_eq!(wall_behind(50, 60, f, -1, 0, 1), wall(50, 60, f + 3));
            assert_eq!(wall_behind(50, 60, f, 1, 0, 2), wall(50, 60, f + 1));
            // Two cells on, and from the far side looking back: still the same wall.
            let (x, y) = view_cell(50, 60, f, 0, 3);
            assert_eq!(
                wall_behind(50, 60, f, 0, 3, 0),
                wall_behind(x, y, f + 2, 0, 1, 0)
            );
        }
        assert_eq!(wall_behind(50, 60, 0, 0, 1, 3), None);
    }

    #[test]
    fn difficulties_run_evenly_from_1_to_100() {
        let mut n = [0u32; 101];
        for w in 0..(MAP * MAP * 2) as u32 {
            n[difficulty(w) as usize] += 1;
        }
        assert_eq!(n[0], 0);
        // 648 each if perfectly even.
        assert!(n[1..].iter().all(|&c| (520..780).contains(&c)), "{n:?}");
    }

    #[test]
    fn calls_reach_their_target_and_fill_the_gap() {
        let b: [u8; 7] = call(0x1000, 0x2000);
        assert_eq!(b, [0xE8, 0xFB, 0x0F, 0, 0, 0x90, 0x90]);
        let b: [u8; 5] = call(0x2000, 0x1000);
        assert_eq!(b, [0xE8, 0xFB, 0xEF, 0xFF, 0xFF]);
    }
}
