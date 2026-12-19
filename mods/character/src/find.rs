//! Finding things in the party's items (PLAN 2.95): a search box and filters over the party's slots. The matches
//! gather onto one view (real slot numbers, so every move still goes to a real slot); the rest of the view is the
//! party's empty slots, so an item dropped there lands in a real empty slot. Everything here is host-tested; the
//! facts it filters on (`Facts`) are read from the game by lib.rs, with the game's own tests (docs/re/
//! character-screen.md "Search and filters (s100, PLAN 2.95)").

use crate::tabs::View;
use crate::ui::{BLUE, BLUE_BG, BRIGHT, Canvas, FAINT, Font, LINE, TEXT, Thing};

/// What the filters know about one party item, as the game would decide it; `false` where the game would show
/// nothing (an unidentified copy's curse or use).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The selected character can use it: the game's equip check for a wearable item, else the USE path's own
    /// tests for its use kind (scribing, a charged spell).
    pub usable: bool,
    /// The 2.86 comparison says it is better than what the selected character wears there.
    pub better: bool,
    /// A critical (quest) item: copy flags bit 24.
    pub critical: bool,
    /// Cursed, as far as the party can know: Super ID would show the curse line.
    pub cursed: bool,
    /// A shop would buy it (0x5E1300: not a critical type, not a container, a price above 0).
    pub sellable: bool,
}

/// The filter buttons; several may be on at once (all must hold).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Unknown,
    Usable,
    Better,
    Critical,
    Cursed,
    Sellable,
}

pub const FLAGS: [(Flag, &str); 6] = [
    (Flag::Unknown, "UNKNOWN"),
    (Flag::Usable, "USABLE"),
    (Flag::Better, "BETTER"),
    (Flag::Critical, "CRITICAL"),
    (Flag::Cursed, "CURSED"),
    (Flag::Sellable, "SELLABLE"),
];

impl Flag {
    fn bit(self) -> u8 {
        1 << FLAGS.iter().position(|(f, _)| *f == self).unwrap_or(0)
    }

    pub fn holds(self, t: &Thing) -> bool {
        match self {
            Flag::Unknown => !t.identified,
            Flag::Usable => t.facts.usable,
            Flag::Better => t.facts.better,
            Flag::Critical => t.facts.critical,
            Flag::Cursed => t.facts.cursed,
            Flag::Sellable => t.facts.sellable,
        }
    }
}

/// The search text and the filters that are on; kept while the game runs, and across a restart with the setting
/// `remember` (2.102, `keep.rs`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    flags: u8,
}

/// The longest search text.
pub const MAX_TEXT: usize = 24;

impl Query {
    pub fn on(&self, f: Flag) -> bool {
        self.flags & f.bit() != 0
    }

    pub fn toggle(&mut self, f: Flag) {
        self.flags ^= f.bit();
    }

    /// The filters that are on, one bit each in [`FLAGS`] order (2.102 keeps them in a file).
    pub fn flag_bits(&self) -> u8 {
        self.flags
    }

    /// A query from its text and [`Query::flag_bits`] (bits past the filters dropped, the text cut to
    /// [`MAX_TEXT`] and stripped of control characters).
    pub fn from_parts(text: &str, bits: u8) -> Self {
        let mut q = Query {
            text: String::new(),
            flags: bits & ((1u16 << FLAGS.len()) - 1) as u8,
        };
        for ch in text.chars() {
            q.push(ch);
        }
        q
    }

    /// Nothing typed and no filter on.
    pub fn is_empty(&self) -> bool {
        self.flags == 0 && self.text.trim().is_empty()
    }

    /// Adds a typed character (control characters and overlong text are ignored); true if the text changed.
    pub fn push(&mut self, ch: char) -> bool {
        if ch.is_control() || self.text.chars().count() >= MAX_TEXT {
            return false;
        }
        self.text.push(ch);
        true
    }

    pub fn backspace(&mut self) -> bool {
        self.text.pop().is_some()
    }
}

/// `t` matches the search text (part of its name as the screen shows it, any case) and every filter that is on.
pub fn matches(t: &Thing, q: &Query) -> bool {
    let needle = q.text.trim().to_lowercase();
    (needle.is_empty() || t.name.to_lowercase().contains(&needle))
        && FLAGS.iter().all(|(f, _)| !q.on(*f) || f.holds(t))
}

/// The one gathered view over `slots` (any list of the party's slots, so pages can feed it): with nothing
/// filtering (2.93's tab ALL, no text, no filter) the slots as they are; else the slots whose item is in the tab
/// `tab` and matches `q` (AND), in slot order, then the empty slots.
pub fn view(
    store: &[Option<Thing>],
    slots: impl IntoIterator<Item = usize> + Clone,
    q: &Query,
    tab: View,
) -> Vec<usize> {
    if q.is_empty() && tab == View::All {
        return slots.into_iter().collect();
    }
    let item = |i: usize| store.get(i).and_then(|t| t.as_ref());
    let mut v: Vec<usize> = slots
        .clone()
        .into_iter()
        .filter(|&i| item(i).is_some_and(|t| tab.keeps(t) && matches(t, q)))
        .collect();
    v.extend(slots.into_iter().filter(|&i| item(i).is_none()));
    v
}

/// "7 OF 63": the matches in the view against the items there.
pub fn count(store: &[Option<Thing>], view: &[usize]) -> (usize, usize) {
    let n = view
        .iter()
        .filter(|&&i| store.get(i).is_some_and(|t| t.is_some()))
        .count();
    (n, store.iter().filter(|t| t.is_some()).count())
}

/// The width of the filter buttons' row.
pub fn flags_w(c: &dyn Canvas) -> i32 {
    FLAGS
        .iter()
        .map(|(_, l)| c.text_w(l, Font::Small) + 18)
        .sum::<i32>()
        - 4
}

/// Draws the filter buttons in a row from `x` at `y` (height 24); returns each button's box and flag.
pub fn paint_flags(c: &mut dyn Canvas, q: &Query, x: i32, y: i32) -> Vec<(i32, i32, Flag)> {
    let mut fx = x;
    let mut out = Vec::new();
    for (f, label) in FLAGS {
        let bw = c.text_w(label, Font::Small) + 14;
        let on = q.on(f);
        c.boxed(
            fx,
            y,
            bw,
            24,
            if on { BLUE_BG } else { [0x2e, 0x27, 0x1e] },
            if on { BLUE } else { LINE },
        );
        c.text(
            fx + 7,
            y + 5,
            label,
            Font::Small,
            if on { BRIGHT } else { TEXT },
        );
        out.push((fx, bw, f));
        fx += bw + 4;
    }
    out
}

/// Draws the search box (`w` wide, height 22) with its text, a caret while it has focus, else a hint.
pub fn paint_box(c: &mut dyn Canvas, q: &Query, focus: bool, x: i32, y: i32, w: i32) {
    c.boxed(
        x,
        y,
        w,
        22,
        [0x16, 0x13, 0x0f],
        if focus { BLUE } else { LINE },
    );
    if q.text.is_empty() && !focus {
        c.text(x + 6, y + 4, "Search...", Font::Small, FAINT);
        return;
    }
    // The end of a long text stays in sight.
    let mut shown: &str = &q.text;
    while c.text_w(shown, Font::Small) > w - 16 && !shown.is_empty() {
        let mut it = shown.chars();
        it.next();
        shown = it.as_str();
    }
    c.text(x + 6, y + 4, shown, Font::Small, BRIGHT);
    if focus {
        let cx = x + 7 + c.text_w(shown, Font::Small);
        c.rect(cx, y + 4, 1, 14, BLUE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(name: &str) -> Thing {
        Thing {
            id: 1,
            name: name.into(),
            identified: true,
            ..Thing::default()
        }
    }

    #[test]
    fn text_and_flags_combine() {
        let mut sword = thing("Longsword");
        sword.facts.sellable = true;
        let mut owl = thing("Owl Figurine");
        owl.facts.critical = true;
        let mut flower = thing("?Flower?");
        flower.identified = false;
        let mut q = Query::default();
        assert!(q.is_empty() && matches(&sword, &q));
        for ch in "SWO".chars() {
            assert!(q.push(ch));
        }
        assert!(matches(&sword, &q) && !matches(&owl, &q));
        q.toggle(Flag::Critical);
        assert!(!matches(&sword, &q));
        q.text.clear();
        assert!(matches(&owl, &q) && !matches(&sword, &q));
        q.toggle(Flag::Critical);
        q.toggle(Flag::Unknown);
        assert!(matches(&flower, &q) && !matches(&owl, &q));
        // The unidentified name only: searching for what it really is finds nothing.
        q.text = "night".into();
        assert!(!matches(&flower, &q));
        q.text = "flow".into();
        assert!(matches(&flower, &q));
        assert!(!q.push('\u{8}'));
    }

    #[test]
    fn view_gathers_then_empty_slots() {
        use crate::tabs::Category;
        let mut store: Vec<Option<Thing>> = vec![None; 8];
        store[1] = Some(thing("Dagger"));
        store[3] = Some(thing("Shirt"));
        store[6] = Some(thing("Long Dagger"));
        for (i, c) in [
            (1, Category::Weapons),
            (3, Category::Armour),
            (6, Category::Weapons),
        ] {
            store[i].as_mut().unwrap().cat = c;
        }
        let q = Query::default();
        assert_eq!(
            view(&store, 0..8, &q, View::All),
            (0..8).collect::<Vec<_>>()
        );
        let q = Query {
            text: "dagger".into(),
            ..Query::default()
        };
        let v = view(&store, 0..8, &q, View::All);
        assert_eq!(v, vec![1, 6, 0, 2, 4, 5, 7]);
        assert_eq!(count(&store, &v), (2, 3));
        // The tab alone gathers too, and ANDs with the search.
        let v = view(
            &store,
            0..8,
            &Query::default(),
            View::Only(Category::Armour),
        );
        assert_eq!(v[..1], [3]);
        let v = view(&store, 0..8, &q, View::Only(Category::Armour));
        assert_eq!(count(&store, &v), (0, 3));
        // Any list of slots (a page).
        let v = view(&store, [6, 7], &q, View::All);
        assert_eq!(v, vec![6, 7]);
    }

    #[test]
    fn text_is_bounded() {
        let mut q = Query::default();
        for _ in 0..40 {
            q.push('a');
        }
        assert_eq!(q.text.len(), MAX_TEXT);
        assert!(q.backspace());
        assert_eq!(q.text.len(), MAX_TEXT - 1);
    }
}
