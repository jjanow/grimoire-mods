//! The quick-use bar's contents and places, in plain code (tested on the host): which of the party's items it
//! lists and in what order, the pins, which copy a use takes, and where the strip and the portraits lie in the
//! game's picture.

use grim_mod_character::tabs::{Category, category_of};

/// What the bar lists: the character screen's Potions, Scrolls and Food tabs (PLAN 2.93).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Potion,
    Scroll,
    Food,
}

/// The bar's kind of an item from its definition (type +6, class +7, place +0xA, critical word +0 bit 0), or None
/// for everything the bar leaves out.
pub fn kind_of(def: &[u8]) -> Option<Kind> {
    let b = |o: usize| def.get(o).copied().unwrap_or(0);
    match category_of(b(6), b(7), b(0xA), b(0) & 1 != 0) {
        Category::Potions => Some(Kind::Potion),
        Category::Scrolls => Some(Kind::Scroll),
        Category::Food => Some(Kind::Food),
        _ => None,
    }
}

/// Copy flags bit 25: identified (ASSAY).
pub const IDENTIFIED: u32 = 1 << 25;
/// Copy flags bit 26: marked as junk (2.97): left off the bar.
pub const JUNK: u32 = 1 << 26;

/// Where a copy lies: a slot of the game's 100 (page 1) or a page item (2.94; its place in the page list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Slot(usize),
    Page(usize),
}

/// One copy the bar can list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub src: Src,
    pub id: u16,
    pub ident: bool,
    /// Items in the stack (a single item: 1).
    pub qty: u32,
    pub kind: Kind,
    pub name: String,
}

/// One cell of the bar: an item kind (id, identified or not) with every copy the party carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u16,
    pub ident: bool,
    pub kind: Kind,
    pub name: String,
    /// Items in all (stacks summed).
    pub count: u32,
    pub pinned: bool,
}

impl Entry {
    pub fn key(&self) -> (u16, bool) {
        (self.id, self.ident)
    }
}

/// The bar's cells: the copies grouped by (id, identified); pinned ids first in the pins' order, then potions,
/// scrolls, food, each by name.
pub fn build(seen: &[Seen], pins: &[u16]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for s in seen {
        if let Some(e) = out.iter_mut().find(|e| e.id == s.id && e.ident == s.ident) {
            e.count += s.qty.max(1);
        } else {
            out.push(Entry {
                id: s.id,
                ident: s.ident,
                kind: s.kind,
                name: s.name.clone(),
                count: s.qty.max(1),
                pinned: pins.contains(&s.id),
            });
        }
    }
    let rank = |e: &Entry| pins.iter().position(|&p| p == e.id).unwrap_or(usize::MAX);
    out.sort_by(|a, b| {
        (rank(a), a.kind, &a.name, a.id, !a.ident).cmp(&(rank(b), b.kind, &b.name, b.id, !b.ident))
    });
    out
}

/// The copy a use takes: one on page 1 before a page item, the smallest stack first, then the first place.
pub fn pick(seen: &[Seen], id: u16, ident: bool) -> Option<Src> {
    seen.iter()
        .filter(|s| s.id == id && s.ident == ident)
        .min_by_key(|s| match s.src {
            Src::Slot(i) => (0, s.qty, i),
            Src::Page(p) => (1, s.qty, p),
        })
        .map(|s| s.src)
}

/// A right click on an item: pinned, it is unpinned; else it goes to the front of the pins.
pub fn toggle_pin(pins: &mut Vec<u16>, id: u16) {
    if let Some(i) = pins.iter().position(|&p| p == id) {
        pins.remove(i);
    } else {
        pins.insert(0, id);
    }
}

/// The pins file (`mods\quick-bar.txt`): an item id at the start of each line, the rest of the line (the item's
/// name) and lines starting with `#` ignored.
pub fn parse_pins(text: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('#') {
            continue;
        }
        let digits: String = l.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(id) = digits.parse::<u16>()
            && id != 0
            && !out.contains(&id)
        {
            out.push(id);
        }
    }
    out
}

pub fn format_pins(pins: &[(u16, String)]) -> String {
    let mut s = String::from(
        "# The quick-use bar's pinned items, first to last: an item id, then its name (only the id counts).\r\n\
         # A right click on an item in the bar pins or unpins it.\r\n",
    );
    for (id, name) in pins {
        s += &format!("{id} {name}\r\n");
    }
    s
}

// ---- places in the game's picture (1024 x 768) ----

/// The strip on a screen without side bars: over the Grimoire title between the moon and the dice buttons, the
/// only part of the exploring screen that is picture only (no button, no text the game writes).
pub const STRIP: [i32; 4] = [318, 552, 388, 58];
/// A strip cell (the game's item bar cells are 36 x 46).
pub const CELL_W: i32 = 38;
pub const CELL_H: i32 = 50;
/// The page arrows at the strip's ends.
pub const ARROW_W: i32 = 14;

/// The strip's cells that fit between its arrows.
pub fn strip_cells() -> usize {
    ((STRIP[2] - 2 * ARROW_W) / CELL_W) as usize
}

/// What lies at game pixel (x, y) in the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripHit {
    /// Visible cell k (add the scroll for the entry).
    Cell(usize),
    Back,
    Forward,
    /// Inside the strip, between things.
    Gap,
}

pub fn strip_hit(x: i32, y: i32) -> Option<StripHit> {
    let [sx, sy, sw, sh] = STRIP;
    if x < sx || y < sy || x >= sx + sw || y >= sy + sh {
        return None;
    }
    if x < sx + ARROW_W {
        return Some(StripHit::Back);
    }
    if x >= sx + sw - ARROW_W {
        return Some(StripHit::Forward);
    }
    let n = strip_cells() as i32;
    let x0 = strip_cells_x();
    let k = (x - x0).div_euclid(CELL_W);
    Some(
        if x >= x0 && k < n && y >= cell_y() && y < cell_y() + CELL_H {
            StripHit::Cell(k as usize)
        } else {
            StripHit::Gap
        },
    )
}

/// The first cell's left edge (the cells centred between the arrows).
pub fn strip_cells_x() -> i32 {
    let inner = STRIP[2] - 2 * ARROW_W;
    STRIP[0] + ARROW_W + (inner - strip_cells() as i32 * CELL_W) / 2
}

pub fn cell_y() -> i32 {
    STRIP[1] + (STRIP[3] - CELL_H) / 2
}

/// The eight character panels of the exploring screen (x, y, w, h): two columns of four, panel i = row i / 2,
/// left (even) or right (odd), the order of the screen's panel list (side-panels-data.md section 2).
pub fn panel_rect(i: usize) -> [i32; 4] {
    let x = if i.is_multiple_of(2) { 10 } else { 814 };
    [x, 8 + (i / 2) as i32 * 188, 200, 180]
}

/// The character panel at game pixel (x, y).
pub fn panel_at(x: i32, y: i32) -> Option<usize> {
    (0..8).find(|&i| {
        let r = panel_rect(i);
        x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
    })
}

/// Scroll position after a step of `d` (cells or rows), kept so the last page stays full.
pub fn scroll(pos: usize, d: i32, n: usize, shown: usize) -> usize {
    let max = n.saturating_sub(shown);
    (pos as i64 + i64::from(d)).clamp(0, max as i64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(src: Src, id: u16, ident: bool, qty: u32, kind: Kind, name: &str) -> Seen {
        Seen {
            src,
            id,
            ident,
            qty,
            kind,
            name: name.into(),
        }
    }

    #[test]
    fn groups_and_orders() {
        let s = [
            seen(Src::Slot(3), 40, true, 2, Kind::Scroll, "Fire"),
            seen(Src::Slot(5), 10, true, 3, Kind::Potion, "Heal"),
            seen(Src::Page(0), 10, true, 4, Kind::Potion, "Heal"),
            seen(Src::Slot(7), 10, false, 0, Kind::Potion, "Potion"),
            seen(Src::Slot(9), 77, true, 1, Kind::Food, "Bread"),
            seen(Src::Slot(1), 12, true, 1, Kind::Potion, "Antidote"),
        ];
        let e = build(&s, &[]);
        let keys: Vec<_> = e.iter().map(|e| (e.id, e.ident, e.count)).collect();
        assert_eq!(
            keys,
            vec![
                (12, true, 1),
                (10, true, 7),
                (10, false, 1),
                (40, true, 2),
                (77, true, 1)
            ]
        );
        // Pins first, newest pin first.
        let mut pins = vec![];
        toggle_pin(&mut pins, 40);
        toggle_pin(&mut pins, 77);
        let e = build(&s, &pins);
        assert_eq!(e[0].id, 77);
        assert_eq!(e[1].id, 40);
        assert!(e[0].pinned && e[1].pinned && !e[2].pinned);
        toggle_pin(&mut pins, 77);
        assert_eq!(pins, vec![40]);
    }

    #[test]
    fn picks_page_one_smallest() {
        let s = [
            seen(Src::Page(0), 10, true, 1, Kind::Potion, "Heal"),
            seen(Src::Slot(5), 10, true, 3, Kind::Potion, "Heal"),
            seen(Src::Slot(8), 10, true, 2, Kind::Potion, "Heal"),
            seen(Src::Slot(2), 10, false, 1, Kind::Potion, "Potion"),
        ];
        assert_eq!(pick(&s, 10, true), Some(Src::Slot(8)));
        assert_eq!(pick(&s[..1], 10, true), Some(Src::Page(0)));
        assert_eq!(pick(&s, 10, false), Some(Src::Slot(2)));
        assert_eq!(pick(&s, 11, true), None);
    }

    #[test]
    fn pins_file() {
        let t = format_pins(&[(40, "Fire".into()), (7, "Bread".into())]);
        assert_eq!(parse_pins(&t), vec![40, 7]);
        assert_eq!(parse_pins("# x\n12 a\n\n12 again\nzz\n0\n9"), vec![12, 9]);
    }

    #[test]
    fn kinds_follow_the_tabs() {
        let mut d = vec![0u8; 0x72];
        d[7] = 19; // potion class
        assert_eq!(kind_of(&d), Some(Kind::Potion));
        d[7] = 13;
        assert_eq!(kind_of(&d), Some(Kind::Scroll));
        d[7] = 5;
        assert_eq!(kind_of(&d), Some(Kind::Food));
        d[7] = 0;
        d[6] = 2;
        assert_eq!(kind_of(&d), None);
    }

    #[test]
    fn strip_places() {
        assert_eq!(strip_cells(), 9);
        let x0 = strip_cells_x();
        assert!(x0 >= STRIP[0] + ARROW_W);
        assert!(x0 + 9 * CELL_W <= STRIP[0] + STRIP[2] - ARROW_W);
        assert_eq!(strip_hit(x0 + 1, cell_y() + 1), Some(StripHit::Cell(0)));
        assert_eq!(
            strip_hit(x0 + CELL_W * 8 + 1, cell_y() + 1),
            Some(StripHit::Cell(8))
        );
        assert_eq!(strip_hit(STRIP[0] + 2, cell_y()), Some(StripHit::Back));
        assert_eq!(
            strip_hit(STRIP[0] + STRIP[2] - 2, cell_y()),
            Some(StripHit::Forward)
        );
        assert_eq!(strip_hit(STRIP[0] - 1, cell_y()), None);
        // Clear of the moon (right edge ~312) and dice (left edge ~708) buttons and the message box (y ~618).
        assert!(STRIP[0] > 312 && STRIP[0] + STRIP[2] < 708 && STRIP[1] + STRIP[3] < 616);
    }

    #[test]
    fn panels() {
        assert_eq!(panel_at(50, 50), Some(0));
        assert_eq!(panel_at(900, 50), Some(1));
        assert_eq!(panel_at(50, 700), Some(6));
        assert_eq!(panel_at(900, 700), Some(7));
        assert_eq!(panel_at(500, 300), None);
        assert_eq!(scroll(0, -1, 20, 9), 0);
        assert_eq!(scroll(10, 5, 20, 9), 11);
        assert_eq!(scroll(0, 1, 5, 9), 0);
    }
}
