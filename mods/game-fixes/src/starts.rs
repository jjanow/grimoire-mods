//! **Every start's own things in one game** (`all_starts`, 2.107, public issue #1; not a bug: a matter of
//! taste, off by default). Notes: docs/re/starting-locations.md.
//!
//! The five starts (main menu SETTINGS → GAME START: THE SHRINE, WILDERNESS, EERIE WASTES, IMPRISONED, SANCTUARY)
//! are open to every party already. What a party can only have from one start is: THE SHRINE's Owl Figurine and
//! WILDERNESS's Key of the Ancients (kind-20 GETITEM records on the start cells, run once at a new game by
//! 0x5A3E70 through the call at 0x5A4085), the Skull of Hathor-Sogg lying in the Eerie Wastes (an area only that
//! start reaches; LOADITEM at (132, 16) puts it on the floor), and the Sanctuary under Crowl (its village hatch
//! at (38, 10) opens only after a step on (163, 144) inside, records ALTERCGX + CGXTHREAD).
//!
//! With the option on, the call at 0x5A4085 goes through `run`: the game runs its own start records first; then,
//! only when the party's cell still held a start record before that run (a new game, not a reload), the party is
//! given the other starts' GETITEM items and, unless it starts in the Eerie Wastes, the skull, the way GETITEM
//! gives an item (0x5F5770 first free slot, 0x5F58F0, the bar refreshes); each record used is unlinked from its
//! cell as the game unlinks a one-shot record (0x5602F0), so the map, which the save carries, never gives it
//! again. Unless it starts in the Sanctuary, the game's own events of (163, 144) are run (0x584E80, tag 33,
//! kind 9), which opens the hatch exactly as the step would. The other starts' journal entries are not added.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicUsize, Ordering};

/// 0x5A3E70: `call 0x408F17` (the 0x584E80 thunk) at 0x5A4085, the new game's kind-20 run.
const CALL_AT: u32 = 0x005A_4085;
const RUN_THUNK: u32 = 0x0040_8F17;
/// Global holding the game object; its +0xA37F word is the party's cell (y × 180 + x).
const GAME_PTR: u32 = 0x006C_34B0;
const GAME_CELL: usize = 0xA37F;
/// First free party item slot 0x5F5770 (thiscall game; −1 when full) and the store 0x5F58F0 (thiscall game,
/// item id, slot; `ret 8`).
const FREE_SLOT: u32 = 0x005F_5770;
const PUT_ITEM: u32 = 0x005F_58F0;
/// The item bar refreshes GETITEM runs after a store (thiscall on `[screen + 0x1B4]`).
const BAR_A: u32 = 0x0050_8900;
const BAR_B: u32 = 0x0050_88C0;
const SCREEN_BAR: usize = 0x1B4;
/// Screen object + 0x4E9: the world map.
const SCREEN_MAP: usize = 0x4E9;

// ---- map layout (GLOBAL.MAP, the live map object the same) ----
const N: usize = 180;
/// Cells of 12 bytes: +8 area, +0xB special number.
const CELLS: usize = 0x3F9C;
const CELL_SIZE: usize = 12;
const CELL_AREA: usize = 8;
const CELL_SPECIAL: usize = 0xB;
/// Specials: the record at +0x279C + (special + 0x100) × 12; byte +0 bit 0 = a start, +7 its GAME START value.
const SPECIALS: usize = 0x279C;
const START_FLAG: u8 = 1;
/// Per-cell head record (word), then 0x3000 records of 12 bytes.
const HEADS: usize = 0x62E5C;
const RECS: usize = 0x72B7C;
const REC_SIZE: usize = 12;
const RECS_N: usize = 0x3000;
pub const MAP_SIZE: usize = RECS + RECS_N * REC_SIZE;

/// Record bytes: +0 kind, +2 action, word +3 D1, +5 D2, +6 D3, +7 tag (bit 7 one-shot), +8 previous, +10 next.
const KIND_START: u8 = 20;
const KIND_EVENT: u8 = 9;
const KIND_FLOOR_ITEM: u8 = 10;
const TAG_STEP: u8 = 33;
const ACT_GETITEM: u8 = 75;

/// The Eerie Wastes' floor item: LOADITEM (action 16) at (132, 16), shipped as kind 9, D3 36, tag 84 one-shot.
const SKULL_CELL: (usize, usize) = (132, 16);
const SKULL_LOAD: [u8; 8] = [0x09, 0x00, 0x10, 0x00, 0x00, 0x00, 0x24, 0xD4];
/// The Sanctuary's hatch: the step events of (163, 144).
const HATCH_CELL: (usize, usize) = (163, 144);

pub const fn cell(x: usize, y: usize) -> usize {
    y * N + x
}

fn rec(map: &[u8], r: usize) -> &[u8] {
    &map[RECS + r * REC_SIZE..RECS + (r + 1) * REC_SIZE]
}

fn word(b: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([b[at], b[at + 1]])
}

/// The records linked on a cell, in order.
pub fn cell_recs(map: &[u8], c: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut r = word(map, HEADS + c * 2);
    while r > 0 && (r as usize) < RECS_N && out.len() < 500 {
        out.push(r as usize);
        r = word(rec(map, r as usize), 10);
    }
    out
}

fn area(map: &[u8], c: usize) -> u8 {
    map[CELLS + c * CELL_SIZE + CELL_AREA]
}

/// Cells whose special is a start, as 0x58B110 finds them.
pub fn start_cells(map: &[u8]) -> Vec<usize> {
    (0..N * N)
        .filter(|&c| {
            let s = map[CELLS + c * CELL_SIZE + CELL_SPECIAL] as usize;
            s != 0 && map[SPECIALS + (s + 0x100) * REC_SIZE] & START_FLAG != 0
        })
        .collect()
}

/// True when the cell still holds a start record (kind 20, tag 33): the game's start run has not used it.
pub fn fresh(map: &[u8], c: usize) -> bool {
    cell_recs(map, c).into_iter().any(|r| {
        let b = rec(map, r);
        b[0] == KIND_START && b[7] & 0x7F == TAG_STEP
    })
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// (record to unlink, item id) per gift.
    pub gifts: Vec<(usize, u16)>,
    /// Run the Sanctuary hatch's step events.
    pub hatch: bool,
}

/// What a new game starting on cell `party` gets besides its own start.
pub fn plan(map: &[u8], party: usize) -> Plan {
    let mut p = Plan::default();
    for c in start_cells(map) {
        if c == party {
            continue;
        }
        for r in cell_recs(map, c) {
            let b = rec(map, r);
            if b[0] == KIND_START && b[7] & 0x7F == TAG_STEP && b[2] == ACT_GETITEM {
                let id = word(b, 3) as u16;
                if id != 0 {
                    p.gifts.push((r, id));
                }
            }
        }
    }
    let skull = cell(SKULL_CELL.0, SKULL_CELL.1);
    if area(map, skull) != area(map, party) {
        let rs = cell_recs(map, skull);
        if let Some(&load) = rs.iter().find(|&&r| rec(map, r)[..8] == SKULL_LOAD) {
            let tag = rec(map, load)[6];
            if let Some(&item) = rs
                .iter()
                .find(|&&r| rec(map, r)[0] == KIND_FLOOR_ITEM && rec(map, r)[7] & 0x7F == tag)
            {
                let id = word(rec(map, item), 3) as u16;
                if id != 0 {
                    p.gifts.push((load, id));
                }
            }
        }
    }
    let hatch = cell(HATCH_CELL.0, HATCH_CELL.1);
    p.hatch = area(map, hatch) != area(map, party)
        && cell_recs(map, hatch).into_iter().any(|r| {
            let b = rec(map, r);
            b[0] == KIND_EVENT && b[7] & 0x7F == TAG_STEP
        });
    p
}

/// Unlinks record `r` from its cell as 0x5602F0 does (tag cleared, one-shot bit kept).
pub fn unlink(map: &mut [u8], r: usize) {
    let at = RECS + r * REC_SIZE;
    map[at + 7] &= 0x80;
    let prev = word(map, at + 8);
    let next = word(map, at + 10);
    let put = |map: &mut [u8], o: usize, v: i16| map[o..o + 2].copy_from_slice(&v.to_le_bytes());
    if prev < 0 {
        put(map, HEADS + (-(prev as i32)) as usize * 2, next);
    } else {
        put(map, RECS + prev as usize * REC_SIZE + 10, next);
    }
    if next != 0 {
        put(map, RECS + next as usize * REC_SIZE + 8, prev);
    }
}

#[cfg(target_arch = "x86")]
static RUN_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static GAME_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static FREE_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static PUT_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static BAR_A_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static BAR_B_VA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
mod live {
    use super::*;

    type RunFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, u32, u32) -> u32;
    type FreeFn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    type PutFn = unsafe extern "thiscall" fn(*mut u8, u32, i32) -> u32;
    type BarFn = unsafe extern "thiscall" fn(*mut u8);

    unsafe fn map<'a>(screen: *mut u8) -> Option<&'a mut [u8]> {
        // SAFETY: the screen's map pointer; the map object is MAP_SIZE bytes (GLOBAL.MAP as loaded).
        unsafe {
            let m = (screen.add(SCREEN_MAP) as *const usize).read_unaligned();
            (m != 0).then(|| std::slice::from_raw_parts_mut(m as *mut u8, MAP_SIZE))
        }
    }

    unsafe fn party_cell() -> Option<(*mut u8, usize)> {
        // SAFETY: the exe's global and the game object's cell word.
        unsafe {
            let g = *(GAME_VA.load(Ordering::Relaxed) as *const *mut u8);
            if g.is_null() {
                return None;
            }
            let c = (g.add(GAME_CELL) as *const u16).read_unaligned() as usize;
            (c < N * N).then_some((g, c))
        }
    }

    /// Replaces the call at 0x5A4085: the game's run, then the other starts' things on a new game.
    pub unsafe extern "thiscall" fn run(
        screen: *mut u8,
        c: u32,
        tag: u32,
        kind: u32,
        value: u32,
    ) -> u32 {
        // SAFETY: the screen and game objects the game passes and holds.
        let before = guard::call_or(
            ID,
            || unsafe { party_cell().and_then(|(_, pc)| map(screen).map(|m| fresh(m, pc))) },
            || None,
        );
        // SAFETY: the game's own call with its own arguments.
        let r = unsafe {
            let f: RunFn = std::mem::transmute(RUN_VA.load(Ordering::Relaxed));
            f(screen, c, tag, kind, value)
        };
        grim_runtime::log(&format!(
            "{ID}: all starts: start events on cell {c} (a new game's: {})",
            before == Some(true)
        ));
        if before == Some(true) {
            // SAFETY: as above; the game functions are called as GETITEM and the step events call them.
            guard::call_or(ID, || unsafe { extras(screen) }, || ());
        }
        r
    }

    unsafe fn extras(screen: *mut u8) {
        // SAFETY: live objects, read and changed on the game's thread at the game start.
        unsafe {
            let Some((game, pc)) = party_cell() else {
                return;
            };
            let Some(m) = map(screen) else { return };
            let p = plan(m, pc);
            let free: FreeFn = std::mem::transmute(FREE_VA.load(Ordering::Relaxed));
            let put: PutFn = std::mem::transmute(PUT_VA.load(Ordering::Relaxed));
            let mut given = 0;
            for (r, id) in p.gifts {
                let slot = free(game);
                if !(0..100).contains(&slot) {
                    grim_runtime::log(&format!(
                        "{ID}: all starts: no free slot for item {id}, not given"
                    ));
                    continue;
                }
                put(game, id as u32, slot);
                unlink(m, r);
                given += 1;
                grim_runtime::log(&format!(
                    "{ID}: all starts: item {id} given (slot {slot}, record {r} used)"
                ));
            }
            if given > 0 {
                let bar = (screen.add(SCREEN_BAR) as *const *mut u8).read_unaligned();
                if !bar.is_null() {
                    let a: BarFn = std::mem::transmute(BAR_A_VA.load(Ordering::Relaxed));
                    let b: BarFn = std::mem::transmute(BAR_B_VA.load(Ordering::Relaxed));
                    a(bar);
                    b(bar);
                }
            }
            if p.hatch {
                let f: RunFn = std::mem::transmute(RUN_VA.load(Ordering::Relaxed));
                f(
                    screen,
                    cell(HATCH_CELL.0, HATCH_CELL.1) as u32,
                    TAG_STEP as u32,
                    KIND_EVENT as u32,
                    u32::MAX,
                );
                grim_runtime::log(&format!(
                    "{ID}: all starts: the Sanctuary hatch in Crowl (38, 10) opened"
                ));
            }
        }
    }
}

/// The call at 0x5A4085 at the preferred base.
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    RUN_VA.store(ctx.va(RUN_THUNK), Ordering::Relaxed);
    GAME_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    FREE_VA.store(ctx.va(FREE_SLOT), Ordering::Relaxed);
    PUT_VA.store(ctx.va(PUT_ITEM), Ordering::Relaxed);
    BAR_A_VA.store(ctx.va(BAR_A), Ordering::Relaxed);
    BAR_B_VA.store(ctx.va(BAR_B), Ordering::Relaxed);
    ctx.patch(
        CALL_AT,
        &call_bytes(CALL_AT as usize, RUN_THUNK as usize),
        &call_bytes(ctx.va(CALL_AT), live::run as *const () as usize),
    )?;
    ctx.log("all starts: a new game also gets the other starts' items and the Sanctuary's way in");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    let _ = call_bytes(CALL_AT as usize, RUN_THUNK as usize);
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map with records linked on cells, built like GLOBAL.MAP.
    struct M(Vec<u8>, usize);
    impl M {
        fn new() -> Self {
            M(vec![0; MAP_SIZE], 1)
        }
        fn add(&mut self, c: usize, b: [u8; 8]) -> usize {
            let r = self.1;
            self.1 += 1;
            let at = RECS + r * REC_SIZE;
            self.0[at..at + 8].copy_from_slice(&b);
            // append at the cell's end
            let head = word(&self.0, HEADS + c * 2);
            let next_at = |r: usize| RECS + r * REC_SIZE + 10;
            if head == 0 {
                self.0[HEADS + c * 2..HEADS + c * 2 + 2].copy_from_slice(&(r as i16).to_le_bytes());
                self.0[at + 8..at + 10].copy_from_slice(&(-(c as i16)).to_le_bytes());
            } else {
                let mut last = head as usize;
                while word(&self.0, next_at(last)) != 0 {
                    last = word(&self.0, next_at(last)) as usize;
                }
                self.0[next_at(last)..next_at(last) + 2].copy_from_slice(&(r as i16).to_le_bytes());
                self.0[at + 8..at + 10].copy_from_slice(&(last as i16).to_le_bytes());
            }
            r
        }
        fn start(&mut self, x: usize, y: usize, special: u8, area: u8) {
            let c = cell(x, y);
            self.0[CELLS + c * CELL_SIZE + CELL_SPECIAL] = special;
            self.0[CELLS + c * CELL_SIZE + CELL_AREA] = area;
            self.0[SPECIALS + (special as usize + 0x100) * REC_SIZE] = START_FLAG;
        }
        fn area(&mut self, x: usize, y: usize, a: u8) {
            self.0[CELLS + cell(x, y) * CELL_SIZE + CELL_AREA] = a;
        }
    }

    fn shipped() -> M {
        let mut m = M::new();
        m.start(3, 12, 1, 1);
        m.start(1, 17, 9, 2);
        m.start(131, 18, 10, 176);
        m.start(177, 142, 11, 178);
        m.start(155, 145, 12, 181);
        m.area(132, 16, 176);
        m.area(163, 144, 181);
        m.add(cell(3, 12), [20, 0, 66, 50, 0, 0, 0, 0xA1]);
        m.add(cell(3, 12), [20, 0, 75, 0x3C, 2, 0, 0, 0xA1]); // 572
        m.add(cell(1, 17), [20, 0, 66, 50, 0, 0, 0, 0xA1]);
        m.add(cell(1, 17), [20, 0, 75, 0xA2, 2, 0, 0, 0xA1]); // 674
        m.add(cell(131, 18), [20, 0, 66, 0x46, 1, 0, 0, 0xA1]);
        m.add(cell(132, 16), SKULL_LOAD);
        m.add(cell(132, 16), [10, 0, 0, 0xA3, 2, 1, 0, 0x24]); // 675, tag 36
        m.add(cell(132, 16), [9, 0, 1, 0x47, 1, 0, 0, 0xA1]);
        m.add(cell(163, 144), [9, 0, 25, 0x26, 0x0A, 5, 27, 0xA1]);
        m.add(cell(163, 144), [9, 0, 42, 0x27, 0x0A, 1, 0, 0xA1]);
        m
    }

    #[test]
    fn starts_found() {
        let m = shipped();
        assert_eq!(start_cells(&m.0).len(), 5);
        assert!(fresh(&m.0, cell(3, 12)));
        assert!(!fresh(&m.0, cell(132, 16)));
    }

    #[test]
    fn shrine_start_gets_key_skull_hatch() {
        let m = shipped();
        let p = plan(&m.0, cell(3, 12));
        let ids: Vec<u16> = p.gifts.iter().map(|g| g.1).collect();
        assert_eq!(ids, vec![674, 675]);
        assert!(p.hatch);
    }

    #[test]
    fn eerie_and_sanctuary_starts_skip_their_own() {
        let m = shipped();
        let p = plan(&m.0, cell(131, 18));
        assert_eq!(
            p.gifts.iter().map(|g| g.1).collect::<Vec<_>>(),
            vec![572, 674]
        );
        assert!(p.hatch);
        let p = plan(&m.0, cell(155, 145));
        assert_eq!(
            p.gifts.iter().map(|g| g.1).collect::<Vec<_>>(),
            vec![572, 674, 675]
        );
        assert!(!p.hatch);
    }

    #[test]
    fn unlink_makes_it_once() {
        let mut m = shipped();
        let p = plan(&m.0, cell(155, 145));
        for (r, _) in &p.gifts {
            unlink(&mut m.0, *r);
        }
        let again = plan(&m.0, cell(155, 145));
        assert!(again.gifts.is_empty());
        // the other records on those cells stay linked
        assert_eq!(cell_recs(&m.0, cell(3, 12)).len(), 1);
        assert_eq!(cell_recs(&m.0, cell(132, 16)).len(), 2);
        assert!(fresh(&m.0, cell(1, 17)));
    }

    #[test]
    fn unlink_first_and_middle() {
        let mut m = M::new();
        let c = cell(5, 5);
        let a = m.add(c, [9, 0, 1, 0, 0, 0, 0, 0xA1]);
        let b = m.add(c, [9, 0, 2, 0, 0, 0, 0, 0xA1]);
        let d = m.add(c, [9, 0, 3, 0, 0, 0, 0, 0xA1]);
        unlink(&mut m.0, b);
        assert_eq!(cell_recs(&m.0, c), vec![a, d]);
        unlink(&mut m.0, a);
        assert_eq!(cell_recs(&m.0, c), vec![d]);
        assert_eq!(word(rec(&m.0, d), 8), -(c as i16));
    }

    #[test]
    fn call_bytes_shipped() {
        assert_eq!(
            call_bytes(CALL_AT as usize, RUN_THUNK as usize),
            [0xE8, 0x8D, 0x4E, 0xE6, 0xFF]
        );
    }
}
