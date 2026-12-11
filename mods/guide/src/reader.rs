//! The guide page's state (option 2 of 2.54): the shown page, its scroll position and open spoilers, the focused
//! link or spoiler, the way back, the contents and type-to-search. Driven by keys (the game's pointer isn't drawn
//! while the page is up) and the wheel; no Windows calls, so it is tested on the host.

use crate::doc::{Block, Doc, Kind, Span};
use crate::layout::{self, Labels, Layout, Measure, Target};
use crate::pack::{self, AreaRef};
use crate::search;

pub const CONTENTS: &str = "@contents";
pub const SEARCH: &str = "@search";

pub const LABELS: Labels = Labels {
    show: "Spoiler: click or press Enter to show the answer",
    hide: "Spoiler (click or Enter hides it)",
    hint: "Hint",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Tab,
    BackTab,
    Enter,
    Backspace,
    Escape,
    /// F1: the contents.
    Contents,
    /// F2: the page of the area the party is in.
    Here,
    /// Alt+Left: back.
    Back,
    Char(char),
    /// Wheel notches (positive = up).
    Wheel(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Redraw,
    Nothing,
    Close,
}

#[derive(Clone, Debug)]
struct Place {
    slug: String,
    query: String,
    scroll: i32,
    open: Vec<bool>,
}

pub struct Reader {
    pub doc: Doc,
    pub open: Vec<bool>,
    pub scroll: i32,
    pub focus: Option<usize>,
    pub query: String,
    /// Where search started (Escape or an emptied query goes back there).
    before_search: Option<Place>,
    history: Vec<Place>,
    here: Option<AreaRef>,
    /// The body's size in pixels (set by the painter).
    pub width: i32,
    pub height: i32,
    lay: Option<Layout>,
    /// The anchor of a page just loaded, applied by `settle` once the layout exists.
    pending_anchor: String,
}

/// The contents: where the party is, then every page by part.
pub fn contents_doc(here: Option<AreaRef>) -> Doc {
    let mut d = Doc {
        slug: CONTENTS.into(),
        title: "Contents".into(),
        summary: "Click a link (or Tab and Enter); type to search the whole guide.".into(),
        ..Doc::default()
    };
    let block = |kind: Kind, spans: Vec<Span>| Block {
        kind,
        marker: "-".into(),
        spans,
        fold: None,
        anchor: String::new(),
    };
    if let Some(a) = here {
        d.blocks.push(block(
            Kind::H2,
            vec![Span {
                text: "Where the party is".into(),
                link: None,
            }],
        ));
        d.blocks.push(block(
            Kind::Item(0),
            vec![Span {
                text: a.name.to_string(),
                link: Some(target_of(a)),
            }],
        ));
    }
    let mut part = "";
    for p in pack::pages() {
        if p.part != part {
            part = p.part;
            d.blocks.push(block(
                Kind::H2,
                vec![Span {
                    text: if part.is_empty() { "Other" } else { part }.into(),
                    link: None,
                }],
            ));
        }
        let depth = u8::from(p.slug.starts_with("regions/") && !p.slug.ends_with("/index"));
        d.blocks.push(block(
            Kind::Item(depth),
            vec![Span {
                text: p.title.to_string(),
                link: Some(p.slug.to_string()),
            }],
        ));
    }
    d
}

fn target_of(a: AreaRef) -> String {
    if a.anchor.is_empty() {
        a.slug.to_string()
    } else {
        format!("{}#{}", a.slug, a.anchor)
    }
}

impl Reader {
    /// Opens on the area's page (at its section), else the guide's first page.
    pub fn new(here: Option<AreaRef>) -> Reader {
        let mut r = Reader {
            doc: Doc::default(),
            open: Vec::new(),
            scroll: 0,
            focus: None,
            query: String::new(),
            before_search: None,
            history: Vec::new(),
            here,
            width: 600,
            height: 400,
            lay: None,
            pending_anchor: String::new(),
        };
        let start = here.map_or(pack::START.to_string(), target_of);
        if !r.load(&start) {
            r.load(pack::START);
        }
        r
    }

    /// The layout for the current width (made when needed).
    pub fn layout(&mut self, m: &dyn Measure) -> &Layout {
        if self.lay.is_none() {
            self.lay = Some(layout::layout(&self.doc, &self.open, self.width, m, LABELS));
        }
        self.lay.as_ref().expect("made above")
    }

    /// The painter's body size changed.
    pub fn resize(&mut self, w: i32, h: i32) {
        if (w, h) != (self.width, self.height) {
            self.width = w;
            self.height = h;
            self.lay = None;
        }
    }

    pub fn here(&self) -> Option<AreaRef> {
        self.here
    }

    /// Shows a page (`slug`, `slug#anchor`, or one of the generated pages); false if there is no such page.
    fn load(&mut self, target: &str) -> bool {
        let (slug, anchor) = target.split_once('#').unwrap_or((target, ""));
        let doc = match slug {
            CONTENTS => contents_doc(self.here),
            SEARCH => search::results_doc(&self.query, &search::search(&self.query)),
            _ => match pack::page(slug) {
                Some(p) => Doc::parse(p.slug, p.text),
                None => return false,
            },
        };
        self.open = vec![false; doc.folds.len()];
        self.doc = doc;
        self.lay = None;
        self.scroll = 0;
        self.focus = None;
        self.pending_anchor = anchor.to_string();
        true
    }

    fn place(&self) -> Place {
        Place {
            slug: self.doc.slug.clone(),
            query: self.query.clone(),
            scroll: self.scroll,
            open: self.open.clone(),
        }
    }

    fn restore(&mut self, p: Place) {
        self.query = p.query.clone();
        if self.load(&p.slug) {
            if p.open.len() == self.open.len() {
                self.open = p.open;
            }
            self.pending_anchor.clear();
            self.scroll = p.scroll;
        }
    }

    /// Follows a link; the page before goes on the way back.
    fn go(&mut self, target: &str) {
        let before = self.place();
        if self.load(target) {
            // From search results: the page the search started on comes first on the way back.
            if let Some(b) = self.before_search.take() {
                self.history.push(b);
            }
            self.history.push(before);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.query.clear();
            self.before_search = None;
        }
    }

    fn back(&mut self) -> bool {
        match self.history.pop() {
            Some(p) => {
                self.restore(p);
                true
            }
            None => false,
        }
    }

    /// Applies a pending anchor (after a load) once the layout exists, and keeps the scroll in range.
    pub fn settle(&mut self, m: &dyn Measure) {
        let anchor = std::mem::take(&mut self.pending_anchor);
        if let Some(b) = self.doc.anchor(&anchor) {
            // A heading inside a spoiler stays folded (an answer is never shown unasked): the view goes to the
            // nearest block shown before it, the spoiler's fold line.
            let lay = self.layout(m);
            self.scroll = (0..=b).rev().find_map(|i| lay.block_y[i]).unwrap_or(0);
        }
        let h = self.layout(m).height;
        self.scroll = self.scroll.clamp(0, (h - self.height / 2).max(0));
    }

    fn visible(&self, lay: &Layout, t: usize) -> bool {
        let y = lay.target_y(t);
        y >= self.scroll && y < self.scroll + self.height - 4
    }

    /// Scrolls so target `t` is in view.
    fn show(&mut self, m: &dyn Measure, t: usize) {
        let lay = self.layout(m);
        let l = &lay.lines[lay.target_line[t]];
        let (y, h) = (l.y, l.h);
        if y < self.scroll {
            self.scroll = y;
        } else if y + h > self.scroll + self.height {
            self.scroll = y + h - self.height;
        }
    }

    /// Next (or previous) target from the focus, or from the top (bottom) of the view when the focus is out of it.
    fn step_focus(&mut self, m: &dyn Measure, fwd: bool) -> bool {
        let n = self.layout(m).targets.len();
        if n == 0 {
            return false;
        }
        let lay = self.lay.as_ref().expect("made above");
        let from = self.focus.filter(|&f| f < n && self.visible(lay, f));
        let next = match (from, fwd) {
            (Some(f), true) => (f + 1 < n).then_some(f + 1),
            (Some(f), false) => f.checked_sub(1),
            (None, true) => (0..n).find(|&t| lay.target_y(t) >= self.scroll),
            (None, false) => (0..n)
                .rev()
                .find(|&t| lay.target_y(t) < self.scroll + self.height),
        };
        match next {
            Some(t) => {
                self.focus = Some(t);
                self.show(m, t);
                true
            }
            None => false,
        }
    }

    fn activate(&mut self, m: &dyn Measure, t: usize) {
        let Some(target) = self.layout(m).targets.get(t).cloned() else {
            return;
        };
        match target {
            Target::Link(l) => {
                self.go(&l);
                self.settle(m);
                // Results and the contents: the first link is ready for Enter.
            }
            Target::Fold(f) => {
                let y = self.layout(m).target_y(t);
                let opened = self.open.get(f).is_some_and(|o| !*o);
                if let Some(o) = self.open.get_mut(f) {
                    *o = !*o;
                }
                self.lay = None;
                // Opened low in the view: bring the fold line up so the answer below it shows (rig s70: a spoiler
                // opened on the last line showed nothing).
                if opened {
                    self.scroll = self.scroll.max(y - self.height / 3);
                }
                // The focus stays on the same fold line (its index doesn't change: targets before it are the same).
                self.focus = Some(t);
            }
        }
    }

    fn search_changed(&mut self, m: &dyn Measure) {
        if self.query.trim().is_empty() {
            if let Some(p) = self.before_search.take() {
                self.restore(p);
                self.query.clear();
            } else if self.doc.slug == SEARCH {
                // Results reached by the way back: leave them for the page before, or the party's area.
                self.query.clear();
                if !self.back() {
                    let t = self.here.map_or(pack::START.to_string(), target_of);
                    self.load(&t);
                }
            }
        } else {
            if self.before_search.is_none() {
                self.before_search = Some(self.place());
            }
            let q = self.query.clone();
            self.load(SEARCH);
            self.query = q;
            self.focus = (!self.layout(m).targets.is_empty()).then_some(0);
        }
        self.settle(m);
    }

    pub fn searching(&self) -> bool {
        !self.query.is_empty()
    }

    /// The target drawn at body pixel (x, y) (from the body's top-left): only lines wholly in view count, as only
    /// those are drawn.
    pub fn target_under(&mut self, m: &dyn Measure, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let (scroll, h) = (self.scroll, self.height);
        let lay = self.layout(m);
        let l = &lay.lines[lay.line_at(y + scroll)?];
        if l.y - scroll < 0 || l.y - scroll + l.h > h {
            return None;
        }
        lay.target_at(x, y + scroll)
    }

    /// A left click at body pixel (x, y): follows a link or result, opens or closes a spoiler.
    pub fn click(&mut self, m: &dyn Measure, x: i32, y: i32) -> Outcome {
        let Some(t) = self.target_under(m, x, y) else {
            return Outcome::Nothing;
        };
        self.focus = Some(t);
        self.activate(m, t);
        self.settle(m);
        Outcome::Redraw
    }

    /// The pointer at body pixel (x, y): a link or spoiler line under it takes the focus (shown as for Tab).
    pub fn hover(&mut self, m: &dyn Measure, x: i32, y: i32) -> Outcome {
        match self.target_under(m, x, y) {
            Some(t) if self.focus != Some(t) => {
                self.focus = Some(t);
                Outcome::Redraw
            }
            _ => Outcome::Nothing,
        }
    }

    /// A right click: back. While searching it leaves the search (as Escape; Backspace there deletes a letter).
    pub fn right_click(&mut self, m: &dyn Measure) -> Outcome {
        if self.searching() {
            self.key(Key::Escape, m)
        } else {
            self.key(Key::Back, m)
        }
    }

    pub fn key(&mut self, k: Key, m: &dyn Measure) -> Outcome {
        let line = m.line_h(layout::Style::Body);
        let page = (self.height - 2 * line).max(line);
        match k {
            Key::Escape => {
                if self.searching() {
                    self.query.clear();
                    self.search_changed(m);
                } else {
                    return Outcome::Close;
                }
            }
            Key::Char(c) => {
                if c.is_control()
                    || self.query.chars().count() >= 40
                    || (c == ' ' && self.query.is_empty())
                {
                    return Outcome::Nothing;
                }
                self.query.push(c);
                self.search_changed(m);
            }
            Key::Backspace => {
                if self.searching() {
                    self.query.pop();
                    self.search_changed(m);
                } else if !self.back() {
                    return Outcome::Nothing;
                }
            }
            Key::Back => {
                if !self.back() {
                    return Outcome::Nothing;
                }
            }
            Key::Contents => {
                self.go(CONTENTS);
            }
            Key::Here => match self.here {
                Some(a) => self.go(&target_of(a)),
                None => return Outcome::Nothing,
            },
            Key::Tab => {
                if !self.step_focus(m, true) {
                    return Outcome::Nothing;
                }
            }
            Key::BackTab => {
                if !self.step_focus(m, false) {
                    return Outcome::Nothing;
                }
            }
            Key::Up | Key::Down if self.doc.slug == SEARCH => {
                if !self.step_focus(m, k == Key::Down) {
                    return Outcome::Nothing;
                }
            }
            Key::Enter => match self.focus {
                Some(t) => self.activate(m, t),
                None => return Outcome::Nothing,
            },
            Key::Up => self.scroll -= line,
            Key::Down => self.scroll += line,
            Key::PageUp => self.scroll -= page,
            Key::PageDown => self.scroll += page,
            Key::Home => self.scroll = 0,
            Key::End => self.scroll = i32::MAX / 2,
            Key::Wheel(n) => self.scroll -= n * 3 * line,
        }
        self.settle(m);
        Outcome::Redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Mono;

    const M: Mono = Mono { cw: 8, lh: 16 };

    fn reader() -> Reader {
        let mut r = Reader::new(pack::area(5));
        r.resize(640, 480);
        r.settle(&M);
        r
    }

    #[test]
    fn opens_on_the_area_section() {
        let r = reader();
        let a = pack::area(5).unwrap();
        assert_eq!(r.doc.slug, a.slug);
        let b = r.doc.anchor(a.anchor).unwrap();
        assert!(r.scroll > 0);
        let _ = b;
        let none = Reader::new(None);
        assert_eq!(none.doc.slug, pack::START);
    }

    #[test]
    fn search_then_escape_returns() {
        let mut r = reader();
        let (slug, scroll) = (r.doc.slug.clone(), r.scroll);
        for c in "owl".chars() {
            assert_eq!(r.key(Key::Char(c), &M), Outcome::Redraw);
        }
        assert_eq!(r.doc.slug, SEARCH);
        assert_eq!(r.focus, Some(0));
        r.key(Key::Down, &M);
        assert_eq!(r.focus, Some(1));
        r.key(Key::Escape, &M);
        assert_eq!(r.doc.slug, slug);
        assert_eq!(r.scroll, scroll);
        assert_eq!(r.key(Key::Escape, &M), Outcome::Close);
    }

    #[test]
    fn backspace_empties_search_then_goes_back() {
        let mut r = reader();
        let slug = r.doc.slug.clone();
        r.key(Key::Char('o'), &M);
        r.key(Key::Backspace, &M);
        assert_eq!(r.doc.slug, slug);
        assert!(!r.searching());
        assert_eq!(r.key(Key::Backspace, &M), Outcome::Nothing);
    }

    #[test]
    fn escape_on_results_reached_by_back() {
        let mut r = reader();
        let slug = r.doc.slug.clone();
        for c in "figurine".chars() {
            r.key(Key::Char(c), &M);
        }
        r.key(Key::Enter, &M);
        r.key(Key::Backspace, &M);
        assert_eq!(r.doc.slug, SEARCH);
        assert!(r.searching());
        r.key(Key::Escape, &M);
        assert_ne!(r.doc.slug, SEARCH);
        assert_eq!(r.doc.slug, slug);
    }

    #[test]
    fn follow_link_and_back() {
        let mut r = reader();
        r.key(Key::Contents, &M);
        assert_eq!(r.doc.slug, CONTENTS);
        assert_eq!(r.key(Key::Tab, &M), Outcome::Redraw);
        let t = r.focus.unwrap();
        r.key(Key::Enter, &M);
        assert_ne!(r.doc.slug, CONTENTS);
        let _ = t;
        r.key(Key::Backspace, &M);
        assert_eq!(r.doc.slug, CONTENTS);
        r.key(Key::Backspace, &M);
        assert_eq!(r.doc.slug, pack::area(5).unwrap().slug);
    }

    #[test]
    fn search_result_opens_page() {
        let mut r = reader();
        for c in "figurine".chars() {
            r.key(Key::Char(c), &M);
        }
        r.key(Key::Enter, &M);
        assert_ne!(r.doc.slug, SEARCH);
        assert!(!r.searching());
        // Back returns to the results.
        r.key(Key::Backspace, &M);
        assert_eq!(r.doc.slug, SEARCH);
    }

    #[test]
    fn spoiler_unfolds_with_enter() {
        let mut r = Reader::new(pack::area(5));
        r.resize(640, 480);
        r.settle(&M);
        // Tab until a spoiler's fold line is focused.
        let mut found = None;
        for _ in 0..400 {
            r.key(Key::Tab, &M);
            let focus = r.focus;
            let lay = r.layout(&M);
            if let Some(f) = focus
                && let Target::Fold(k) = lay.targets[f]
            {
                found = Some(k);
                break;
            }
        }
        let k = found.expect("a spoiler on the shrine's page");
        let h = r.layout(&M).height;
        let ft = r.focus.unwrap();
        let fold_y = r.layout(&M).target_y(ft);
        r.key(Key::Enter, &M);
        assert!(r.open[k]);
        // The fold line sits in the upper part of the view, the answer below it.
        assert!(fold_y - r.scroll <= r.height / 3 + 1);
        assert!(r.layout(&M).height > h);
        r.key(Key::Enter, &M);
        assert!(!r.open[k]);
    }

    /// Body pixel of a target's first run, if its line is in view.
    fn point_of(r: &mut Reader, t: usize) -> Option<(i32, i32)> {
        let scroll = r.scroll;
        let lay = r.layout(&M);
        let l = &lay.lines[lay.target_line[t]];
        let run = l.runs.iter().find(|x| x.target == Some(t))?;
        Some((run.x + 1, l.y - scroll + 1))
    }

    #[test]
    fn click_follows_link_and_right_click_goes_back() {
        let mut r = reader();
        let slug = r.doc.slug.clone();
        r.key(Key::Contents, &M);
        let lay = r.layout(&M);
        let t = (0..lay.targets.len())
            .find(|&t| matches!(lay.targets[t], Target::Link(_)))
            .unwrap();
        let (x, y) = point_of(&mut r, t).unwrap();
        assert_eq!(r.target_under(&M, x, y), Some(t));
        assert_eq!(r.hover(&M, x, y), Outcome::Redraw);
        assert_eq!(r.focus, Some(t));
        assert_eq!(r.hover(&M, x, y), Outcome::Nothing);
        assert_eq!(r.click(&M, x, y), Outcome::Redraw);
        assert_ne!(r.doc.slug, CONTENTS);
        assert_eq!(r.right_click(&M), Outcome::Redraw);
        assert_eq!(r.doc.slug, CONTENTS);
        r.right_click(&M);
        assert_eq!(r.doc.slug, slug);
        assert_eq!(r.right_click(&M), Outcome::Nothing);
    }

    #[test]
    fn click_outside_targets_and_view() {
        let mut r = reader();
        assert_eq!(r.click(&M, -1, 5), Outcome::Nothing);
        assert_eq!(r.click(&M, 5, r.height), Outcome::Nothing);
        assert_eq!(r.target_under(&M, r.width, 0), None);
        // A target on a line below the view is not hit, even at a point inside the body.
        let scroll = r.scroll;
        let h = r.height;
        let lay = r.layout(&M);
        if let Some(t) = (0..lay.targets.len()).find(|&t| lay.target_y(t) >= scroll + h) {
            let y = lay.target_y(t) - scroll;
            assert!(y >= h);
            assert_eq!(r.target_under(&M, 1, y), None);
        }
    }

    #[test]
    fn click_toggles_a_spoiler() {
        let mut r = reader();
        // Bring a fold line into view with Tab, then click it.
        let mut fold = None;
        for _ in 0..400 {
            r.key(Key::Tab, &M);
            let f = r.focus.unwrap();
            if let Target::Fold(k) = r.layout(&M).targets[f] {
                fold = Some((f, k));
                break;
            }
        }
        let (t, k) = fold.expect("a spoiler on the page");
        r.focus = None;
        let (_, y) = point_of(&mut r, t).unwrap();
        // The whole fold line counts, past the end of its text too.
        let x = r.width - 2;
        assert_eq!(r.click(&M, x, y), Outcome::Redraw);
        assert!(r.open[k]);
        let (_, y) = point_of(&mut r, t).unwrap();
        r.click(&M, x, y);
        assert!(!r.open[k]);
    }

    #[test]
    fn click_opens_a_search_result_and_right_click_leaves_search() {
        let mut r = reader();
        let slug = r.doc.slug.clone();
        for c in "figurine".chars() {
            r.key(Key::Char(c), &M);
        }
        assert_eq!(r.right_click(&M), Outcome::Redraw);
        assert!(!r.searching());
        assert_eq!(r.doc.slug, slug);
        for c in "figurine".chars() {
            r.key(Key::Char(c), &M);
        }
        let (x, y) = point_of(&mut r, 0).unwrap();
        r.click(&M, x, y);
        assert_ne!(r.doc.slug, SEARCH);
        assert!(!r.searching());
    }

    #[test]
    fn scroll_stays_in_range() {
        let mut r = reader();
        r.key(Key::Home, &M);
        assert_eq!(r.scroll, 0);
        r.key(Key::Up, &M);
        assert_eq!(r.scroll, 0);
        r.key(Key::End, &M);
        let h = r.layout(&M).height;
        assert!(r.scroll <= h);
        r.key(Key::Wheel(2), &M);
        assert!(r.scroll < h);
    }
}
