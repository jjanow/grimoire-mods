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
    Portrait,
    Action,
    /// Arrow e3 (previous action) or e4 (next).
    Arrow(u8),
    /// e9, the small icon under CONDITIONS.
    Small,
    Name,
    /// A control of the screen itself (not a panel): see `CONTROLS`.
    Ctl(Ctl),
}

/// The screen's own controls (docs/re/explore-screen.md): the five picture icons at game +0x198 + 4·n, the gold
/// widget +0x1AC, the floor button +0x1B8, and the item bar's (+0x1B4) four arrow buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ctl {
    Rest,
    Map,
    Journal,
    Menu,
    Inventory,
    Gold,
    Floor,
    /// Bar arrows: -9, -1, +1, +9.
    BarArrow(i8),
}

/// (offset in the game object, control); the bar's buttons are inside the bar widget, see `BAR_BUTTONS`.
pub const CONTROLS: [(usize, Ctl); 7] = [
    (0x198, Ctl::Rest),
    (0x19C, Ctl::Map),
    (0x1A0, Ctl::Journal),
    (0x1A4, Ctl::Menu),
    (0x1A8, Ctl::Inventory),
    (0x1AC, Ctl::Gold),
    (0x1B8, Ctl::Floor),
];
pub const BAR_WIDGET: usize = 0x1B4;
pub const BAR_BUTTONS: [(usize, i8); 4] = [(0xD6, -9), (0xCE, -1), (0xD2, 1), (0xDA, 9)];

/// What the controls' texts need from the party (party object = [0x6C34B0]).
#[derive(Clone, Copy, Debug, Default)]
pub struct PartyNow {
    pub gold: i32,
    /// Standing on a safe haven the party has found (+0xA39E): Spirit regenerates.
    pub haven: bool,
    /// Terrain +0xA39F: 2 = water.
    pub terrain: u8,
    /// The cell forbids sleeping (cell flag bit 9).
    pub no_sleep: bool,
}
pub const PARTY_GOLD: usize = 0xA389;
pub const PARTY_HAVEN: usize = 0xA39E;
pub const PARTY_TERRAIN: usize = 0xA39F;
/// The game object's pointer to the current cell's flag dword.
pub const CELL_FLAGS: usize = 0x4F1;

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

pub const ELEMENTS: [(usize, Part); 11] = [
    (0, Part::Portrait),
    (1, Part::Bars),
    (2, Part::Action),
    (3, Part::Arrow(3)),
    (4, Part::Arrow(4)),
    (9, Part::Small),
    (10, Part::Name),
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

/// `mode` is the panels' game mode (0 exploring, 2 combat): in combat the action icon holds the round's order
/// and the scales are the STATUS button.
pub fn describe(p: Part, s: &Snap, mode: u32) -> Option<(String, String)> {
    match p {
        Part::Action | Part::Arrow(_) if mode != 0 => Some((
            format!("{}: ORDER", s.name),
            "In combat the icon holds this character's order for the round. Click it or step with the arrows to \
             choose one; right-click for the list of all orders (the PARTY ORDERS screen sets everyone at once)."
                .into(),
        )),
        Part::Resist if mode == 2 => Some((
            format!("{}: STATUS", s.name),
            "In combat this button shows whether the character has a valid order for the round (BATTLE counts \
             only those) or cannot act. Hold it down for the resistances."
                .into(),
        )),
        Part::Bars => Some(bars(s)),
        Part::Resist => Some(resists(s)),
        Part::Conditions => Some(conditions(s)),
        Part::Bar(_) | Part::Ctl(_) => None,
        Part::Portrait => Some(portrait(s)),
        Part::Action | Part::Arrow(_) => Some(action(p, s)),
        Part::Small => Some(small(s)),
        Part::Name => Some((
            format!("{}: NAME PLATE", s.name),
            "Click, then another member: the two swap places in the marching order.\n- Not during meetings; needs two or more members.".into(),
        )),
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

/// Unspent attribute and skill points plus spells to scribe (0x5F4D90's test for the small icon).
fn unspent(s: &Snap) -> i32 {
    s.pools.iter().map(|&p| i32::from(p.max(0))).sum::<i32>() + i32::from(s.scribe.max(0))
}

fn portrait(s: &Snap) -> (String, String) {
    let mut b = format!(
        "!Level {}: {} of {} experience for the next.\n",
        s.level, s.exp, s.next
    );
    if s.level_due() {
        b += "!A level is due: click to take it (the game's level-up screen).\n";
    }
    let u = unspent(s);
    if u > 0 {
        b += &format!("!Unspent: {u} points or spells to scribe.\n");
    }
    b += "Click: the character sheet (review screen). Right-click: change name, portrait or profession \
          (level 4+), the workshop, move to another place, or dismiss forever.\n- With portraits: your own \
          pictures in mods\\portraits can be picked in CHANGE PORTRAIT (the More button).";
    (format!("{}: PORTRAIT", s.name), b)
}

/// The exploring actions in icon order (mode 0 list at 0x6B5458), with what each does (explore-screen.md).
const ACTIONS: [(&str, &str); 7] = [
    (
        "AUTOHEAL",
        "Heals the living, conscious member with the lowest hitpoint percentage. Casts the known healing spell and power with the highest cost the caster's Magic can pay (powers 1..6), once per click; it can fizzle like any cast.",
    ),
    (
        "LOOK",
        "Holding an item: describes it. Empty-handed: searches here for secrets and safe havens (Scout).",
    ),
    (
        "ASSAY",
        "Pick an item: identified when Assaying (+8 if it is the item's skill) + Identify reaches its difficulty. No roll: the same item fails until the skill grows.",
    ),
    (
        "SPELL",
        "Opens Cast Spell: school, spell and power (the dice), then targets. Rest the pointer on a spell there for its numbers.",
    ),
    (
        "USE",
        "Uses the held item, or empty-handed lets you pick one from the item bar.",
    ),
    (
        "PICK LOCK",
        "The lock puzzle: pick = Lockpicking + AGI/4, inspect = Inspection + INT/4, against difficulty = level + 10 + Curse.\nHolding the lock's own key opens it (the key is used up). With game-fixes locksmith_key the Locksmith's Key opens any lock but vaults and unpickable ones, trap skipped.",
    ),
    (
        "EQUIP",
        "Empty-handed: the equipment screen. Holding an item: equips it if this character can.",
    ),
];

fn action(p: Part, s: &Snap) -> (String, String) {
    let cur = usize::from(s.choice).min(ACTIONS.len() - 1);
    let (name, what) = ACTIONS[cur];
    let mut b = format!("!Shown: {name}\n{what}\n");
    match p {
        Part::Arrow(3) => b += "This arrow steps back through the actions (wraps round).\n",
        Part::Arrow(_) => b += "This arrow steps on through the actions (wraps round).\n",
        _ => {
            b += "Click: perform it. Right-click: the list of all actions (a pick performs it at once).\n"
        }
    }
    b += "- In combat the icon holds the round's order instead.";
    (format!("{}: ACTION", s.name), b)
}

fn small(s: &Snap) -> (String, String) {
    let u = unspent(s);
    let b = if u > 0 {
        format!(
            "!{u} unspent points or spells to scribe: a click opens the character sheet to spend them.\nWithout any it opens the workshop."
        )
    } else {
        "Click: the Inventory Workshop for this character. With unspent points or spells to scribe it opens the character sheet instead.".to_string()
    };
    (format!("{}: WORKSHOP", s.name), b)
}

/// A control of the screen itself.
pub fn control(c: Ctl, p: &PartyNow) -> (String, String) {
    let (t, b): (&str, String) = match c {
        Ctl::Rest => {
            let mut b = String::new();
            if p.terrain == 2 || p.terrain == 3 || p.no_sleep {
                b += "!Not here: PARTY CANNOT SLEEP HERE (water, harmful ground or a no-sleep place).\n";
            }
            b += if grim_mod_fix::fast_rests() {
                "Rests up to 21 h 20 min of game time (1280 one-minute steps, under a second with fix's fast_rest); Escape, Space, Enter or a click ends it early."
            } else {
                "Rests up to 21 h 20 min of game time (1280 one-minute steps, at least ~19 s); Escape, Space, Enter or a click ends it early."
            };
            b += if grim_mod_fix::rest_stops() {
                " A rest started with someone hurt ends once everyone is restored (hitpoints, vitality, magic, conditions a rest wears off); started with everyone restored it runs its full length.\n"
            } else {
                " It does not stop when everyone is healed.\n"
            };
            b += "Each step: Hitpoints and Magic regain max(10%, 2) once per their period; Vitality rises instead of falling; other conditions wear off as usual. No food is used.\n";
            if p.haven {
                b += "!You are on a found safe haven: Spirit regenerates here.\n";
            } else {
                b += "Spirit does not come back unless you are on a safe haven you have found.\n";
            }
            b += "Wandering monsters: a check every 10 minutes; one roll per ~17 h (NEVER), 3 h 40 min (RARE), 2 h (FREQUENT) or 50 min (ONSLAUGHT).\n";
            b += "On waking each sleeper makes a Mesmeric save (Sleep left - Vitality%) or sleeps on. A character below the race's minimum CON gains 1 CON per rest.\n";
            b += "- F2 rests too.";
            if grim_mod_fix::moon_runs_fix() {
                b += "\n- Right-click (or F): FIX. Every healer cures and heals until its magic runs out (no potions or items), the party rests only until their magic is back, and again until everyone is restored.";
            }
            ("REST PARTY", b)
        }
        Ctl::Map => ("ORIENTEER", "The automap of this area (F3).".into()),
        Ctl::Journal => (
            "JOURNAL",
            "Quest notes and other journal entries (F4).\n- With notebook: N opens a page for your own notes (mods\\notebook.txt).\n- With guide: G opens the guide on the page for the area the party is in (type to search; click or Tab and Enter for links and spoilers, right click goes back; Escape closes).".into(),
        ),
        Ctl::Menu => (
            "GAME CONTROL",
            "The game menu: save, load (escape-back menu_load_game: LOAD GAME picks a save and loads it at once; progress since the last save is dropped), options (F5). The WANDERING MONSTERS option sets how often rests are interrupted. DIFFICULTY LEVEL (SETTINGS) can be changed at any time; each fight from then on takes it (game-fixes: the game itself let later fights drift below it): the higher, the bigger the monster groups and the better their rolls; NOVICE always the lowest. NPCs' stats (hit points, vitality, magic, level) follow it too (game-fixes npc_difficulty; the game itself kept the level the game began with), except NPCs who are or were in the party. CRITICAL ITEM LOCK (SETTINGS): NONE lets quest items be dropped on the floor (they still can't be sold), and left in the TAKE/LEAVE window (game-fixes leave_follows_lock; a quest item left goes to the floor); ALWAYS and ADAPTIVE keep them.".into(),
        ),
        Ctl::Inventory => (
            "INVENTORY",
            "The Inventory Workshop: the party's 100 item cells, crafting and sorting.\n- With inventory-switch: in the workshop, Tab or a character's hand slot opens their equipment screen; there, Tab or this icon comes back. An item on the pointer stays on it.".into(),
        ),
        Ctl::Gold => (
            "PARTY GOLD",
            format!(
                "!{} gold.\nThe number is the party's gold. A click shows the Combat Orders table: each member's order and what it uses; a click closes it.",
                p.gold
            ),
        ),
        Ctl::Floor => (
            "FLOOR",
            "The floor of this square. Empty-handed: a click picks up the top item lying here (its picture shows). Holding an item: a click drops it here.\n- A critical (quest) item drops only with SETTINGS > CRITICAL ITEM LOCK at NONE; ALWAYS and ADAPTIVE both refuse it (\"CRITICAL!\").\n- An item locked on the character screen (LOCK, key L; the character mod) is refused as well (\"ITEM LOCKED!\").".to_string()
                + if grim_mod_game_fixes::floor::ON.load(std::sync::atomic::Ordering::Relaxed) {
                    "\n- An item picked up again keeps its enchantments, identification and junk or lock mark (game-fixes; the game itself kept only what an item is and how many). Ctrl+Z (the character mod) takes the last dropped item back while the party stands on this square; a valuable item asks before it drops."
                } else {
                    "\n- The floor keeps only what an item is and how many: picked up again with a click, it loses its enchantments and marks. Ctrl+Z (the character mod) takes the last dropped item back as it was while the party stands on this square; a valuable item asks before it drops."
                },
        ),
        Ctl::BarArrow(n) => (
            "ITEM BAR",
            format!(
                "Scrolls the bar {} by {} of the party's 100 item cells (wraps round).",
                if n < 0 { "left" } else { "right" },
                n.abs()
            ),
        ),
    };
    (t.to_string(), b)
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
    b += "Spirit comes back only on a safe haven the party has found (resting elsewhere does not restore it).\n";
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
    b += &format!(
        "The picture shows the encumbrance level: {} of 3 (one level per 25% of the load limit).\n",
        (s.cond[5].cur / 25).clamp(0, 3)
    );
    b += "- Hold the button down for the game's panel; the review screen explains each one.";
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
    } else {
        b += "The icon shows the most serious one: Petrification, Paralyzation, Unconscious, Poison, Sleep, Curse or Disease, then the others.\n";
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
