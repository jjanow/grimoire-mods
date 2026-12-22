//! **Stepping onto a cell outside every area crashes the game** (docs/re/crashes.md). Each map cell carries its
//! area (checkpoint, cell byte at map +0x3FA4 + 12·cell); the area table (8 bytes per area at map +0x1FA4)
//! gives the area's sky, atmospherics, music, lighting and view borders. A few cells the party can walk or fall
//! into have area 0, and area 0 has no entry: its 8 bytes are the map file's "MAPGRIM\0" header. Entering such a
//! cell, the area change 0x585310 takes atmospherics 0x41 and music 0x50 from those letters (8 atmospherics and
//! 42 songs exist): an access violation in the atmospherics (rig s44, Skulheim pier) or "Failed To Load And Play
//! MIDI" (rig s44, Tower of Knossos pit). The places found (static scan of `GLOBAL.MAP`, s44, s121):
//! - Skulheim, the pier (0, 62): north and south lie water cells of area 0;
//! - Alien Barracks: when the bridge is lowered, the event at (51, 82) turns the north wall of (51, 81) from
//!   a blocking picture (0xC9) into an open one (0xB7, the broken glass); beyond it (51, 80) is a pit of area 0;
//! - Tower of Knossos (52, 119): pits of area 0 north and south; Mystic Forge of the Owl (15, 176): a pit of
//!   area 0 to the north;
//! - Shelach (101, 62): once a save has been loaded, a pit of area 0 to the west (the wall there is gone after the
//!   rebuild 0x5701B0; found and run s121; most likely the spot of a player's report).
//!
//! `missing_area_cells` (a crash, so on by default): after the game has moved the party onto a new cell
//! (0x585020, which also runs for teleports), a cell with area 0 is given the area the party came from, in the
//! live map, before anything reads it. The step then goes on as in any cell of that area: a pit is a fall
//! ("YOU PLUNGED TO YOUR DEATH"), water is water. The change lasts until the map is
//! loaded again (saves hold event records, not cells); it touches only cells the party enters.
//!
//! **Leaving the Tabernacle of Music forwards crashed the game** (B20; docs/re/crashes.md). The view's cell
//! walk 0x5386A0 marks each cell it visits in a 25 × 14 grid at view +0x1017 + 25·depth + side, side −12..11,
//! but tests only the upper bounds (side < 12, depth ≤ 12). Stepping forwards onto the exit (1, 90), the view
//! looks west through the open doorway at the map edge, where the cells have no walls, and the walk runs
//! sideways far past −12: its marks (byte 1) land below the grid, in the view's rain drops (+0xB58) and
//! whatever else lies there. With drops still falling from the Raven Wildes' rain, the next rain draw 0x5373D0
//! reads its pixel row from a damaged drop: an access violation at 0x53748C. Walking out backwards faces east,
//! into the building, so it never happened that way. Always on: the walk skips a cell with side below −12, as
//! it skips one above 11 (nothing out there is drawn; the grid has no room for it).

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicU32, AtomicUsize};

/// 0x585020 (thiscall: the screen; no stack arguments; `ret`): the party's new position, cell and area after a
/// move or teleport. `push ebp; mov ebp, esp; push ecx; mov dword ptr [ebp-4], 0xCCCCCCCC`.
const NEW_CELL: u32 = 0x0058_5020;
const NEW_CELL_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];

/// Screen +0x4E9: the map object. Map +0x3FA4 + 12 × cell: the cell's area.
const SCREEN_MAP: usize = 0x4E9;
const MAP_CELL_AREA: usize = 0x3FA4;
const CELL_SIZE: usize = 12;
const CELLS: i32 = 180 * 180;
/// Game object (at [0x6C34B0]): +0xA379/+0xA37B x, y; +0xA37F the cell; +0xA387 the area of the cell;
/// +0xA377 the area the last area change set up (0x585310).
const POS_X: usize = 0xA379;
const POS_Y: usize = 0xA37B;
const CUR_CELL: usize = 0xA37F;
const CUR_AREA: usize = 0xA387;
const SET_AREA: usize = 0xA377;

/// 0x5386A0 (thiscall: the view; six stack arguments: side, depth, left, right, the side it came from, clear
/// the grid; `ret 0x18`): the view's cell walk. `push ebp; mov ebp, esp; sub esp, 0x30`.
const VIEW_WALK: u32 = 0x0053_86A0;
const VIEW_WALK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x30];
/// The grid's sides: −12..11 (the game tests only the upper end).
const SIDE_MIN: i32 = -12;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static TRAMP: AtomicUsize = AtomicUsize::new(0);
static WALK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static WALK_LOGGED: AtomicU32 = AtomicU32::new(0);

/// Whether the view walk may visit the cell at `side` (the upper end the game tests itself).
fn walk_in_grid(side: i32) -> bool {
    side >= SIDE_MIN
}

/// The area to give a cell of area 0: the one the party stood in (`before`, game +0xA387 before the move),
/// else the one the last area change set up; none if both are 0 (or that field holds no area).
fn area_for_gap(before: u8, set_up: u16) -> Option<u8> {
    if before != 0 {
        Some(before)
    } else if (1..=0xFF).contains(&set_up) {
        Some(set_up as u8)
    } else {
        None
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    use grim_runtime::guard;

    type NewCellFn = unsafe extern "thiscall" fn(*mut u8);

    fn game() -> *mut u8 {
        let p = GAME_VA.load(Ordering::Relaxed);
        if p == 0 {
            return std::ptr::null_mut();
        }
        // SAFETY: the address of the exe's game-object global, set at install.
        unsafe { (p as *const *mut u8).read_unaligned() }
    }

    fn area_now() -> u8 {
        let g = game();
        if g.is_null() {
            return 0;
        }
        // SAFETY: the game object is live while the exploring screen moves the party.
        unsafe { g.add(CUR_AREA).read() }
    }

    fn fill_gap(screen: *mut u8, before: u8) {
        let g = game();
        if g.is_null() || screen.is_null() {
            return;
        }
        // SAFETY: the game object and the screen's map, as 0x585020 has just used them.
        unsafe {
            let cell = (g.add(CUR_CELL) as *const i16).read_unaligned() as i32;
            if !(0..CELLS).contains(&cell) {
                return;
            }
            let map = (screen.add(SCREEN_MAP) as *const *mut u8).read_unaligned();
            if map.is_null() {
                return;
            }
            let at = map.add(MAP_CELL_AREA + cell as usize * CELL_SIZE);
            if at.read() != 0 {
                return;
            }
            let set_up = (g.add(SET_AREA) as *const u16).read_unaligned();
            let Some(area) = area_for_gap(before, set_up) else {
                return;
            };
            at.write(area);
            g.add(CUR_AREA).write(area);
            if LOGGED.fetch_add(1, Ordering::Relaxed) < 20 {
                let x = (g.add(POS_X) as *const i16).read_unaligned();
                let y = (g.add(POS_Y) as *const i16).read_unaligned();
                grim_runtime::log(&format!(
                    "{ID}: cell ({x}, {y}) belongs to no area; given area {area}, where the party came from"
                ));
            }
        }
    }

    /// 0x585020: remember the area the party stands in, run the game's routine, then fill an area-0 cell.
    pub extern "thiscall" fn new_cell(screen: *mut u8) {
        let before = guard::call_or(ID, area_now, || 0);
        let f = TRAMP.load(Ordering::Relaxed);
        // SAFETY: the trampoline of 0x585020, stored at install, with the game's own argument.
        unsafe { std::mem::transmute::<usize, NewCellFn>(f)(screen) };
        guard::call_or(ID, || fill_gap(screen, before), || ());
    }

    type WalkFn = unsafe extern "thiscall" fn(*mut u8, i32, i32, i32, i32, u32, u32);

    /// 0x5386A0: a cell left of the grid is skipped, as the game skips one right of it.
    pub extern "thiscall" fn view_walk(
        view: *mut u8,
        side: i32,
        depth: i32,
        left: i32,
        right: i32,
        from: u32,
        clear: u32,
    ) {
        if !walk_in_grid(side) {
            if WALK_LOGGED.fetch_add(1, Ordering::Relaxed) < 5 {
                grim_runtime::log(&format!(
                    "{ID}: view walk stopped at side {side}, depth {depth} (outside its grid; the game wrote there)"
                ));
            }
            return;
        }
        let f = WALK_TRAMP.load(Ordering::Relaxed);
        // SAFETY: the trampoline of 0x5386A0, stored at install, with the game's own arguments.
        unsafe {
            std::mem::transmute::<usize, WalkFn>(f)(view, side, depth, left, right, from, clear)
        };
    }
}

/// The view walk's missing lower bound (always on).
#[cfg(target_arch = "x86")]
pub fn install_view_walk(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detour is thiscall with the same six stack arguments as 0x5386A0 (callee pops 0x18), and calls
    // the trampoline, which is stored before the game runs.
    unsafe {
        let t = ctx.hook(
            VIEW_WALK,
            &VIEW_WALK_PROLOGUE,
            detours::view_walk as *const () as usize,
        )?;
        WALK_TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log("the view's cell walk keeps inside its grid (leaving the Tabernacle of Music forwards no longer crashes)");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_view_walk(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    // SAFETY: the detour is thiscall with no stack arguments, as 0x585020, and calls the trampoline, which is
    // stored before the game runs.
    unsafe {
        let t = ctx.hook(
            NEW_CELL,
            &NEW_CELL_PROLOGUE,
            detours::new_cell as *const () as usize,
        )?;
        TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log("a cell that belongs to no area takes the area the party came from (no crash on entering it)");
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
    fn gap_takes_the_area_left() {
        assert_eq!(area_for_gap(71, 71), Some(71));
        assert_eq!(area_for_gap(116, 0xFFFF), Some(116));
        assert_eq!(area_for_gap(0, 93), Some(93));
        assert_eq!(area_for_gap(0, 0), None);
        assert_eq!(area_for_gap(0, 0xFFFF), None);
        assert_eq!(area_for_gap(0, 300), None);
    }

    #[test]
    fn view_walk_bounds() {
        assert!(walk_in_grid(0));
        assert!(walk_in_grid(-12));
        assert!(walk_in_grid(11));
        assert!(!walk_in_grid(-13));
        assert!(!walk_in_grid(-185));
        // push ebp (1), mov ebp, esp (2), sub esp, imm8 (3)
        assert_eq!(VIEW_WALK_PROLOGUE.len(), 1 + 2 + 3);
    }

    #[test]
    fn hook_states_whole_instructions() {
        // push ebp (1), mov ebp, esp (2), push ecx (1), mov dword ptr [ebp-4], imm32 (7)
        assert_eq!(NEW_CELL_PROLOGUE.len(), 1 + 2 + 1 + 7);
        assert_eq!(NEW_CELL_PROLOGUE[4..7], [0xC7, 0x45, 0xFC]);
    }
}
