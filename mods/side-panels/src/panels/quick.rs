//! The quick-use bar as a side-bar panel (PLAN 2.101; the list, the clicks and the uses: `crate::quick`). Cells in
//! rows, the item's picture at the picture's scale with its count; the wheel scrolls by rows. A left click chooses
//! an item (then a portrait or a party-panel row uses it), a right click pins it to the front or unpins it. In a
//! fight the cells are dimmed and take no clicks.

use super::{
    Area, LEAVE, Metrics, View, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN,
};
use crate::draw::{Canvas, Text};
use crate::quick::{self, model};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

const GOLD: u32 = 0xE8_C060;
const LIT: u32 = 0xC8_C8C8;
const EDGE: u32 = 0x58_4C40;
const TEXT: u32 = 0xE6_DCC0;

/// Rows of cells the panel is made for (slots.rs sizes it from this).
pub const ROWS: i32 = 2;

/// The panel's place: its top in client pixels and whether it is in the right bar (for the info text's side).
pub static TOP: AtomicI32 = AtomicI32::new(0);
pub static RIGHT: AtomicBool = AtomicBool::new(false);

pub struct QuickView {
    generation: u32,
    armed: Option<(u16, bool)>,
    fight: bool,
    /// First row shown.
    row: usize,
    hover: Option<usize>,
    /// Where the info text for the hovered cell goes (game pixels).
    near: Option<(i32, i32)>,
    /// Cell size and columns of the last paint (client pixels).
    cell: (i32, i32),
    cols: usize,
    rows: usize,
}

impl QuickView {
    pub fn new() -> QuickView {
        QuickView {
            generation: u32::MAX,
            armed: None,
            fight: false,
            row: 0,
            hover: None,
            near: None,
            cell: (1, 1),
            cols: 1,
            rows: 1,
        }
    }

    fn cell_at(&self, x: i32, y: i32, a: Area) -> Option<usize> {
        let (cw, ch) = self.cell;
        if x < a.x || y < a.y || cw <= 0 || ch <= 0 {
            return None;
        }
        let (c, r) = (((x - a.x) / cw) as usize, ((y - a.y) / ch) as usize);
        (c < self.cols && r < self.rows).then(|| (self.row + r) * self.cols + c)
    }
}

impl View for QuickView {
    fn title(&self) -> String {
        if self.armed.is_some() {
            "CLICK A CHARACTER".into()
        } else {
            "QUICK USE".into()
        }
    }

    fn poll(&mut self) -> bool {
        let g = quick::generation();
        let armed = quick::armed().map(|a| (a.id, a.ident));
        let fight = quick::in_fight();
        let changed = g != self.generation || armed != self.armed || fight != self.fight;
        self.generation = g;
        self.armed = armed;
        self.fight = fight;
        // The info text lapses unless renewed (about 8 times a second here).
        if let (Some(i), Some(near)) = (self.hover, self.near)
            && let Some(c) = quick::snapshot().cells.get(i)
        {
            quick::hover_text(c, near);
        }
        changed
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        let snap = quick::snapshot();
        let sc = f64::from(a.h) / f64::from(ROWS * model::CELL_H);
        let ch = (a.h / ROWS).max(8);
        let cw = ((f64::from(model::CELL_W) * sc) as i32).max(8);
        let cols = (a.w / cw).max(1) as usize;
        self.cell = (cw, ch);
        self.cols = cols;
        self.rows = ROWS as usize;
        let n = snap.cells.len();
        let max_row = n.div_ceil(cols).saturating_sub(self.rows);
        self.row = self.row.min(max_row);
        if n == 0 {
            c.text(&[
                Text::new(a.x, a.y, m.body, TEXT, "No potions, scrolls or food.")
                    .width(a.w)
                    .wrap(a.h),
            ]);
            return;
        }
        let pal = grim_art::art::get().map(|a| a.pal);
        let x0 = a.x + (a.w - cols as i32 * cw) / 2;
        for r in 0..self.rows {
            for col in 0..cols {
                let i = (self.row + r) * cols + col;
                let (x, y) = (x0 + col as i32 * cw, a.y + r as i32 * ch);
                c.fill(x + 1, y + 1, cw - 2, ch - 2, 0x10_0C08);
                let Some(cell) = snap.cells.get(i) else {
                    c.rect(x + 1, y + 1, cw - 2, ch - 2, 1, 0x30_2820);
                    continue;
                };
                let armed = quick::is_armed(&cell.e);
                let edge = if armed {
                    GOLD
                } else if self.hover == Some(i) {
                    LIT
                } else {
                    EDGE
                };
                let t = ((sc * 2.0) as i32).max(1);
                c.rect(
                    x + 1,
                    y + 1,
                    cw - 2,
                    ch - 2,
                    if armed { t } else { t / 2 + 1 },
                    edge,
                );
                if let (Some(p), Some(pal)) = (cell.pic.as_ref(), pal.as_ref()) {
                    blit(c, p, x, y, cw, ch, sc, pal);
                }
                if cell.e.pinned {
                    let d = (sc * 4.0) as i32;
                    c.fill(x + t + 2, y + t + 2, d, d, GOLD);
                }
                if cell.e.count > 1 {
                    let s = cell.e.count.to_string();
                    let size = (m.body * 4 / 5).max(10);
                    c.text(&[Text::new(x, y + ch - size * 3 / 2, size, 0xFF_FFFF, &s)
                        .right()
                        .width(cw - 3 * t)
                        .bold()
                        .shadow()]);
                }
                if self.fight {
                    c.tint(x + 1, y + 1, cw - 2, ch - 2, 0, 160);
                }
            }
        }
        if self.row > 0 || self.row < max_row {
            let s = format!("{}/{} (wheel)", self.row + 1, max_row + 1);
            let size = (m.body * 3 / 5).max(9);
            c.text(&[Text::new(a.x, a.y + a.h - size, size, LIT, &s)
                .right()
                .width(a.w)
                .shadow()]);
        }
    }

    fn mouse(&mut self, msg: u32, wp: usize, x: i32, y: i32, a: Area) -> bool {
        let snap = quick::snapshot();
        let at = if msg == LEAVE {
            None
        } else {
            self.cell_at(x, y, a).filter(|&i| i < snap.cells.len())
        };
        let mut repaint = at != self.hover;
        self.hover = at;
        match msg {
            WM_LBUTTONDOWN if !self.fight => {
                if let Some(i) = at {
                    quick::arm(&snap.cells[i].e);
                    repaint = true;
                }
            }
            WM_RBUTTONDOWN => {
                // While a choice waits a right click only drops it; else it pins or unpins the cell.
                match at {
                    Some(i) if !self.fight && quick::armed().is_none() => {
                        quick::toggle_pin(&snap.cells[i].e)
                    }
                    _ => quick::disarm(),
                }
                repaint = true;
            }
            WM_MOUSEWHEEL => {
                let d = if (wp >> 16) as u16 as i16 > 0 { -1 } else { 1 };
                let max_row = snap
                    .cells
                    .len()
                    .div_ceil(self.cols.max(1))
                    .saturating_sub(self.rows);
                self.row = model::scroll(self.row, d, max_row + self.rows, self.rows);
                repaint = true;
            }
            WM_MOUSEMOVE | LEAVE => {}
            _ => {}
        }
        match at {
            Some(i) => {
                // Beside the picture's edge next to this bar, at the cell's height.
                if let Some(l) = grim_mod_fit_screen::current()
                    && l.dh > 0
                {
                    let gy = ((TOP.load(Ordering::Relaxed) + y - l.dy) * 768 / l.dh).clamp(0, 767);
                    let gx = if RIGHT.load(Ordering::Relaxed) {
                        1023
                    } else {
                        0
                    };
                    self.near = Some((gx, gy));
                    quick::hover_text(&snap.cells[i], (gx, gy));
                }
            }
            None if repaint => {
                self.near = None;
                quick::hover_off();
            }
            None => {}
        }
        repaint
    }

    fn reset(&mut self) {
        self.hover = None;
        self.row = 0;
        self.generation = u32::MAX;
    }
}

/// The item's picture centred in its cell, each game pixel a block of `sc` (the picture's scale).
#[allow(clippy::too_many_arguments)]
fn blit(
    c: &mut Canvas,
    p: &quick::Pic,
    x: i32,
    y: i32,
    cw: i32,
    ch: i32,
    sc: f64,
    pal: &[u32; 256],
) {
    let (dw, dh) = ((f64::from(p.w) * sc) as i32, (f64::from(p.h) * sc) as i32);
    let (ox, oy) = (x + (cw - dw) / 2, y + (ch - dh) / 2);
    for yy in oy.max(y + 2)..(oy + dh).min(y + ch - 2) {
        let py = (f64::from(yy - oy) / sc) as i32;
        if py < 0 || py >= p.h || yy < 0 || yy >= c.h {
            continue;
        }
        for xx in ox.max(x + 2)..(ox + dw).min(x + cw - 2) {
            let px = (f64::from(xx - ox) / sc) as i32;
            if px < 0 || px >= p.w || xx < 0 || xx >= c.w {
                continue;
            }
            let i = p.px[(py * p.w + px) as usize];
            if i != 0 {
                c.px[(yy * c.w + xx) as usize] = pal[usize::from(i)] & 0xFF_FFFF;
            }
        }
    }
}
