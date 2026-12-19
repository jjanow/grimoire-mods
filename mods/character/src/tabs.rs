//! Category tabs over the party's items (PLAN 2.93, s100): each tab is a view of the same 100-slot store
//! (game +0x48F0); items keep their slots, nothing is saved. A tab gathers its items into the front cells of
//! the grid, followed by the store's empty slots, so every cell shown is a real slot (a drop goes there).
//!
//! The category is a function of the item's definition alone ([`category_of`]), so other views (pages beyond
//! 100 slots, the search and filters of 2.95) can use it: item type +6 (`@ITEMTYPE`), item class +7
//! (`@ITEMCLASSES`), equip location +0xA and the critical bit (word +0 bit 0; docs/re/character-screen.md
//! "Category tabs (s100, PLAN 2.93)").

use crate::ui::Thing;

/// What an item is, for the tabs. Every item has exactly one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Weapons,
    Armour,
    Scrolls,
    Potions,
    Food,
    Ammunition,
    /// Keys, and critical (quest) items that fit no other tab.
    Keys,
    #[default]
    Other,
}

/// A tab: all the party's items, or one category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    All,
    Only(Category),
}

/// The tabs in their order, with their labels.
pub const TABS: [(View, &str); 9] = [
    (View::All, "ALL"),
    (View::Only(Category::Weapons), "WEAPONS"),
    (View::Only(Category::Armour), "ARMOUR"),
    (View::Only(Category::Scrolls), "SCROLLS"),
    (View::Only(Category::Potions), "POTIONS"),
    (View::Only(Category::Food), "FOOD"),
    (View::Only(Category::Ammunition), "AMMO"),
    (View::Only(Category::Keys), "KEYS/QUEST"),
    (View::Only(Category::Other), "OTHER"),
];

// `@ITEMCLASSES` (definition +7) used below.
const FOOD: u8 = 5;
const DRINK: u8 = 6;
const SCROLL: u8 = 13;
const POTION: u8 = 19;
const SPELL_TOME: u8 = 34;
const KEY: u8 = 41;
const ARROW: u8 = 42;
const CARRIER: u8 = 44;
const POWER_CELL: u8 = 51;
const PROJECTILE: u8 = 57;
const BULLET: u8 = 61;

/// The category of an item from its definition: `kind` = item type (+6: 1 Armor, 2 Weapon, 3 Shield,
/// 4 Missile, 5 Magic Item, 6 Scroll, 7 Musical), `class` = item class (+7), `place` = equip location (+0xA,
/// 0 none, 6 Prime, 7 Alter, 10 the ammunition place), `critical` = word +0 bit 0.
///
/// First match wins: keys; ammunition (arrows, bullets, projectiles, power cells, anything worn in the
/// ammunition place); food and drink; potions (thrown ones too); scrolls (scroll class or type, spell tomes);
/// containers to Other; armour and shields by type; weapons by type; then by where it is worn: in a hand
/// (wands, staves, instruments, thrown weapons) weapons, on the body (head to feet, ring, adornment) armour;
/// what is left goes to keys and quest items if critical, else Other. So a critical sword stays a weapon (the
/// critical filter of 2.95 finds it).
pub fn category_of(kind: u8, class: u8, place: u8, critical: bool) -> Category {
    use Category::*;
    match (class, kind, place) {
        (KEY, ..) => Keys,
        (ARROW | POWER_CELL | PROJECTILE | BULLET, ..) | (_, _, 10) => Ammunition,
        (FOOD | DRINK, ..) => Food,
        (POTION, ..) => Potions,
        (SCROLL | SPELL_TOME, ..) | (_, 6, _) => Scrolls,
        (CARRIER, ..) => Other,
        (_, 1 | 3, _) => Armour,
        (_, 2, _) | (_, _, 6 | 7) => Weapons,
        (_, _, 1..=5 | 8 | 9) => Armour,
        _ if critical => Keys,
        _ => Other,
    }
}

impl View {
    pub fn keeps(self, t: &Thing) -> bool {
        match self {
            View::All => true,
            View::Only(c) => t.cat == c,
        }
    }
}

/// How many slots each tab holds, in [`TABS`] order (ALL = the slots used).
pub fn counts(store: &[Option<Thing>]) -> [usize; 9] {
    let mut n = [0; 9];
    for t in store.iter().flatten() {
        for (i, (v, _)) in TABS.iter().enumerate() {
            if v.keeps(t) {
                n[i] += 1;
            }
        }
    }
    n
}

/// The cells of a view: cell `k` shows store slot `cells[k]`. ALL is the store in order; a category gives its
/// items in slot order, then the empty slots (so a drop on an empty cell lands in a real slot). Cells past the
/// end of the list are not shown.
pub fn cells(store: &[Option<Thing>], view: View) -> Vec<usize> {
    match view {
        View::All => (0..store.len()).collect(),
        View::Only(_) => {
            let mut v: Vec<usize> = (0..store.len())
                .filter(|&i| store[i].as_ref().is_some_and(|t| view.keeps(t)))
                .collect();
            v.extend((0..store.len()).filter(|&i| store[i].is_none()));
            v
        }
    }
}

/// The order SORT puts items in: by tab, then kind, place on the body, name.
pub fn sort_key(t: &Thing) -> (Category, u8, u8, String, u16) {
    (t.cat, t.kind, t.place, t.name.to_lowercase(), t.id)
}

/// The swaps of two store slots that sort a view. ALL sorts everything to the front (empty cells last); a
/// category sorts its items among the slots they already hold, so the other tabs' items stay where they are.
pub fn sort_swaps(store: &[Option<Thing>], view: View) -> Vec<(usize, usize)> {
    // A locked item (2.98) stays in its cell; the others sort around it.
    let fixed = |i: usize| store[i].as_ref().is_some_and(|t| t.locked);
    let mut want: Vec<usize> = (0..store.len())
        .filter(|&i| !fixed(i) && store[i].as_ref().is_some_and(|t| view.keeps(t)))
        .collect();
    // Where they go: the front for ALL (skipping locked cells), else their own slots (ascending).
    let targets: Vec<usize> = match view {
        View::All => (0..store.len())
            .filter(|&i| !fixed(i))
            .take(want.len())
            .collect(),
        View::Only(_) => want.clone(),
    };
    want.sort_by_key(|&i| store[i].as_ref().map(sort_key));
    // pos[item] = where the item first in slot `item` is now; at[slot] = which item is in it.
    let mut pos: Vec<usize> = (0..store.len()).collect();
    let mut at: Vec<usize> = (0..store.len()).collect();
    let mut swaps = Vec::new();
    for (&target, &item) in targets.iter().zip(&want) {
        let from = pos[item];
        if from != target {
            swaps.push((target, from));
            let other = at[target];
            at.swap(target, from);
            pos[item] = target;
            pos[other] = from;
        }
    }
    swaps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(id: u16, name: &str, kind: u8, class: u8, place: u8, crit: bool) -> Option<Thing> {
        Some(Thing {
            id,
            name: name.into(),
            kind,
            place,
            cat: category_of(kind, class, place, crit),
            ..Thing::default()
        })
    }

    #[test]
    fn categories() {
        use Category::*;
        let c = category_of;
        assert_eq!(c(2, 1, 6, false), Weapons, "Longsword");
        assert_eq!(c(2, 1, 6, true), Weapons, "a critical sword stays a weapon");
        assert_eq!(c(4, 8, 7, false), Weapons, "darts in the off hand");
        assert_eq!(c(5, 30, 7, false), Weapons, "a wand");
        assert_eq!(c(7, 26, 6, false), Weapons, "a lyre");
        assert_eq!(c(1, 21, 3, false), Armour);
        assert_eq!(c(3, 29, 7, false), Armour, "a shield");
        assert_eq!(c(0, 27, 5, false), Armour, "sandals (clothes have no type)");
        assert_eq!(c(5, 12, 8, false), Armour, "a ring");
        assert_eq!(c(0, 55, 9, true), Armour, "a critical amulet");
        assert_eq!(c(6, 13, 0, false), Scrolls);
        assert_eq!(c(0, 34, 0, false), Scrolls, "a spell tome");
        assert_eq!(c(0, 19, 0, true), Potions);
        assert_eq!(c(4, 19, 0, false), Potions, "Burning Oil");
        assert_eq!(c(0, 5, 0, false), Food);
        assert_eq!(c(0, 6, 4, false), Food, "a drink");
        assert_eq!(c(4, 42, 10, false), Ammunition, "arrows");
        assert_eq!(c(4, 57, 7, false), Ammunition, "lead balls");
        assert_eq!(c(5, 51, 10, false), Ammunition, "a power cell");
        assert_eq!(
            c(4, 8, 10, false),
            Ammunition,
            "a dart in the ammunition place"
        );
        assert_eq!(c(0, 41, 0, false), Keys, "a key not critical");
        assert_eq!(c(0, 16, 0, true), Keys, "the owl figurine");
        assert_eq!(c(0, 44, 0, false), Other, "a container");
        assert_eq!(c(1, 44, 0, false), Other, "the Ivory Scrollcase");
        assert_eq!(c(0, 48, 0, false), Other, "a plant");
        assert_eq!(c(4, 3, 0, false), Other, "a poison to apply");
        assert_eq!(c(7, 23, 0, false), Other, "an instrument not held");
    }

    fn store() -> Vec<Option<Thing>> {
        let mut s = vec![None; 12];
        s[1] = it(1, "Torch", 0, 39, 0, false);
        s[2] = it(2, "Healing", 0, 19, 0, false);
        s[4] = it(3, "Axe", 2, 11, 6, false);
        s[5] = it(4, "Cure", 0, 19, 0, false);
        s[7] = it(5, "Apple", 0, 5, 0, false);
        s[8] = it(6, "Antidote", 0, 19, 0, false);
        s[10] = it(7, "Owl", 0, 16, 0, true);
        s
    }

    #[test]
    fn counts_sum_to_all() {
        let s = store();
        let n = counts(&s);
        assert_eq!(n[0], 7);
        assert_eq!(n[1..].iter().sum::<usize>(), n[0], "one tab each");
        assert_eq!(n[4], 3, "potions");
        assert_eq!(n[7], 1, "keys and quest");
    }

    #[test]
    fn cells_gather_then_empties() {
        let s = store();
        assert_eq!(cells(&s, View::All), (0..12).collect::<Vec<_>>());
        let p = cells(&s, View::Only(Category::Potions));
        assert_eq!(&p[..3], &[2, 5, 8]);
        assert_eq!(&p[3..], &[0, 3, 6, 9, 11], "then the empty slots");
        assert!(
            p.iter()
                .all(|&i| s[i].as_ref().is_none_or(|t| t.cat == Category::Potions))
        );
    }

    #[test]
    fn sort_in_a_tab_keeps_the_others() {
        let s0 = store();
        let mut s = s0.clone();
        for (a, b) in sort_swaps(&s0, View::Only(Category::Potions)) {
            s.swap(a, b);
        }
        let name = name_of(&s);
        assert_eq!([name(2), name(5), name(8)], ["Antidote", "Cure", "Healing"]);
        for i in [1, 4, 7, 10] {
            assert_eq!(s[i], s0[i], "other tabs stay put");
        }
        assert!(sort_swaps(&s, View::Only(Category::Potions)).is_empty());
        // ALL: by tab, to the front.
        let mut s = s0.clone();
        for (a, b) in sort_swaps(&s0, View::All) {
            s.swap(a, b);
        }
        let names: Vec<String> = (0..8).map(name_of(&s)).collect();
        assert_eq!(
            names,
            [
                "Axe", "Antidote", "Cure", "Healing", "Apple", "Owl", "Torch", ""
            ]
        );
    }

    #[test]
    fn sort_keeps_locked_cells() {
        let s0 = store();
        for (view, at) in [
            (View::All, 1),
            (View::All, 5),
            (View::All, 10),
            (View::Only(Category::Potions), 5),
        ] {
            let mut s0 = s0.clone();
            s0[at].as_mut().expect("an item there").locked = true;
            let mut s = s0.clone();
            let swaps = sort_swaps(&s0, view);
            for &(a, b) in &swaps {
                assert!(a != at && b != at, "a locked cell is never part of a swap");
                s.swap(a, b);
            }
            assert_eq!(s[at], s0[at]);
            // Sorted again: nothing left to do.
            assert!(sort_swaps(&s, view).is_empty(), "{view:?} {at}");
        }
    }

    fn name_of(s: &[Option<Thing>]) -> impl Fn(usize) -> String + '_ {
        |i| s[i].as_ref().map_or("", |t| t.name.as_str()).to_string()
    }

    /// The tab of each item of the game's list: `GRIM_ITEMS_TSV` (id, type, class, place, critical, name per
    /// line, made from the game data outside the repo). `cargo test -p grim-mod-character -- --ignored`.
    #[test]
    #[ignore]
    fn game_list_counts() {
        let Ok(path) = std::env::var("GRIM_ITEMS_TSV") else {
            return;
        };
        let text = std::fs::read_to_string(path).expect("the list");
        let mut n = std::collections::BTreeMap::new();
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            let p = |i: usize| f[i].parse::<u8>().expect("a number");
            let c = category_of(p(1), p(2), p(3), p(4) == 1);
            n.entry(c).or_insert_with(Vec::new).push(f[5].to_string());
        }
        for (c, v) in &n {
            println!("{c:?} {}: {}", v.len(), v.join(", "));
        }
    }
}
