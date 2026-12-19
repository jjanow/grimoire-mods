//! The load change before a move (PLAN 2.104): while an item is carried, or pointed at on the Equipment tab, the
//! LOAD line shows the selected character's load after the move it would make and the Encumbrance that gives,
//! in the warning colour when that crosses a step.
//!
//! The numbers are the game's (docs/re/combat.md "Encumbrance", character.md "Max Load"): the load is the worn
//! items' weight (definition short +0x22) x quantity, in tenths of a pound (record +0x26, 0x5F3B40); Encumbrance
//! is 0 up to Max Load, then (load / 10 - max) x 100 / max, clamped to 0..100 (0x5F3510). Steps are where the
//! effects change: any Encumbrance (the condition's stat penalty), 60 % (turns lost), above 90 % (most actions
//! refused). Party items weigh nothing unless `page_weight` (2.94) is on: then the page items' weight, shared
//! equally by the members present (`pages.rs`), lands on every member's load.
//!
//! The moves, as the screen makes them (lib.rs): a party item carried or pointed at goes on the selected character
//! through the game's equip 0x5F4A30, a plain swap that never merges stacks (its old item, and with a two-handed
//! weapon for the Prime hand the Alter hand's item, go to page 1: game-fixes `twohand`); the game's equip check
//! refuses a place holding a cursed item, so `wearable` is false then; a worn item whose curse bits are set stays
//! on (0x5F4C10), else it comes off into page 1 (with page 1 full, `pages::room`'s item makes room on the pages),
//! or into the page cell it is dropped on; a party item dropped on another cell, a page tab or another character's
//! card changes this character's load only through the page share.

use crate::ui::{Hit, Model, Src, State, Tab};

/// The first store slot of the pages (store slot 100 + k is page item k).
const PAGE: usize = 100;
/// Prime and Alter hands.
const PRIME: u8 = 6;
const ALTER: u8 = 7;

/// What `page_weight` needs, read by lib.rs (None with the setting or pages off).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shares {
    /// The members present (the share's divisor).
    pub members: i32,
    /// The page-1 slot that goes to the pages when page 1 is full and something must come in (`pages::room`).
    pub room: Option<usize>,
}

/// The load before and after, tenths of a pound; Max Load in pounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub before: i32,
    pub after: i32,
    pub max: i32,
}

impl Preview {
    pub fn enc_before(&self) -> i32 {
        encumbrance(self.before, self.max)
    }

    pub fn enc_after(&self) -> i32 {
        encumbrance(self.after, self.max)
    }

    /// The step goes up (true) or down (false); None when it stays.
    pub fn crosses(&self) -> Option<bool> {
        let (a, b) = (step(self.enc_before()), step(self.enc_after()));
        (a != b).then_some(b > a)
    }

    /// "LOAD AFTER 61.4 LB, ENCUMBRANCE 12 %" with the step's effect.
    pub fn line(&self) -> String {
        let e = self.enc_after();
        let what = match step(e) {
            0 => String::new(),
            1 => format!(", encumbered {e}%"),
            2 => format!(", encumbered {e}%: loses turns"),
            _ => format!(", encumbered {e}%: most actions refused"),
        };
        format!(
            "After: {}.{} lb{what}",
            self.after.max(0) / 10,
            self.after.max(0) % 10
        )
    }
}

/// Encumbrance from a load in tenths and Max Load in pounds (0x5F3510).
pub fn encumbrance(tenths: i32, max: i32) -> i32 {
    let load = tenths.max(0) / 10;
    if max <= 0 || load <= max {
        0
    } else {
        ((load - max) * 100 / max).clamp(0, 100)
    }
}

/// 0 none, 1 encumbered, 2 from 60 % (turns lost), 3 above 90 % (most actions refused).
pub fn step(enc: i32) -> u8 {
    match enc {
        ..=0 => 0,
        1..=59 => 1,
        60..=90 => 2,
        _ => 3,
    }
}

fn w(m: &Model, i: usize) -> i32 {
    m.store
        .get(i)
        .and_then(|t| t.as_ref())
        .map_or(0, |t| t.weight)
}

fn worn_w(m: &Model, p: u8) -> i32 {
    m.worn
        .get(usize::from(p))
        .and_then(|t| t.as_ref())
        .map_or(0, |t| t.weight)
}

/// The page items' total weight.
fn pages_total(m: &Model) -> i32 {
    m.store.iter().skip(PAGE).flatten().map(|t| t.weight).sum()
}

/// Page 1 has no empty slot.
fn full(m: &Model) -> bool {
    m.store.iter().take(PAGE).all(|t| t.is_some())
}

/// The move the screen would make now: (change of the selected character's worn weight, change of the pages'
/// total weight). None when nothing would move or nothing is shown.
fn delta(m: &Model, s: &State) -> Option<(i32, i32)> {
    let paged = |i: usize| i >= PAGE;
    // An item coming onto page 1 from elsewhere with page 1 full: `room`'s item goes to the pages.
    let room_w = || {
        m.shares
            .as_ref()
            .and_then(|r| r.room)
            .filter(|_| full(m))
            .map_or(0, |r| w(m, r))
    };
    let put_on = |i: usize| -> Option<(i32, i32)> {
        let t = m.store.get(i)?.as_ref()?;
        if t.place == 0 || !t.wearable {
            return None;
        }
        // A cursed item in the place (or in the Alter hand for a two-handed weapon) stays: the game's equip
        // check refuses (with game-fixes `twohand` for the Alter hand), so nothing would move.
        let stuck = |p: u8| {
            m.worn
                .get(usize::from(p))
                .and_then(|w| w.as_ref())
                .is_some_and(|w| w.stuck)
        };
        if stuck(t.place) || (t.place == PRIME && t.two_handed && stuck(ALTER)) {
            return None;
        }
        let mut worn = t.weight - worn_w(m, t.place);
        if t.place == PRIME && t.two_handed {
            worn -= worn_w(m, ALTER);
        }
        // A page item comes to page 1 first (in `room`'s place when page 1 is full).
        let pages = if paged(i) { room_w() - t.weight } else { 0 };
        Some((worn, pages))
    };
    let take_off = |p: u8, to: Option<usize>| -> Option<(i32, i32)> {
        let x = worn_w(m, p);
        // A cursed worn item stays on (the game's take-off check 0x5F4C10): nothing would move.
        if m.worn.get(usize::from(p))?.as_ref()?.stuck {
            return None;
        }
        let pages = match to {
            // Into page 1 first (`room` going to the pages when it is full), then onto that page.
            Some(c) if paged(c) => x + room_w(),
            Some(c) if m.store.get(c).is_some_and(|t| t.is_none()) => 0,
            _ => room_w(),
        };
        Some((-x, pages))
    };
    let at = match s.point {
        Some(h @ (Hit::Page(_) | Hit::Member(_))) if s.held.is_some() => Some(h),
        _ => s.hover,
    };
    match (s.held, at) {
        (Some(Src::Cell(i)), Some(Hit::Cell(j))) => {
            // A swap of two party slots: only the pages' total can change.
            let d = match (paged(i), paged(j)) {
                (false, true) => w(m, i) - w(m, j),
                (true, false) => w(m, j) - w(m, i),
                _ => 0,
            };
            Some((0, d))
        }
        (Some(Src::Cell(i)), Some(Hit::Page(p))) => Some((
            0,
            match (paged(i), p) {
                (false, 1..) => w(m, i),
                (true, 0) => room_w() - w(m, i),
                _ => 0,
            },
        )),
        (Some(Src::Cell(i)), Some(Hit::Member(ch))) if ch != m.sel => {
            let t = m.store.get(i)?.as_ref()?;
            (t.wearers >> ch & 1 != 0).then(|| (0, if paged(i) { room_w() - t.weight } else { 0 }))
        }
        (Some(Src::Cell(i)), _) => put_on(i),
        (Some(Src::Place(p)), Some(Hit::Cell(j))) => take_off(p, Some(j)),
        // A worn item let go on a page tab or a card moves nothing (the tab is shown, the card selected).
        (Some(Src::Place(_)), Some(Hit::Page(_) | Hit::Member(_))) => None,
        (Some(Src::Place(p)), _) => take_off(p, None),
        (None, Some(Hit::Cell(i))) => put_on(i),
        (None, Some(Hit::Place(p))) => take_off(p, None),
        _ => None,
    }
}

/// The selected character's load after the move the screen would make now (Equipment tab, no item button or
/// mark armed); None when the load wouldn't change.
pub fn preview(m: &Model, s: &State) -> Option<Preview> {
    if s.tab != Tab::Equipment || s.arming().is_some() || s.marking().is_some() {
        return None;
    }
    let (worn, pages) = delta(m, s)?;
    let share = match &m.shares {
        Some(r) if r.members > 0 && pages != 0 => {
            let t = pages_total(m);
            (t + pages).max(0) / r.members - t / r.members
        }
        _ => 0,
    };
    let before = m.snap.load_tenths;
    let after = before + worn + share;
    (after != before).then_some(Preview {
        before,
        after,
        max: m.snap.max_load,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Thing;

    fn thing(weight: i32, place: u8) -> Option<Thing> {
        Some(Thing {
            id: 1,
            name: "x".into(),
            weight,
            place,
            wearable: place != 0,
            wearers: 0xFF,
            ..Thing::default()
        })
    }

    fn model() -> Model {
        let mut m = Model {
            store: vec![None; 100],
            worn: vec![None; 11],
            ..Model::default()
        };
        m.snap.load_tenths = 850;
        m.snap.max_load = 90;
        m
    }

    fn st(held: Option<Src>, hover: Option<Hit>) -> State {
        // As lib.rs sets them: `hover` only for cells and places, `point` for page tabs and cards.
        let (hover, point) = match hover {
            Some(Hit::Page(_) | Hit::Member(_)) => (None, hover),
            h => (h, None),
        };
        State {
            held,
            hover,
            point,
            ..State::default()
        }
    }

    #[test]
    fn encumbrance_and_steps() {
        assert_eq!(encumbrance(909, 90), 0);
        assert_eq!(encumbrance(1000, 90), 11);
        assert_eq!(encumbrance(5000, 90), 100);
        assert_eq!(step(0), 0);
        assert_eq!(step(59), 1);
        assert_eq!(step(60), 2);
        assert_eq!(step(90), 2);
        assert_eq!(step(91), 3);
    }

    #[test]
    fn put_on_crosses_a_step() {
        let mut m = model();
        m.store[3] = thing(150, 5);
        m.worn[5] = thing(20, 5);
        let p = preview(&m, &st(None, Some(Hit::Cell(3)))).unwrap();
        assert_eq!(p.after, 980);
        assert_eq!(p.enc_after(), 8);
        assert_eq!(p.crosses(), Some(true));
        assert!(p.line().contains("98.0 lb, encumbered 8%"), "{}", p.line());
        // Held, over the figure: the same move.
        assert_eq!(preview(&m, &st(Some(Src::Cell(3)), None)), Some(p));
    }

    #[test]
    fn not_crossing_and_not_wearable() {
        let mut m = model();
        m.store[3] = thing(30, 5);
        let p = preview(&m, &st(None, Some(Hit::Cell(3)))).unwrap();
        assert_eq!((p.after, p.crosses()), (880, None));
        m.store[3].as_mut().unwrap().wearable = false;
        assert_eq!(preview(&m, &st(None, Some(Hit::Cell(3)))), None);
        // Not on the Equipment tab, or a button armed: nothing.
        m.store[3].as_mut().unwrap().wearable = true;
        let mut s = st(None, Some(Hit::Cell(3)));
        s.tab = Tab::Stats;
        assert_eq!(preview(&m, &s), None);
    }

    #[test]
    fn take_off_goes_down_a_step() {
        let mut m = model();
        m.snap.load_tenths = 1000;
        m.worn[2] = thing(200, 2);
        let p = preview(&m, &st(Some(Src::Place(2)), None)).unwrap();
        assert_eq!((p.after, p.crosses()), (800, Some(false)));
        assert_eq!(preview(&m, &st(None, Some(Hit::Place(2)))), Some(p));
        assert_eq!(preview(&m, &st(None, Some(Hit::Place(3)))), None);
        // Cursed: it stays on, so no change is shown.
        m.worn[2].as_mut().unwrap().stuck = true;
        assert_eq!(preview(&m, &st(Some(Src::Place(2)), None)), None);
        assert_eq!(preview(&m, &st(None, Some(Hit::Place(2)))), None);
    }

    #[test]
    fn two_handed_sends_the_shield_away() {
        let mut m = model();
        m.store[0] = thing(100, PRIME);
        m.store[0].as_mut().unwrap().two_handed = true;
        m.worn[usize::from(PRIME)] = thing(40, PRIME);
        m.worn[usize::from(ALTER)] = thing(50, ALTER);
        let p = preview(&m, &st(None, Some(Hit::Cell(0)))).unwrap();
        assert_eq!(p.after, 850 + 100 - 40 - 50);
        // A cursed Alter item stays, so the weapon can't go on: no preview.
        m.worn[usize::from(ALTER)].as_mut().unwrap().stuck = true;
        assert_eq!(preview(&m, &st(None, Some(Hit::Cell(0)))), None);
        // A cursed item in the place itself: the same.
        m.worn[usize::from(ALTER)].as_mut().unwrap().stuck = false;
        m.worn[usize::from(PRIME)].as_mut().unwrap().stuck = true;
        assert_eq!(preview(&m, &st(None, Some(Hit::Cell(0)))), None);
    }

    #[test]
    fn page_weight_shares() {
        let mut m = model();
        m.store.push(thing(120, 5)); // page item 0
        m.store[4] = thing(60, 0);
        // Off: page moves weigh nothing.
        assert_eq!(
            preview(&m, &st(Some(Src::Cell(4)), Some(Hit::Page(1)))),
            None
        );
        m.shares = Some(Shares {
            members: 4,
            room: None,
        });
        // Page-1 item to a page: +60 / 4.
        let p = preview(&m, &st(Some(Src::Cell(4)), Some(Hit::Page(1)))).unwrap();
        assert_eq!(p.after, 850 + 15);
        // The page item put on: +120 worn, -120 / 4 share.
        let p = preview(&m, &st(None, Some(Hit::Cell(100)))).unwrap();
        assert_eq!(p.after, 850 + 120 - 30);
        // Given to another member: only the share leaves.
        let p = preview(&m, &st(Some(Src::Cell(100)), Some(Hit::Member(2)))).unwrap();
        assert_eq!(p.after, 850 - 30);
        // Worn item taken off onto a page cell: -x worn, +x / 4.
        m.worn[1] = thing(80, 1);
        let p = preview(&m, &st(Some(Src::Place(1)), Some(Hit::Cell(100)))).unwrap();
        assert_eq!(p.after, 850 - 80 + 20);
        // Onto an occupied page-1 cell: into the first empty slot, the cell's item stays.
        let p = preview(&m, &st(Some(Src::Place(1)), Some(Hit::Cell(4)))).unwrap();
        assert_eq!(p.after, 850 - 80);
        // Let go on a page tab or a card: nothing moves.
        assert_eq!(
            preview(&m, &st(Some(Src::Place(1)), Some(Hit::Page(1)))),
            None
        );
        assert_eq!(
            preview(&m, &st(Some(Src::Place(1)), Some(Hit::Member(2)))),
            None
        );
    }

    #[test]
    fn page_one_full_makes_room() {
        let mut m = model();
        for t in m.store.iter_mut().take(100) {
            *t = thing(10, 0);
        }
        m.store[99] = thing(40, 0);
        m.worn[1] = thing(80, 1);
        m.shares = Some(Shares {
            members: 2,
            room: Some(99),
        });
        // Taking off with page 1 full: slot 99's item goes to the pages.
        let p = preview(&m, &st(Some(Src::Place(1)), None)).unwrap();
        assert_eq!(p.after, 850 - 80 + 20);
        // Onto a page cell: slot 99's item and the worn one both go to the pages.
        m.store.push(None);
        let p = preview(&m, &st(Some(Src::Place(1)), Some(Hit::Cell(100)))).unwrap();
        assert_eq!(p.after, 850 - 80 + 60);
    }
}
