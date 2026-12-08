//! The exploring screen's character panels (pcplate.cpp). The game object (the exploring pass's `this`) holds a
//! panel per character at +0x178 + 4·i; a panel's record at +0xC1 and its 11 element widgets at +0xD1 + 4·n, each
//! with its rectangle at +0x1C x, +0x20 y, +0x24 width, +0x28 height (rig s34: e0 portrait, e1 the four bars,
//! e2 action icon, e3/e4 arrows, e5 RESISTANCE, e6 CONDITIONS, e7/e8 the hands, e9 INVENTORY WORKSHOP, e10 name).

use crate::snap::Snap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Bars,
    Resist,
    Conditions,
    /// Hand element 7 or 8.
    Hand(u8),
    /// The party item list's entry shown in a slot of the bar under the 3D view.
    Bar(u8),
}

/// The item bar under the 3D view (rig s34): nine slots 37.5 px apart from x 323, y 499..536; the first shown
/// is party item index [party +0x4C12] (one arrow click moved it by 1); items are 8-byte copies at party
/// +0x48F0 + 8 × index, 100 of them.
pub const BAR_FIRST: usize = 0x4C12;
pub const PARTY_ITEMS: usize = 0x48F0;
pub const PARTY_ITEM_COUNT: usize = 100;

/// The bar slot 0..8 at game pixel (x, y).
pub fn bar_slot(x: i32, y: i32) -> Option<u8> {
    if !(499..=536).contains(&y) || !(323..661).contains(&x) {
        return None;
    }
    Some(((f64::from(x - 323)) / 37.5) as u8)
}

pub const ELEMENTS: [(usize, Part); 5] = [
    (1, Part::Bars),
    (5, Part::Resist),
    (6, Part::Conditions),
    (7, Part::Hand(7)),
    (8, Part::Hand(8)),
];

pub const CONDITION_NAMES: [&str; 31] = [
    "",
    "Hitpoints",
    "Spirit",
    "Vitality",
    "Magic",
    "Encumbrance",
    "Beholden",
    "Unconscious",
    "Sleep",
    "Silence",
    "Fear",
    "Confusion",
    "Irritation",
    "Berserk",
    "Nausea",
    "Blindness",
    "Curse",
    "Poison",
    "Charm",
    "Disease",
    "Insane",
    "Petrification",
    "Paralyzation",
    "Blink",
    "Lycanthropy",
    "Invisibility",
    "Protection",
    "Morphed",
    "MagicShield",
    "MissileShield",
    "FizzleField",
];

pub const RESIST_NAMES: [&str; 17] = [
    "",
    "System",
    "Death",
    "Sorcery",
    "Sonic",
    "Mental",
    "Mesmeric",
    "Luma",
    "Toxin",
    "Fire",
    "Cold",
    "Air",
    "Aqua",
    "Earth",
    "Caustic",
    "Galvanic",
    "Paralytic",
];

pub fn describe(p: Part, s: &Snap) -> Option<(String, String)> {
    match p {
        Part::Bars => Some(bars(s)),
        Part::Resist => Some(resists(s)),
        Part::Conditions => Some(conditions(s)),
        Part::Bar(_) => None,
        Part::Hand(e) => {
            // e7 holds the right hand (Prime, location 6), e8 the left (Alter, 7): rig s34, Flint's knife.
            let loc = if e == 7 { 6 } else { 7 };
            let body = match s.worn.get(loc).and_then(|w| w.as_ref()) {
                Some(it) => crate::items::describe(it),
                None => {
                    "Empty hand: fists use Hand-to-Hand (and Ninjitsu, Iron Hands).".to_string()
                }
            };
            Some((
                format!(
                    "{}: {}",
                    s.name,
                    crate::items::LOCATIONS[loc].to_uppercase()
                ),
                body,
            ))
        }
    }
}

fn bars(s: &Snap) -> (String, String) {
    let mut b = String::new();
    let names = [
        "",
        "HPS Hitpoints",
        "SPI Spirit",
        "VIT Vitality",
        "MAG Magic",
    ];
    for (n, name) in names.iter().enumerate().skip(1) {
        let c = s.cond[n];
        b += &format!("!{name}: {} of {}\n", c.cur, c.max);
    }
    for (n, verb) in [
        (1, "HP regain"),
        (4, "Magic regains"),
        (3, "Vitality burns"),
    ] {
        let c = s.cond[n];
        if c.period > 0 {
            b += &format!(
                "{verb} {} every {} game minutes{}.\n",
                (c.cur / 10).max(2),
                c.period,
                if n == 3 {
                    " while awake (rises while resting)"
                } else {
                    ""
                }
            );
        }
    }
    b += "Spirit comes back only while resting.\n";
    b += "- Each step is max(10% of current, 2): fuller bars refill faster.";
    (format!("{}: BARS", s.name), b)
}

fn resists(s: &Snap) -> (String, String) {
    let mut b = String::new();
    let mut line = String::new();
    for n in 1..17 {
        let item = format!("{} {}", RESIST_NAMES[n], s.resist[n]);
        if line.len() + item.len() > 40 {
            b += &format!("!{}\n", line.trim_end_matches(", "));
            line.clear();
        }
        line += &item;
        line += ", ";
    }
    if !line.is_empty() {
        b += &format!("!{}\n", line.trim_end_matches(", "));
    }
    b += "A save fails when d(resistance + the attack's bonus) rolls below the attack; 240 or more always saves.\n";
    b += "- Click the scales for the game's panel; the review screen explains each one.";
    (format!("{}: RESISTANCES", s.name), b)
}

fn conditions(s: &Snap) -> (String, String) {
    let mut b = String::new();
    let mut any = false;
    for n in 5..31 {
        let c = s.cond[n];
        if c.cur > 0 {
            any = true;
            b += &format!("!{}: {}", CONDITION_NAMES[n], c.cur);
            if matches!(n, 21 | 24) {
                b += ", never wears off";
            } else if matches!(n, 16 | 19) {
                b += ", needs a cure";
            } else if c.period > 0 {
                b += &format!(", wears off {} every {} min", (c.cur / 10).max(2), c.period);
            }
            b += "\n";
        }
    }
    if !any {
        b += "No conditions: OK.\n";
    }
    b += "- Rest the pointer on a condition on the review screen to see what it does.";
    (format!("{}: CONDITIONS", s.name), b)
}

/// The Inventory Workshop's 10 × 10 grid (rig s34): cells 37 × 46.5 game pixels from (252, 39); cell
/// row × 10 + column shows party item index row × 10 + column (sorting reorders the list itself).
pub fn workshop_cell(x: i32, y: i32) -> Option<u8> {
    if !(252..622).contains(&x) || !(39..504).contains(&y) {
        return None;
    }
    let c = (x - 252) / 37;
    let r = (f64::from(y - 39) / 46.5) as i32;
    Some((r * 10 + c) as u8)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bar() {
        assert_eq!(super::bar_slot(342, 517), Some(0));
        assert_eq!(super::bar_slot(400, 517), Some(2));
        assert_eq!(super::bar_slot(655, 517), Some(8));
        assert_eq!(super::bar_slot(300, 517), None);
        assert_eq!(super::workshop_cell(270, 62), Some(0));
        assert_eq!(super::workshop_cell(603, 62), Some(9));
        assert_eq!(super::workshop_cell(270, 108), Some(10));
        assert_eq!(super::workshop_cell(603, 490), Some(99));
    }
}
