//! The mini-map: what the game's own F3 map shows for the party's current area, no more
//! (docs/re/side-panels-data.md section 4).
//!
//! - **Cells**: the area's cells of the world grid (`MAP = [S+0x4E9]`, 180 × 180, record 0xC bytes at
//!   `MAP+0x3F9C`, area byte +8), drawn when visited (`G+0x4C1A`) or revealed (`G+0x7B90`), coloured as F3
//!   colours them (0x618760): floor picture (+5) 0 dark, its picture-table flags bit 3 water, bit 4 the other
//!   flat fill, else a light shade if visited and a dim one if only revealed.
//! - **Icons**: F3's own (0x618760): each of the cell's seven pictures (+0..+3 the sides N, E, S, W, +4..+6 the
//!   rest) as its MAPPAK mask in black, the cell's marker (+0xB) in red; then the overlay F3 builds (0x51ABB0):
//!   the party's arrow, the F7 breadcrumbs, the route while the party walks it (EXIT & WALK, F8), each a MCGPAK
//!   picture; then the **footnotes** (`G+0xA3B1`) as their picture and their text (0x6192F0). Scaled from 16 px to
//!   the panel's cell size (art.rs reads the icons). Without the art: lines for walls and doors, a triangle.
//! - The title is the area's name (`@CHKPOINTS`, looked up on the game thread) and the explored % as F3 computes
//!   it (0x51A5F0, truncated).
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
/// The cell's marker: an icon from picture-table entry 0x100 + v (0x618760).
const CELL_MARK: usize = 0xB;
/// Picture-table entry byte: its MAPPAK icon (a side picture draws icon + side).
const PIC_ICON: usize = 0xA;
/// No icon in [`Cell::icons`].
const NONE: u8 = 0xFF;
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
/// F7's breadcrumbs, one record of 0x14 bytes per area: x, y, set (the area, 0 = none), facing (dwords; 0x5A30B0
/// writes, F8 0x5A3450 walks back to it, F3 draws MCGPAK 0x11 there, 0x51AAF0).
const G_CRUMBS: usize = 0x8D89;
const CRUMB_SIZE: usize = 0x14;

/// Exploring screen: the walk along a route (EXIT & WALK, F8) is on while this dword is non-zero; the route's
/// cells (a vector of words, begin and end at +0 and +4; the destination first, the next step last) hang off the
/// pointer at +0x2B5 (0x51DB20 copies F3's route in, 0x5A3450 F8's; 0x5A2550 walks it, 0x5A24F0 empties it).
const S_WALKING: usize = 0x30E;
const S_ROUTE: usize = 0x2B5;

/// The game's colour table (a vector of palette indices, 0x4E1610) and its remap tables (256 bytes each,
/// 0x4E41A0); colour numbers and remaps F3 uses.
const COLOURS: u32 = 0x006C_3A64;
const REMAPS: u32 = 0x006C_3A04;
const COL_INK: usize = 0;
const COL_MARK: usize = 3;
const COL_OUTLINE: usize = 6;
const COL_OTHER: usize = 0xC;
const COL_WATER: usize = 0xD;
const REMAP_VISITED: usize = 0x13;
const REMAP_REVEALED: usize = 4;

/// MCGPAK pictures F3's overlay uses (0x51ABB0): the party's arrow (+ facing), a route step into a cell (+ the
/// direction moved, N E S W), the route's end, the breadcrumbs.
const MCG_PARTY: u8 = 7;
const MCG_STEP: u8 = 0xB;
const MCG_END: u8 = 0xF;
const MCG_CRUMBS: u8 = 0x11;

const BODY: u32 = 0x3C_2414;
/// Colours of the plain drawing (used only when F3's icons can't be read; F3's own colours are read from the game,
/// `Look`): visited cells lighter than the parchment, only-revealed ones a darker wash, walls in dark ink.
pub const C_EMPTY: u32 = 0x5A_4632;
pub const C_WATER: u32 = 0x4A_78A8;
pub const C_OTHER: u32 = 0xA8_5838;
pub const C_VISITED: u32 = 0xF2_E6CA;
pub const C_REVEALED: u32 = 0xBE_A47C;
const C_WALL: u32 = 0x2A_1808;
const C_PARTY: u32 = 0xA0_1808;
const C_NOTE: u32 = 0x20_48B0;
/// F3's colours from the game palette (TRUERGB): ink 0, marker 3, footnote outline 6 and text 0xD, fills 0xC and
/// 0xD; used when the game's colour table can't be read.
const G_INK: u32 = 0x00_0000;
const G_MARK: u32 = 0xFF_301C;
const G_OUTLINE: u32 = 0xFF_FF00;
const G_OTHER: u32 = 0xC7_0000;
const G_WATER: u32 = 0x00_00BE;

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
    /// MAPPAK icons of the seven pictures (`NONE`: not drawn) and of the marker (index 7).
    icons: [u8; 8],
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
/// The route the party is walking (cells, in order), copied on the game thread after each exploring pass; empty
/// when it walks none.
static ROUTE: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// F3's colours (RGB) and the two remap tables of its cell tints, read from the game.
#[derive(Clone)]
struct Look {
    ink: u32,
    mark: u32,
    outline: u32,
    other: u32,
    water: u32,
    /// Per-channel factors (×256) of F3's two cell tints, visited and only revealed: F3 remaps each parchment pixel
    /// through a palette table (0x4E41A0); the panel's parchment is filtered, not palette colours, so the tables'
    /// mean effect on the parchment's palette colours is applied instead (rig s96: a remap per pixel came out
    /// patchy, purple and olive, where F3's is even).
    visited: [u32; 3],
    revealed: [u32; 3],
}

/// The parchment's mean colour (rig s96: F3's 0xD9B594, the panel's about the same).
const PARCH: u32 = 0xD9_B594;

/// The mean per-channel factor (×256) of remap table `t` over the palette colours near the parchment.
fn factors(pal: &[u32; 256], t: &[u8; 256]) -> Option<[u32; 3]> {
    let ch = |c: u32, k: u32| (c >> (16 - 8 * k)) & 0xFF;
    let near: Vec<usize> = (0..256)
        .filter(|&i| {
            (0..3)
                .map(|k| ch(pal[i], k).abs_diff(ch(PARCH, k)))
                .sum::<u32>()
                < 70
        })
        .collect();
    if near.is_empty() {
        return None;
    }
    let mut f = [0u32; 3];
    for (k, v) in f.iter_mut().enumerate() {
        let (i, o): (u32, u32) = near.iter().fold((0, 0), |(i, o), &n| {
            (
                i + ch(pal[n], k as u32),
                o + ch(pal[usize::from(t[n])], k as u32),
            )
        });
        *v = (o * 256).checked_div(i).unwrap_or(256);
    }
    Some(f)
}

/// `c` with each channel times `f`/256, capped.
fn scale_rgb(c: u32, f: [u32; 3]) -> u32 {
    (0..3).fold(0, |acc, k| {
        let v = ((c >> (16 - 8 * k)) & 0xFF) * f[k as usize] / 256;
        acc | v.min(255) << (16 - 8 * k)
    })
}

impl Look {
    const PLAIN: Look = Look {
        ink: G_INK,
        mark: G_MARK,
        outline: G_OUTLINE,
        other: G_OTHER,
        water: G_WATER,
        // Measured from the game's tables on the rig (s96): visited a little lighter, revealed about 0.73.
        visited: [268, 276, 287],
        revealed: [190, 187, 182],
    };

    /// From the game's colour and remap tables (allocated at start-up, never freed) and the palette.
    fn read(pal: &[u32; 256]) -> Look {
        let mut l = Look::PLAIN;
        // SAFETY: globals of the exe; the table pointers are checked for null and the colour vector for its length.
        unsafe {
            let b: usize = game::rd(grim_runtime::va(COLOURS));
            let e: usize = game::rd(grim_runtime::va(COLOURS) + 4);
            if b != 0 && e > b && (e - b) / 4 > COL_WATER && (e - b) / 4 < 256 {
                let c = |k: usize| pal[(game::rd::<u32>(b + 4 * k) & 0xFF) as usize];
                l.ink = c(COL_INK);
                l.mark = c(COL_MARK);
                l.outline = c(COL_OUTLINE);
                l.other = c(COL_OTHER);
                l.water = c(COL_WATER);
            }
            let t: usize = game::rd(grim_runtime::va(REMAPS));
            if t != 0 {
                let (v, r): ([u8; 256], [u8; 256]) = (
                    game::rd(t + 0x100 * REMAP_VISITED),
                    game::rd(t + 0x100 * REMAP_REVEALED),
                );
                if let (Some(v), Some(r)) = (factors(pal, &v), factors(pal, &r)) {
                    l.visited = v;
                    l.revealed = r;
                }
            }
        }
        l
    }
}

/// F3's icons scaled to one cell size: masks as ink coverage, pictures as palette indices (0 clear).
struct Scaled {
    cs: i32,
    masks: Vec<Vec<bool>>,
    pics: Vec<Vec<u8>>,
}

/// The source pixels (0..16) under destination pixel `d` of `n`: one pixel when growing, the whole footprint when
/// shrinking (so a 1-pixel wall line still shows at 8 px).
fn footprint(d: i32, n: i32) -> std::ops::Range<usize> {
    let s = crate::art::ICON as i32;
    let a = d * s / n;
    let b = (((d + 1) * s + n - 1) / n).max(a + 1).min(s);
    a as usize..b as usize
}

impl Scaled {
    fn new(icons: &crate::art::MapIcons, cs: i32) -> Scaled {
        let n = (cs * cs) as usize;
        let masks = icons
            .masks
            .iter()
            .map(|m| {
                let mut o = vec![false; n];
                for dy in 0..cs {
                    for dx in 0..cs {
                        o[(dy * cs + dx) as usize] = footprint(dy, cs)
                            .any(|y| footprint(dx, cs).any(|x| m[y] >> (15 - x) & 1 != 0));
                    }
                }
                o
            })
            .collect();
        let pics = icons
            .pics
            .iter()
            .map(|p| {
                let mut o = vec![0u8; n];
                for dy in 0..cs {
                    for dx in 0..cs {
                        // The centre pixel, or the first set one in the footprint.
                        let (cy, cx) = (
                            ((2 * dy + 1) * 16 / (2 * cs)) as usize,
                            ((2 * dx + 1) * 16 / (2 * cs)) as usize,
                        );
                        let mut v = p[cy * 16 + cx];
                        if v == 0 {
                            v = footprint(dy, cs)
                                .flat_map(|y| footprint(dx, cs).map(move |x| p[y * 16 + x]))
                                .find(|&v| v != 0)
                                .unwrap_or(0);
                        }
                        o[(dy * cs + dx) as usize] = v;
                    }
                }
                o
            })
            .collect();
        Scaled { cs, masks, pics }
    }
}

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
    /// The F7 breadcrumbs of the shown area (x, y).
    crumbs: Option<(i32, i32)>,
    route: Vec<u16>,
    look: Option<Look>,
    scaled: Option<Scaled>,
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
            crumbs: None,
            route: Vec::new(),
            look: None,
            scaled: None,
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
            // As 0x618760: picture i (bytes +0..+6) draws icon `entry +0xA` plus the side for the four sides (drawn
            // even when that is 0), the others only when their icon isn't 0; the marker from entry 0x100 + v.
            let mut icons = [NONE; 8];
            // SAFETY: as above; the table holds 0x200 entries (up to the cell records).
            let (pics, mark) =
                unsafe { (game::rd::<[u8; 7]>(rec), game::rd::<u8>(rec + CELL_MARK)) };
            let icon_of = |v: usize| -> u8 {
                // SAFETY: as above, v < 0x200.
                unsafe { game::rd(map + MAP_PICTURES + PICTURE_SIZE * v + PIC_ICON) }
            };
            for (i, &v) in pics.iter().enumerate() {
                if v == 0 {
                    continue;
                }
                let side = if i < 4 { i as u8 } else { 0 };
                let icon = icon_of(usize::from(v)).wrapping_add(side);
                if icon != 0 || i < 4 {
                    icons[i] = icon;
                }
            }
            if mark != 0 {
                let m = icon_of(0x100 + usize::from(mark));
                if m != 0 {
                    icons[7] = m;
                }
            }
            self.in_area[c >> 3] |= 1 << (c & 7);
            self.cells.push(Cell {
                x: (c % GRID) as u8,
                y: (c / GRID) as u8,
                floor,
                flags,
                walls,
                icons,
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

impl MapView {
    /// F3's look (0x618760, 0x618FD0, 0x6192F0): fills and tints, the cells' icons, the overlay, the footnotes.
    #[allow(clippy::too_many_arguments)]
    fn paint_icons(
        &mut self,
        c: &mut Canvas,
        a: Area,
        m: Metrics,
        l: Lay,
        b: Bbox,
        icons: &crate::art::MapIcons,
        pal: &[u32; 256],
    ) {
        let cs = l.cs;
        let party = (i32::from(self.pos.0), i32::from(self.pos.1));
        if self.look.is_none() {
            self.look = Some(Look::read(pal));
        }
        let look = self.look.clone().unwrap_or(Look::PLAIN);
        if self.scaled.as_ref().is_none_or(|s| s.cs != cs) {
            self.scaled = Some(Scaled::new(icons, cs));
        }
        let Some(sc) = self.scaled.take() else {
            return;
        };
        // F3 fills a 16-px cell less a 1-px rim (CRect::DeflateRect 1).
        let rim = ((cs + 8) / 16).max(1);
        let inside = |px: i32, py: i32| px + cs > 0 && py + cs > 0 && px < a.w && py < a.h;
        let cells = std::mem::take(&mut self.cells);
        for cell in &cells {
            let i = cell.index();
            let vis = bit(&self.visited, i);
            if !vis && !bit(&self.revealed, i) {
                continue;
            }
            let (px, py) = (l.ox + i32::from(cell.x) * cs, l.oy + i32::from(cell.y) * cs);
            if !inside(px, py) {
                continue;
            }
            let (fx, fy, fs) = (px + rim, py + rim, cs - 2 * rim);
            match shade(cell.floor, cell.flags, vis) {
                Shade::Empty => Clip { c, a }.fill(fx, fy, fs, fs, look.ink),
                Shade::Water => Clip { c, a }.fill(fx, fy, fs, fs, look.water),
                Shade::Other => Clip { c, a }.fill(fx, fy, fs, fs, look.other),
                s => {
                    // F3 remaps the parchment's pixels through table 0x13 (visited) or 4 (only revealed).
                    let f = if s == Shade::Visited {
                        look.visited
                    } else {
                        look.revealed
                    };
                    let (x0, y0) = ((a.x + fx).max(a.x), (a.y + fy).max(a.y));
                    let (x1, y1) = (
                        (a.x + fx + fs).min(a.x + a.w),
                        (a.y + fy + fs).min(a.y + a.h),
                    );
                    for y in y0..y1 {
                        let o = (y * c.w) as usize;
                        for p in &mut c.px[o + x0 as usize..o + x1.max(x0) as usize] {
                            *p = scale_rgb(*p, f);
                        }
                    }
                }
            }
            for (k, &icon) in cell.icons.iter().enumerate() {
                if let Some(mask) = (icon != NONE)
                    .then(|| sc.masks.get(usize::from(icon)))
                    .flatten()
                {
                    let col = if k == 7 { look.mark } else { look.ink };
                    Clip { c, a }.mask(px, py, cs, mask, col);
                }
            }
        }
        // The overlay, in 0x51ABB0's order: the party's arrow; the breadcrumbs (over it); the route's steps where
        // nothing is yet, its end over anything.
        let mut over: Vec<(i32, i32, u8)> = Vec::new();
        let mut put = |x: i32, y: i32, icon: u8, over_any: bool| {
            if let Some(o) = over.iter_mut().find(|o| (o.0, o.1) == (x, y)) {
                if over_any {
                    o.2 = icon;
                }
            } else {
                over.push((x, y, icon));
            }
        };
        if Some(self.pos.3) == self.area {
            put(party.0, party.1, MCG_PARTY + (self.pos.2 & 3), true);
        }
        if let Some((x, y)) = self.crumbs
            && (0..GRID as i32).contains(&x)
            && (0..GRID as i32).contains(&y)
            && bit(&self.in_area, y as usize * GRID + x as usize)
        {
            put(x, y, MCG_CRUMBS, true);
        }
        // The walk's vector holds the destination first and the next step last (the walker 0x5A2550 takes the
        // back and pops the cells it reaches), so the route runs from the back to the front.
        // Cells behind the party (the walker pops the cell it left only at its next step) are not drawn.
        let mut prev = party.1 as usize * GRID + party.0 as usize;
        let ahead = self
            .route
            .iter()
            .position(|&r| usize::from(r) == prev)
            .unwrap_or(self.route.len());
        for (k, &r) in self.route[..ahead].iter().enumerate().rev() {
            let r = usize::from(r);
            if r >= CELLS || r == prev {
                continue;
            }
            let dir = if r + GRID == prev {
                Some(0)
            } else if r == prev + 1 {
                Some(1)
            } else if r == prev + GRID {
                Some(2)
            } else if r + 1 == prev {
                Some(3)
            } else {
                None
            };
            let (x, y) = ((r % GRID) as i32, (r / GRID) as i32);
            if bit(&self.in_area, r) {
                if k == 0 {
                    put(x, y, MCG_END, true);
                } else if let Some(d) = dir {
                    put(x, y, MCG_STEP + d, false);
                }
            }
            prev = r;
        }
        for &(x, y, icon) in &over {
            if let Some(p) = sc.pics.get(usize::from(icon)) {
                Clip { c, a }.pic(l.ox + x * cs, l.oy + y * cs, cs, p, pal);
            }
        }
        // Footnotes in the shown area and inside the box, with text (0x6192F0): the picture (record +2; FOOTNOTE
        // writes 0x11), then the text above the cell, blue outlined in yellow (0x4E2000: four offset copies in
        // colour 6, then colour 0xD), moved left when it would pass the right edge.
        let size = (cs * 3 / 4).clamp(8, m.body);
        let mut labels = Vec::new();
        for nrec in self.notes.as_chunks::<NOTE_SIZE>().0 {
            let (x, y) = (i32::from(nrec[0]), i32::from(nrec[1]));
            if (x, y) == (0, 0) || x < b.x0 || x >= b.x1 || y < b.y0 || y >= b.y1 {
                continue;
            }
            let text: String = nrec[3..]
                .iter()
                .take_while(|&&ch| ch != 0)
                .map(|&ch| char::from(ch))
                .collect();
            if text.is_empty() || !bit(&self.in_area, y as usize * GRID + x as usize) {
                continue;
            }
            let (px, py) = (l.ox + x * cs, l.oy + y * cs);
            // Only cells in view (the area can be wider than the body: zoomed in, or centred on the party).
            if px + cs <= 0 || py + cs <= 0 || px >= a.w || py >= a.h {
                continue;
            }
            if let Some(p) = sc.pics.get(usize::from(nrec[2])) {
                Clip { c, a }.pic(px, py, cs, p, pal);
            }
            labels.push((px, py, text));
        }
        for (px, py, text) in labels {
            let w = crate::draw::text_width(size, false, &text);
            let tx = if px + w > a.w { px - w } else { px };
            // Kept inside the body (a label wider than it starts at its left edge).
            let tx = tx.min(a.w - w).max(0);
            // Above the cell, as F3 draws it (rig s96: the text's foot on the cell's top edge).
            let (tx, ty) = (a.x + tx, a.y + py - crate::draw::glyph_h(size, false) - 1);
            if ty < a.y || ty + size > a.y + a.h {
                continue;
            }
            let mut items = Vec::new();
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                items.push(Text::new(tx + dx, ty + dy, size, look.outline, &text));
            }
            items.push(Text::new(tx, ty, size, look.water, &text));
            c.text(&items);
        }
        self.cells = cells;
        self.scaled = Some(sc);
    }

    /// Without F3's icons (art not readable): filled cells, walls and doors as lines, a triangle for the party,
    /// footnotes as dots.
    fn paint_lines(&mut self, c: &mut Canvas, a: Area, l: Lay, b: Bbox) {
        let party = (i32::from(self.pos.0), i32::from(self.pos.1));
        let cs = l.cs;
        let gap = i32::from(cs >= 6);
        let wall = (cs / 8).max(1);
        let inside = |px: i32, py: i32| px + cs > 0 && py + cs > 0 && px < a.w && py < a.h;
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
        if Some(self.pos.3) == self.area {
            let (px, py) = (l.ox + party.0 * cs, l.oy + party.1 * cs);
            arrow(&mut body, px, py, cs, self.pos.2);
        }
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
            let rec = g + G_CRUMBS + CRUMB_SIZE * usize::from(area);
            let crumbs = (game::rd::<u32>(rec + 8) != 0)
                .then(|| (game::rd::<i32>(rec), game::rd::<i32>(rec + 4)));
            if crumbs != self.crumbs {
                self.crumbs = crumbs;
                changed = true;
            }
        }
        if let Ok(r) = ROUTE.try_lock()
            && *r != self.route
        {
            self.route.clone_from(&r);
            changed = true;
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
        let art = crate::art::get();
        match art.and_then(|t| t.map.as_ref().map(|m| (m, &t.pal))) {
            Some((icons, pal)) => self.paint_icons(c, a, m, l, b, icons, pal),
            None => self.paint_lines(c, a, l, b),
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
    /// Ink of a scaled mask (`cs`×`cs`) at (x, y), clipped.
    fn mask(&mut self, x: i32, y: i32, cs: i32, m: &[bool], col: u32) {
        for dy in 0..cs {
            let yy = y + dy;
            if yy < 0 || yy >= self.a.h {
                continue;
            }
            for dx in 0..cs {
                let xx = x + dx;
                if xx >= 0 && xx < self.a.w && m[(dy * cs + dx) as usize] {
                    let o = ((self.a.y + yy) * self.c.w + self.a.x + xx) as usize;
                    self.c.px[o] = col;
                }
            }
        }
    }

    /// A scaled picture (palette indices, 0 clear) at (x, y), clipped.
    fn pic(&mut self, x: i32, y: i32, cs: i32, p: &[u8], pal: &[u32; 256]) {
        for dy in 0..cs {
            let yy = y + dy;
            if yy < 0 || yy >= self.a.h {
                continue;
            }
            for dx in 0..cs {
                let xx = x + dx;
                let v = p[(dy * cs + dx) as usize];
                if xx >= 0 && xx < self.a.w && v != 0 {
                    let o = ((self.a.y + yy) * self.c.w + self.a.x + xx) as usize;
                    self.c.px[o] = pal[usize::from(v)];
                }
            }
        }
    }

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

/// Game thread, after each exploring pass of `s`: copies the route the party is walking (EXIT & WALK, F8) for the
/// panel; empty when it walks none. Allocates only when the route changes.
#[cfg(target_arch = "x86")]
pub fn on_pass(s: usize) {
    // SAFETY: on the game thread inside a pass of the live screen; the vector is the game's own (0x51EA10, words).
    let (b, n) = unsafe {
        if game::rd::<u32>(s + S_WALKING) == 0 {
            (0, 0)
        } else {
            let v: usize = game::rd(s + S_ROUTE);
            if v == 0 {
                (0, 0)
            } else {
                let (b, e): (usize, usize) = (game::rd(v), game::rd(v + 4));
                if b == 0 || e < b || (e - b) / 2 > CELLS {
                    (0, 0)
                } else {
                    (b, (e - b) / 2)
                }
            }
        }
    };
    // SAFETY: n words at b, checked above.
    let now: &[u16] = if n == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(b as *const u16, n) }
    };
    let mut r = ROUTE.lock().unwrap_or_else(|e| e.into_inner());
    if r.as_slice() != now {
        r.clear();
        r.extend_from_slice(now);
    }
}

/// The adventure ended (a load, a new game, back to the menu): no route is being walked.
pub fn clear_route() {
    ROUTE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footprints_cover_the_icon() {
        // Shrinking: every source pixel falls under some destination pixel, so a 1-pixel line still shows.
        for n in [3, 8, 12] {
            let mut seen = [false; 16];
            for d in 0..n {
                for s in footprint(d, n) {
                    seen[s] = true;
                }
            }
            assert!(seen.iter().all(|&b| b), "{n}");
        }
        // Growing: one source pixel each, in order.
        assert_eq!(footprint(0, 32), 0..1);
        assert_eq!(footprint(31, 32), 15..16);
        assert_eq!(footprint(1, 32), 0..1);
    }

    #[test]
    fn scaled_wall_survives_shrinking() {
        // A one-pixel line along the top row (a north wall), shrunk to 8 px: the top row is ink, the rest not.
        let mut m = [0u16; 16];
        m[0] = 0xFFFF;
        let icons = crate::art::MapIcons {
            masks: vec![m],
            pics: vec![[0u8; 256]],
        };
        let s = Scaled::new(&icons, 8);
        assert!((0..8).all(|x| s.masks[0][x]));
        assert!((8..64).all(|i| !s.masks[0][i]));
    }

    #[test]
    fn tints_scale_channels() {
        assert_eq!(scale_rgb(0x80_8080, [256, 128, 512]), 0x80_40FF);
        // A remap table that maps every colour to black darkens the parchment fully; identity keeps it.
        let mut pal = [0u32; 256];
        pal[1] = PARCH;
        let mut t = [0u8; 256];
        assert_eq!(factors(&pal, &t), Some([0, 0, 0]));
        t[1] = 1;
        assert_eq!(factors(&pal, &t), Some([256, 256, 256]));
    }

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
