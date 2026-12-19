//! The party panel: the eight characters in the game's screen order, a row each: name, hit points, spirit,
//! vitality and magic as bars with current/maximum under their full names (s65), the active conditions with their strength, a "LEVEL UP"
//! marker when points wait to be spent or a level is due (game-fixes `levelup_on_demand`), dead characters greyed.
//! A left click opens that character's review screen (as a click on the portrait does, exploring only).
//! docs/re/side-panels-data.md section 2, side-panels.md.
//!
//! `poll` reads the records into a fixed snapshot (no allocation) and repaints only when it changed.

use super::{Area, LEAVE, Metrics, View, WM_LBUTTONDOWN, WM_MOUSEMOVE};
use crate::draw::{Canvas, Text, glyph_h, text_width};
use crate::game;
use grim_runtime::toml;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Dead characters, and conditions and LEVEL UP keep their own colours whatever the text colour.
const DIM: u32 = 0x80_7868;
const GOLD: u32 = 0xF0_C850;
const COND: u32 = 0xE8_A868;
/// Hover: the row lit a little.
const HOVER: u32 = 0xC8_B490;
/// Hit points, spirit, vitality, magic: spelt out above the bars (user, s64), or the character boxes' own short
/// labels where a bar is too narrow for the full names at a readable size (1920×1080 with two panels a bar).
const BAR_LABEL: [&str; 4] = ["HIT POINTS", "SPIRIT", "VITALITY", "MAGIC"];
const BAR_SHORT: [&str; 4] = ["HPS", "SPI", "VIT", "MAG"];

/// The party window's text colours (`party_text`, s65): (setting value, names, bar names, numbers).
pub const TEXT_COLOURS: [(&str, u32, u32, u32); 8] = [
    ("game", 0xE6_DCC0, 0xC8_BCA0, 0xFF_FFFF),
    ("white", 0xFF_FFFF, 0xFF_FFFF, 0xFF_FFFF),
    ("black", 0x00_0000, 0x00_0000, 0x00_0000),
    ("gold", 0xF0_C850, 0xF0_C850, 0xF0_C850),
    ("blue", 0xB6_CADB, 0xB6_CADB, 0xB6_CADB),
    ("parchment", 0xDA_C8A1, 0xDA_C8A1, 0xDA_C8A1),
    ("green", 0x98_E080, 0x98_E080, 0x98_E080),
    ("red", 0xF0_8068, 0xF0_8068, 0xF0_8068),
];

static TEXT: AtomicUsize = AtomicUsize::new(0);

/// Reads `party_text` (absent: "game").
pub fn set_text(v: Option<&toml::Value>) -> Result<(), String> {
    let name = match v {
        None => "game",
        Some(toml::Value::String(s)) => s.trim(),
        Some(other) => return Err(format!("party_text: expected a colour name, got {other}")),
    };
    let i = TEXT_COLOURS
        .iter()
        .position(|c| c.0.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let all: Vec<&str> = TEXT_COLOURS.iter().map(|c| c.0).collect();
            format!(
                "party_text: unknown colour \"{name}\" (one of {})",
                all.join(", ")
            )
        })?;
    TEXT.store(i, Ordering::Relaxed);
    Ok(())
}

fn colours() -> (u32, u32, u32) {
    let c = TEXT_COLOURS[TEXT.load(Ordering::Relaxed).min(TEXT_COLOURS.len() - 1)];
    (c.1, c.2, c.3)
}

// Record fields (side-panels-data.md section 2; rig-checked s62).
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
        let end = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        grim_runtime::text::decode(&self.name[..end])
            .chars()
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

/// The glyph heights a row is built from: name, bar name, the bar's numbers at their wanted and smallest size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heights {
    pub name: i32,
    pub label: i32,
    pub value: i32,
    pub value_min: i32,
}

/// Where a row's parts go: the name's glyph top, each bar line's label top and bar top (`lines` of them: 1 with
/// four bars side by side, 2 with two), the bar height. Gaps share what the row leaves, up to `pad` each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowPlan {
    pub name: i32,
    pub label: [i32; 2],
    pub bar: [i32; 2],
    pub bh: i32,
}

/// A bar's height for numbers `g` pixels high: a pixel of track above and below, the shadow, a pixel spare.
fn bar_h(g: i32) -> i32 {
    g + 4
}

/// The height a row wants (`pad` gaps).
pub fn row_want(hs: Heights, lines: i32, pad: i32) -> i32 {
    hs.name + lines * (hs.label + bar_h(hs.value)) + (2 * lines + 2) * pad
}

/// The least height a row can take (one-pixel gaps, numbers at their smallest). Without bar names (`label` 0,
/// [`Form::Header`]) a bar follows the name or the bar above after one gap.
pub fn row_least(hs: Heights, lines: i32) -> i32 {
    hs.name + lines * (hs.label + bar_h(hs.value_min)) + gaps_least(hs, lines)
}

/// The gaps a row needs at the least: above the name, after it and after each bar name; none below the last bar
/// (the next row's first gap is there).
fn gaps_least(hs: Heights, lines: i32) -> i32 {
    if hs.label > 0 {
        2 * lines + 1
    } else {
        lines + 1
    }
}

/// How the rows are laid out (s105). `Labelled`: each row with its own bar names over the bars. `Header`: the bar
/// names once above the rows, which hold only the name and the bars (rows too short for the names: 768 px high
/// with two panels in a bar). `OneLine`: the name and the four bars side by side under that header, LEVEL UP and
/// conditions only marked "+" and "!" after the name (shorter still: three panels in a bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Labelled,
    Header,
    OneLine,
}

/// A one-line row's least height: the taller of the name and the smallest bar, and a pixel between rows.
pub fn line_least(hs: Heights) -> i32 {
    hs.name.max(bar_h(hs.value_min)) + 1
}

/// The layout of `n` rows in a body `body_h` high: the form, the header's height (0 without one) and the rows
/// shown: all of them, unless not even one-line rows fit (four or more panels in a short bar); then the first that
/// do. The two-line layout (`lines` 2) is only picked where it fits, so the header holds one line of names.
pub fn choose(body_h: i32, n: i32, hs: Heights, lines: i32) -> (Form, i32, i32) {
    let n = n.max(1);
    if row_least(hs, lines) <= body_h / n {
        return (Form::Labelled, 0, n);
    }
    let head = hs.label + 1;
    let bare = Heights { label: 0, ..hs };
    if row_least(bare, lines) <= (body_h - head) / n {
        return (Form::Header, head, n);
    }
    (
        Form::OneLine,
        head,
        n.min(((body_h - head) / line_least(hs)).max(0)),
    )
}

/// The height a row of `form` is capped at (a short party's rows are no taller).
pub fn row_cap(form: Form, hs: Heights, lines: i32, pad: i32) -> i32 {
    match form {
        Form::Labelled => row_want(hs, lines, pad),
        Form::Header => row_want(Heights { label: 0, ..hs }, lines, pad),
        Form::OneLine => line_least(hs) + 2 * pad,
    }
}

/// A one-line row's name glyph top, bar tops (one line) and bar height, centred in the row less its last pixel.
pub fn one_line(y: i32, h: i32, hs: Heights) -> (i32, [i32; 2], i32) {
    let bh = (h - 1).clamp(bar_h(hs.value_min), bar_h(hs.value));
    let top = y + (h - 1 - bh) / 2;
    (y + (h - 1 - hs.name) / 2, [top, top], bh)
}

pub fn plan(y: i32, h: i32, hs: Heights, lines: i32, pad: i32) -> RowPlan {
    let fixed = hs.name + lines * hs.label;
    // The bars as tall as the numbers want, shrinking to the smallest numbers before the gaps go below a pixel.
    let bh =
        ((h - fixed - gaps_least(hs, lines)) / lines).clamp(bar_h(hs.value_min), bar_h(hs.value));
    let gaps = if hs.label > 0 {
        2 * lines + 2
    } else {
        lines + 2
    };
    let g = ((h - fixed - lines * bh) / gaps).clamp(1, pad.max(1));
    let mut p = RowPlan {
        name: y + g,
        label: [0; 2],
        bar: [0; 2],
        bh,
    };
    let mut yy = p.name + hs.name + g;
    for l in 0..lines.clamp(1, 2) as usize {
        p.label[l] = yy;
        p.bar[l] = if hs.label > 0 {
            yy + hs.label + g.min(2)
        } else {
            yy
        };
        yy = p.bar[l] + bh + g;
    }
    p
}

/// The size to draw the bar names at in bars `bw` wide: the largest up to `want` at which every name fits, given
/// the widest name's width `w_ref` at size `ref_size`; `None` below `least` (where the game's fonts blur).
pub fn label_size(bw: i32, want: i32, least: i32, ref_size: i32, w_ref: i32) -> Option<i32> {
    if w_ref <= 0 {
        return Some(want);
    }
    let fit = ref_size * bw / w_ref;
    (fit >= least).then(|| fit.min(want).max(least))
}

pub struct Party {
    snap: Snap,
    hover: Option<usize>,
    /// The row height cap of the last paint (for the mouse's hit test).
    max_h: i32,
    /// The header's height and the rows shown in the last paint (for the hit test too).
    head: i32,
    shown: usize,
}

impl Party {
    pub fn new() -> Party {
        Party {
            snap: Snap::default(),
            hover: None,
            max_h: i32::MAX,
            head: 0,
            shown: 0,
        }
    }

    /// Reads the records (window thread; plain fields of the party block, see side-panels-data.md section 1).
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
                // Points to spend, spells to scribe, or a level waiting (game-fixes `levelup_on_demand`).
                row.ready = pools > 0
                    || game::rd::<i16>(r + BONUS) > 0
                    || game::rd::<i16>(r + SPELLS_TO_SCRIBE) > 0
                    || grim_mod_game_fixes::levelup::due(r);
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
        let (name_col, label_col, value_col) = colours();
        if n == 0 {
            self.max_h = i32::MAX;
            self.shown = 0;
            c.text(&[Text::new(a.x, a.y, m.body, DIM, "No party.").width(a.w)]);
            return;
        }
        let small = m.body * 4 / 5;
        let pad = (m.body / 6).max(1);
        let gap = (m.body / 3).max(2);
        // Bar names: the light font (DATA), at most three fifths of the body size, never below the font's own.
        let least = glyph_h(1, false).max(8);
        let ref_size = glyph_h(10, false);
        let widest = |l: &[&str; 4]| {
            l.iter()
                .map(|t| text_width(ref_size, false, t))
                .max()
                .unwrap_or(0)
        };
        let want = (m.body * 3 / 5).max(least);
        let hs = |ls: i32| Heights {
            name: glyph_h(m.body, true),
            label: glyph_h(ls, false),
            value: glyph_h(small, true),
            value_min: glyph_h(1, true),
        };
        let room = a.h / n as i32;
        let bw4 = (a.w - 3 * gap) / 4;
        let bw2 = (a.w - gap) / 2;
        // Four bars side by side under their full names; else two by two where the rows have the height; else
        // four under the short names.
        let (cols, labels, ls) = match label_size(bw4, want, least, ref_size, widest(&BAR_LABEL)) {
            Some(ls) => (4, &BAR_LABEL, ls),
            None => match label_size(bw2, want, least, ref_size, widest(&BAR_LABEL)) {
                Some(ls) if row_least(hs(ls), 2) <= room => (2, &BAR_LABEL, ls),
                _ => (
                    4,
                    &BAR_SHORT,
                    label_size(bw4, want, least, ref_size, widest(&BAR_SHORT)).unwrap_or(least),
                ),
            },
        };
        let lines = 4 / cols as i32;
        let (form, head, shown) = choose(a.h, n as i32, hs(ls), lines);
        // One-line rows: the name in the left third, the four bars beside it under the short names, two pixels
        // apart (room for a three-digit number at 1920x1080).
        let name_w1 = a.w / 3;
        let bw1 = (a.w - name_w1 - gap - 6) / 4;
        let (labels, ls) = if form == Form::OneLine {
            let w = widest(&BAR_SHORT);
            (
                &BAR_SHORT,
                // No larger than the header `choose` made room for.
                label_size(bw1, want, least, ref_size, w)
                    .unwrap_or(least)
                    .min(ls),
            )
        } else {
            (labels, ls)
        };
        let hs = hs(ls);
        // The rows' heights: without bar names under a header (the names drawn there once).
        let rhs = if form == Form::Labelled {
            hs
        } else {
            Heights { label: 0, ..hs }
        };
        let bw = match form {
            Form::OneLine => bw1,
            _ if cols == 4 => bw4,
            _ => bw2,
        };
        let (bx0, gap) = if form == Form::OneLine {
            (a.x + name_w1 + gap, 2)
        } else {
            (a.x, gap)
        };
        let shown = shown as usize;
        let ra = Area {
            y: a.y + head,
            h: a.h - head,
            ..a
        };
        self.max_h = row_cap(form, hs, lines, pad);
        self.head = head;
        self.shown = shown;
        // Where a row's name and bars go: (name's glyph top, bar tops, bar height).
        let place = |y: i32, h: i32| -> (i32, [i32; 2], i32) {
            if form == Form::OneLine {
                one_line(y, h, hs)
            } else {
                let p = plan(y, h, rhs, lines, pad);
                (p.name, p.bar, p.bh)
            }
        };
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
        // The numbers' size: as the bars allow (all rows share the height).
        let (_, rh0) = row_box(0, shown, ra, self.max_h);
        let vsize = (place(0, rh0).2 - 4).min(small);
        // One form per column, the longest every row's value fits in, so the rows read alike.
        let fits = |t: &str| text_width(vsize, true, t) <= bw - 2;
        let forms: [u8; 4] = std::array::from_fn(|j| {
            self.snap.rows[..n]
                .iter()
                .map(|r| bar_form(r.bars[j].0, r.bars[j].1, fits))
                .max()
                .unwrap_or(1)
        });
        for r in &self.snap.rows[..n] {
            for (j, &(cur, max)) in r.bars.iter().enumerate() {
                nums.push(bar_text(cur, max, forms[j]));
            }
        }
        // Text boxes put the glyphs' cell size/8 below their top.
        let at = |top: i32, size: i32| top - size / 8;
        let mut texts = Vec::with_capacity(n * 11 + 4);
        if form != Form::Labelled {
            for (j, l) in labels.iter().enumerate() {
                texts.push(
                    Text::new(bx0 + j as i32 * (bw + gap), at(a.y, ls), ls, label_col, l)
                        .width(bw)
                        .shadow()
                        .center(),
                );
            }
        }
        // Characters left out (four or more panels in a short bar): how many, at the header's left.
        let hidden = format!("+{} more", n - shown);
        if shown < n {
            texts.push(Text::new(a.x, at(a.y, ls), ls, DIM, &hidden).width(bx0 - a.x - gap));
        }
        for (i, r) in self.snap.rows[..shown].iter().enumerate() {
            let (y, h) = row_box(i, shown, ra, self.max_h);
            let (name_y, bar_y, bh) = place(y, h);
            if self.hover == Some(i) {
                c.tint(a.x - pad, y, a.w + 2 * pad, h, HOVER, 40);
            }
            // The name takes the whole row unless a LEVEL UP or conditions share it (narrow bars, 1920×1080), or
            // the bars do (one-line rows, its left third; LEVEL UP and conditions only marked there).
            // One-line rows mark LEVEL UP with a gold "+" and conditions with an orange "!" after the name.
            let marks: &[(&str, u32)] = match (r.ready && r.alive, r.nc > 0 && r.alive) {
                _ if form != Form::OneLine => &[],
                (true, true) => &[("+", GOLD), ("!", COND)],
                (true, false) => &[("+", GOLD)],
                (false, true) => &[("!", COND)],
                (false, false) => &[],
            };
            let marks_w: i32 = marks
                .iter()
                .map(|(s, _)| text_width(m.body, true, s) + 1)
                .sum();
            let name_w = if form == Form::OneLine {
                name_w1 - marks_w
            } else if r.nc > 0 || (r.ready && r.alive) {
                a.w * 2 / 5
            } else {
                a.w
            };
            texts.push(
                Text::new(
                    a.x,
                    at(name_y, m.body),
                    m.body,
                    if r.alive { name_col } else { DIM },
                    &names[i],
                )
                .bold()
                .shadow()
                .width(name_w),
            );
            let mut mx = a.x + text_width(m.body, true, &names[i]).min(name_w) + 1;
            for &(s, col) in marks {
                texts.push(
                    Text::new(mx, at(name_y, m.body), m.body, col, s)
                        .bold()
                        .shadow(),
                );
                mx += text_width(m.body, true, s) + 1;
            }
            // LEVEL UP and conditions: on the name's line, their glyphs' feet on the name's.
            let sy = at(name_y + hs.name - glyph_h(small, true), small);
            let mut cx = a.x + name_w + gap;
            let tags = form != Form::OneLine;
            if tags && r.ready && r.alive {
                texts.push(Text::new(cx, sy, small, GOLD, "LEVEL UP").bold().shadow());
                cx += text_width(small, true, "LEVEL UP") + gap;
            }
            if tags && r.nc > 0 {
                texts.push(
                    Text::new(cx, sy, small, if r.alive { COND } else { DIM }, &conds[i])
                        .width((a.x + a.w - cx).max(0))
                        .shadow()
                        .right(),
                );
            }
            for (j, &(cur, max)) in r.bars.iter().enumerate() {
                let (col, line) = if form == Form::Labelled {
                    (j % cols, j / cols)
                } else {
                    (j, 0)
                };
                let bx = bx0 + col as i32 * (bw + gap);
                let by = bar_y[line];
                if form == Form::Labelled {
                    texts.push(
                        Text::new(
                            bx,
                            at(plan(y, h, hs, lines, pad).label[line], ls),
                            ls,
                            if r.alive { label_col } else { DIM },
                            labels[j],
                        )
                        .width(bw)
                        .shadow()
                        .center(),
                    );
                }
                crate::skin::bar(c, bx, by, bw, bh, j, fill_width(cur, max, bw - 2), r.alive);
                let vg = glyph_h(vsize, true);
                texts.push(
                    Text::new(
                        bx,
                        at(by + (bh - vg - 1) / 2, vsize),
                        vsize,
                        if r.alive { value_col } else { DIM },
                        &nums[i * 4 + j],
                    )
                    .width(bw)
                    .bold()
                    .shadow()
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
            let ra = Area {
                y: a.y + self.head,
                h: a.h - self.head,
                ..a
            };
            row_at(y, self.shown.min(n), ra, self.max_h)
        };
        match msg {
            WM_LBUTTONDOWN => {
                if let Some(i) = at {
                    let rec = self.snap.rows[i].rec as usize;
                    // A quick-bar item chosen: this character uses it (PLAN 2.101); else the review screen.
                    if !crate::quick::target(game::Who::Record(rec)) {
                        game::request(game::Request::Review(rec));
                    }
                }
                false
            }
            super::WM_RBUTTONDOWN => {
                crate::quick::disarm();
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

/// A bar's text in form 1 "12/20", 2 "12" or 3 none (the bar's name is above it since s65).
pub fn bar_text(cur: i16, max: i16, form: u8) -> String {
    match form {
        1 => format!("{cur}/{max}"),
        2 => cur.to_string(),
        _ => String::new(),
    }
}

/// The first form of a bar's text that fits (narrow bars drop the maximum, the narrowest the number: one-line rows,
/// s105).
pub fn bar_form(cur: i16, max: i16, fits: impl Fn(&str) -> bool) -> u8 {
    if fits(&bar_text(cur, max, 1)) {
        1
    } else if fits(&bar_text(cur, max, 2)) {
        2
    } else {
        3
    }
}

/// A condition's short name (the info mod's table, combat.md).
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
        assert_eq!(bar_form(12, 20, fits(6)), 1);
        assert_eq!(bar_form(12, 20, fits(3)), 2);
        assert_eq!(bar_text(12, 20, 1), "12/20");
        assert_eq!(bar_text(12, 20, 2), "12");
        assert_eq!(bar_form(100, 100, fits(2)), 3);
        assert_eq!(bar_text(100, 100, 3), "");
    }

    /// The game fonts' heights (INFOFONT 17, DATA 15) at the three sizes looked at (s64 metrics).
    fn hs(body: i32, ls: i32) -> Heights {
        Heights {
            name: body.max(17),
            label: ls.max(15),
            value: (body * 4 / 5).max(17),
            value_min: 17,
        }
    }

    #[test]
    fn rows_hold_name_label_and_bar() {
        // 3440×1440: body 28, rows ~79 px: everything at its wanted size, the numbers inside the bar.
        let h = hs(28, 16);
        let p = plan(0, 79, h, 1, 4);
        assert!(p.label[0] >= p.name + h.name && p.bar[0] >= p.label[0] + h.label);
        assert!(p.bar[0] + p.bh <= 79, "{p:?}");
        assert!(p.bh >= h.value_min + 4);
        // 1920×1080: body 15, rows ~59 px, one line of four bars.
        let h = hs(15, 15);
        assert!(row_least(h, 1) <= 59);
        let p = plan(0, 59, h, 1, 2);
        assert!(p.bar[0] + p.bh <= 59 && p.bh >= 21, "{p:?}");
        // Two lines of two bars want more than a 59 px row.
        assert!(row_least(h, 2) > 59);
        let p = plan(0, row_least(h, 2), h, 2, 2);
        assert!(
            p.label[1] >= p.bar[0] + p.bh && p.bar[1] + p.bh <= row_least(h, 2),
            "{p:?}"
        );
        // A short party: rows capped at what they want.
        assert_eq!(row_want(h, 1, 2), 17 + 15 + 21 + 4 * 2);
    }

    #[test]
    fn short_bodies_drop_to_a_header_then_one_line() {
        // 1504x768, two panels a bar: body 337 px, 8 rows of 42; the bar names don't fit in each row (s105).
        let h = hs(13, 15);
        assert_eq!(choose(337, 8, h, 1), (Form::Header, 16, 8));
        // The least body the header fits is 336 (16 + 8 x 40); a pixel less and the rows go to one line.
        assert_eq!(choose(336, 8, h, 1).0, Form::Header);
        assert_eq!(choose(335, 8, h, 1).0, Form::OneLine);
        // Six or seven characters: 56 and 48 px rows; at 56 the names fit again.
        assert_eq!(choose(337, 6, h, 1).0, Form::Labelled);
        assert_eq!(choose(337, 7, h, 1).0, Form::Header);
        // 1920x1080 (rows ~59) and 3440x1440 (~79) keep their names in the rows.
        assert_eq!(choose(8 * 59, 8, hs(15, 15), 1).0, Form::Labelled);
        assert_eq!(choose(8 * 79, 8, hs(28, 16), 1).0, Form::Labelled);
        // Three panels a bar at 768: body ~210, one-line rows.
        assert_eq!(choose(210, 8, h, 1), (Form::OneLine, 16, 8));
        // Four: not even one-line rows for all eight; the first that fit.
        assert_eq!(choose(147, 8, h, 1), (Form::OneLine, 16, 5));
    }

    #[test]
    fn rows_never_overlap() {
        let pad = 2;
        for h in [hs(13, 15), hs(15, 15), hs(28, 16)] {
            for body in 60..=800 {
                for n in 1..=8 {
                    let a = Area {
                        x: 0,
                        y: 30,
                        w: 200,
                        h: body,
                    };
                    let (form, head, shown) = choose(body, n, h, 1);
                    let ra = Area {
                        y: a.y + head,
                        h: a.h - head,
                        ..a
                    };
                    let bare = Heights { label: 0, ..h };
                    let max_h = row_cap(form, h, 1, pad);
                    if line_least(h) * n + head <= body {
                        assert_eq!(shown, n, "{body} {n} {form:?}");
                    }
                    for i in 0..shown as usize {
                        let (y, rh) = row_box(i, shown as usize, ra, max_h);
                        let ctx = format!("{form:?} body {body} n {n} row {i} y {y} h {rh}");
                        assert!(y >= a.y + head && y + rh <= a.y + a.h, "{ctx}");
                        let (top, bottom) = match form {
                            Form::OneLine => {
                                let (ny, by, bh) = one_line(y, rh, h);
                                (ny.min(by[0]), (ny + h.name).max(by[0] + bh))
                            }
                            _ => {
                                let rows = if form == Form::Labelled { h } else { bare };
                                let p = plan(y, rh, rows, 1, pad);
                                assert!(p.bar[0] >= p.name + h.name, "{ctx} {p:?}");
                                if form == Form::Labelled {
                                    assert!(p.label[0] >= p.name + h.name, "{ctx} {p:?}");
                                    assert!(p.bar[0] >= p.label[0] + h.label, "{ctx} {p:?}");
                                }
                                (p.name, p.bar[0] + p.bh)
                            }
                        };
                        assert!(top >= y && bottom <= y + rh, "{ctx} {top}..{bottom}");
                    }
                }
            }
        }
    }

    #[test]
    fn label_sizes() {
        // "HIT POINTS" is 74 px in DATA at its own 15 (s65).
        assert_eq!(label_size(165, 17, 15, 15, 74), Some(17));
        assert_eq!(label_size(95, 18, 15, 15, 74), Some(18));
        assert_eq!(label_size(47, 15, 15, 15, 74), None);
        assert_eq!(label_size(100, 15, 15, 15, 74), Some(15));
    }

    #[test]
    fn text_colours() {
        assert_eq!(colours().2, 0xFF_FFFF);
        set_text(Some(&toml::Value::String("Black".into()))).unwrap();
        assert_eq!(colours(), (0, 0, 0));
        assert!(set_text(Some(&toml::Value::String("plaid".into()))).is_err());
        set_text(None).unwrap();
        assert_eq!(colours().0, 0xE6_DCC0);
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
