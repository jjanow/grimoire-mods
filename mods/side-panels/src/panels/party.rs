//! The party panel: the eight characters in the game's screen order, a row each: name, hit points, spirit,
//! vitality and magic as bars with current/maximum, the active conditions with their strength, a "LEVEL UP"
//! marker when points wait to be spent, dead characters greyed. A left click opens that character's review
//! screen (as a click on the portrait does, exploring only). docs/re/side-panels-data.md §2, side-panels.md.
//!
//! `poll` reads the records into a fixed snapshot (no allocation) and repaints only when it changed.

use super::{Area, LEAVE, Metrics, View, WM_LBUTTONDOWN, WM_MOUSEMOVE};
use crate::draw::{Canvas, Text};
use crate::game;

const NAME: u32 = 0xE8_E4DC;
const DIM: u32 = 0x60_6670;
const GOLD: u32 = 0xE8_C060;
const COND: u32 = 0xD8_A070;
const HOVER: u32 = 0x1E_242C;
const TRACK: u32 = 0x22_272E;
/// Hit points, spirit, vitality, magic.
const BAR: [u32; 4] = [0xB0_3A3A, 0x3A_7AB0, 0x4A_A050, 0x8A_5AC0];
const BAR_LABEL: [&str; 4] = ["HP", "SP", "VI", "MA"];

// Record fields (side-panels-data.md §2; rig-checked s62).
const REC_SIZE: usize = 0x43C;
const FLAGS: usize = 0x18;
const NAME_AT: usize = 4;
/// Condition n's slot: +0x40 + 0xB·n; current short +0, maximum short +4.
const COND_BASE: usize = 0x40;
const COND_STEP: usize = 0xB;
const SPELLS_TO_SCRIBE: usize = 0x3F8;
const BONUS: usize = 0x414;
const POOLS: [usize; 3] = [0x418, 0x41A, 0x41C];
// The exploring screen's panels (S + 0x178 + 4i) and the record each shows (+0xC1).
const SCREEN_PANELS: usize = 0x178;
const PANEL_RECORD: usize = 0xC1;

/// Conditions shown per row (the first ones by number).
const MAX_CONDS: usize = 6;
/// The first condition shown: 1..4 are the bars, 5 the encumbrance band.
const FIRST_COND: usize = 6;
const LAST_COND: usize = 30;

/// One character as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Row {
    /// Record index 0..7 (what a click asks the review screen for).
    pub rec: u8,
    pub alive: bool,
    pub ready: bool,
    pub name: [u8; 16],
    /// (current, maximum) for conditions 1..4.
    pub bars: [(i16, i16); 4],
    /// (condition number, value), the first `nc` used.
    pub conds: [(u8, i16); MAX_CONDS],
    pub nc: u8,
    /// More active conditions than shown.
    pub more: bool,
}

impl Row {
    fn name(&self) -> String {
        self.name
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| char::from(b))
            .filter(|c| !c.is_control())
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Snap {
    pub rows: [Row; 8],
    pub n: u8,
}

/// The order to show the records in: the screen panels' records when `panel_recs` gives a full, valid set (each
/// index once), else record order.
pub fn order(panel_recs: &[Option<usize>; 8]) -> [usize; 8] {
    let mut seen = [false; 8];
    let mut out = [0usize; 8];
    for (i, r) in panel_recs.iter().enumerate() {
        match r {
            Some(k) if *k < 8 && !seen[*k] => {
                seen[*k] = true;
                out[i] = *k;
            }
            _ => return [0, 1, 2, 3, 4, 5, 6, 7],
        }
    }
    out
}

/// Row `i` of `n` in the body: (y, height). Rows share the height, capped at `max_h`.
pub fn row_box(i: usize, n: usize, a: Area, max_h: i32) -> (i32, i32) {
    if n == 0 {
        return (a.y, 0);
    }
    let h = (a.h / n as i32).min(max_h).max(1);
    (a.y + i as i32 * h, h)
}

/// The row at panel-relative `y`, if any.
pub fn row_at(y: i32, n: usize, a: Area, max_h: i32) -> Option<usize> {
    (0..n).find(|&i| {
        let (ry, rh) = row_box(i, n, a, max_h);
        y >= ry && y < ry + rh
    })
}

/// A bar's filled width: `cur / max` of `w`, clamped to 0..w (max ≤ 0 → empty).
pub fn fill_width(cur: i16, max: i16, w: i32) -> i32 {
    if max <= 0 || cur <= 0 {
        return 0;
    }
    ((i32::from(cur) * w) / i32::from(max)).clamp(0, w)
}

/// The tallest row: three lines of body text.
fn max_row(m: Metrics) -> i32 {
    m.body * 4
}

pub struct Party {
    snap: Snap,
    hover: Option<usize>,
    /// The row height cap of the last paint (for the mouse's hit test).
    max_h: i32,
}

impl Party {
    pub fn new() -> Party {
        Party {
            snap: Snap::default(),
            hover: None,
            max_h: i32::MAX,
        }
    }

    /// Reads the records (window thread; plain fields of the party block, see side-panels-data.md §1).
    fn read() -> Snap {
        let mut s = Snap::default();
        let Some(g) = game::party_block() else {
            return s;
        };
        let mut recs = [None; 8];
        if let Some(sc) = game::screen() {
            for (i, r) in recs.iter_mut().enumerate() {
                // SAFETY: the screen is published (alive) and its eight panel pointers are fields of it.
                let p: usize = unsafe { game::rd(sc + SCREEN_PANELS + 4 * i) };
                if p == 0 {
                    continue;
                }
                // SAFETY: a panel of the live screen.
                let rec: usize = unsafe { game::rd(p + PANEL_RECORD) };
                if rec >= g && (rec - g).is_multiple_of(REC_SIZE) && (rec - g) / REC_SIZE < 8 {
                    *r = Some((rec - g) / REC_SIZE);
                }
            }
        }
        for k in order(&recs) {
            let r = g + k * REC_SIZE;
            // SAFETY: record k of the party block (8 records, never freed).
            unsafe {
                let flags: u32 = game::rd(r + FLAGS);
                if flags & 2 == 0 {
                    continue;
                }
                let mut row = Row {
                    rec: k as u8,
                    alive: flags & 1 != 0,
                    name: game::rd(r + NAME_AT),
                    ..Row::default()
                };
                for (j, b) in row.bars.iter_mut().enumerate() {
                    let slot = r + COND_BASE + COND_STEP * (j + 1);
                    *b = (game::rd(slot), game::rd(slot + 4));
                }
                for c in FIRST_COND..=LAST_COND {
                    let v: i16 = game::rd(r + COND_BASE + COND_STEP * c);
                    if v > 0 {
                        if (row.nc as usize) < MAX_CONDS {
                            row.conds[row.nc as usize] = (c as u8, v);
                            row.nc += 1;
                        } else {
                            row.more = true;
                        }
                    }
                }
                let pools: i32 = POOLS
                    .iter()
                    .map(|&o| i32::from(game::rd::<i16>(r + o)))
                    .sum();
                row.ready = pools > 0
                    || game::rd::<i16>(r + BONUS) > 0
                    || game::rd::<i16>(r + SPELLS_TO_SCRIBE) > 0;
                s.rows[s.n as usize] = row;
                s.n += 1;
            }
        }
        s
    }
}

impl View for Party {
    fn title(&self) -> String {
        "PARTY".to_string()
    }

    fn poll(&mut self) -> bool {
        let s = Self::read();
        if s != self.snap {
            self.snap = s;
            if self.hover.is_some_and(|h| h >= s.n as usize) {
                self.hover = None;
            }
            return true;
        }
        false
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        let n = self.snap.n as usize;
        self.max_h = max_row(m);
        if n == 0 {
            c.text(&[Text::new(a.x, a.y, m.body, DIM, "No party.").width(a.w)]);
            return;
        }
        let small = m.body * 4 / 5;
        let pad = (m.body / 6).max(1);
        // Strings first (the texts borrow them).
        let mut names = Vec::with_capacity(n);
        let mut conds = Vec::with_capacity(n);
        let mut nums = Vec::with_capacity(n * 4);
        for r in &self.snap.rows[..n] {
            names.push(if r.alive {
                r.name()
            } else {
                format!("{} (dead)", r.name())
            });
            let mut s = String::new();
            for &(k, v) in &r.conds[..r.nc as usize] {
                if !s.is_empty() {
                    s.push_str(", ");
                }
                s.push_str(cond_name(k));
                s.push(' ');
                s.push_str(&v.to_string());
            }
            if r.more {
                s.push_str(", ...");
            }
            conds.push(s);
        }
        let gap = (m.body / 3).max(2);
        let bw = (a.w - 3 * gap) / 4;
        // One form per column, the longest every row's value fits in, so the rows read alike.
        let fits = |t: &str| crate::draw::text_width(small, false, t) <= bw;
        let forms: [u8; 4] = std::array::from_fn(|j| {
            self.snap.rows[..n]
                .iter()
                .map(|r| bar_form(BAR_LABEL[j], r.bars[j].0, r.bars[j].1, fits))
                .max()
                .unwrap_or(0)
        });
        for r in &self.snap.rows[..n] {
            for (j, &(cur, max)) in r.bars.iter().enumerate() {
                nums.push(bar_text(BAR_LABEL[j], cur, max, forms[j]));
            }
        }
        let mut texts = Vec::with_capacity(n * 7);
        for (i, r) in self.snap.rows[..n].iter().enumerate() {
            let (y, h) = row_box(i, n, a, max_row(m));
            if self.hover == Some(i) {
                c.fill(a.x - pad, y, a.w + 2 * pad, h - pad, HOVER);
            }
            let ty = y + pad;
            let by = ty + m.body * 3 / 2;
            // The name takes the whole row unless a LEVEL UP or conditions share it (narrow bars, 1920×1080).
            let name_w = if r.nc > 0 || (r.ready && r.alive) {
                a.w * 2 / 5
            } else {
                a.w
            };
            let bh = (h - (by - y) - 2 * pad).clamp(2, m.body * 5 / 4);
            texts.push(
                Text::new(a.x, ty, m.body, if r.alive { NAME } else { DIM }, &names[i])
                    .bold()
                    .width(name_w),
            );
            let mut cx = a.x + name_w + gap;
            if r.ready && r.alive {
                texts
                    .push(Text::new(cx, ty + (m.body - small) / 2, small, GOLD, "LEVEL UP").bold());
                cx += crate::draw::text_width(small, true, "LEVEL UP") + gap;
            }
            if r.nc > 0 {
                texts.push(
                    Text::new(
                        cx,
                        ty + (m.body - small) / 2,
                        small,
                        if r.alive { COND } else { DIM },
                        &conds[i],
                    )
                    .width((a.x + a.w - cx).max(0))
                    .right(),
                );
            }
            for (j, &(cur, max)) in r.bars.iter().enumerate() {
                let bx = a.x + j as i32 * (bw + gap);
                c.fill(bx, by, bw, bh, TRACK);
                let col = if r.alive { BAR[j] } else { 0x3A_3E44 };
                c.fill(bx, by, fill_width(cur, max, bw), bh, col);
                texts.push(
                    Text::new(
                        bx,
                        by + (bh - small * 3 / 2) / 2,
                        small,
                        if r.alive { NAME } else { DIM },
                        &nums[i * 4 + j],
                    )
                    .width(bw)
                    .center(),
                );
            }
        }
        c.text(&texts);
    }

    fn mouse(&mut self, msg: u32, _wp: usize, _x: i32, y: i32, a: Area) -> bool {
        let n = self.snap.n as usize;
        let at = if msg == LEAVE {
            None
        } else {
            row_at(y, n, a, self.max_h)
        };
        match msg {
            WM_LBUTTONDOWN => {
                if let Some(i) = at {
                    game::request(game::Request::Review(self.snap.rows[i].rec as usize));
                }
                false
            }
            WM_MOUSEMOVE | LEAVE => {
                let changed = at != self.hover;
                self.hover = at;
                changed
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.snap = Snap::default();
        self.hover = None;
    }
}

/// A condition's short name (the info mod's table, combat.md).
/// A bar's text in form 0 "HP 12/20", 1 "12/20" or 2 "12".
pub fn bar_text(label: &str, cur: i16, max: i16, form: u8) -> String {
    match form {
        0 => format!("{label} {cur}/{max}"),
        1 => format!("{cur}/{max}"),
        _ => cur.to_string(),
    }
}

/// The first form of a bar's text that fits (narrow bars, 1920×1080, drop the label, then the maximum).
pub fn bar_form(label: &str, cur: i16, max: i16, fits: impl Fn(&str) -> bool) -> u8 {
    (0..2)
        .find(|&f| fits(&bar_text(label, cur, max, f)))
        .unwrap_or(2)
}

fn cond_name(k: u8) -> &'static str {
    grim_mod_info::explore::CONDITION_NAMES
        .get(k as usize)
        .copied()
        .unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Area = Area {
        x: 10,
        y: 50,
        w: 700,
        h: 640,
    };

    #[test]
    fn rows_share_the_body() {
        assert_eq!(row_box(0, 8, A, 1000), (50, 80));
        assert_eq!(row_box(7, 8, A, 1000), (50 + 7 * 80, 80));
        // Capped: a short party doesn't stretch.
        assert_eq!(row_box(1, 2, A, 96), (50 + 96, 96));
        assert_eq!(row_at(49, 8, A, 1000), None);
        assert_eq!(row_at(50, 8, A, 1000), Some(0));
        assert_eq!(row_at(129, 8, A, 1000), Some(0));
        assert_eq!(row_at(130, 8, A, 1000), Some(1));
        assert_eq!(row_at(689, 8, A, 1000), Some(7));
        assert_eq!(row_at(690, 8, A, 1000), None);
        assert_eq!(row_at(300, 2, A, 96), None);
    }

    #[test]
    fn bar_text_shortens() {
        let fits = |n: usize| move |t: &str| t.len() <= n;
        assert_eq!(bar_form("HP", 12, 20, fits(9)), 0);
        assert_eq!(bar_form("HP", 12, 20, fits(6)), 1);
        assert_eq!(bar_form("HP", 12, 20, fits(3)), 2);
        assert_eq!(bar_text("HP", 12, 20, 0), "HP 12/20");
        assert_eq!(bar_text("HP", 12, 20, 1), "12/20");
        assert_eq!(bar_text("HP", 12, 20, 2), "12");
    }

    #[test]
    fn bars_clamp() {
        assert_eq!(fill_width(5, 10, 100), 50);
        assert_eq!(fill_width(-3, 10, 100), 0);
        assert_eq!(fill_width(20, 10, 100), 100);
        assert_eq!(fill_width(5, 0, 100), 0);
    }

    #[test]
    fn screen_order_or_record_order() {
        let recs = [
            Some(1),
            Some(0),
            Some(3),
            Some(2),
            Some(5),
            Some(4),
            Some(7),
            Some(6),
        ];
        assert_eq!(order(&recs), [1, 0, 3, 2, 5, 4, 7, 6]);
        let mut bad = recs;
        bad[3] = Some(1);
        assert_eq!(order(&bad), [0, 1, 2, 3, 4, 5, 6, 7]);
        bad[3] = None;
        assert_eq!(order(&bad), [0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn snapshot_compares_by_value() {
        let mut a = Snap {
            n: 1,
            ..Default::default()
        };
        a.rows[0].bars[0] = (10, 20);
        let mut b = a;
        assert_eq!(a, b);
        b.rows[0].bars[0].0 = 9;
        assert_ne!(a, b);
        b = a;
        b.rows[0].conds[0] = (17, 3);
        b.rows[0].nc = 1;
        assert_ne!(a, b);
        let mut r = Row::default();
        r.name[..5].copy_from_slice(b"Zolt\x01");
        assert_eq!(r.name(), "Zolt");
    }
}
