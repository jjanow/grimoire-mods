//! The screen remembers its state (PLAN 2.102): the tab, the party items' category tab (2.93), search text and
//! filters (2.95) and page (2.94), and the character shown, from one opening to the next while the game runs; with
//! the setting `remember` (off by default) also across a restart, in a small text file in the mods folder.
//!
//! - The game's ways in that name a tab (a hand slot, EQUIP, key-map's `action_equip`: Equipment; a portrait:
//!   Stats; the backpack: Workshop; s92) still open on it; the screen's own key opens the tab last shown.
//! - SORT is no state: it reorders the party's slots in the game's data, which the save keeps.
//! - What no longer fits falls back on opening ([`Kept::apply`]): a category tab with nothing in it goes back to
//!   ALL, a search or filter that matches nothing is cleared, a page past the last is the last.
//! - One state for the whole party (the items are the party's, not a character's).

use crate::find::{self, Query};
use crate::tabs::{self, View};
use crate::ui::{self, State, Tab, Thing};

/// The file, in the mods folder.
pub const FILE: &str = "character-screen.txt";
/// The most of the file read (it is a few lines; anything longer is not ours).
pub const MAX_FILE: usize = 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub tab: Tab,
    pub view: View,
    pub page: usize,
    pub query: Query,
    /// The character record shown (0..7).
    pub sel: usize,
}

impl Default for Kept {
    fn default() -> Self {
        Kept {
            tab: Tab::Equipment,
            view: View::All,
            page: 0,
            query: Query::default(),
            sel: 0,
        }
    }
}

impl Kept {
    /// What the screen shows as it closes.
    pub fn of(st: &State, sel: usize) -> Self {
        Kept {
            tab: st.tab,
            view: st.view,
            page: st.page,
            query: st.query.clone(),
            sel,
        }
    }

    /// Puts the kept state on a fresh screen: on tab `route` where the way in names one, else the kept tab; the
    /// category, search and page fall back where the party's items (`store`) no longer fit them.
    pub fn apply(&self, st: &mut State, route: Option<Tab>, store: &[Option<Thing>]) {
        st.tab = route.unwrap_or(self.tab);
        let (view, query, page) = fallback(store, self.view, &self.query, self.page);
        st.view = view;
        st.query = query;
        st.page = page;
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        format!(
            "# The character screen as it was last closed (mod character, setting remember).\n\
             tab = {}\nview = {}\npage = {}\nfilters = {}\nsearch = {}\ncharacter = {}\n",
            tab_label(self.tab),
            view_label(self.view),
            self.page + 1,
            self.query.flag_bits(),
            self.query.text,
            self.sel + 1,
        )
    }

    /// Reads the file's text; lines it doesn't know, and bad values, keep the defaults.
    pub fn parse(text: &str) -> Self {
        let mut k = Kept::default();
        let (mut search, mut bits) = (String::new(), 0u8);
        for line in text.lines().take(32) {
            let Some((key, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match key.trim() {
                "tab" => {
                    if let Some((t, _)) = ui::TABS.iter().find(|(_, l)| l.eq_ignore_ascii_case(v)) {
                        k.tab = *t;
                    }
                }
                "view" => {
                    if let Some((w, _)) = tabs::TABS.iter().find(|(_, l)| l.eq_ignore_ascii_case(v))
                    {
                        k.view = *w;
                    }
                }
                "page" => k.page = v.parse::<usize>().unwrap_or(1).clamp(1, 1000) - 1,
                "filters" => bits = v.parse().unwrap_or(0),
                "search" => search = v.to_string(),
                "character" => k.sel = v.parse::<usize>().unwrap_or(1).clamp(1, 8) - 1,
                _ => {}
            }
        }
        k.query = Query::from_parts(&search, bits);
        k
    }
}

fn tab_label(t: Tab) -> &'static str {
    ui::TABS
        .iter()
        .find(|(x, _)| *x == t)
        .map_or("EQUIPMENT", |(_, l)| l)
}

fn view_label(v: View) -> &'static str {
    tabs::TABS
        .iter()
        .find(|(x, _)| *x == v)
        .map_or("ALL", |(_, l)| l)
}

/// The category tab, search and page as they can be shown over `store`: a category tab with none of the party's
/// items goes back to ALL; a search or filter matching nothing there is cleared; the page is clamped to the last.
pub fn fallback(
    store: &[Option<Thing>],
    view: View,
    query: &Query,
    page: usize,
) -> (View, Query, usize) {
    let mut view = view;
    let mut query = query.clone();
    if !store.iter().flatten().any(|t| view.keeps(t)) {
        view = View::All;
    }
    if !query.is_empty()
        && !store
            .iter()
            .flatten()
            .any(|t| view.keeps(t) && find::matches(t, &query))
    {
        query = Query::default();
    }
    let (_, _, page) = ui::paged(store, &query, view, page);
    (view, query, page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::Flag;
    use crate::tabs::Category;

    fn it(name: &str, cat: Category) -> Option<Thing> {
        Some(Thing {
            id: 1,
            name: name.into(),
            cat,
            ..Thing::default()
        })
    }

    fn store() -> Vec<Option<Thing>> {
        let mut s = vec![None; 100];
        s[0] = it("Longsword", Category::Weapons);
        s[1] = it("Healing Potion", Category::Potions);
        s
    }

    #[test]
    fn kept_state_comes_back() {
        let mut st = State::on(Tab::Skills);
        st.view = View::Only(Category::Potions);
        st.query.push('h');
        let k = Kept::of(&st, 3);
        let mut fresh = State::default();
        k.apply(&mut fresh, None, &store());
        assert_eq!(fresh.tab, Tab::Skills);
        assert_eq!(fresh.view, View::Only(Category::Potions));
        assert_eq!(fresh.query.text, "h");
    }

    #[test]
    fn a_route_naming_a_tab_wins() {
        let k = Kept {
            tab: Tab::Spells,
            ..Kept::default()
        };
        let mut st = State::default();
        k.apply(&mut st, Some(Tab::Stats), &store());
        assert_eq!(st.tab, Tab::Stats);
    }

    #[test]
    fn used_up_category_goes_back_to_all() {
        let mut s = store();
        s[1] = None;
        let (v, _, _) = fallback(&s, View::Only(Category::Potions), &Query::default(), 0);
        assert_eq!(v, View::All);
    }

    #[test]
    fn search_matching_nothing_is_cleared() {
        let q = Query::from_parts("potion", 0);
        let (v, q2, _) = fallback(&store(), View::Only(Category::Weapons), &q, 0);
        assert_eq!(v, View::Only(Category::Weapons));
        assert!(q2.is_empty());
        let (_, q3, _) = fallback(&store(), View::All, &q, 0);
        assert_eq!(q3.text, "potion");
        // A filter nothing passes (nothing is critical here).
        let mut f = Query::default();
        f.toggle(Flag::Critical);
        assert!(fallback(&store(), View::All, &f, 0).1.is_empty());
    }

    #[test]
    fn page_past_the_last_is_clamped() {
        let mut s = store();
        s.push(it("Rope", Category::Other));
        assert_eq!(fallback(&s, View::All, &Query::default(), 5).2, 1);
        s.pop();
        assert_eq!(fallback(&s, View::All, &Query::default(), 5).2, 0);
    }

    #[test]
    fn file_round_trip_and_bad_lines() {
        let mut q = Query::from_parts("heal", 0);
        q.toggle(Flag::Usable);
        let k = Kept {
            tab: Tab::Workshop,
            view: View::Only(Category::Potions),
            page: 2,
            query: q,
            sel: 5,
        };
        assert_eq!(Kept::parse(&k.to_text()), k);
        let bad = Kept::parse(
            "tab = NOPE\npage = x\nfilters = 255\nsearch = \u{7}abcdefghijklmnopqrstuvwxyz0123\ncharacter = 99\njunk",
        );
        assert_eq!(bad.tab, Tab::Equipment);
        assert_eq!(bad.page, 0);
        assert_eq!(bad.query.flag_bits(), 0x3F);
        assert_eq!(bad.query.text.chars().count(), find::MAX_TEXT);
        assert_eq!(bad.sel, 7);
        assert_eq!(Kept::parse(""), Kept::default());
    }
}
