//! The mini-map: what the game's own F3 map shows for the party's current area, no more
//! (docs/re/side-panels-data.md §4).
//!
//! - **Cells**: the area's cells of the world grid (`MAP = [S+0x4E9]`, 180 × 180, record 0xC bytes at
//!   `MAP+0x3F9C`, area byte +8), drawn when visited (`G+0x4C1A`) or revealed (`G+0x7B90`), coloured as F3
//!   colours them (0x618760): floor picture (+5) 0 dark, its picture-table flags bit 3 water, bit 4 the other
//!   flat fill, else a light shade if visited and a dim one if only revealed.
//! - **Walls**: F3 draws the four side pictures (+0..+3 = N, E, S, W; rig-checked) as icons; here a side with a
//!   picture is a line inside that edge, with a gap when the picture is a door (picture flag 4).
//! - **Party** marker with its facing, **footnotes** (`G+0xA3B1`) as dots, the title the area's name
//!   (`@CHKPOINTS`, looked up on the game thread) and the explored % as F3 computes it (0x51A5F0, truncated).
//! - **Cost**: the area's cell list is built once per area change (only while the exploring screen is up: `MAP`
//!   hangs off it); `poll` compares the two 4 KB bitsets, the footnotes and the position with its copies (no
//!   allocation unless something changed). Painting fills the shown cells.
//! - **Mouse**: a left click opens the game's own F3 map (game thread, exploring only); the wheel zooms.

use std::sync::Mutex;

use super::{Area, Metrics, View, WM_LBUTTONDOWN, WM_MOUSEWHEEL};
use crate::draw::{Canvas, Text};
use crate::game;

/// The world grid's side.
pub const GRID: usize = 180;
const CELLS: usize = GRID * GRID;
/// A bitset over the grid's cells (bit = cell, `1 << (cell & 7)` in byte `cell >> 3`, 0x613B70).
const BITS: usize = CELLS.div_ceil(8);

/// The map object's pointer in the exploring screen.
const SCREEN_MAP: usize = 0x4E9;
/// The cell records and the picture table in the map object.
const MAP_CELLS: usize = 0x3F9C;
const CELL_SIZE: usize = 0xC;
const CELL_FLOOR: usize = 5;
const CELL_AREA: usize = 8;
const MAP_PICTURES: usize = 0x279C;
const PICTURE_SIZE: usize = 0xC;
/// Picture flags (entry byte +0; rig s62, six entries seen): 1 floor, 2 wall, 4 door (one door picture seen `[?]`
/// whether all doors carry it), 8 water (F3's code), 0x10 `[?]`.
const PIC_DOOR: u8 = 4;

/// Party block: visited and revealed bitsets, position, facing, area, footnotes.
const G_VISITED: usize = 0x4C1A;
const G_REVEALED: usize = 0x7B90;
const G_X: usize = 0xA379;
const G_Y: usize = 0xA37B;
const G_FACING: usize = 0xA37D;
const G_AREA: usize = 0xA387;
const G_NOTES: usize = 0xA3B1;
const NOTES: usize = 1024;
const NOTE_SIZE: usize = 0x13;

const BODY: u32 = 0x3C_2414;
/// Colours. F3 draws on parchment: visited cells a light tint of it (rig: about 0xDBC3AB on 0xD8B49A), walls as
/// black icons, the party as a dark red arrow. The panel draws on the game's parchment too (about 0xDAC8A1, s64):
/// visited cells lighter, only-revealed ones a darker wash, walls in dark ink. Water, the other flat fill and the
/// only-revealed tint are not yet seen on the rig `[?]` (F3: palette fills 0xD and 0xC, remap table 4; the game
/// palette is not read).
pub const C_EMPTY: u32 = 0x5A_4632;
pub const C_WATER: u32 = 0x4A_78A8;
pub const C_OTHER: u32 = 0xA8_5838;
pub const C_VISITED: u32 = 0xF2_E6CA;
pub const C_REVEALED: u32 = 0xBE_A47C;
const C_WALL: u32 = 0x2A_1808;
const C_PARTY: u32 = 0xA0_1808;
const C_NOTE: u32 = 0x20_48B0;

/// Cell sizes: the smallest readable one when fitting the area, the largest a fit may pick, the zoom limits.
pub const MIN_READ: i32 = 8;
pub const MAX_FIT: i32 = 28;
const MIN_CS: i32 = 3;
const MAX_CS: i32 = 48;

/// What F3 fills a cell with (0x618760).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    /// Floor picture 0.
    Empty,
    /// Picture flag bit 3.
    Water,
    /// Picture flag bit 4 (`[?]` what it marks).
    Other,
    Visited,
    Revealed,
}

impl Shade {
    pub fn color(self) -> u32 {
        match self {
            Shade::Empty => C_EMPTY,
            Shade::Water => C_WATER,
            Shade::Other => C_OTHER,
            Shade::Visited => C_VISITED,
            Shade::Revealed => C_REVEALED,
        }
    }
}

/// The fill for a shown cell: floor picture, that picture's flags, visited (else only revealed).
pub fn shade(floor: u8, flags: u8, visited: bool) -> Shade {
    if floor == 0 {
        Shade::Empty
    } else if flags & 8 != 0 {
        Shade::Water
    } else if flags & 0x10 != 0 {
        Shade::Other
    } else if visited {
        Shade::Visited
    } else {
        Shade::Revealed
    }
}

/// A cell of the area (the static part, from the map object).
#[derive(Clone, Copy, Debug)]
struct Cell {
    x: u8,
    y: u8,
    floor: u8,
    flags: u8,
    /// Bit i: side i (0..3, N E S W) has a picture; bits 4..7: that picture is a door.
    walls: u8,
}

impl Cell {
    fn index(&self) -> usize {
        self.y as usize * GRID + self.x as usize
    }
}

fn bit(bits: &[u8], c: usize) -> bool {
    bits[c >> 3] >> (c & 7) & 1 != 0
}

/// Cells (x0, y0)..(x1, y1), end exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bbox {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// The bounding box of the cells for which `shown` is true; None when none is.
pub fn bbox(cells: impl Iterator<Item = (i32, i32)>) -> Option<Bbox> {
    let mut b: Option<Bbox> = None;
    for (x, y) in cells {
        b = Some(match b {
            None => Bbox {
                x0: x,
                y0: y,
                x1: x + 1,
                y1: y + 1,
            },
            Some(b) => Bbox {
                x0: b.x0.min(x),
                y0: b.y0.min(y),
                x1: b.x1.max(x + 1),
                y1: b.y1.max(y + 1),
            },
        });
    }
    b
}

/// Where cells go: cell (cx, cy) is drawn at (ox + cx·cs, oy + cy·cs) in the body's coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lay {
    pub cs: i32,
    pub ox: i32,
    pub oy: i32,
}

/// Fits `b` into `w`×`h` with an integer cell size (between `MIN_READ` and `MAX_FIT`, then `zoom` steps of 2 px,
/// within `MIN_CS..=MAX_CS`): centred when it fits, else centred on the party along that axis without leaving
/// space beyond the box's edges.
pub fn layout(b: Bbox, party: (i32, i32), w: i32, h: i32, zoom: i32) -> Lay {
    let (bw, bh) = ((b.x1 - b.x0).max(1), (b.y1 - b.y0).max(1));
    let fit = (w / bw).min(h / bh).clamp(MIN_READ, MAX_FIT);
    let cs = (fit + 2 * zoom).clamp(MIN_CS, MAX_CS);
    let axis = |lo: i32, hi: i32, p: i32, room: i32| {
        let span = (hi - lo) * cs;
        if span <= room {
            (room - span) / 2 - lo * cs
        } else {
            let o = room / 2 - (p * cs + cs / 2);
            o.clamp(room - hi * cs, -lo * cs)
        }
    };
    Lay {
        cs,
        ox: axis(b.x0, b.x1, party.0, w),
        oy: axis(b.y0, b.y1, party.1, h),
    }
}

/// The explored % as F3 computes it (0x51A5F0, 0x4AF4A0: visited cells with a floor × 100 / cells with a floor,
/// truncated).
pub fn percent(explored: u32, total: u32) -> Option<u32> {
    (total > 0).then(|| explored * 100 / total)
}

/// The area name looked up on the game thread: (area, name).
static NAME: Mutex<Option<(u8, String)>> = Mutex::new(None);
/// Area builds logged (capped).
static BUILD_LOGS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// When the panel was last clicked: a request older than `CLICK_FRESH` (made in a fight or under a modal window,
/// run when exploring resumes) is dropped.
static CLICKED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const CLICK_FRESH: std::time::Duration = std::time::Duration::from_millis(300);

pub struct MapView {
    /// The area whose cells are built, and the map object they came from.
    area: Option<u8>,
    map: usize,
    cells: Vec<Cell>,
    /// Cells of the area (bitset), for the footnotes.
    in_area: Vec<u8>,
    visited: Box<[u8]>,
    revealed: Box<[u8]>,
    notes: Box<[u8]>,
    pos: (u16, u16, u8, u8),
    pct: Option<u32>,
    name: Option<(u8, String)>,
    name_asked: Option<u8>,
    zoom: i32,
}

impl Default for MapView {
    fn default() -> Self {
        Self::new()
    }
}

impl MapView {
    pub fn new() -> MapView {
        MapView {
            area: None,
            map: 0,
            cells: Vec::new(),
            in_area: Vec::new(),
            visited: vec![0; BITS].into_boxed_slice(),
            revealed: vec![0; BITS].into_boxed_slice(),
            notes: vec![0; NOTES * NOTE_SIZE].into_boxed_slice(),
            pos: (0, 0, 0, 0),
            pct: None,
            name: None,
            name_asked: None,
            zoom: 0,
        }
    }

    /// Builds the area's cell list from the map object (exploring screen up).
    fn build(&mut self, map: usize, area: u8) {
        self.cells.clear();
        self.in_area = vec![0; BITS];
        for c in 1..CELLS {
            let rec = map + MAP_CELLS + CELL_SIZE * c;
            // SAFETY: the map object is alive while the exploring screen is published; 0x7E90 records.
            let (a, sides, floor) = unsafe {
                (
                    game::rd::<u8>(rec + CELL_AREA),
                    game::rd::<[u8; 4]>(rec),
                    game::rd::<u8>(rec + CELL_FLOOR),
                )
            };
            if a != area {
                continue;
            }
            let flags = if floor == 0 {
                0
            } else {
                // SAFETY: the picture table (256 entries and more) in the same object.
                unsafe { game::rd::<u8>(map + MAP_PICTURES + PICTURE_SIZE * floor as usize) }
            };
            let walls = sides.iter().enumerate().fold(0u8, |m, (i, &v)| {
                if v == 0 {
                    return m;
                }
                // SAFETY: as above.
                let f: u8 = unsafe { game::rd(map + MAP_PICTURES + PICTURE_SIZE * v as usize) };
                m | 1 << i | if f & PIC_DOOR != 0 { 0x10 << i } else { 0 }
            });
            self.in_area[c >> 3] |= 1 << (c & 7);
            self.cells.push(Cell {
                x: (c % GRID) as u8,
                y: (c / GRID) as u8,
                floor,
                flags,
                walls,
            });
        }
        self.area = Some(area);
        self.map = map;
        self.update_pct();
        if BUILD_LOGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 10 {
            let walls = self.cells.iter().filter(|c| c.walls != 0).count();
            grim_runtime::log(&format!(
                "{}: map area {area}: {} cells, {walls} with side pictures, {}% explored",
                crate::ID,
                self.cells.len(),
                self.pct.unwrap_or(0)
            ));
        }
    }

    fn update_pct(&mut self) {
        let (mut e, mut t) = (0, 0);
        for c in self.cells.iter().filter(|c| c.floor != 0) {
            t += 1;
            if bit(&self.visited, c.index()) {
                e += 1;
            }
        }
        self.pct = percent(e, t);
    }

    fn shown(&self, c: &Cell) -> bool {
        let i = c.index();
        bit(&self.visited, i) || bit(&self.revealed, i)
    }
}

/// Copies `n` bytes at `addr` into `keep` if they differ; true when they did.
///
/// # Safety
/// `addr` readable for `keep.len()` bytes.
unsafe fn sync(keep: &mut [u8], addr: usize) -> bool {
    // SAFETY: the caller's.
    let now = unsafe { std::slice::from_raw_parts(addr as *const u8, keep.len()) };
    if now == keep {
        return false;
    }
    keep.copy_from_slice(now);
    true
}

impl View for MapView {
    fn title(&self) -> String {
        let name = match &self.name {
            Some((a, n)) if Some(*a) == self.area && !n.is_empty() => n.as_str(),
            _ => "MAP",
        };
        match self.pct {
            Some(p) => format!("{name}  {p}%"),
            None => name.to_string(),
        }
    }

    fn surface(&self) -> crate::skin::Surface {
        crate::skin::Surface::Parchment
    }

    fn poll(&mut self) -> bool {
        let Some(g) = game::party_block() else {
            return false;
        };
        let mut changed = false;
        // SAFETY: the party block is allocated once and never moved; fixed offsets inside it.
        unsafe {
            let area: u8 = game::rd(g + G_AREA);
            if let Some(s) = game::screen() {
                let map: usize = game::rd(s + SCREEN_MAP);
                if map != 0 && (self.area != Some(area) || self.map != map) {
                    self.build(map, area);
                    changed = true;
                }
            }
            let pos = (
                game::rd::<u16>(g + G_X),
                game::rd::<u16>(g + G_Y),
                game::rd::<u8>(g + G_FACING),
                area,
            );
            if pos != self.pos {
                self.pos = pos;
                changed = true;
            }
            let v = sync(&mut self.visited, g + G_VISITED);
            let r = sync(&mut self.revealed, g + G_REVEALED);
            if v {
                self.update_pct();
            }
            changed |= v || r;
            changed |= sync(&mut self.notes, g + G_NOTES);
        }
        if let Some(a) = self.area
            && self.name.as_ref().map(|n| n.0) != Some(a)
        {
            if let Ok(n) = NAME.try_lock()
                && let Some((na, s)) = n.as_ref()
                && *na == a
            {
                self.name = Some((a, s.clone()));
                changed = true;
            } else if self.name_asked != Some(a) {
                self.name_asked = Some(a);
                game::request(game::Request::AreaName(a));
            }
        }
        changed
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        if self.area.is_none() || self.cells.is_empty() {
            c.text(&[Text::new(a.x, a.y, m.body, BODY, "No map here yet.").width(a.w)]);
            return;
        }
        let party = (i32::from(self.pos.0), i32::from(self.pos.1));
        let b = bbox(
            self.cells
                .iter()
                .filter(|c| self.shown(c))
                .map(|c| (i32::from(c.x), i32::from(c.y))),
        )
        .unwrap_or(Bbox {
            x0: party.0,
            y0: party.1,
            x1: party.0 + 1,
            y1: party.1 + 1,
        });
        let l = layout(b, party, a.w, a.h, self.zoom);
        let cs = l.cs;
        let gap = i32::from(cs >= 6);
        let wall = (cs / 8).max(1);
        // Clip to the body: draw only cells that lie wholly or partly inside.
        let inside = |px: i32, py: i32| px + cs > 0 && py + cs > 0 && px < a.w && py < a.h;
        // Straight into the panel's canvas, clipped to the body.
        let mut body = Clip { c, a };
        for cell in self.cells.iter() {
            let i = cell.index();
            let vis = bit(&self.visited, i);
            if !vis && !bit(&self.revealed, i) {
                continue;
            }
            let (px, py) = (l.ox + i32::from(cell.x) * cs, l.oy + i32::from(cell.y) * cs);
            if !inside(px, py) {
                continue;
            }
            let col = shade(cell.floor, cell.flags, vis).color();
            // Walls inside the cell's fill, so a wall on the area's outside edge still shows on the dark panel.
            let (fx, fy, fs) = (px + gap, py + gap, cs - 2 * gap);
            body.fill(fx, fy, fs, fs, col);
            for side in 0..4 {
                if cell.walls & 1 << side != 0 {
                    edge(
                        &mut body,
                        (fx, fy, fs),
                        wall,
                        side,
                        cell.walls & 0x10 << side != 0,
                    );
                }
            }
        }
        // Footnotes in the shown area and inside the box (as 0x6192F0).
        let dot = (cs / 3).max(2);
        for n in self.notes.as_chunks::<NOTE_SIZE>().0 {
            let (x, y) = (i32::from(n[0]), i32::from(n[1]));
            if (x, y) == (0, 0) || x < b.x0 || x >= b.x1 || y < b.y0 || y >= b.y1 {
                continue;
            }
            if !bit(&self.in_area, y as usize * GRID + x as usize) {
                continue;
            }
            let (px, py) = (l.ox + x * cs, l.oy + y * cs);
            body.fill(px + cs - dot - gap, py + gap, dot, dot, C_NOTE);
        }
        // Not over another area's cells (area changed while the screen was down).
        if Some(self.pos.3) == self.area {
            let (px, py) = (l.ox + party.0 * cs, l.oy + party.1 * cs);
            arrow(&mut body, px, py, cs, self.pos.2);
        }
    }

    fn mouse(&mut self, msg: u32, wp: usize, _x: i32, _y: i32, _a: Area) -> bool {
        match msg {
            WM_LBUTTONDOWN => {
                *CLICKED.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(std::time::Instant::now());
                game::request(game::Request::Map);
                false
            }
            WM_MOUSEWHEEL => {
                let d = (wp >> 16) as u16 as i16;
                let z = (self.zoom + i32::from(d.signum())).clamp(-4, 10);
                let ch = z != self.zoom;
                self.zoom = z;
                ch
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        let zoom = self.zoom;
        *self = MapView::new();
        self.zoom = zoom;
    }
}

/// Fills in body coordinates, clipped to the body's area.
struct Clip<'a> {
    c: &'a mut Canvas,
    a: Area,
}

impl Clip<'_> {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, col: u32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.a.w), (y + h).min(self.a.h));
        if x1 > x0 && y1 > y0 {
            self.c
                .fill(self.a.x + x0, self.a.y + y0, x1 - x0, y1 - y0, col);
        }
    }
}

/// A wall (or a door: the wall with a gap in its middle third) on side `side` (0 N, 1 E, 2 S, 3 W) of the cell
/// fill (x, y, size), `t` thick.
fn edge(c: &mut Clip, (x, y, s): (i32, i32, i32), t: i32, side: u8, door: bool) {
    let (ex, ey, horiz) = match side {
        0 => (x, y, true),
        1 => (x + s - t, y, false),
        2 => (x, y + s - t, true),
        _ => (x, y, false),
    };
    let runs: &[(i32, i32)] = if door {
        &[(0, s / 3), (s - s / 3, s / 3)]
    } else {
        &[(0, s)]
    };
    for &(o, n) in runs {
        if horiz {
            c.fill(ex + o, ey, n, t, C_WALL);
        } else {
            c.fill(ex, ey + o, t, n, C_WALL);
        }
    }
}

/// The party's marker: a triangle in the cell at (x, y) pointing to `facing` (0 N, 1 E, 2 S, 3 W).
fn arrow(c: &mut Clip, x: i32, y: i32, cs: i32, facing: u8) {
    let pad = (cs / 4).max(1);
    let len = cs - 2 * pad;
    if len <= 0 {
        return;
    }
    for i in 0..len {
        // Half-width grows from the tip (i = 0) to the base.
        let hw = (i * len / 2) / len.max(1);
        let (a, b) = (len / 2 - hw, 2 * hw + 1);
        match facing & 3 {
            0 => c.fill(x + pad + a, y + pad + i, b, 1, C_PARTY),
            2 => c.fill(x + pad + a, y + pad + len - 1 - i, b, 1, C_PARTY),
            1 => c.fill(x + pad + len - 1 - i, y + pad + a, 1, b, C_PARTY),
            _ => c.fill(x + pad + i, y + pad + a, 1, b, C_PARTY),
        }
    }
}

/// Game thread: looks up the area's name (`@CHKPOINTS`) for the panel.
#[cfg(target_arch = "x86")]
pub fn look_up_name(area: u8) {
    /// Text manager (global pointer) and its raw lookup (thiscall: manager, group, id, GString*; `ret 0xC`);
    /// group 0xC is `@CHKPOINTS`; GString construct and destroy (thiscall), as notebook uses them.
    const TEXT_MGR: u32 = 0x006C_34A8;
    const TEXT_GET: u32 = 0x0060_E980;
    const TEXT_AREAS: u32 = 0xC;
    const GS_NEW: u32 = 0x004F_A340;
    const GS_DROP: u32 = 0x0041_2A40;
    // SAFETY: a global of the exe; the game's GString constructor, text lookup and destructor on 32 bytes of our
    // stack, on the game's thread (as notebook calls them).
    let name = unsafe {
        let mgr: usize = game::rd(grim_runtime::va(TEXT_MGR));
        if mgr == 0 || area == 0 {
            String::new()
        } else {
            type GsFn = unsafe extern "thiscall" fn(usize);
            type TextFn = unsafe extern "thiscall" fn(usize, u32, u32, usize);
            let new: GsFn = std::mem::transmute(grim_runtime::va(GS_NEW));
            let get: TextFn = std::mem::transmute(grim_runtime::va(TEXT_GET));
            let drop: GsFn = std::mem::transmute(grim_runtime::va(GS_DROP));
            let mut g = [0u32; 8];
            let p = g.as_mut_ptr() as usize;
            new(p);
            get(mgr, TEXT_AREAS, u32::from(area), p);
            let buf = g[1] as usize;
            let len = (g[3] as usize).min(80);
            let out = if buf == 0 {
                String::new()
            } else {
                std::slice::from_raw_parts(buf as *const u8, len)
                    .iter()
                    .map(|&b| char::from(b))
                    .filter(|c| !c.is_control())
                    .collect::<String>()
            };
            drop(p);
            out
        }
    };
    *NAME.lock().unwrap_or_else(|e| e.into_inner()) = Some((area, name.trim().to_string()));
}

/// Game thread, after an exploring pass of `s`: opens F3's map for the party's area, as the F3 key does
/// (0x5A3900 key 0x3D: thiscall 0x58E360(S, area 0), `ret 4`), only while exploring and out of a fight.
#[cfg(target_arch = "x86")]
pub fn open_map(s: usize) {
    const OPEN_MAP: u32 = 0x0058_E360;
    let fresh = CLICKED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some_and(|t| t.elapsed() < CLICK_FRESH);
    if !fresh {
        return;
    }
    type OpenFn = unsafe extern "thiscall" fn(usize, u32);
    // SAFETY: on the game thread inside a pass of the live screen `s`; the same call F3 makes from that pass.
    unsafe {
        if game::rd::<u8>(s + grim_runtime::addr::EXPLORE_READY) != 1 {
            return;
        }
        let Some(g) = game::party_block() else {
            return;
        };
        if game::rd::<u16>(g + 0x4C10) != 0 {
            return;
        }
        let f: OpenFn = std::mem::transmute(grim_runtime::va(OPEN_MAP));
        f(s, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shades_follow_f3() {
        assert_eq!(shade(0, 0xFF, true), Shade::Empty);
        assert_eq!(shade(3, 8, false), Shade::Water);
        assert_eq!(shade(3, 0x18, true), Shade::Water);
        assert_eq!(shade(3, 0x10, true), Shade::Other);
        assert_eq!(shade(3, 0, true), Shade::Visited);
        assert_eq!(shade(3, 0x7, false), Shade::Revealed);
        assert_ne!(Shade::Visited.color(), Shade::Revealed.color());
    }

    #[test]
    fn bounding_box() {
        assert_eq!(bbox(std::iter::empty()), None);
        let b = bbox([(5, 7), (9, 3), (6, 6)].into_iter()).unwrap();
        assert_eq!(
            b,
            Bbox {
                x0: 5,
                y0: 3,
                x1: 10,
                y1: 8
            }
        );
    }

    #[test]
    fn small_area_is_centred_and_capped() {
        let b = Bbox {
            x0: 10,
            y0: 20,
            x1: 14,
            y1: 22,
        };
        let l = layout(b, (11, 21), 700, 500, 0);
        assert_eq!(l.cs, MAX_FIT);
        // Box centred: its left edge at (700 - 4·cs) / 2.
        assert_eq!(l.ox + 10 * l.cs, (700 - 4 * l.cs) / 2);
        assert_eq!(l.oy + 20 * l.cs, (500 - 2 * l.cs) / 2);
    }

    #[test]
    fn fit_picks_integer_size() {
        let b = Bbox {
            x0: 0,
            y0: 0,
            x1: 50,
            y1: 30,
        };
        let l = layout(b, (3, 3), 700, 500, 0);
        assert_eq!(l.cs, 14);
        assert!(50 * l.cs <= 700 && 30 * l.cs <= 500);
    }

    #[test]
    fn big_area_centres_on_party_within_edges() {
        let b = Bbox {
            x0: 0,
            y0: 0,
            x1: 180,
            y1: 180,
        };
        let l = layout(b, (90, 90), 700, 500, 0);
        assert_eq!(l.cs, MIN_READ);
        // Party cell's centre at the body's centre.
        assert_eq!(l.ox + 90 * 8 + 4, 350);
        assert_eq!(l.oy + 90 * 8 + 4, 250);
        // Near the edge: clamped, no space left of the box.
        let l = layout(b, (1, 179), 700, 500, 0);
        assert_eq!(l.ox, 0);
        assert_eq!(l.oy + 180 * 8, 500);
    }

    #[test]
    fn zoom_is_bounded() {
        let b = Bbox {
            x0: 0,
            y0: 0,
            x1: 4,
            y1: 4,
        };
        assert_eq!(layout(b, (0, 0), 700, 500, 100).cs, MAX_CS);
        assert_eq!(layout(b, (0, 0), 700, 500, -100).cs, MIN_CS);
    }

    #[test]
    fn percent_truncates() {
        assert_eq!(percent(0, 0), None);
        assert_eq!(percent(2, 3), Some(66));
        assert_eq!(percent(3, 3), Some(100));
    }

    #[test]
    fn arrow_stays_in_cell() {
        for f in 0..4 {
            let mut c = Canvas::new(20, 20, 0);
            let a = Area {
                x: 0,
                y: 0,
                w: 20,
                h: 20,
            };
            arrow(&mut Clip { c: &mut c, a }, 4, 4, 12, f);
            for y in 0..20 {
                for x in 0..20 {
                    if c.px[(y * 20 + x) as usize] != 0 {
                        assert!((4..16).contains(&x) && (4..16).contains(&y));
                    }
                }
            }
        }
    }

    #[test]
    fn door_leaves_a_gap() {
        let a = Area {
            x: 0,
            y: 0,
            w: 12,
            h: 12,
        };
        let mut c = Canvas::new(12, 12, 0);
        edge(&mut Clip { c: &mut c, a }, (0, 0, 12), 1, 0, true);
        assert_eq!(c.px[0], C_WALL);
        assert_eq!(c.px[6], 0);
        assert_eq!(c.px[11], C_WALL);
        let mut c = Canvas::new(12, 12, 0);
        edge(&mut Clip { c: &mut c, a }, (0, 0, 12), 1, 1, false);
        assert!((0..12).all(|y| c.px[y * 12 + 11] == C_WALL));
    }
}
