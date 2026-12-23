//! The character screen without the game: the model it shows, its state, the painting (onto any [`Canvas`]) and
//! what clicks and keys do. Everything here runs and is tested on the host; lib.rs reads the model from the game,
//! paints it into the frame and carries out the [`Action`]s through quick-equip's routines.

use crate::find;
use crate::marks::{MARKS, Mark};
use crate::tabs::{self, Category, View};
use grim_mod_info::snap::Snap;

use crate::help::{self, Tip};
pub use grim_mod_quick_equip::api::ItemAct;

pub const W: i32 = 1024;
pub const H: i32 = 768;

pub type Rgb = [u8; 3];

pub const GROUND: Rgb = [0x1b, 0x17, 0x12];
pub const BAR: Rgb = [0x2a, 0x23, 0x1a];
pub const STRIP: Rgb = [0x21, 0x1b, 0x14];
pub const PANEL: Rgb = [0x24, 0x1f, 0x18];
pub const WELL: Rgb = [0x16, 0x13, 0x0f];
pub const CELL: Rgb = [0x2e, 0x27, 0x1e];
pub const LINE: Rgb = [0x4a, 0x3d, 0x2a];
pub const EDGE: Rgb = [0x6b, 0x5a, 0x3e];
pub const GOLD: Rgb = [0xe6, 0xd3, 0xa0];
pub const LABEL: Rgb = [0xc9, 0xb7, 0x87];
pub const TEXT: Rgb = [0xdd, 0xd0, 0xb2];
pub const BRIGHT: Rgb = [0xf0, 0xe2, 0xbc];
pub const DIM: Rgb = [0xa7, 0x97, 0x7a];
pub const FAINT: Rgb = [0x6e, 0x63, 0x50];
pub const BLUE: Rgb = [0x7f, 0xb2, 0xe5];
pub const BLUE_BG: Rgb = [0x22, 0x38, 0x4f];
pub const ORANGE: Rgb = [0xe8, 0x96, 0x4a];
pub const ORANGE_BG: Rgb = [0x4a, 0x2a, 0x17];
/// A button that can't be used now (a craft without its station or skill).
pub const DEAD: Rgb = [0x1d, 0x19, 0x14];
pub const HP: Rgb = [0xc8, 0x64, 0x3c];
pub const SPI: Rgb = [0xd4, 0xa8, 0x4c];
pub const VIT: Rgb = [0x6f, 0xaa, 0x6a];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The screen's own title (the game's gothic banner font where its art is drawn; else as `Title`).
    Banner,
    /// Screen title and the character's name.
    Title,
    /// Tab labels and panel headings (capitals).
    Head,
    Body,
    Bold,
    Small,
}

/// A picture of the game's: picture `entry` of picture set `set` (0x4195C0).
pub fn pic_key(set: u16, entry: u16) -> u32 {
    u32::from(set) << 16 | u32::from(entry)
}

/// Item pictures are set 6, by the definition's picture number (+0x6D); a crafted copy gets set 0's 99..102
/// laid over it (forged, sharpened, poisoned, enchanted: 0x56CCE0 by 0x53FBA0).
pub const ITEM_SET: u16 = 6;

/// Where things are drawn: the frame in game pixels (lib.rs), or a test double.
pub trait Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb);
    fn text(&mut self, x: i32, y: i32, s: &str, f: Font, c: Rgb);
    fn text_w(&self, s: &str, f: Font) -> i32;
    fn line_h(&self, f: Font) -> i32;
    /// Draws the game's picture `key` ([`pic_key`]) centred in the box; false if there is none to draw (names are
    /// shown instead).
    fn picture(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _key: u32) -> bool {
        false
    }

    /// The figure's area of the equipment page (inside its panel): the game's look puts the dragons of the
    /// equipment screen (its view trim) along its left and right edges; nothing in the flat look.
    fn ornament(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}

    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }
    fn boxed(&mut self, x: i32, y: i32, w: i32, h: i32, fill: Rgb, edge: Rgb) {
        self.rect(x, y, w, h, fill);
        self.frame(x, y, w, h, edge);
    }
    /// Text right-aligned to `right`.
    fn text_r(&mut self, right: i32, y: i32, s: &str, f: Font, c: Rgb) {
        let w = self.text_w(s, f);
        self.text(right - w, y, s, f, c);
    }
    /// Text centred on `cx`.
    fn text_c(&mut self, cx: i32, y: i32, s: &str, f: Font, c: Rgb) {
        let w = self.text_w(s, f);
        self.text(cx - w / 2, y, s, f, c);
    }
    /// A bar `pct` (0..100) full.
    fn gauge(&mut self, x: i32, y: i32, w: i32, h: i32, pct: i32, c: Rgb) {
        self.rect(x, y, w, h, CELL);
        let f = w * pct.clamp(0, 100) / 100;
        if f > 0 {
            self.rect(x, y, f, h, c);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Equipment,
    Stats,
    Skills,
    Spells,
    Conditions,
    Party,
    Workshop,
}

pub const TABS: [(Tab, &str); 7] = [
    (Tab::Equipment, "EQUIPMENT"),
    (Tab::Stats, "STATS"),
    (Tab::Skills, "SKILLS"),
    (Tab::Spells, "SPELLS"),
    (Tab::Conditions, "CONDITIONS"),
    (Tab::Party, "PARTY"),
    (Tab::Workshop, "WORKSHOP"),
];

/// What lies under a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Tab(Tab),
    Member(usize),
    Close,
    /// A worn place, 1 Head .. 10 Quill.
    Place(u8),
    /// A party item slot 0..99.
    Cell(usize),
    /// A skill row (its `@SKILLS` id).
    Skill(usize),
    /// A cell of the Party tab: (character, place).
    Worn(usize, u8),
    OpenWorkshop,
    /// The Stats tab's button to the game's own review screen.
    OpenReview,
    /// A school button of the Spells tab (its number 1..12).
    School(u8),
    /// A spell row (its id).
    Spell(u8),
    /// A category tab of the party's items (2.93).
    View(View),
    /// The SORT button of the party's items.
    Sort,
    /// The search box of the party's items (2.95).
    Search,
    /// A filter button under the party's items (2.95).
    Flag(crate::find::Flag),
    /// The AUTO-STACK button of the party's items (PLAN 2.91, `stack.rs`).
    AutoStack,
    /// The SPLIT button of the party's items (PLAN 2.114): the next stack clicked is split.
    Split,
    /// A craft button of the Workshop tab (1 FORGE, 2 SHARPEN, 3 POISON, 4 ENCHANT, 5 MERGE).
    Craft(u8),
    /// An item button of the Equipment tab (LOOK, USE, ASSAY, DROP, TAKE).
    Act(ItemAct),
    /// A page tab of the party's items (2.94; 0 = page 1, the game's 100 slots).
    Page(usize),
    /// The page arrows: back (true) or on.
    Turn(bool),
    /// ASSAY ALL on the Equipment tab (PLAN 2.99, `assay.rs`).
    AssayAll,
    /// A mark button of the Equipment tab (JUNK, LOCK; PLAN 2.97, 2.98, `marks.rs`).
    Mark(Mark),
}

/// The Equipment tab's item buttons, in their order.
pub const ITEM_ACTS: [(ItemAct, &str); 5] = [
    (ItemAct::Look, "LOOK"),
    (ItemAct::Use, "USE"),
    (ItemAct::Assay, "ASSAY"),
    (ItemAct::Drop, "DROP"),
    (ItemAct::Take, "TAKE"),
];

/// The ASSAY ALL button's label (PLAN 2.99).
pub const ASSAY_ALL: &str = "ASSAY ALL";

fn act_name(a: ItemAct) -> &'static str {
    ITEM_ACTS
        .iter()
        .find(|(x, _)| *x == a)
        .map_or("", |(_, l)| l)
}

/// The swaps of two store slots that sort all the party's items (each swap is one move the game's store
/// makes): by category tab, kind, place, name; empty cells last. A tab sorts only its own: [`tabs::sort_swaps`].
pub fn sort_swaps(store: &[Option<Thing>]) -> Vec<(usize, usize)> {
    tabs::sort_swaps(store, View::All)
}

/// An item as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thing {
    pub id: u16,
    pub name: String,
    pub quantity: u8,
    pub charges: u8,
    /// Its place (1..10), 0 if it can't be worn.
    pub place: u8,
    /// The selected character may wear it (the game's check).
    pub wearable: bool,
    /// One line about it: kind, damage or armour.
    pub detail: String,
    /// The definition's kind (1 armour, 2 weapon, 3 shield, 4 missile, 5 magic item, 6 scroll, 7 musical).
    pub kind: u8,
    /// Its category tab (2.93, [`tabs::category_of`] of its definition).
    pub cat: Category,
    /// The crafts it takes: bit 0 FORGE (definition +0x20 bit 13), 1 SHARPEN (word +0 bit 7), 2 POISON (word +0
    /// bit 11), 3 ENCHANT (+0x20 bit 14).
    pub accepts: u8,
    /// This copy's sharpen, forge and poison levels (copy flags bits 11..13, 14..16, 17..19) and enchantment
    /// (bit 23).
    pub levels: [u8; 3],
    pub enchanted: bool,
    /// This copy is identified (flags bit 25): the game shows its crafts and merges only then (0x61DB50).
    pub identified: bool,
    /// The merges it holds (definition +0x43..+0x5A); empty for a copy not identified.
    pub recipes: Vec<Recipe>,
    /// Who in the party may wear it (bit = record index), the game's check.
    pub wearers: u8,
    /// Its picture (definition +0x6D; 0 none) and the craft mark over it (set 0's picture, 0 none).
    pub pic: u16,
    pub mark: u16,
    /// What the filters of 2.95 know about it (party items only).
    pub facts: crate::find::Facts,
    /// Marked as junk (copy flags bit 26, PLAN 2.97) or locked (bit 27, 2.98).
    pub junk: bool,
    pub locked: bool,
    /// Weight x quantity, tenths of a pound (definition +0x22, as the load sums it; 2.104).
    pub weight: i32,
    /// A two-handed weapon (definition word +0 bit 2).
    pub two_handed: bool,
    /// Worn and cursed: the worn copy's curse bits 20..22 are set, so the game's take-off check 0x5F4C10 keeps it
    /// on (2.104).
    pub stuck: bool,
}

/// A merge recipe: the item merges with `partner`; `skill` is the `@SKILLS` id rolled (0: none) and `need` the
/// value needed. The game's MERGE WITH list names partners, never what they make (0x61DB50).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recipe {
    pub partner: u16,
    pub partner_name: String,
    pub skill: u8,
    pub need: u8,
}

/// The crafts in the game's button order.
pub const CRAFTS: [(u8, &str); 5] = [
    (1, "FORGE"),
    (2, "SHARPEN"),
    (3, "POISON"),
    (4, "ENCHANT"),
    (5, "MERGE"),
];

/// Each craft's skill (`@SKILLS` id, 0x61BBE0) and the value its routine wants (0x61C440..0x61CD00).
pub const CRAFT_SKILL: [(usize, i32); 4] = [(49, 12), (13, 6), (30, 8), (46, 16)];

/// The stations where craft `k` (1..4) runs (the workshop's button list 0x61F4C0).
pub fn craft_stations(k: u8) -> &'static [u8] {
    match k {
        1 => &[1],
        2 => &[1, 2],
        3 => &[2, 4],
        4 => &[3],
        _ => &[],
    }
}

/// A station's name (SETCRAFT's benches: 1 forges, 2 hearths, 3 shrines, 4 alchemy benches and cauldrons).
pub fn station_name(st: u8) -> &'static str {
    match st {
        1 => "a forge",
        2 => "a hearth",
        3 => "a shrine",
        4 => "an alchemy bench or cauldron",
        _ => "",
    }
}

/// How a craft button stands for the selected character here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CraftState {
    /// The game offers it here to this character.
    pub live: bool,
    /// Why not (empty when live).
    pub why: String,
    /// What it takes, with the character's values.
    pub needs: String,
}

pub fn craft_state(m: &Model, k: u8) -> CraftState {
    let who = sel_name(m);
    let sn = &m.snap;
    let skill = |id: usize, need: i32| {
        let n = Names::get(&m.names.skills, id);
        format!("{n} {} of {need}", sn.skills[id].value)
    };
    if k == 5 {
        return CraftState {
            live: m.shop.may_merge,
            why: if m.shop.may_merge {
                String::new()
            } else {
                format!("{who} can't work just now.")
            },
            needs: "Recipes roll on their own skill; stacks join.".into(),
        };
    }
    let (sid, need) = CRAFT_SKILL[usize::from(k - 1)];
    let needs = match k {
        1 => format!("{} · 5 % of VIT", skill(sid, need)),
        2 | 3 => format!("{} · 2 % of VIT", skill(sid, need)),
        _ => format!(
            "{} · {} {} of 32 · 10 % of MAG",
            skill(sid, need),
            Names::get(&m.names.attrs, 8),
            sn.attr_cur[8]
        ),
    };
    let here = craft_stations(k).contains(&m.shop.station);
    let known = sn.flags >> (23 + u32::from(k)) & 1 != 0;
    let why = if !here {
        let at: Vec<&str> = craft_stations(k).iter().map(|&s| station_name(s)).collect();
        format!("Only at {}.", at.join(" or "))
    } else if !known {
        format!("{who} hasn't learnt it.")
    } else {
        String::new()
    };
    CraftState {
        live: here && known,
        why,
        needs,
    }
}

/// `a` and `b` combine: the same item (a stack) or a recipe of either.
pub fn combines(a: &Thing, b: &Thing) -> bool {
    a.id == b.id
        || a.recipes.iter().any(|r| r.partner == b.id)
        || b.recipes.iter().any(|r| r.partner == a.id)
}

/// What the Workshop tab knows about the place and the character.
#[derive(Clone, Debug, Default)]
pub struct Shop {
    /// 0 none, 1 forge, 2 hearth, 3 shrine, 4 alchemy bench or cauldron.
    pub station: u8,
    /// The game lets the character MERGE (capability 0x1C).
    pub may_merge: bool,
}

impl Thing {
    /// 0 weapons (kinds weapon and missile, or worn in Prime), 1 armour (kinds armour and shield, or worn on
    /// Head, Arms, Upper, Lower, Feet or Alter: clothes have no kind), 2 magic (magic items, scrolls, musical
    /// items, or worn as Ring, Adorn or Quill), 3 the rest.
    pub fn group(&self) -> u8 {
        match (self.kind, self.place) {
            (2 | 4, _) | (0, 6) => 0,
            (1 | 3, _) | (0, 1..=5 | 7) => 1,
            (5..=7, _) | (0, 8..=10) => 2,
            _ => 3,
        }
    }

    /// The count shown in its cell, as the game's bar shows it: quantity, else charges.
    pub fn count(&self) -> Option<u8> {
        if self.quantity >= 2 {
            Some(self.quantity)
        } else if self.charges >= 2 {
            Some(self.charges)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    /// Record index 0..7.
    pub ch: usize,
    pub name: String,
    /// "Human Warrior · 7"
    pub line: String,
    /// Hit points, Spirit, Vitality, Magic: current, maximum.
    pub vitals: [(i32, i32); 4],
}

/// One row of the Party tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub ch: usize,
    pub name: String,
    /// Worn item names by place 1..10 (index 0 unused).
    pub worn: Vec<String>,
    /// The Prime item is two-handed (the Alter cell says so).
    pub two_handed: bool,
    pub tac: i32,
    /// The party's Armorplate, on top of TAC.
    pub plate: i32,
    pub load_pct: i32,
}

/// The game's own words for the lists (text groups), filled by lib.rs.
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// `@ATTRIBUTES` 1..11 at 0..10.
    pub attrs: Vec<String>,
    /// `@CONDITIONS` 1..30 at 1..30.
    pub conds: Vec<String>,
    /// `@RESISTANCES` 1..16 at 1..16.
    pub resists: Vec<String>,
    /// `@SKILLS` 1..49 at 1..49.
    pub skills: Vec<String>,
    /// `@EQUIP` 1..10 at 1..10.
    pub places: Vec<String>,
}

impl Names {
    fn get(v: &[String], i: usize) -> &str {
        v.get(i).map_or("", |s| s.as_str())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub members: Vec<Member>,
    /// The selected character's record index.
    pub sel: usize,
    pub snap: Snap,
    /// Race, class, sex of the selected character, in the game's words.
    pub race: String,
    pub class: String,
    pub sex: String,
    /// Worn items by place 1..10 (index 0 unused).
    pub worn: Vec<Option<Thing>>,
    /// The party's 100 items.
    pub store: Vec<Option<Thing>>,
    /// How many party items (pack and every member's worn ones) are not identified (ASSAY ALL, 2.99).
    pub unknown: usize,
    pub rows: Vec<Row>,
    pub names: Names,
    /// info's text for each skill of the selected character (title, body), by `@SKILLS` id (0 unused).
    pub skill_texts: Vec<(String, String)>,
    /// The selected character's known spells.
    pub spells: Vec<Spell>,
    /// The game's school names, 1..12 at 1..12.
    pub schools: Vec<String>,
    pub shop: Shop,
    /// `page_weight`'s share (2.104, [`crate::weigh`]); None when page items weigh nothing.
    pub shares: Option<crate::weigh::Shares>,
}

/// A known spell, with info's text about it for this caster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spell {
    pub id: u8,
    pub name: String,
    /// 1..12.
    pub school: u8,
    /// Spell points per power.
    pub cost: u8,
    /// "explore", "combat", "both" or "" (where it can be cast).
    pub when: &'static str,
    pub title: String,
    pub body: String,
}

/// What the screen asks lib.rs to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Close,
    Select(usize),
    /// Put the item of store slot `slot` on the selected character.
    PutOn {
        slot: usize,
    },
    /// Take the item at `place` off the selected character into `to` (None: the first empty slot).
    TakeOff {
        place: u8,
        to: Option<usize>,
    },
    Swap(usize, usize),
    OpenWorkshop,
    /// The game's review screen for the selected character.
    OpenReview,
    /// Sort the party's items.
    Sort,
    /// Merge every pair of the party's items the game would merge (`stack.rs`).
    AutoStack,
    /// Craft `k` (1 FORGE .. 4 ENCHANT) by the selected character on store slot `slot` (the game's routine).
    Craft {
        k: u8,
        slot: usize,
    },
    /// MERGE by the selected character: slot `.0` into slot `.1` (the game's routine).
    Merge(usize, usize),
    /// Put the item of store slot `slot` on character `ch` (dropped on a roster card).
    Give {
        ch: usize,
        slot: usize,
    },
    /// JUNK or LOCK toggled on an item (PLAN 2.97, 2.98).
    Mark {
        mark: Mark,
        src: Src,
    },
    /// LOOK, USE, ASSAY or DROP of an item by the selected character (the game's own actions).
    Item {
        act: ItemAct,
        src: Src,
    },
    /// Store slot `from`'s item dropped on page tab `page` (2.94; 0 = page 1).
    ToPage {
        from: usize,
        page: usize,
    },
    /// ASSAY ALL by the selected character (`assay.rs`).
    AssayAll,
    /// Ctrl+Z: the last drop taken back from the floor (PLAN 2.103, `drop.rs`).
    UndoDrop,
    /// SPLIT (or the split-stack key + click) on store slot `.0` (PLAN 2.114): half of the stack is carried.
    Split(usize),
    /// The carried part of a split goes back on its stack (right-click or Esc).
    Unsplit,
    /// One more (true) or one fewer of the stack in the carried part (wheel, + / -).
    SplitMore(bool),
}

/// Where an item was picked up from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Cell(usize),
    Place(u8),
}

#[derive(Clone, Debug)]
pub struct State {
    pub tab: Tab,
    pub held: Option<Src>,
    /// The left press: what it was on.
    pub press: Option<Hit>,
    pub hover: Option<Hit>,
    /// A page tab or party card under the pointer while an item is carried (2.104's load preview).
    pub point: Option<Hit>,
    /// The last result line (a refusal or a curse, in the game's words).
    pub message: String,
    pub skill: usize,
    /// The Spells tab's school (0: the first the character knows a spell of) and spell (0: the first listed).
    pub school: u8,
    pub spell: u8,
    /// The party items' category tab (2.93).
    pub view: View,
    /// The party items' page shown (2.94; 0 = page 1).
    pub page: usize,
    /// The search text and filters of the party's items (2.95), and the search box has the keys.
    pub query: crate::find::Query,
    pub typing: bool,
    /// The Workshop tab's armed craft (1..5, as [`CRAFTS`]).
    pub craft: Option<u8>,
    /// The Equipment tab's armed item button: the next item clicked gets it.
    pub arm: Option<ItemAct>,
    /// The Equipment tab's armed mark button (JUNK, LOCK): the next item clicked gets it.
    pub mark: Option<Mark>,
    /// SPLIT is armed (Equipment and Workshop tabs): the next stack clicked is split (PLAN 2.114).
    pub split: bool,
    /// The last split's (stack, carried part) store slots while the part is carried: right-click or Esc puts it
    /// back, the wheel and + / - change how many.
    pub parted: Option<(usize, usize)>,
    /// split-stack's key (Shift) is down at this release: a click on a stack splits it.
    pub split_key: bool,
    /// The side bars are there (fit-screen): the roster goes to the left bar, the item and messages to the
    /// right, and the picture loses its strip and bottom line.
    pub wide: bool,
    /// info's text about the item shown (description and comparison), set by lib.rs; one line of it for 4:3.
    pub item_text: String,
    pub item_line: String,
    /// The stat or bar under the pointer (PLAN 2.92) and its help's title; its body is in `item_text`.
    pub tip: Option<Tip>,
    pub tip_title: String,
    /// The latest lines said (newest last).
    pub log: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            tab: Tab::Equipment,
            held: None,
            press: None,
            hover: None,
            point: None,
            message: String::new(),
            skill: 0,
            school: 0,
            spell: 0,
            view: View::All,
            page: 0,
            query: crate::find::Query::default(),
            typing: false,
            craft: None,
            arm: None,
            mark: None,
            split: false,
            parted: None,
            split_key: false,
            wide: false,
            item_text: String::new(),
            item_line: String::new(),
            tip: None,
            tip_title: String::new(),
            log: Vec::new(),
        }
    }
}

fn tab_index(t: Tab) -> usize {
    TABS.iter().position(|(x, _)| *x == t).unwrap_or(0)
}

impl State {
    /// A fresh screen on tab `tab`.
    pub fn on(tab: Tab) -> Self {
        State {
            tab,
            ..State::default()
        }
    }

    pub fn next_tab(&mut self, back: bool) {
        let i = tab_index(self.tab);
        let n = TABS.len();
        self.tab = TABS[if back { (i + n - 1) % n } else { (i + 1) % n }].0;
        self.held = None;
        self.craft = None;
        self.arm = None;
        self.mark = None;
        self.split = false;
    }

    /// Shows `line` and keeps it in the log.
    pub fn say(&mut self, line: String) {
        if !line.is_empty() {
            self.log.push(line.clone());
            let n = self.log.len();
            if n > 12 {
                self.log.drain(..n - 12);
            }
        }
        self.message = line;
    }

    /// The item the bars and the bottom line describe: the one carried, else the one under the pointer.
    pub fn shown(&self) -> Option<Src> {
        match (self.held, self.hover) {
            (Some(src), _) => Some(src),
            (None, Some(Hit::Cell(i))) => Some(Src::Cell(i)),
            (None, Some(Hit::Place(p))) => Some(Src::Place(p)),
            _ => None,
        }
    }

    /// A craft is armed on the Workshop tab.
    fn crafting(&self) -> Option<u8> {
        self.craft.filter(|_| self.tab == Tab::Workshop)
    }

    /// An item button is armed on the Equipment tab.
    pub fn arming(&self) -> Option<ItemAct> {
        self.arm.filter(|_| self.tab == Tab::Equipment)
    }

    /// A mark button is armed on the Equipment tab.
    pub fn marking(&self) -> Option<Mark> {
        self.mark.filter(|_| self.tab == Tab::Equipment)
    }

    /// SPLIT is armed on a tab with the party's items.
    pub fn splitting(&self) -> bool {
        self.split && matches!(self.tab, Tab::Equipment | Tab::Workshop)
    }

    /// The item carried is the part a split took (PLAN 2.114).
    pub fn carrying_part(&self) -> bool {
        matches!((self.held, self.parted), (Some(Src::Cell(c)), Some((_, to))) if c == to)
    }

    /// Lets go of what is carried: the part a split took goes back on its stack.
    fn let_go(&mut self) -> Option<Action> {
        let part = self.carrying_part();
        self.held = None;
        part.then(|| {
            self.parted = None;
            Action::Unsplit
        })
    }

    /// The item JUNK or LOCK by key goes to: the one carried, else the one under the pointer (with an item).
    fn mark_target(&self, m: &Model) -> Option<Src> {
        let src = self.shown()?;
        let has = match src {
            Src::Cell(c) => m.store.get(c).is_some_and(|t| t.is_some()),
            Src::Place(p) => m.worn.get(usize::from(p)).is_some_and(|t| t.is_some()),
        };
        has.then_some(src)
    }

    fn click(&mut self, m: &Model, hit: Hit) -> Option<Action> {
        self.typing = hit == Hit::Search;
        match hit {
            Hit::Search => None,
            Hit::Flag(f) => {
                self.query.toggle(f);
                self.held = None;
                None
            }
            Hit::Tab(t) => {
                if t != self.tab {
                    self.craft = None;
                    self.arm = None;
                    self.mark = None;
                    self.split = false;
                }
                self.tab = t;
                self.held = None;
                None
            }
            Hit::Craft(k) => {
                self.held = None;
                self.split = false;
                let cs = craft_state(m, k);
                if !cs.live {
                    self.craft = None;
                    self.message = cs.why;
                } else if self.craft == Some(k) {
                    self.craft = None;
                } else {
                    self.craft = Some(k);
                    self.message.clear();
                }
                None
            }
            Hit::Mark(k) => {
                self.arm = None;
                self.split = false;
                if let Some(src) = self.held.take() {
                    self.mark = None;
                    return Some(Action::Mark { mark: k, src });
                }
                if self.mark == Some(k) {
                    self.mark = None;
                } else {
                    self.mark = Some(k);
                    self.message.clear();
                }
                None
            }
            Hit::Split => {
                self.arm = None;
                self.mark = None;
                self.craft = None;
                match self.held {
                    // The part a split took: split again by wheel or + / -, not here.
                    Some(Src::Cell(_)) if self.carrying_part() => None,
                    Some(Src::Cell(c)) => {
                        self.held = None;
                        self.split = false;
                        Some(Action::Split(c))
                    }
                    _ => {
                        self.held = None;
                        self.split = !self.split;
                        self.message.clear();
                        None
                    }
                }
            }
            Hit::Cell(c) if self.splitting() && self.held.is_none() => {
                self.split = false;
                m.store
                    .get(c)
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Split(c))
            }
            Hit::Cell(c) if self.marking().is_some() && self.held.is_none() => {
                let k = self.mark.take()?;
                m.store
                    .get(c)
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Mark {
                        mark: k,
                        src: Src::Cell(c),
                    })
            }
            Hit::Place(p) if self.marking().is_some() && self.held.is_none() => {
                let k = self.mark.take()?;
                m.worn
                    .get(usize::from(p))
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Mark {
                        mark: k,
                        src: Src::Place(p),
                    })
            }
            Hit::Act(a) => {
                self.mark = None;
                self.split = false;
                if let Some(src) = self.held.take() {
                    self.arm = None;
                    return Some(Action::Item { act: a, src });
                }
                if self.arm == Some(a) {
                    self.arm = None;
                } else {
                    self.arm = Some(a);
                    self.message.clear();
                }
                None
            }
            Hit::Cell(c) if self.arming().is_some() && self.held.is_none() => {
                let a = self.arm.take()?;
                m.store
                    .get(c)
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Item {
                        act: a,
                        src: Src::Cell(c),
                    })
            }
            Hit::Place(p) if self.arming().is_some() && self.held.is_none() => {
                let a = self.arm.take()?;
                m.worn
                    .get(usize::from(p))
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Item {
                        act: a,
                        src: Src::Place(p),
                    })
            }
            Hit::Member(ch) if matches!(self.held, Some(Src::Cell(_))) => {
                let Some(Src::Cell(a)) = self.held.take() else {
                    return None;
                };
                Some(Action::Give { ch, slot: a })
            }
            Hit::Member(ch) => {
                self.held = None;
                if ch != m.sel {
                    self.craft = None;
                    self.school = 0;
                    self.spell = 0;
                }
                (ch != m.sel).then_some(Action::Select(ch))
            }
            Hit::Close => Some(Action::Close),
            Hit::OpenWorkshop => Some(Action::OpenWorkshop),
            Hit::OpenReview => Some(Action::OpenReview),
            Hit::School(k) => {
                self.school = k;
                self.spell = 0;
                None
            }
            Hit::Spell(id) => {
                self.spell = id;
                None
            }
            Hit::View(v) => {
                if v != self.view {
                    self.page = 0;
                }
                self.view = v;
                None
            }
            Hit::Page(p) => match self.held.take() {
                Some(Src::Cell(a)) => Some(Action::ToPage { from: a, page: p }),
                _ => {
                    self.page = p;
                    None
                }
            },
            Hit::Turn(back) => {
                self.turn(m, back);
                None
            }
            Hit::Sort => {
                self.held = None;
                Some(Action::Sort)
            }
            Hit::AutoStack => {
                self.held = None;
                Some(Action::AutoStack)
            }
            Hit::AssayAll => {
                self.held = None;
                self.arm = None;
                if m.unknown == 0 {
                    self.message = crate::assay::line("", &[], 0, true);
                    return None;
                }
                Some(Action::AssayAll)
            }
            Hit::Skill(s) => {
                self.skill = s;
                None
            }
            Hit::Worn(ch, _) => {
                self.tab = Tab::Equipment;
                (ch != m.sel).then_some(Action::Select(ch))
            }
            Hit::Cell(c) if self.crafting().is_some() => {
                let full = m.store.get(c).is_some_and(|t| t.is_some());
                match (self.crafting(), self.held.take()) {
                    (Some(k @ 1..=4), None) if full => Some(Action::Craft { k, slot: c }),
                    (Some(5), Some(Src::Cell(a))) if a == c => None,
                    (Some(5), Some(Src::Cell(a))) if full => Some(Action::Merge(a, c)),
                    (_, Some(Src::Cell(a))) => Some(Action::Swap(a, c)),
                    (Some(5), None) if full => {
                        self.held = Some(Src::Cell(c));
                        None
                    }
                    _ => None,
                }
            }
            Hit::Cell(c) => match self.held.take() {
                Some(Src::Cell(a)) if a == c => None,
                Some(Src::Cell(a)) => Some(Action::Swap(a, c)),
                Some(Src::Place(p)) => Some(Action::TakeOff {
                    place: p,
                    to: Some(c),
                }),
                None => {
                    if m.store.get(c).is_some_and(|t| t.is_some()) {
                        self.held = Some(Src::Cell(c));
                    }
                    None
                }
            },
            Hit::Place(p) => match self.held.take() {
                Some(Src::Cell(a)) => Some(Action::PutOn { slot: a }),
                Some(Src::Place(q)) if q == p => None,
                Some(Src::Place(_)) | None => {
                    if m.worn.get(usize::from(p)).is_some_and(|t| t.is_some()) {
                        self.held = Some(Src::Place(p));
                    }
                    None
                }
            },
        }
    }

    /// Turns the party items' page, wrapping round.
    pub fn turn(&mut self, m: &Model, back: bool) {
        let (_, n, p) = paged(&m.store, &self.query, self.view, self.page);
        self.page = if back { (p + n - 1) % n } else { (p + 1) % n };
    }

    /// A character typed (WM_CHAR) while the search box has the keys.
    pub fn typed(&mut self, ch: char) {
        if self.typing && self.query.push(ch) {
            self.held = None;
        }
    }

    /// A left press on `hit`.
    pub fn left_down(&mut self, hit: Option<Hit>) {
        if hit != Some(Hit::Search) {
            self.typing = false;
        }
        self.press = hit;
    }

    /// The left release on `hit`: a click (press and release on the same thing) or a drag from an item to a
    /// place or cell.
    pub fn left_up(&mut self, m: &Model, hit: Option<Hit>) -> Option<Action> {
        let press = self.press.take()?;
        let up = hit?;
        if press == up {
            // split-stack's key + click on a stack, nothing carried or armed: SPLIT (PLAN 2.114).
            if let Hit::Cell(c) = up
                && self.split_key
                && self.held.is_none()
                && matches!(self.tab, Tab::Equipment | Tab::Workshop)
                && self.crafting().is_none()
                && self.arming().is_none()
                && self.marking().is_none()
            {
                self.split = false;
                return m
                    .store
                    .get(c)
                    .is_some_and(|t| t.is_some())
                    .then_some(Action::Split(c));
            }
            return self.click(m, up);
        }
        let from = match press {
            Hit::Cell(c) if m.store.get(c).is_some_and(|t| t.is_some()) => Src::Cell(c),
            Hit::Place(p) if m.worn.get(usize::from(p)).is_some_and(|t| t.is_some()) => {
                Src::Place(p)
            }
            _ => return None,
        };
        self.held = Some(from);
        if matches!(self.crafting(), Some(1..=4)) {
            // A drag with FORGE..ENCHANT armed is a move, not a craft.
            self.held = None;
            return match (from, up) {
                (Src::Cell(a), Hit::Cell(b)) if a != b => Some(Action::Swap(a, b)),
                _ => None,
            };
        }
        match up {
            Hit::Cell(_) | Hit::Place(_) => self.click(m, up),
            Hit::Page(_) if matches!(from, Src::Cell(_)) => self.click(m, up),
            Hit::Member(_) if matches!(from, Src::Cell(_)) => self.click(m, up),
            _ => {
                self.held = None;
                None
            }
        }
    }

    /// A right click: drops what is held; else a quick move (a cell's item onto the character, a worn item into
    /// the pack).
    pub fn right(&mut self, m: &Model, hit: Option<Hit>) -> Option<Action> {
        self.typing = false;
        if self.held.is_some() {
            return self.let_go();
        }
        if self.crafting().is_some() {
            self.craft = None;
            return None;
        }
        if self.arm.take().is_some() || self.mark.take().is_some() {
            return None;
        }
        if self.split {
            self.split = false;
            return None;
        }
        match hit? {
            Hit::Cell(c)
                if m.store
                    .get(c)
                    .is_some_and(|t| t.as_ref().is_some_and(|t| t.place != 0)) =>
            {
                Some(Action::PutOn { slot: c })
            }
            Hit::Place(p) if m.worn.get(usize::from(p)).is_some_and(|t| t.is_some()) => {
                Some(Action::TakeOff { place: p, to: None })
            }
            _ => None,
        }
    }

    /// A key (virtual key code). `shift`: Shift is down.
    pub fn key(&mut self, m: &Model, vk: u32, shift: bool) -> Option<Action> {
        if self.typing {
            // The search box has the keys: nothing reaches the tabs, the roster or the game. Characters come
            // through `typed`.
            match vk {
                0x1B if !self.query.text.is_empty() => {
                    self.query.text.clear();
                    self.held = None;
                }
                0x1B | 0x0D | 0x09 => self.typing = false,
                0x08 if self.query.backspace() => self.held = None,
                _ => {}
            }
            return None;
        }
        match vk {
            0x1B => {
                if self.held.is_some() {
                    self.let_go()
                } else if self.crafting().is_some() {
                    self.craft = None;
                    None
                } else if self.arm.take().is_some() || self.mark.take().is_some() {
                    None
                } else if self.split {
                    self.split = false;
                    None
                } else {
                    Some(Action::Close)
                }
            }
            // + / - (main keys or keypad) while the part a split took is carried: one more or one fewer.
            0xBB | 0x6B | 0xBD | 0x6D if self.carrying_part() => {
                Some(Action::SplitMore(matches!(vk, 0xBB | 0x6B)))
            }
            0x09 => {
                self.next_tab(shift);
                None
            }
            // PgUp / PgDn: the party items' pages (2.94), where the grid is shown.
            0x21 | 0x22 if matches!(self.tab, Tab::Equipment | Tab::Workshop) => {
                self.turn(m, vk == 0x21);
                None
            }
            0x25 => {
                self.next_tab(true);
                None
            }
            0x27 => {
                self.next_tab(false);
                None
            }
            0x4A | 0x4C if self.tab == Tab::Equipment => {
                let k = if vk == 0x4A { Mark::Junk } else { Mark::Lock };
                self.arm = None;
                if let Some(src) = self.mark_target(m) {
                    self.held = None;
                    self.mark = None;
                    return Some(Action::Mark { mark: k, src });
                }
                self.mark = if self.mark == Some(k) { None } else { Some(k) };
                None
            }
            0x31..=0x38 => {
                let k = (vk - 0x31) as usize;
                let ch = m.members.get(k)?.ch;
                self.held = None;
                if ch != m.sel {
                    self.craft = None;
                    self.school = 0;
                    self.spell = 0;
                }
                (ch != m.sel).then_some(Action::Select(ch))
            }
            _ => None,
        }
    }
}

// ---- painting ----

/// Hit rectangles, in paint order (the last that holds a point wins), and the help areas (only hovered).
#[derive(Default)]
pub struct Hits(
    Vec<(i32, i32, i32, i32, Hit)>,
    Vec<(i32, i32, i32, i32, Tip)>,
);

impl Hits {
    fn add(&mut self, x: i32, y: i32, w: i32, h: i32, hit: Hit) {
        self.0.push((x, y, w, h, hit));
    }
    fn tip(&mut self, x: i32, y: i32, w: i32, h: i32, tip: Tip) {
        self.1.push((x, y, w, h, tip));
    }
    pub fn tip_at(&self, px: i32, py: i32) -> Option<Tip> {
        self.1
            .iter()
            .rev()
            .find(|(x, y, w, h, _)| px >= *x && px < x + w && py >= *y && py < y + h)
            .map(|r| r.4)
    }
    pub fn at(&self, px: i32, py: i32) -> Option<Hit> {
        self.0
            .iter()
            .rev()
            .find(|(x, y, w, h, _)| px >= *x && px < x + w && py >= *y && py < y + h)
            .map(|r| r.4)
    }
}

pub const TOP_H: i32 = 44;
pub const STRIP_H: i32 = 64;
pub const LINE_H: i32 = 56;
pub const BODY_Y: i32 = TOP_H + STRIP_H;
pub const BODY_H: i32 = H - BODY_Y - LINE_H;

/// Paints the whole screen; returns where things are.
pub fn paint(c: &mut dyn Canvas, m: &Model, s: &State) -> Hits {
    let mut hits = Hits::default();
    c.rect(0, 0, W, H, GROUND);
    top(c, s, &mut hits);
    let (x, y, w, h) = if s.wide {
        (12, TOP_H + 12, W - 24, H - TOP_H - 24)
    } else {
        strip(c, m, &mut hits);
        (12, BODY_Y + 12, W - 24, BODY_H - 24)
    };
    match s.tab {
        Tab::Equipment => equipment(c, m, s, &mut hits, x, y, w, h),
        Tab::Stats => stats(c, m, &mut hits, x, y, w, h),
        Tab::Skills => skills(c, m, s, &mut hits, x, y, w, h),
        Tab::Spells => spells(c, m, s, &mut hits, x, y, w, h),
        Tab::Conditions => conditions(c, m, &mut hits, x, y, w, h),
        Tab::Party => party(c, m, &mut hits, x, y, w, h),
        Tab::Workshop => workshop(c, m, s, &mut hits, x, y, w, h),
    }
    if !s.wide {
        bottom(c, m, s);
    }
    hits
}

/// The thing `src` points at.
fn thing_at(m: &Model, src: Src) -> Option<Thing> {
    match src {
        Src::Cell(i) => m.store.get(i).cloned().flatten(),
        Src::Place(p) => m.worn.get(usize::from(p)).cloned().flatten(),
    }
}

/// The left bar (`w` × `h` in game pixels): the party, a card each; an item dropped on a card is put on.
pub fn paint_left(c: &mut dyn Canvas, m: &Model, s: &State, w: i32, h: i32) -> Hits {
    let mut hits = Hits::default();
    c.rect(0, 0, w, h, GROUND);
    let carried = s
        .held
        .and_then(|src| thing_at(m, src))
        .filter(|_| matches!(s.held, Some(Src::Cell(_))));
    let x = 10.max(w / 24);
    let cw = w - 2 * x;
    heading(c, x, 12, "PARTY");
    let hint = if carried.is_some() {
        "Drop on a card to put it on."
    } else {
        "Click a card to select."
    };
    c.text(x, 32, hint, Font::Small, DIM);
    let top = 52;
    let n = m.members.len().max(1) as i32;
    let gap = 6;
    let ch = ((h - top - 10 - gap * (n - 1)) / n).min(104);
    for (i, mb) in m.members.iter().enumerate() {
        let y = top + i as i32 * (ch + gap);
        let sel = mb.ch == m.sel;
        let can = carried
            .as_ref()
            .map(|t| t.place != 0 && t.wearers >> mb.ch & 1 != 0);
        let edge = match can {
            Some(true) => SPI,
            Some(false) => LINE,
            None if sel => BLUE,
            None => LINE,
        };
        c.boxed(
            x,
            y,
            cw,
            ch,
            if can == Some(false) { WELL } else { BAR },
            edge,
        );
        if sel {
            c.frame(x + 1, y + 1, cw - 2, ch - 2, BLUE);
        }
        let faint = can == Some(false);
        c.text(
            x + 10,
            y + 6,
            &mb.name,
            Font::Bold,
            if faint { FAINT } else { BRIGHT },
        );
        // The class line where it fits beside the name.
        if c.text_w(&mb.name, Font::Bold) + c.text_w(&mb.line, Font::Small) + 28 <= cw {
            c.text_r(x + cw - 10, y + 8, &mb.line, Font::Small, DIM);
        }
        let labels = [("HPS", HP), ("SPI", SPI), ("VIT", VIT), ("MAG", BLUE)];
        let step = ((ch - 28) / 4).clamp(11, 16);
        let rows = ((ch - 26) / step).clamp(0, 4) as usize;
        for (k, (label, col)) in labels.iter().enumerate().take(rows) {
            let gy = y + 25 + k as i32 * step;
            let (cur, max) = mb.vitals[k];
            c.text(x + 10, gy, label, Font::Small, LABEL);
            let num = format!("{cur} / {max}");
            let nw = c.text_w("0000 / 0000", Font::Small);
            c.gauge(
                x + 46,
                gy + 4,
                (cw - 66 - nw).max(10),
                6,
                pct(cur, max),
                *col,
            );
            c.text_r(x + cw - 10, gy, &num, Font::Small, TEXT);
            hits.tip(x + 4, gy - 1, cw - 8, step, Tip::Vital(mb.ch, k as u8 + 1));
        }
        hits.add(x, y, cw, ch, Hit::Member(mb.ch));
    }
    hits
}

/// The right bar: the item carried or pointed at (info's description and comparison, who can wear it), then
/// the latest lines said and the keys.
pub fn paint_right(c: &mut dyn Canvas, m: &Model, s: &State, w: i32, h: i32) -> Hits {
    c.rect(0, 0, w, h, GROUND);
    let x = 10.max(w / 24);
    let cw = w - 2 * x;
    let stat = s.shown().is_none() && s.tip.is_some();
    let head = match s.tip {
        _ if !stat => "ITEM",
        Some(Tip::Grid(_)) => "BUTTON",
        _ => "STAT",
    };
    heading(c, x, 12, head);
    let mut y = 40;
    let log_top = h - 200;
    match s.shown().and_then(|src| thing_at(m, src).map(|t| (src, t))) {
        Some((src, t)) => {
            if s.held.is_some() {
                c.text(x, y, "Carrying", Font::Small, BLUE);
                y += 16;
            }
            for l in wrap(c, &t.name, Font::Title, cw) {
                c.text(x, y, &l, Font::Title, BRIGHT);
                y += c.line_h(Font::Title);
            }
            if !t.detail.is_empty() {
                for l in wrap(c, &t.detail, Font::Body, cw) {
                    c.text(x, y, &l, Font::Body, DIM);
                    y += c.line_h(Font::Body);
                }
            }
            y += 6;
            if matches!(src, Src::Cell(_)) && t.place != 0 {
                let who: Vec<String> = m
                    .members
                    .iter()
                    .filter(|mb| t.wearers >> mb.ch & 1 != 0)
                    .map(|mb| mb.name.clone())
                    .collect();
                let line = if who.is_empty() {
                    "No one here can wear it.".to_string()
                } else {
                    format!("Can wear: {}", who.join(", "))
                };
                for l in wrap(c, &line, Font::Small, cw) {
                    c.text(x, y, &l, Font::Small, LABEL);
                    y += c.line_h(Font::Small);
                }
                y += 6;
            }
            if s.tab == Tab::Workshop {
                c.text(x, y, &craft_line(&t), Font::Small, TEXT);
                y += c.line_h(Font::Small) + 6;
            }
            prose(c, x, y, cw, log_top - 10, &s.item_text);
        }
        None if s.tip.is_some() => {
            for l in wrap(c, &s.tip_title, Font::Title, cw) {
                c.text(x, y, &l, Font::Title, BRIGHT);
                y += c.line_h(Font::Title);
            }
            prose(c, x, y + 6, cw, log_top - 10, &s.item_text);
        }
        None => {
            // Wrapped to the bar: at 240 px bars (1504x768, 1920x1080) it ran off the screen's edge.
            let hint = "Point at an item, a stat or a bar to see it here.";
            for l in wrap(c, hint, Font::Small, cw) {
                c.text(x, y, &l, Font::Small, DIM);
                y += c.line_h(Font::Small);
            }
        }
    }
    c.rect(x, log_top, cw, 1, LINE);
    heading(c, x, log_top + 8, "MESSAGES");
    let lh = c.line_h(Font::Small);
    let mut ly = h - 14 - lh * 3;
    for (i, line) in s.log.iter().rev().enumerate() {
        let lines = wrap(c, line, Font::Small, cw);
        let need = lh * lines.len() as i32;
        if ly - need + lh < log_top + 30 {
            break;
        }
        let col = if i == 0 && !s.message.is_empty() {
            ORANGE
        } else {
            DIM
        };
        for (k, l) in lines.iter().enumerate() {
            c.text(x, ly - need + lh + k as i32 * lh, l, Font::Small, col);
        }
        ly -= need + 4;
    }
    let keys = wrap(c, keys_line(s), Font::Small, cw);
    for (i, l) in keys.iter().enumerate() {
        c.text(x, h - 8 - lh * (keys.len() - i) as i32, l, Font::Small, DIM);
    }
    Hits::default()
}

fn top(c: &mut dyn Canvas, s: &State, hits: &mut Hits) {
    c.rect(0, 0, W, TOP_H, BAR);
    c.rect(0, TOP_H - 2, W, 2, EDGE);
    c.text(12, 10, "CHARACTER", Font::Banner, GOLD);
    let mut x = 12 + c.text_w("CHARACTER", Font::Banner) + 18;
    for (t, label) in TABS {
        let w = c.text_w(label, Font::Head) + 22;
        let on = t == s.tab;
        let (bg, fg, edge) = if on {
            (GROUND, BRIGHT, SPI)
        } else {
            ([0x33, 0x29, 0x1e], LABEL, LINE)
        };
        c.boxed(x, 8, w, TOP_H - 8, bg, edge);
        if on {
            c.rect(x + 1, TOP_H - 2, w - 2, 2, GROUND);
        }
        c.text(x + 11, 17, label, Font::Head, fg);
        hits.add(x, 8, w, TOP_H - 8, Hit::Tab(t));
        x += w + 4;
    }
    c.boxed(W - 44, 6, 32, 32, [0x3a, 0x30, 0x24], LINE);
    c.text_c(W - 28, 13, "X", Font::Bold, GOLD);
    hits.add(W - 44, 6, 32, 32, Hit::Close);
}

fn strip(c: &mut dyn Canvas, m: &Model, hits: &mut Hits) {
    c.rect(0, TOP_H, W, STRIP_H, STRIP);
    c.rect(0, BODY_Y - 1, W, 1, LINE);
    let n = m.members.len().max(1) as i32;
    let gap = 6;
    let w = (W - 20 - gap * (n - 1)) / n;
    for (i, mb) in m.members.iter().enumerate() {
        let x = 10 + i as i32 * (w + gap);
        let y = TOP_H + 6;
        let sel = mb.ch == m.sel;
        c.boxed(x, y, w, STRIP_H - 12, BAR, if sel { BLUE } else { LINE });
        if sel {
            c.frame(x + 1, y + 1, w - 2, STRIP_H - 14, BLUE);
        }
        c.text(x + 8, y + 4, &mb.name, Font::Bold, BRIGHT);
        c.text(x + 8, y + 21, &mb.line, Font::Small, DIM);
        let (cur, max) = mb.vitals[0];
        c.gauge(x + 8, y + 40, w - 16, 5, pct(cur, max), HP);
        hits.add(x, y, w, STRIP_H - 12, Hit::Member(mb.ch));
        hits.tip(x + 4, y + 36, w - 8, 12, Tip::Vital(mb.ch, 1));
    }
}

fn pct(cur: i32, max: i32) -> i32 {
    if max <= 0 { 0 } else { cur * 100 / max }
}

fn bottom(c: &mut dyn Canvas, m: &Model, s: &State) {
    let y = H - LINE_H;
    c.rect(0, y, W, LINE_H, STRIP);
    c.rect(0, y, W, 2, EDGE);
    let hover = if matches!(s.tab, Tab::Equipment | Tab::Workshop) {
        s.hover
    } else {
        None
    };
    let shown = match (s.held, hover) {
        (Some(src), _) => Some((src, true)),
        (None, Some(Hit::Cell(i))) => Some((Src::Cell(i), false)),
        (None, Some(Hit::Place(p))) => Some((Src::Place(p), false)),
        _ => None,
    };
    let thing = shown.and_then(|(src, held)| {
        let t = match src {
            Src::Cell(i) => m.store.get(i).cloned().flatten(),
            Src::Place(p) => m.worn.get(usize::from(p)).cloned().flatten(),
        }?;
        Some((t, held, src))
    });
    c.text_r(W - 14, y + 9, keys_line(s), Font::Small, DIM);
    let mut line2 = s.message.clone();
    if line2.is_empty() && s.splitting() {
        line2 = "SPLIT: click a stack to carry half of it. Esc or right-click: stop.".into();
    }
    if line2.is_empty()
        && let Some(a) = s.arming()
    {
        line2 = format!(
            "{} by {}: click the item. Esc or right-click: stop.",
            act_name(a),
            sel_name(m)
        );
    }
    if thing.is_none() && s.tip.is_some() {
        let mut short = s.item_line.split('\n');
        let (first, second) = (
            short.next().unwrap_or_default().to_string(),
            short.next().unwrap_or_default().to_string(),
        );
        c.text(14, y + 9, &s.tip_title, Font::Bold, BRIGHT);
        let x = 14 + c.text_w(&s.tip_title, Font::Bold) + 10;
        let w =
            W - 14 - x - c.text_w("Tab: next tab   1-8: character   Esc: close", Font::Small) - 16;
        // One line each; "..." where the right bar would say more.
        let cut = |c: &dyn Canvas, t: &str, w: i32| {
            let l = wrap(c, t, Font::Body, w - c.text_w("...", Font::Body));
            match l.len() {
                0 => String::new(),
                1 => l[0].clone(),
                _ => format!("{}...", l[0]),
            }
        };
        c.text(x, y + 9, &cut(c, &first, w.max(60)), Font::Body, BLUE);
        if line2.is_empty() {
            line2 = cut(c, &second, W - 28);
        }
    }
    if let Some((t, held, src)) = thing {
        let mut x = 14;
        if held {
            c.text(x, y + 9, "Carrying:", Font::Body, BLUE);
            x += c.text_w("Carrying:", Font::Body) + 6;
        }
        c.text(x, y + 9, &t.name, Font::Bold, BRIGHT);
        x += c.text_w(&t.name, Font::Bold) + 8;
        if !t.detail.is_empty() {
            c.text(x, y + 9, &t.detail, Font::Body, DIM);
        }
        if line2.is_empty() && s.tab == Tab::Workshop {
            line2 = craft_line(&t);
        }
        if line2.is_empty() && !held && !s.item_line.is_empty() {
            line2 = s.item_line.clone();
        }
        if line2.is_empty() {
            line2 = match (held, src) {
                (true, Src::Cell(_)) if s.carrying_part() => {
                    "Wheel or + / -: more or fewer. Put it in a cell, on its stack or a like one, or on a character. Right-click or Esc: back."
                        .into()
                }
                (true, Src::Cell(_)) => {
                    "Click a place on the figure to put it on, or a cell to move it. Right-click or Esc lets go."
                        .into()
                }
                (true, Src::Place(_)) => {
                    "Click a cell to take it off into it. Right-click or Esc lets go.".into()
                }
                (false, Src::Cell(_)) if t.place != 0 && !t.wearable => {
                    format!("{} can't wear it.", sel_name(m))
                }
                (false, Src::Cell(_)) if t.place != 0 => {
                    "Drag it to the figure, or right-click to put it on.".into()
                }
                (false, Src::Place(_)) => "Drag it to a cell, or right-click to take it off.".into(),
                _ => String::new(),
            };
        }
    }
    c.text(
        14,
        y + 31,
        &line2,
        Font::Body,
        if s.message.is_empty() { DIM } else { ORANGE },
    );
}

/// The keys line: the screen's keys, or the search box's while it has them.
fn keys_line(s: &State) -> &'static str {
    if s.typing {
        "Type part of a name   Esc: clear, again: done   Enter: done"
    } else {
        "Tab: next tab   1-8: character   Esc: close"
    }
}

fn sel_name(m: &Model) -> String {
    m.members
        .iter()
        .find(|mb| mb.ch == m.sel)
        .map_or(String::new(), |mb| mb.name.clone())
}

fn heading(c: &mut dyn Canvas, x: i32, y: i32, s: &str) {
    c.text(x, y, s, Font::Head, GOLD);
}

fn panel(c: &mut dyn Canvas, x: i32, y: i32, w: i32, h: i32) {
    c.boxed(x, y, w, h, PANEL, LINE);
}

/// The paperdoll's places (left, top) inside its area, by `@EQUIP` id.
pub const DOLL: [(u8, i32, i32); 10] = [
    (1, 158, 0),
    (9, 300, 0),
    (2, 16, 86),
    (3, 158, 86),
    (8, 300, 86),
    (6, 16, 178),
    (4, 158, 178),
    (7, 300, 178),
    (10, 16, 262),
    (5, 158, 262),
];
pub const SLOT: i32 = 60;
pub const GRID_CELL: i32 = 40;
pub const GRID_GAP: i32 = 3;
/// The height of a category tab (2.93).
pub const TAB_ROW: i32 = 24;

/// Up to three short lines of an item's name for a small cell.
pub fn cell_lines(name: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in name.split_whitespace() {
        if let Some(last) = lines.last_mut() {
            let joined = format!("{last} {word}");
            if fits(&joined) {
                *last = joined;
                continue;
            }
        }
        let mut w = word.to_string();
        while !fits(&w) && w.chars().count() > 1 {
            w.pop();
        }
        lines.push(w);
    }
    lines.truncate(3);
    lines
}

fn item_in(c: &mut dyn Canvas, x: i32, y: i32, size: i32, t: &Thing, font: Font, faint: bool) {
    item_body(c, x, y, size, t, font, faint);
    marks_in(c, x, y, size, t);
}

/// The junk and lock marks (2.97, 2.98) in the cell's top corners, small as the count in the bottom one: junk a
/// "J" in orange on the well colour (top left), locked a padlock in gold (top right).
fn marks_in(c: &mut dyn Canvas, x: i32, y: i32, size: i32, t: &Thing) {
    let lh = c.line_h(Font::Small);
    if t.junk {
        let w = c.text_w("J", Font::Small);
        c.rect(x + 1, y + 1, w + 4, lh, WELL);
        c.text(x + 3, y + 1, "J", Font::Small, ORANGE);
    }
    if t.locked {
        // A padlock 9 x 11 (shackle 5 wide over a body 9 x 6), on the well colour.
        let (lx, ly) = (x + size - 13, y + 1);
        c.rect(lx, ly, 12, 13, WELL);
        c.rect(lx + 3, ly + 1, 1, 5, GOLD);
        c.rect(lx + 8, ly + 1, 1, 5, GOLD);
        c.rect(lx + 3, ly + 1, 6, 1, GOLD);
        c.rect(lx + 1, ly + 5, 10, 7, GOLD);
        c.rect(lx + 5, ly + 7, 2, 3, WELL);
    }
}

fn item_body(c: &mut dyn Canvas, x: i32, y: i32, size: i32, t: &Thing, font: Font, faint: bool) {
    if t.pic != 0 && c.picture(x, y, size, size, pic_key(ITEM_SET, t.pic)) {
        if t.mark != 0 {
            c.picture(x, y, size, size, pic_key(0, t.mark));
        }
        if faint {
            // Dimmed: a veil of the cell's colour every other pixel.
            for yy in (y + 1..y + size - 1).step_by(2) {
                c.rect(x + 1, yy, size - 2, 1, WELL);
            }
        }
        if let Some(n) = t.count() {
            let s = n.to_string();
            let w = c.text_w(&s, Font::Small);
            let lh = c.line_h(Font::Small);
            c.rect(x + size - w - 4, y + size - lh - 1, w + 3, lh, WELL);
            c.text_r(x + size - 2, y + size - lh - 1, &s, Font::Small, SPI);
        }
        return;
    }
    let lines = cell_lines(&t.name, |s| c.text_w(s, font) <= size - 4);
    let lh = c.line_h(font);
    let top = y + (size - lh * lines.len() as i32) / 2;
    for (i, l) in lines.iter().enumerate() {
        c.text_c(
            x + size / 2,
            top + i as i32 * lh,
            l,
            font,
            if faint { FAINT } else { BRIGHT },
        );
    }
    if let Some(n) = t.count() {
        c.text_r(
            x + size - 2,
            y + size - lh,
            &n.to_string(),
            Font::Small,
            SPI,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn equipment(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    x: i32,
    y: i32,
    _w: i32,
    h: i32,
) {
    let lw = 410;
    panel(c, x, y, lw, h);
    c.text(x + 12, y + 8, &sel_name(m), Font::Title, BRIGHT);
    let who = format!("{} {} · level {}", m.race, m.class, m.snap.level);
    c.text_r(x + lw - 12, y + 14, &who, Font::Body, DIM);
    let (dx, dy) = (x + 12, y + 44);
    // The places and their names end 334 below `dy`; the armour boxes start at 344.
    c.ornament(x, dy, lw, 334);
    for (place, px, py) in DOLL {
        let (sx, sy) = (dx + px, dy + py);
        let thing = m.worn.get(usize::from(place)).cloned().flatten();
        let held_here = s.held == Some(Src::Place(place));
        let target = matches!(s.held, Some(Src::Cell(i)) if m.store.get(i).cloned().flatten().is_some_and(|t| t.place == place));
        let edge = if held_here || target {
            BLUE
        } else if thing.is_some() {
            EDGE
        } else {
            LINE
        };
        c.boxed(sx, sy, SLOT, SLOT, WELL, edge);
        if held_here || target {
            c.frame(sx + 1, sy + 1, SLOT - 2, SLOT - 2, BLUE);
        }
        if let Some(t) = &thing {
            item_in(c, sx, sy, SLOT, t, Font::Small, false);
        } else if place == 7
            && m.worn
                .get(6)
                .cloned()
                .flatten()
                .is_some_and(|t| t.detail.contains("two-handed"))
        {
            c.text_c(sx + SLOT / 2, sy + 22, "(both hands)", Font::Small, FAINT);
        }
        c.text_c(
            sx + SLOT / 2,
            sy + SLOT + 2,
            Names::get(&m.names.places, usize::from(place)),
            Font::Small,
            LABEL,
        );
        hits.add(sx, sy, SLOT, SLOT, Hit::Place(place));
    }
    // Armour values, as the review screen names them.
    let ay = dy + 344;
    let labels = help::ARMOUR;
    let bw = (lw - 24 - 5 * 4) / 6;
    for (i, l) in labels.iter().enumerate() {
        let bx = x + 12 + i as i32 * (bw + 4);
        c.boxed(bx, ay, bw, 40, WELL, LINE);
        c.text_c(bx + bw / 2, ay + 3, l, Font::Small, LABEL);
        c.text_c(
            bx + bw / 2,
            ay + 18,
            &tac_text(i, m.snap.armour[i], m.snap.armorplate()),
            Font::Bold,
            // Temporary: conditions (CAC), Bless (MAC), and Armorplate on top of TAC.
            if (i >= 4 && m.snap.armour[i] != 0) || (i == 0 && m.snap.armorplate() > 0) {
                BLUE
            } else {
                TEXT
            },
        );
        hits.tip(bx, ay, bw, 40, Tip::Armour(i as u8));
    }
    // Vitals and load.
    let mut vy = ay + 52;
    let vit = [
        ("HPS", 1, HP),
        ("SPI", 2, SPI),
        ("VIT", 3, VIT),
        ("MAG", 4, BLUE),
    ];
    for (label, n, col) in vit {
        let cd = m.snap.cond[n];
        c.text(x + 12, vy, label, Font::Small, LABEL);
        c.gauge(x + 52, vy + 4, lw - 150, 7, pct(cd.cur, cd.max), col);
        c.text_r(
            x + lw - 12,
            vy,
            &format!("{} / {}", cd.cur, cd.max),
            Font::Small,
            TEXT,
        );
        hits.tip(x + 8, vy - 1, lw - 16, 17, Tip::Vital(m.sel, n as u8));
        vy += 17;
    }
    let lp = pct(m.snap.load, m.snap.max_load.max(1));
    c.text(x + 12, vy + 2, "LOAD", Font::Small, LABEL);
    // The load after the move the screen would make (2.104): the gauge's mark and a line under it, in the
    // warning colour when the Encumbrance step goes up, green when it goes down.
    let after = crate::weigh::preview(m, s);
    let (num, num_col) = match &after {
        Some(p) => (
            format!(
                "{} > {} / {} lb",
                m.snap.load,
                p.after.max(0) / 10,
                m.snap.max_load
            ),
            match p.crosses() {
                Some(true) => ORANGE,
                Some(false) => VIT,
                None => BRIGHT,
            },
        ),
        None => (format!("{} / {} lb", m.snap.load, m.snap.max_load), TEXT),
    };
    // The gauge gives way to a longer number.
    let gw = (lw - 150)
        .min(lw - 12 - 52 - 10 - c.text_w(&num, Font::Small))
        .max(0);
    c.gauge(
        x + 52,
        vy + 6,
        gw,
        7,
        lp,
        if lp > 100 { ORANGE } else { SPI },
    );
    if let Some(p) = &after {
        if gw >= 4 {
            let ax =
                x + 52 + gw * pct(p.after.max(0) / 10, m.snap.max_load.max(1)).clamp(0, 100) / 100;
            c.rect(ax.min(x + 52 + gw - 2), vy + 3, 2, 13, num_col);
        }
        c.text(x + 52, vy + 20, &p.line(), Font::Small, num_col);
    }
    c.text_r(x + lw - 12, vy + 2, &num, Font::Small, num_col);
    hits.tip(x + 8, vy, lw - 16, 18, Tip::Load);
    // The item buttons: the game's LOOK, USE, ASSAY and DROP by this character, and TAKE (the screen closes
    // with the item on the game's pointer, for the world: a key for a lock, an item for a place).
    // Then JUNK and LOCK (2.97, 2.98): a mark on the next item clicked, or keys J and L on the one pointed at.
    // ASSAY ALL (2.99) ends the row, dead (black) while nothing in the party is unidentified. Each button is
    // its label's width plus an even share of the row.
    let by = y + h - 40;
    let buttons: Vec<(Hit, &str, bool)> = ITEM_ACTS
        .iter()
        .map(|(a, l)| (Hit::Act(*a), *l, s.arming() == Some(*a)))
        .chain(
            MARKS
                .iter()
                .map(|(k, l, _)| (Hit::Mark(*k), *l, s.marking() == Some(*k))),
        )
        .collect();
    let n = buttons.len() as i32 + 1;
    let gap = 4;
    let tw: Vec<i32> = buttons
        .iter()
        .map(|&(_, l, _)| l)
        .chain([ASSAY_ALL])
        .map(|l| c.text_w(l, Font::Small) + 8)
        .collect();
    let extra = ((lw - 24 - (n - 1) * gap) - tw.iter().sum::<i32>()).max(0) / n;
    let mut bx = x + 12;
    for (i, &(hit, label, on)) in buttons.iter().enumerate() {
        let bw = tw[i] + extra;
        c.boxed(
            bx,
            by,
            bw,
            28,
            if on { BLUE_BG } else { [0x2e, 0x27, 0x1e] },
            if on { BLUE } else { LINE },
        );
        c.text_c(
            bx + bw / 2,
            by + 6,
            label,
            Font::Small,
            if on { BRIGHT } else { TEXT },
        );
        hits.add(bx, by, bw, 28, hit);
        bx += bw + gap;
    }
    let bw = tw[buttons.len()] + extra;
    let (fill, fg) = if m.unknown == 0 {
        (DEAD, FAINT)
    } else {
        ([0x2e, 0x27, 0x1e], TEXT)
    };
    c.boxed(bx, by, bw, 28, fill, LINE);
    c.text_c(bx + bw / 2, by + 6, ASSAY_ALL, Font::Small, fg);
    hits.add(bx, by, bw, 28, Hit::AssayAll);

    // The party's items.
    let hint = match s.arming() {
        _ if s.marking().is_some() => format!(
            "{}: click an item to mark or unmark it. Esc or right-click: stop.",
            if s.marking() == Some(Mark::Junk) {
                "JUNK"
            } else {
                "LOCK"
            }
        ),
        Some(ItemAct::Take) => {
            "TAKE: click an item to carry it out on the pointer. Esc or right-click: stop."
                .to_string()
        }
        Some(a) => format!(
            "{}: click an item, or the figure. Esc or right-click: stop.",
            act_name(a)
        ),
        None => format!(
            "Grey: {} can't wear it. Right-click: put on, or take off.",
            sel_name(m)
        ),
    };
    grid(
        c,
        m,
        s,
        hits,
        x + lw + 12,
        y,
        h,
        [
            "Drag an item, or click it and then click where it goes.",
            &hint,
        ],
    );
}

/// The store slots shown on page `page` of the party's items (2.94), the number of pages and the page (clamped).
/// Unfiltered, page 1 is the game's 100 slots and page p the page items 100·p.. (slots past the last item are
/// empty cells: a drop there puts the item at the end). A tab, search or filter pages through its matches (all
/// pages together), then page 1's empty slots, 100 to a page.
pub fn paged(
    store: &[Option<Thing>],
    q: &find::Query,
    view: View,
    page: usize,
) -> (Vec<usize>, usize, usize) {
    let n = store.len();
    if q.is_empty() && view == View::All {
        let pages = crate::pages::page_count(n.saturating_sub(100));
        let p = page.min(pages - 1);
        let cells = if p == 0 {
            (0..n.min(100)).collect()
        } else {
            (100 * p..100 * p + 100).collect()
        };
        return (cells, pages, p);
    }
    let all = find::view(store, 0..n, q, view);
    let pages = all.len().div_ceil(100).max(1);
    let p = page.min(pages - 1);
    let cells = all[(100 * p).min(all.len())..(100 * p + 100).min(all.len())].to_vec();
    (cells, pages, p)
}

/// The party's 100 items, with the category tabs (2.93) beside them and SORT under them, in the panel from `gx0`
/// to the right edge. `hint`: two lines under the grid. A category tab gathers its items into the front cells,
/// then the empty slots ([`tabs::cells`]); each cell's hit is its real store slot.
#[allow(clippy::too_many_arguments)]
fn grid(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    gx0: i32,
    y: i32,
    h: i32,
    hint: [&str; 2],
) {
    let gw = W - 12 - gx0;
    panel(c, gx0, y, gw, h);
    heading(c, gx0 + 12, y + 10, "PARTY ITEMS");
    let used = m.store.iter().take(100).filter(|t| t.is_some()).count();
    let on_pages = m.store.iter().skip(100).filter(|t| t.is_some()).count();
    // One view: the tab (2.93), the search and the filters (2.95) together gather the matches at the front, then
    // the empty slots; each cell is still its real slot. Paged 100 at a time (2.94).
    let (shown, pages, page) = paged(&m.store, &s.query, s.view, s.page);
    let count = if s.query.is_empty() && s.view == View::All {
        if on_pages > 0 {
            format!("{used} of 100 slots, {on_pages} on pages")
        } else {
            format!("{used} of 100 slots used")
        }
    } else {
        let (n, of) = find::count(
            &m.store,
            &find::view(&m.store, 0..m.store.len(), &s.query, s.view),
        );
        format!("{n} OF {of}")
    };
    c.text_r(gx0 + gw - 12, y + 10, &count, Font::Small, DIM);
    let bx = gx0 + 12 + c.text_w("PARTY ITEMS", Font::Head) + 16;
    let bw = gx0 + gw - 12 - c.text_w(&count, Font::Small) - 12 - bx;
    find::paint_box(c, &s.query, s.typing, bx, y + 7, bw);
    hits.add(bx, y + 7, bw, 22, Hit::Search);
    let grid_w = 10 * GRID_CELL + 9 * GRID_GAP;
    let gx = gx0 + gw - 12 - grid_w;
    let gy = y + 38;
    // The category tabs, a column left of the grid, each with its count.
    let (tx, tw) = (gx0 + 12, gx - 8 - (gx0 + 12));
    let counts = tabs::counts(&m.store);
    for (k, (v, label)) in tabs::TABS.iter().enumerate() {
        let ty = gy + k as i32 * (TAB_ROW + 3);
        let on = *v == s.view;
        let hover = s.hover == Some(Hit::View(*v));
        c.boxed(
            tx,
            ty,
            tw,
            TAB_ROW,
            if on { BLUE_BG } else { [0x2e, 0x27, 0x1e] },
            if on {
                BLUE
            } else if hover {
                GOLD
            } else {
                LINE
            },
        );
        let fg = if on { BRIGHT } else { TEXT };
        c.text(tx + 7, ty + 5, label, Font::Small, fg);
        let n = counts[k].to_string();
        c.text_r(
            tx + tw - 7,
            ty + 5,
            &n,
            Font::Small,
            if on { fg } else { DIM },
        );
        hits.add(tx, ty, tw, TAB_ROW, Hit::View(*v));
    }
    page_tabs(
        c,
        m,
        s,
        hits,
        (tx, gy + tabs::TABS.len() as i32 * (TAB_ROW + 3) + 10, tw),
        gy + 10 * (GRID_CELL + GRID_GAP),
        (pages, page),
    );
    for k in 0..100usize {
        let cx = gx + (k % 10) as i32 * (GRID_CELL + GRID_GAP);
        let cy = gy + (k / 10) as i32 * (GRID_CELL + GRID_GAP);
        // Past the view's cells (the other tabs' items, the items the search leaves out): not drawn, so the
        // grid visibly ends there.
        let Some(&i) = shown.get(k) else {
            break;
        };
        let thing = m.store.get(i).cloned().flatten();
        let held = s.held == Some(Src::Cell(i));
        let hover = s.hover == Some(Hit::Cell(i));
        let partner = match (s.crafting(), s.held, &thing) {
            (Some(5), Some(Src::Cell(a)), Some(t)) if a != i => m
                .store
                .get(a)
                .cloned()
                .flatten()
                .is_some_and(|h| combines(&h, t)),
            _ => false,
        };
        let (fill, edge) = match (&thing, held) {
            (_, true) => (BLUE_BG, BLUE),
            (Some(_), _) if partner => (CELL, SPI),
            (Some(_), _) if hover => (CELL, GOLD),
            (Some(_), _) => (CELL, LINE),
            (None, _) if hover && s.held.is_some() => (WELL, BLUE),
            (None, _) => (WELL, [0x2a, 0x24, 0x1b]),
        };
        c.boxed(cx, cy, GRID_CELL, GRID_CELL, fill, edge);
        if let Some(t) = &thing {
            let faint = match s.crafting() {
                Some(k @ 1..=4) => t.identified && t.accepts >> (k - 1) & 1 == 0,
                Some(_) => false,
                None if s.tab == Tab::Workshop => false,
                None => t.place != 0 && !t.wearable,
            };
            item_in(c, cx, cy, GRID_CELL, t, Font::Small, faint);
        }
        hits.add(cx, cy, GRID_CELL, GRID_CELL, Hit::Cell(i));
    }
    let ty = gy + 10 * (GRID_CELL + GRID_GAP) + 8;
    c.text(gx0 + 12, ty, hint[0], Font::Small, DIM);
    c.text(gx0 + 12, ty + 16, hint[1], Font::Small, DIM);
    // The buttons under the grid, one set flush left (2.112, user s104): AUTO-STACK and SORT (within the tab
    // shown), then the filters of 2.95 (all that are on must hold) on the same row, or on the next row from the
    // same left edge when they don't fit (they don't in the 1024-wide picture, the same at every resolution).
    let fy = ty + 42;
    let mut bx = gx0 + 12;
    // SPLIT (2.114) is armed like the item buttons; each of the three has hover help.
    for (n, (label, hit)) in [
        ("AUTO-STACK", Hit::AutoStack),
        ("SORT", Hit::Sort),
        ("SPLIT", Hit::Split),
    ]
    .into_iter()
    .enumerate()
    {
        let bw = c.text_w(label, Font::Small) + 14;
        let (fill, edge) = if hit == Hit::Split && s.splitting() {
            (BLUE_BG, BLUE)
        } else {
            ([0x3a, 0x30, 0x24], SPI)
        };
        c.boxed(bx, fy, bw, 24, fill, edge);
        c.text(bx + 7, fy + 5, label, Font::Small, BRIGHT);
        hits.add(bx, fy, bw, 24, hit);
        hits.tip(bx, fy, bw, 24, Tip::Grid(n as u8));
        bx += bw + 4;
    }
    let fw = find::flags_w(c);
    let (fx, ffy) = if bx + 8 + fw <= gx0 + gw - 12 {
        (bx + 8, fy)
    } else {
        (gx0 + 12, fy + 30)
    };
    for (x, w, f) in find::paint_flags(c, &s.query, fx, ffy) {
        hits.add(x, ffy, w, 24, Hit::Flag(f));
    }
}

/// The page controls under the category tabs (2.94): the arrows round "PAGE n OF m", then a tab per page (a
/// window of them round the one shown), each with its item count, and NEW PAGE while an item is held and no
/// page has room. A click shows the page; an item dropped on a tab goes there.
#[allow(clippy::too_many_arguments)]
fn page_tabs(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    (x, y, w): (i32, i32, i32),
    bottom: i32,
    (pages, page): (usize, usize),
) {
    let filtered = !(s.query.is_empty() && s.view == View::All);
    // The arrows and the page line.
    let aw = 24;
    for (ax, back) in [(x, true), (x + w - aw, false)] {
        let hover = s.hover == Some(Hit::Turn(back));
        c.boxed(
            ax,
            y,
            aw,
            TAB_ROW,
            [0x2e, 0x27, 0x1e],
            if hover { GOLD } else { LINE },
        );
        c.text_c(
            ax + aw / 2,
            y + 5,
            if back { "<" } else { ">" },
            Font::Small,
            TEXT,
        );
        hits.add(ax, y, aw, TAB_ROW, Hit::Turn(back));
    }
    c.text_c(
        x + w / 2,
        y + 5,
        &format!("PAGE {}/{pages}", page + 1),
        Font::Small,
        LABEL,
    );
    // The tabs: as many as fit, the shown page among them.
    let ty0 = y + TAB_ROW + 6;
    let holding = matches!(s.held, Some(Src::Cell(_)));
    let n_items = m.store.len().saturating_sub(100);
    let new_page = holding && !filtered && n_items.is_multiple_of(100);
    let rows = ((bottom - ty0) / (TAB_ROW + 3)).max(1) as usize;
    let total = pages + usize::from(new_page);
    let first = if total <= rows {
        0
    } else {
        page.saturating_sub(rows / 2).min(total - rows)
    };
    for (k, p) in (first..total).take(rows).enumerate() {
        let ty = ty0 + k as i32 * (TAB_ROW + 3);
        let on = p == page;
        let hover = s.hover == Some(Hit::Page(p));
        let fresh = p == pages;
        c.boxed(
            x,
            ty,
            w,
            TAB_ROW,
            if on { BLUE_BG } else { [0x2e, 0x27, 0x1e] },
            if on || (hover && holding) {
                BLUE
            } else if hover {
                GOLD
            } else {
                LINE
            },
        );
        let fg = if on { BRIGHT } else { TEXT };
        let label = if fresh {
            "NEW PAGE".to_string()
        } else {
            format!("PAGE {}", p + 1)
        };
        c.text(x + 7, ty + 5, &label, Font::Small, fg);
        if !fresh {
            let (cells, _, _) = paged(&m.store, &s.query, s.view, p);
            let n = cells
                .iter()
                .filter(|&&i| m.store.get(i).is_some_and(|t| t.is_some()))
                .count();
            c.text_r(
                x + w - 7,
                ty + 5,
                &n.to_string(),
                Font::Small,
                if on { fg } else { DIM },
            );
        }
        hits.add(x, ty, w, TAB_ROW, Hit::Page(p));
    }
}

#[allow(clippy::too_many_arguments)]
fn stats(c: &mut dyn Canvas, m: &Model, hits: &mut Hits, x: i32, y: i32, w: i32, h: i32) {
    let sn = &m.snap;
    let pw = 300;
    panel(c, x, y, pw, h);
    heading(c, x + 12, y + 10, "RECORD");
    let rows: Vec<(&str, String)> = vec![
        ("Name", sel_name(m)),
        ("Race", m.race.clone()),
        ("Class", m.class.clone()),
        ("Sex", m.sex.clone()),
        ("Level", sn.level.to_string()),
        ("Life / Age", format!("{} / {}", sn.life, sn.age)),
        ("Experience", sn.exp.to_string()),
        ("Next Level", sn.next.to_string()),
        ("Max Load", format!("{} of {} lbs", sn.load, sn.max_load)),
        ("Killed #", sn.kills.to_string()),
        (
            "Killed %",
            (sn.kills * 100)
                .checked_div(sn.party_kills)
                .unwrap_or(0)
                .to_string(),
        ),
    ];
    let mut ry = y + 40;
    for (k, v) in rows {
        if let Some(t) = help::field(k) {
            hits.tip(x + 8, ry - 2, pw - 16, 25, t);
        }
        c.text(x + 12, ry, k, Font::Body, DIM);
        c.text_r(x + pw - 12, ry, &v, Font::Body, TEXT);
        c.rect(x + 12, ry + 20, pw - 24, 1, [0x3a, 0x30, 0x24]);
        ry += 25;
    }
    let x2 = x + pw + 12;
    panel(c, x2, y, pw, h);
    heading(c, x2 + 12, y + 10, "VITALS");
    let mut vy = y + 40;
    for (n, col) in [(1usize, HP), (2, SPI), (3, VIT), (4, BLUE)] {
        let cd = sn.cond[n];
        c.text(x2 + 12, vy, Names::get(&m.names.conds, n), Font::Body, TEXT);
        c.text_r(
            x2 + pw - 12,
            vy,
            &format!("{} / {}", cd.cur, cd.max),
            Font::Body,
            TEXT,
        );
        c.gauge(x2 + 12, vy + 21, pw - 24, 9, pct(cd.cur, cd.max), col);
        hits.tip(x2 + 8, vy - 2, pw - 16, 40, Tip::Vital(m.sel, n as u8));
        vy += 44;
    }
    let pools = sn.pools;
    let skill_pts: i32 = pools[1..].iter().map(|&p| i32::from(p)).sum();
    let due = sn.level_due();
    let owed = pools[0] > 0 || skill_pts > 0 || sn.scribe > 0 || due;
    // The game's review screen: points are spent and spells scribed there.
    let (bx, by, bw, bh) = (x2 + 12, y + h - 56, pw - 24, 42);
    c.boxed(
        bx,
        by,
        bw,
        bh,
        [0x3a, 0x30, 0x24],
        if owed { SPI } else { LINE },
    );
    c.text_c(bx + bw / 2, by + 12, "REVIEW SCREEN", Font::Head, BRIGHT);
    hits.add(bx, by, bw, bh, Hit::OpenReview);
    c.text(
        x2 + 12,
        by - 36,
        "Spend points and scribe spells on",
        Font::Small,
        DIM,
    );
    c.text(
        x2 + 12,
        by - 20,
        "the game's own review screen.",
        Font::Small,
        DIM,
    );
    if owed {
        c.boxed(x2 + 12, vy + 8, pw - 24, 76, WELL, SPI);
        hits.tip(x2 + 12, vy + 8, pw - 24, 76, Tip::Spend);
        c.text(
            x2 + 22,
            vy + 14,
            if due { "LEVEL UP DUE" } else { "TO SPEND" },
            Font::Head,
            SPI,
        );
        c.text(
            x2 + 22,
            vy + 36,
            &if due {
                "REVIEW SCREEN takes the level".to_string()
            } else {
                format!("{skill_pts} skill points · {} bonus points", pools[0])
            },
            Font::Body,
            TEXT,
        );
        if sn.scribe > 0 && !due {
            c.text(
                x2 + 22,
                vy + 56,
                &format!("{} spells to scribe", sn.scribe),
                Font::Body,
                TEXT,
            );
        }
    }
    let x3 = x2 + pw + 12;
    let w3 = x + w - x3;
    panel(c, x3, y, w3, h);
    heading(c, x3 + 12, y + 10, "ATTRIBUTES");
    c.text_r(x3 + w3 - 168, y + 12, "base", Font::Small, DIM);
    c.text_r(x3 + w3 - 116, y + 12, "items", Font::Small, DIM);
    c.text_r(x3 + w3 - 64, y + 12, "temp", Font::Small, DIM);
    c.text_r(x3 + w3 - 12, y + 12, "now", Font::Small, DIM);
    let mut ay = y + 40;
    for i in 0..11 {
        let (b, n) = (i32::from(sn.attr_base[i]), sn.attr_cur[i]);
        c.text(x3 + 12, ay, Names::get(&m.names.attrs, i), Font::Body, TEXT);
        c.text_r(x3 + w3 - 168, ay, &b.to_string(), Font::Body, TEXT);
        let item = sn.attr_parts[i][0];
        if item != 0 {
            c.text_r(x3 + w3 - 116, ay, &format!("{item:+}"), Font::Body, TEXT);
        }
        let temp = grim_mod_info::temp::attr_temp(i, sn);
        if temp != 0 {
            let col = if temp < 0 { ORANGE } else { BLUE };
            c.text_r(x3 + w3 - 64, ay, &format!("{temp:+}"), Font::Body, col);
        }
        // Coloured only while something temporary is in it.
        let col = match temp {
            0 => TEXT,
            1.. => BLUE,
            _ => ORANGE,
        };
        c.text_r(x3 + w3 - 12, ay, &n.to_string(), Font::Bold, col);
        c.rect(x3 + 12, ay + 20, w3 - 24, 1, [0x3a, 0x30, 0x24]);
        hits.tip(x3 + 8, ay - 2, w3 - 16, 26, Tip::Attr(i as u8));
        ay += 26;
    }
    c.text(
        x3 + 12,
        ay + 6,
        "The game's review screen shows the base.",
        Font::Small,
        DIM,
    );
    c.text(
        x3 + 12,
        ay + 22,
        "Temp: spells and conditions; it wears off.",
        Font::Small,
        DIM,
    );
}

/// An armour value; TAC (0) with the party's Armorplate, which the game counts on top of it: "37+84".
fn tac_text(i: usize, v: i32, plate: i32) -> String {
    if i == 0 && plate > 0 {
        format!("{v}+{plate}")
    } else {
        v.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn skills(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let sn = &m.snap;
    let known: Vec<usize> = (1..50).filter(|&i| sn.skills[i].known()).collect();
    let lw = 520;
    panel(c, x, y, lw, h);
    heading(c, x + 12, y + 10, "SKILLS");
    let cols = [
        (x + lw - 286, "base"),
        (x + lw - 234, "items"),
        (x + lw - 182, "temp"),
        (x + lw - 130, "value"),
    ];
    for (cx, l) in cols {
        c.text_r(cx, y + 12, l, Font::Small, DIM);
    }
    c.text(x + lw - 112, y + 12, "training", Font::Small, DIM);
    let sel = if known.contains(&s.skill) {
        s.skill
    } else {
        known.first().copied().unwrap_or(0)
    };
    let row_h = ((h - 44) / known.len().max(1) as i32).clamp(16, 24);
    let font = if row_h < 20 { Font::Small } else { Font::Body };
    let mut ry = y + 36;
    for &i in &known {
        let k = sn.skills[i];
        if i == sel {
            c.rect(x + 4, ry - 2, lw - 8, row_h, BLUE_BG);
        }
        c.text(x + 12, ry, Names::get(&m.names.skills, i), font, TEXT);
        c.text_r(cols[0].0, ry, &k.base.to_string(), font, TEXT);
        if k.item > 0 {
            c.text_r(cols[1].0, ry, &format!("+{}", k.item), font, TEXT);
        }
        if k.other != 0 {
            let col = if k.other < 0 { ORANGE } else { BLUE };
            c.text_r(cols[2].0, ry, &format!("{:+}", k.other), font, col);
        }
        c.text_r(cols[3].0, ry, &k.value.to_string(), Font::Bold, BRIGHT);
        if k.threshold > 0 {
            c.gauge(
                x + lw - 112,
                ry + 6,
                96,
                6,
                i32::from(k.points()) * 100 / i32::from(k.threshold),
                SPI,
            );
        }
        hits.add(x + 4, ry - 2, lw - 8, row_h, Hit::Skill(i));
        ry += row_h;
    }
    let x2 = x + lw + 12;
    let w2 = x + w - x2;
    panel(c, x2, y, w2, h);
    if sel == 0 {
        c.text(x2 + 14, y + 14, "No skills known.", Font::Body, DIM);
        return;
    }
    let k = sn.skills[sel];
    c.text(
        x2 + 14,
        y + 12,
        Names::get(&m.names.skills, sel),
        Font::Title,
        BRIGHT,
    );
    let parts = [
        ("base", k.base.to_string()),
        ("items", format!("+{}", k.item)),
        ("temp", format!("{:+}", k.other)),
        ("value", k.value.to_string()),
    ];
    let bw = (w2 - 28 - 18) / 4;
    for (i, (l, v)) in parts.iter().enumerate() {
        let bx = x2 + 14 + i as i32 * (bw + 6);
        c.boxed(bx, y + 46, bw, 46, WELL, LINE);
        c.text_c(bx + bw / 2, y + 50, l, Font::Small, DIM);
        c.text_c(bx + bw / 2, y + 66, v, Font::Bold, TEXT);
    }
    let train = if k.threshold == 0 {
        "Training: this class never trains it by use.".to_string()
    } else {
        format!(
            "Training: {} of {} points toward +1.",
            k.points(),
            k.threshold
        )
    };
    match m.skill_texts.get(sel).filter(|t| !t.1.is_empty()) {
        // info's text names the training too.
        Some((_, body)) => {
            prose(c, x2 + 14, y + 106, w2 - 28, y + h - 8, body);
        }
        None => c.text(x2 + 14, y + 106, &train, Font::Body, TEXT),
    }
}

/// Splits `text` into lines that fit `w` in `font` (words longer than a line are cut).
pub fn wrap(c: &dyn Canvas, text: &str, font: Font, w: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let joined = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if c.text_w(&joined, font) <= w || line.is_empty() {
            line = joined;
            while c.text_w(&line, font) > w && line.chars().count() > 1 {
                line.pop();
            }
        } else {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// info's panel text in a box: one paragraph a line; `!` lines stand out, `-` lines are notes. Stops at `bottom`
/// (a last line "..." says there is more). Returns where it ended.
pub fn prose(c: &mut dyn Canvas, x: i32, y: i32, w: i32, bottom: i32, body: &str) -> i32 {
    let mut y = y;
    for para in body.lines() {
        let (text, font, col) = if let Some(r) = para.strip_prefix('!') {
            (r, Font::Small, BLUE)
        } else if let Some(r) = para.strip_prefix('-') {
            (r.trim_start(), Font::Small, DIM)
        } else {
            (para, Font::Small, TEXT)
        };
        let lh = c.line_h(font) + 1;
        for l in wrap(c, text, font, w) {
            if y + 2 * lh > bottom {
                c.text(x, y, "...", Font::Small, DIM);
                return y + lh;
            }
            c.text(x, y, &l, font, col);
            y += lh;
        }
        y += 3;
    }
    y
}

/// The schools the character knows a spell of, in the game's order.
fn known_schools(m: &Model) -> Vec<u8> {
    let mut v: Vec<u8> = m.spells.iter().map(|s| s.school).collect();
    v.sort_unstable();
    v.dedup();
    v
}

impl State {
    /// The school the Spells tab shows: the chosen one if the character knows a spell of it, else the first.
    pub fn shown_school(&self, m: &Model) -> u8 {
        let k = known_schools(m);
        if k.contains(&self.school) {
            self.school
        } else {
            k.first().copied().unwrap_or(0)
        }
    }
    /// The spell the Spells tab describes.
    pub fn shown_spell<'a>(&self, m: &'a Model) -> Option<&'a Spell> {
        let school = self.shown_school(m);
        let mut list = m.spells.iter().filter(|s| s.school == school);
        m.spells
            .iter()
            .find(|s| s.id == self.spell && s.school == school)
            .or_else(|| list.next())
    }
}

#[allow(clippy::too_many_arguments)]
fn spells(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let lw = 470;
    panel(c, x, y, lw, h);
    heading(c, x + 12, y + 10, &format!("SPELLS · {}", sel_name(m)));
    let mag = m.snap.cond[4];
    c.text_r(
        x + lw - 12,
        y + 12,
        &format!("magic {} / {}", mag.cur, mag.max),
        Font::Small,
        DIM,
    );
    if m.spells.is_empty() {
        c.text(x + 12, y + 44, "Knows no spells.", Font::Body, DIM);
        panel(c, x + lw + 12, y, w - lw - 12, h);
        return;
    }
    let school = s.shown_school(m);
    // School buttons, wrapped to the panel.
    let (mut bx, mut by) = (x + 12, y + 38);
    for k in known_schools(m) {
        let label = Names::get(&m.schools, usize::from(k)).to_ascii_uppercase();
        let bw = c.text_w(&label, Font::Small) + 16;
        if bx + bw > x + lw - 12 {
            bx = x + 12;
            by += 28;
        }
        let on = k == school;
        c.boxed(
            bx,
            by,
            bw,
            24,
            if on { BLUE_BG } else { [0x2e, 0x27, 0x1e] },
            if on { BLUE } else { LINE },
        );
        c.text(
            bx + 8,
            by + 5,
            &label,
            Font::Small,
            if on { BRIGHT } else { TEXT },
        );
        hits.add(bx, by, bw, 24, Hit::School(k));
        bx += bw + 6;
    }
    let hy = by + 36;
    c.text(x + 12, hy, "spell", Font::Small, DIM);
    c.text(x + 250, hy, "cast", Font::Small, DIM);
    c.text_r(x + lw - 12, hy, "magic", Font::Small, DIM);
    let shown = s.shown_spell(m).map(|sp| sp.id);
    let rows: Vec<&Spell> = m.spells.iter().filter(|sp| sp.school == school).collect();
    let row_h = 24;
    let room = ((y + h - 8 - (hy + 20)) / row_h).max(1) as usize;
    let mut ry = hy + 20;
    for sp in rows.iter().take(room) {
        if Some(sp.id) == shown {
            c.rect(x + 4, ry - 3, lw - 8, row_h, BLUE_BG);
        }
        c.text(x + 12, ry, &sp.name, Font::Body, TEXT);
        let when = match sp.when {
            "both" => "exploring, combat",
            "explore" => "exploring",
            "combat" => "combat",
            _ => "-",
        };
        c.text(x + 250, ry, when, Font::Small, DIM);
        c.text_r(
            x + lw - 12,
            ry,
            &format!("{}/power", sp.cost),
            Font::Small,
            if i32::from(sp.cost) > mag.cur {
                ORANGE
            } else {
                TEXT
            },
        );
        hits.add(x + 4, ry - 3, lw - 8, row_h, Hit::Spell(sp.id));
        ry += row_h;
    }
    if rows.len() > room {
        c.text(
            x + 12,
            y + h - 20,
            &format!("{} more not shown", rows.len() - room),
            Font::Small,
            DIM,
        );
    }
    let x2 = x + lw + 12;
    let w2 = x + w - x2;
    panel(c, x2, y, w2, h);
    if let Some(sp) = s.shown_spell(m) {
        c.text(x2 + 14, y + 12, &sp.name, Font::Title, BRIGHT);
        let mut ty = y + 46;
        if sp.cost > 0 {
            let afford = (mag.cur / i32::from(sp.cost)).clamp(0, 7);
            c.text(
                x2 + 14,
                ty,
                &format!(
                    "Power 1..7 costs {}..{} magic; {} can cast it up to power {} now.",
                    sp.cost,
                    7 * i32::from(sp.cost),
                    sel_name(m),
                    afford
                ),
                Font::Small,
                LABEL,
            );
            ty += 22;
        }
        prose(c, x2 + 14, ty, w2 - 28, y + h - 8, &sp.body);
    }
}

#[allow(clippy::needless_range_loop)]
#[allow(clippy::too_many_arguments)]
fn conditions(c: &mut dyn Canvas, m: &Model, hits: &mut Hits, x: i32, y: i32, w: i32, h: i32) {
    let sn = &m.snap;
    let lw = 500;
    panel(c, x, y, lw, h);
    heading(c, x + 12, y + 10, "CONDITIONS");
    c.text_r(
        x + lw - 12,
        y + 12,
        "lit: active, with its strength",
        Font::Small,
        DIM,
    );
    let cw = (lw - 24 - 8) / 3;
    for n in 1..=30usize {
        let i = (n - 1) as i32;
        let cx = x + 12 + (i % 3) * (cw + 4);
        let cy = y + 38 + (i / 3) * 34;
        let cd = sn.cond[n];
        let vital = n <= 4;
        let active = !vital && cd.cur > 0;
        let good = matches!(n, 25 | 26 | 28 | 29);
        let (bg, edge, fg) = if active && good {
            (BLUE_BG, BLUE, BRIGHT)
        } else if active {
            (ORANGE_BG, ORANGE, BRIGHT)
        } else if vital {
            (WELL, LINE, TEXT)
        } else {
            (WELL, [0x3a, 0x30, 0x24], DIM)
        };
        c.boxed(cx, cy, cw, 30, bg, edge);
        c.text(
            cx + 8,
            cy + 7,
            Names::get(&m.names.conds, n),
            Font::Small,
            fg,
        );
        if vital || active {
            c.text_r(cx + cw - 8, cy + 7, &cd.cur.to_string(), Font::Bold, fg);
        }
        // Hover help (2.113): the vitals as on the other tabs, the rest what the condition does.
        let tip = if vital {
            Tip::Vital(m.sel, n as u8)
        } else {
            Tip::Cond(n as u8)
        };
        hits.tip(cx, cy, cw, 30, tip);
    }
    // The spells running on the whole party: the game shows them only as icons.
    let ey = y + 38 + 10 * 34 + 8;
    c.rect(x + 12, ey, lw - 24, 1, LINE);
    heading(c, x + 12, ey + 8, "PARTY EFFECTS");
    c.text_r(
        x + lw - 12,
        ey + 10,
        "temporary, whole party: what is left",
        Font::Small,
        DIM,
    );
    let running = grim_mod_info::temp::running(sn);
    if running.is_empty() {
        c.text(x + 12, ey + 36, "None running.", Font::Small, DIM);
    }
    // 22 effects fit in 3 columns of 8 rows.
    let step = ((y + h - 6 - (ey + 34)) / 8).min(24);
    for (i, (n, v)) in running.iter().enumerate() {
        let i = i as i32;
        let cx = x + 12 + (i % 3) * (cw + 4);
        let cy = ey + 34 + (i / 3) * step;
        c.boxed(cx, cy, cw, step - 2, BLUE_BG, BLUE);
        let ty = cy + (step - 2 - c.line_h(Font::Small)) / 2;
        let name = grim_mod_info::temp::EFFECTS[*n].name;
        c.text(cx + 8, ty, name, Font::Small, BRIGHT);
        c.text_r(cx + cw - 8, ty, &v.to_string(), Font::Small, BRIGHT);
        hits.tip(cx, cy, cw, step - 2, Tip::Effect(*n as u8));
    }
    let x2 = x + lw + 12;
    let w2 = x + w - x2;
    panel(c, x2, y, w2, h);
    heading(c, x2 + 12, y + 10, "RESISTANCES");
    c.text_r(x2 + w2 - 12, y + 12, "temp, raised by", Font::Small, DIM);
    let mut ry = y + 38;
    for n in 1..=16usize {
        let v = sn.resist[n];
        c.text(
            x2 + 12,
            ry,
            Names::get(&m.names.resists, n),
            Font::Body,
            TEXT,
        );
        let col = match grim_mod_info::temp::resist_temp(n, sn) {
            0 => BRIGHT,
            1 => BLUE,
            _ => ORANGE,
        };
        c.text_r(x2 + 132, ry, &v.to_string(), Font::Bold, col);
        c.gauge(x2 + 142, ry + 6, w2 - 290, 7, v * 100 / 240, BLUE);
        let by = match n {
            4..=6 => "x Meditation",
            7 => "x Astral Vision",
            8 => "x Mephistics",
            _ => "",
        };
        // A temporary part takes the skill's place here; the hover help has both.
        let [_, _, magic, pc] = sn.resist_parts[n];
        let mut note = String::new();
        if pc != 0 && pc != 100 {
            note += &format!(" x{pc}%");
        }
        if magic != 0 {
            note += &format!(" +{magic}");
        }
        if note.is_empty() {
            c.text_r(x2 + w2 - 12, ry, by, Font::Small, DIM);
        } else {
            c.text_r(x2 + w2 - 12, ry, &format!("temp{note}"), Font::Small, col);
        }
        hits.tip(x2 + 8, ry - 7, w2 - 16, 30, Tip::Resist(n as u8));
        ry += 32;
    }
}

#[allow(clippy::too_many_arguments)]
fn party(c: &mut dyn Canvas, m: &Model, hits: &mut Hits, x: i32, y: i32, w: i32, h: i32) {
    panel(c, x, y, w, h);
    heading(c, x + 12, y + 10, "WORN BY THE PARTY");
    c.text(
        x + 220,
        y + 12,
        "Click a cell to open that character's Equipment tab.",
        Font::Small,
        DIM,
    );
    let order: [u8; 10] = [1, 3, 2, 4, 5, 9, 6, 7, 8, 10];
    let name_w = 100;
    let tail = 110;
    let cw = (w - 24 - name_w - tail) / 10;
    let hy = y + 40;
    for (i, p) in order.iter().enumerate() {
        let label = Names::get(&m.names.places, usize::from(*p)).to_ascii_uppercase();
        c.text(
            x + 12 + name_w + i as i32 * cw,
            hy,
            &label,
            Font::Small,
            LABEL,
        );
    }
    c.text(x + w - 12 - tail + 8, hy, "TAC", Font::Small, LABEL);
    c.text(x + w - 12 - 50, hy, "LOAD", Font::Small, LABEL);
    let rh = ((h - 70) / m.rows.len().max(1) as i32).min(58);
    for (r, row) in m.rows.iter().enumerate() {
        let ry = hy + 22 + r as i32 * rh;
        c.rect(x + 12, ry - 4, w - 24, 1, LINE);
        c.text(x + 12, ry + 4, &row.name, Font::Bold, BRIGHT);
        for (i, p) in order.iter().enumerate() {
            let cx = x + 12 + name_w + i as i32 * cw;
            let name = row.worn.get(usize::from(*p)).cloned().unwrap_or_default();
            let (txt, col) = if name.is_empty() && *p == 7 && row.two_handed {
                ("(both hands)".to_string(), ORANGE)
            } else if name.is_empty() {
                ("-".to_string(), FAINT)
            } else {
                (name, TEXT)
            };
            let lines = cell_lines(&txt, |s| c.text_w(s, Font::Small) <= cw - 6);
            for (k, l) in lines.iter().take(2).enumerate() {
                c.text(cx, ry + 4 + k as i32 * 15, l, Font::Small, col);
            }
            hits.add(cx - 2, ry - 3, cw, rh - 2, Hit::Worn(row.ch, *p));
        }
        c.text(
            x + w - 12 - tail + 8,
            ry + 4,
            &tac_text(0, row.tac, row.plate),
            Font::Body,
            if row.plate > 0 { BLUE } else { TEXT },
        );
        c.text(
            x + w - 12 - 50,
            ry + 4,
            &format!("{} %", row.load_pct),
            Font::Body,
            if row.load_pct > 100 { ORANGE } else { TEXT },
        );
    }
}

/// One line about an item's crafts: what it takes and the levels it holds.
pub fn craft_line(t: &Thing) -> String {
    if !t.identified {
        return "Not identified.".into();
    }
    let mut takes = Vec::new();
    for (k, name) in CRAFTS.iter().take(4) {
        if t.accepts >> (k - 1) & 1 != 0 {
            takes.push(*name);
        }
    }
    let has = levels_line(t);
    let a = if takes.is_empty() {
        "Takes no craft".to_string()
    } else {
        format!("Takes {}", takes.join(", "))
    };
    if has.is_empty() {
        a
    } else {
        format!("{a} · now {has}")
    }
}

/// "sharpened 3, enchanted": the craft levels this copy holds.
pub fn levels_line(t: &Thing) -> String {
    let mut has = Vec::new();
    for (i, what) in ["sharpened", "forged", "poisoned"].iter().enumerate() {
        if t.levels[i] > 0 {
            has.push(format!("{what} {}", t.levels[i]));
        }
    }
    if t.enchanted {
        has.push("enchanted".into());
    }
    has.join(", ")
}

#[allow(clippy::too_many_arguments)]
fn workshop(
    c: &mut dyn Canvas,
    m: &Model,
    s: &State,
    hits: &mut Hits,
    x: i32,
    y: i32,
    _w: i32,
    h: i32,
) {
    let lw = 410;
    panel(c, x, y, lw, h);
    c.text(x + 12, y + 8, &sel_name(m), Font::Title, BRIGHT);
    let vit = m.snap.cond[3];
    let mag = m.snap.cond[4];
    c.text_r(
        x + lw - 12,
        y + 14,
        &format!(
            "VIT {} / {}   MAG {} / {}",
            vit.cur, vit.max, mag.cur, mag.max
        ),
        Font::Small,
        DIM,
    );
    let here = match m.shop.station {
        0 => "No workbench here: only MERGE.".to_string(),
        st => format!("At {}.", station_name(st)),
    };
    c.text(x + 12, y + 42, &here, Font::Body, TEXT);
    let mut ry = y + 66;
    for (k, label) in CRAFTS {
        let cs = craft_state(m, k);
        let armed = s.craft == Some(k);
        let bw = 96;
        let (fill, edge, fg) = if armed {
            (BLUE_BG, BLUE, BRIGHT)
        } else if cs.live {
            ([0x3a, 0x30, 0x24], SPI, BRIGHT)
        } else {
            (DEAD, LINE, FAINT)
        };
        c.boxed(x + 12, ry, bw, 30, fill, edge);
        c.text_c(x + 12 + bw / 2, ry + 7, label, Font::Head, fg);
        hits.add(x + 12, ry, bw, 30, Hit::Craft(k));
        let tx = x + 12 + bw + 10;
        c.text(
            tx,
            ry,
            &cs.needs,
            Font::Small,
            if cs.live { TEXT } else { DIM },
        );
        let state = if armed {
            match k {
                5 if s.held.is_some() => "Now click the item to merge it with.".to_string(),
                5 => "Click the first item, then the second.".to_string(),
                _ => "Click an item to work on it.".to_string(),
            }
        } else {
            cs.why.clone()
        };
        c.text(
            tx,
            ry + 16,
            &state,
            Font::Small,
            if armed { BLUE } else { FAINT },
        );
        ry += 42;
    }
    // The item under the pointer (or being merged).
    let shown = match (s.held, s.hover) {
        (Some(Src::Cell(i)), _) | (None, Some(Hit::Cell(i))) => m.store.get(i).cloned().flatten(),
        _ => None,
    };
    let iy = ry + 4;
    c.rect(x + 12, iy, lw - 24, 1, LINE);
    heading(c, x + 12, iy + 8, "ITEM");
    let bottom_y = y + h - 48;
    if let Some(t) = shown {
        c.text(x + 12, iy + 30, &t.name, Font::Bold, BRIGHT);
        let mut ly = iy + 48;
        c.text(x + 12, ly, &craft_line(&t), Font::Small, TEXT);
        ly += 18;
        if !t.recipes.is_empty() {
            c.text(x + 12, ly, "Merges:", Font::Small, LABEL);
            ly += 16;
        }
        for r in &t.recipes {
            if ly + 14 > bottom_y {
                break;
            }
            let sk = usize::from(r.skill);
            let (need, able) = if r.skill == 0 || r.need == 0 {
                ("no skill needed".to_string(), true)
            } else {
                (
                    format!("{} {}", Names::get(&m.names.skills, sk), r.need),
                    m.snap
                        .skills
                        .get(sk)
                        .is_some_and(|v| v.value >= i32::from(r.need)),
                )
            };
            let mut l = format!("+ {}", r.partner_name);
            while c.text_w(&l, Font::Small) > lw - 190 && l.chars().count() > 4 {
                l.pop();
            }
            c.text(x + 20, ly, &l, Font::Small, if able { TEXT } else { FAINT });
            c.text_r(
                x + lw - 12,
                ly,
                &need,
                Font::Small,
                if able { DIM } else { FAINT },
            );
            ly += 16;
        }
    } else {
        c.text(
            x + 12,
            iy + 30,
            "Point at an item to see its crafts and merges.",
            Font::Small,
            DIM,
        );
    }
    // The game's own workshop, for anything not here (its assay and recipe lists).
    let bw = lw - 24;
    c.boxed(x + 12, y + h - 40, bw, 28, [0x2e, 0x27, 0x1e], LINE);
    c.text_c(
        x + 12 + bw / 2,
        y + h - 34,
        "THE GAME'S INVENTORY WORKSHOP",
        Font::Small,
        TEXT,
    );
    hits.add(x + 12, y + h - 40, bw, 28, Hit::OpenWorkshop);

    let hint = match s.crafting() {
        Some(k @ 1..=4) => format!(
            "Grey: it takes no {}. Esc or right-click: stop.",
            CRAFTS[usize::from(k - 1)].1
        ),
        Some(_) => "Gold: it merges with the first item. Esc or right-click: stop.".into(),
        None => "Pick a craft on the left, then click an item.".into(),
    };
    grid(
        c,
        m,
        s,
        hits,
        x + lw + 12,
        y,
        h,
        [
            &hint,
            "Without a craft, items move as on the Equipment tab.",
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A canvas that records text and uses 7 px per character.
    #[derive(Default)]
    struct Rec {
        texts: Vec<(i32, i32, String)>,
        rects: usize,
    }

    impl Canvas for Rec {
        fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, _: Rgb) {
            assert!(w >= 0 && h >= 0, "negative size at {x},{y}");
            self.rects += 1;
        }
        fn text(&mut self, x: i32, y: i32, s: &str, _: Font, _: Rgb) {
            self.texts.push((x, y, s.to_string()));
        }
        fn text_w(&self, s: &str, _: Font) -> i32 {
            7 * s.chars().count() as i32
        }
        fn line_h(&self, _: Font) -> i32 {
            14
        }
    }

    fn thing(id: u16, name: &str, place: u8) -> Thing {
        Thing {
            id,
            name: name.into(),
            place,
            wearable: true,
            identified: true,
            ..Thing::default()
        }
    }

    fn model() -> Model {
        let mut m = Model {
            members: (0..4)
                .map(|ch| Member {
                    ch,
                    name: format!("M{ch}"),
                    line: "Human Warrior · 1".into(),
                    vitals: [(5, 10); 4],
                })
                .collect(),
            sel: 0,
            worn: vec![None; 11],
            store: vec![None; 100],
            ..Model::default()
        };
        m.worn[6] = Some(thing(1, "Short Sword", 6));
        m.store[3] = Some(thing(2, "Long Sword", 6));
        m.store[7] = Some(thing(3, "Torch", 0));
        m.rows = vec![Row {
            ch: 0,
            name: "M0".into(),
            worn: vec![String::new(); 11],
            ..Row::default()
        }];
        m
    }

    #[test]
    fn every_tab_paints_inside_the_screen() {
        let m = model();
        for (t, _) in TABS {
            let mut c = Rec::default();
            let s = State {
                tab: t,
                ..State::default()
            };
            let hits = paint(&mut c, &m, &s);
            assert!(c.rects > 10);
            for (x, y, txt) in &c.texts {
                assert!(
                    *x >= 0 && *x < W && *y >= 0 && *y < H,
                    "{t:?}: {txt} at {x},{y}"
                );
            }
            assert_eq!(hits.at(W - 30, 20), Some(Hit::Close));
        }
    }

    #[test]
    fn mark_buttons_and_keys() {
        let m = model();
        let mut s = State::default();
        for wide in [false, true] {
            s.wide = wide;
            let h = hits_for(&m, &s);
            for (k, _, _) in MARKS {
                let (x, y) = centre(&h, Hit::Mark(k));
                assert_eq!(h.at(x, y), Some(Hit::Mark(k)), "wide {wide}");
            }
        }
        let cell = m.store.iter().position(|t| t.is_some()).expect("an item");
        // The button arms, a click on an item marks it; arming JUNK lets go of an armed LOOK.
        s.arm = Some(ItemAct::Look);
        s.left_down(Some(Hit::Mark(Mark::Junk)));
        assert_eq!(s.left_up(&m, Some(Hit::Mark(Mark::Junk))), None);
        assert_eq!((s.arming(), s.marking()), (None, Some(Mark::Junk)));
        s.left_down(Some(Hit::Cell(cell)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(cell))),
            Some(Action::Mark {
                mark: Mark::Junk,
                src: Src::Cell(cell)
            })
        );
        assert_eq!(s.marking(), None);
        // L over an item: at once; with nothing pointed at it arms, Esc lets go.
        s.hover = Some(Hit::Cell(cell));
        assert_eq!(
            s.key(&m, 0x4C, false),
            Some(Action::Mark {
                mark: Mark::Lock,
                src: Src::Cell(cell)
            })
        );
        s.hover = None;
        assert_eq!(s.key(&m, 0x4A, false), None);
        assert_eq!(s.marking(), Some(Mark::Junk));
        assert_eq!(s.key(&m, 0x1B, false), None);
        assert_eq!(s.marking(), None);
        // The search box has the keys.
        s.typing = true;
        s.hover = Some(Hit::Cell(cell));
        assert_eq!(s.key(&m, 0x4A, false), None);
        assert_eq!(s.marking(), None);
    }

    #[test]
    fn item_buttons_arm_and_act() {
        let m = model();
        let mut s = State::default();
        for wide in [false, true] {
            s.wide = wide;
            let h = hits_for(&m, &s);
            for (a, _) in ITEM_ACTS {
                let (x, y) = centre(&h, Hit::Act(a));
                assert_eq!(h.at(x, y), Some(Hit::Act(a)), "wide {wide}");
            }
        }
        let cell = m.store.iter().position(|t| t.is_some()).expect("an item");
        let empty = m.store.iter().position(|t| t.is_none()).expect("a gap");
        // Armed, then a click on an item: the action, and the button lets go.
        s.left_down(Some(Hit::Act(ItemAct::Assay)));
        assert_eq!(s.left_up(&m, Some(Hit::Act(ItemAct::Assay))), None);
        assert_eq!(s.arming(), Some(ItemAct::Assay));
        s.left_down(Some(Hit::Cell(cell)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(cell))),
            Some(Action::Item {
                act: ItemAct::Assay,
                src: Src::Cell(cell)
            })
        );
        assert_eq!(s.arming(), None);
        // An empty cell does nothing; right-click and Esc let go; a second click on the button too.
        s.arm = Some(ItemAct::Look);
        s.left_down(Some(Hit::Cell(empty)));
        assert_eq!(s.left_up(&m, Some(Hit::Cell(empty))), None);
        s.arm = Some(ItemAct::Look);
        assert_eq!(s.right(&m, Some(Hit::Cell(cell))), None);
        assert_eq!(s.arm, None);
        s.arm = Some(ItemAct::Look);
        assert_eq!(s.key(&m, 0x1B, false), None);
        assert_eq!(s.arm, None);
        s.left_down(Some(Hit::Act(ItemAct::Use)));
        s.left_up(&m, Some(Hit::Act(ItemAct::Use)));
        s.left_down(Some(Hit::Act(ItemAct::Use)));
        s.left_up(&m, Some(Hit::Act(ItemAct::Use)));
        assert_eq!(s.arm, None);
        // An item carried, then a button: at once.
        s.left_down(Some(Hit::Cell(cell)));
        s.left_up(&m, Some(Hit::Cell(cell)));
        s.left_down(Some(Hit::Act(ItemAct::Drop)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Act(ItemAct::Drop))),
            Some(Action::Item {
                act: ItemAct::Drop,
                src: Src::Cell(cell)
            })
        );
        assert_eq!(s.held, None);
        // Right-click without an armed button is still the quick move.
        assert!(matches!(
            s.right(&m, Some(Hit::Cell(cell))),
            Some(Action::PutOn { .. }) | None
        ));
    }

    #[test]
    fn assay_all_button_dead_or_live() {
        let mut m = model();
        let mut s = State::default();
        for wide in [false, true] {
            s.wide = wide;
            let h = hits_for(&m, &s);
            let (x, y) = centre(&h, Hit::AssayAll);
            assert_eq!(h.at(x, y), Some(Hit::AssayAll), "wide {wide}");
            // In the item buttons' row, after TAKE, and inside the left panel (x + 12 .. x + 398).
            let take =
                h.0.iter()
                    .find(|r| r.4 == Hit::Act(ItemAct::Take))
                    .expect("TAKE");
            let all =
                h.0.iter()
                    .find(|r| r.4 == Hit::AssayAll)
                    .expect("ASSAY ALL");
            assert_eq!(take.1, all.1);
            assert!(all.0 > take.0 + take.2);
            let look =
                h.0.iter()
                    .find(|r| r.4 == Hit::Act(ItemAct::Look))
                    .expect("LOOK");
            assert!(all.0 + all.2 <= look.0 + 410 - 24, "wide {wide}");
        }
        // Dead: nothing unidentified; the click says so and does nothing.
        m.unknown = 0;
        s.left_down(Some(Hit::AssayAll));
        assert_eq!(s.left_up(&m, Some(Hit::AssayAll)), None);
        assert_eq!(s.message, "Nothing in the party is unidentified.");
        // Live: the action, and an armed button lets go.
        m.unknown = 3;
        s.left_down(Some(Hit::Act(ItemAct::Look)));
        s.left_up(&m, Some(Hit::Act(ItemAct::Look)));
        s.left_down(Some(Hit::AssayAll));
        assert_eq!(s.left_up(&m, Some(Hit::AssayAll)), Some(Action::AssayAll));
        assert_eq!(s.arming(), None);
    }

    fn hits_for(m: &Model, s: &State) -> Hits {
        let mut c = Rec::default();
        paint(&mut c, m, s)
    }

    #[test]
    fn temporary_values_stand_apart() {
        let mut m = model();
        m.snap.effects = [5; 22];
        m.snap.effects[16] = 84;
        m.snap.armour[0] = 37;
        m.snap.attr_base[3] = 40;
        m.snap.attr_parts[3] = [0, 150, 0];
        m.snap.attr_cur[3] = 60;
        m.snap.resist_parts[9] = [20, 0, 28, 0];
        let shown = |tab, want: &str| {
            let mut c = Rec::default();
            let s = State {
                tab,
                ..State::default()
            };
            let h = paint(&mut c, &m, &s);
            assert!(c.texts.iter().any(|t| t.2 == want), "{tab:?}: {want}");
            h
        };
        shown(Tab::Equipment, "37+84");
        shown(Tab::Stats, "+20");
        shown(Tab::Conditions, "temp +28");
        // All 22 at once: each has its help and stays inside the panel.
        let h = shown(Tab::Conditions, "Armorplate");
        for n in 0..22 {
            let r = h.1.iter().find(|r| r.4 == Tip::Effect(n)).expect("tip");
            assert!(r.3 >= 14 && r.1 + r.3 <= BODY_Y + BODY_H, "{n}: {r:?}");
            assert_eq!(h.tip_at(r.0 + r.2 / 2, r.1 + r.3 / 2), Some(Tip::Effect(n)));
        }
    }

    #[test]
    fn every_stat_has_help_under_its_centre() {
        let mut m = model();
        m.snap.pools[0] = 2;
        let tips = |h: &Hits| h.1.iter().map(|r| r.4).collect::<Vec<_>>();
        let found = |h: &Hits, t: Tip| {
            let r = h.1.iter().find(|r| r.4 == t).expect("tip");
            let (x, y) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            assert_eq!(h.tip_at(x, y), Some(t), "{t:?} at {x},{y}");
            (x, y)
        };
        for wide in [false, true] {
            for tab in [Tab::Equipment, Tab::Stats, Tab::Conditions] {
                let s = State {
                    tab,
                    wide,
                    ..State::default()
                };
                let h = paint(&mut Rec::default(), &m, &s);
                let mut want: Vec<Tip> = (1..5).map(|n| Tip::Vital(0, n)).collect();
                if tab == Tab::Equipment {
                    want.extend((0..6).map(Tip::Armour));
                    want.push(Tip::Load);
                    // The grid buttons (2.114).
                    want.extend((0..3).map(Tip::Grid));
                } else if tab == Tab::Conditions {
                    // 2.113: every condition cell and every resistance row.
                    want.extend((5..31).map(Tip::Cond));
                    want.extend((1..17).map(Tip::Resist));
                } else {
                    want.extend((0..11).map(Tip::Attr));
                    want.push(Tip::Spend);
                    want.push(help::field("Killed %").expect("field"));
                    want.push(help::field("Life / Age").expect("field"));
                }
                if !wide {
                    // The strip's HP gauges; a click there still selects.
                    for mb in &m.members {
                        let (x, y) = found(&h, Tip::Vital(mb.ch, 1));
                        assert_eq!(h.at(x, y), Some(Hit::Member(mb.ch)));
                    }
                }
                for t in want {
                    found(&h, t);
                }
                assert!(!tips(&h).contains(&Tip::Field(0)), "no help on Name");
            }
        }
        // The left bar's cards: every bar of every member, and a click on one still selects that member.
        let h = paint_left(&mut Rec::default(), &m, &State::default(), 405, 768);
        for mb in &m.members {
            for n in 1..5 {
                let (x, y) = found(&h, Tip::Vital(mb.ch, n));
                assert_eq!(h.at(x, y), Some(Hit::Member(mb.ch)));
            }
        }
        assert_eq!(h.tip_at(1, 1), None);
    }

    fn centre(h: &Hits, want: Hit) -> (i32, i32) {
        let r = h.0.iter().find(|r| r.4 == want).expect("hit");
        (r.0 + r.2 / 2, r.1 + r.3 / 2)
    }

    #[test]
    fn click_then_click_puts_on() {
        let m = model();
        let mut s = State::default();
        let h = hits_for(&m, &s);
        let (cx, cy) = centre(&h, Hit::Cell(3));
        let (px, py) = centre(&h, Hit::Place(6));
        s.left_down(h.at(cx, cy));
        assert_eq!(s.left_up(&m, h.at(cx, cy)), None);
        assert_eq!(s.held, Some(Src::Cell(3)));
        s.left_down(h.at(px, py));
        assert_eq!(s.left_up(&m, h.at(px, py)), Some(Action::PutOn { slot: 3 }));
        assert_eq!(s.held, None);
    }

    #[test]
    fn drag_moves_and_takes_off() {
        let m = model();
        let mut s = State::default();
        s.left_down(Some(Hit::Cell(3)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Place(6))),
            Some(Action::PutOn { slot: 3 })
        );
        s.left_down(Some(Hit::Cell(7)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(50))),
            Some(Action::Swap(7, 50))
        );
        s.left_down(Some(Hit::Place(6)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(9))),
            Some(Action::TakeOff {
                place: 6,
                to: Some(9)
            })
        );
        // From an empty cell or place: nothing.
        s.left_down(Some(Hit::Cell(1)));
        assert_eq!(s.left_up(&m, Some(Hit::Place(6))), None);
        s.left_down(Some(Hit::Place(1)));
        assert_eq!(s.left_up(&m, Some(Hit::Cell(2))), None);
        // Released off any target: nothing held.
        s.left_down(Some(Hit::Cell(3)));
        assert_eq!(s.left_up(&m, Some(Hit::Tab(Tab::Stats))), None);
        assert_eq!(s.held, None);
        assert_eq!(s.tab, Tab::Equipment);
    }

    #[test]
    fn right_click_and_keys() {
        let m = model();
        let mut s = State::default();
        assert_eq!(
            s.right(&m, Some(Hit::Cell(3))),
            Some(Action::PutOn { slot: 3 })
        );
        assert_eq!(
            s.right(&m, Some(Hit::Cell(7))),
            None,
            "a torch can't be worn"
        );
        assert_eq!(
            s.right(&m, Some(Hit::Place(6))),
            Some(Action::TakeOff { place: 6, to: None })
        );
        s.held = Some(Src::Cell(3));
        assert_eq!(s.right(&m, Some(Hit::Place(6))), None, "lets go first");
        assert_eq!(s.held, None);
        s.held = Some(Src::Cell(3));
        assert_eq!(s.key(&m, 0x1B, false), None);
        assert_eq!(s.key(&m, 0x1B, false), Some(Action::Close));
        s.key(&m, 0x09, false);
        assert_eq!(s.tab, Tab::Stats);
        s.key(&m, 0x09, true);
        s.key(&m, 0x09, true);
        assert_eq!(s.tab, Tab::Workshop);
        assert_eq!(s.key(&m, 0x32, false), Some(Action::Select(1)));
        assert_eq!(s.key(&m, 0x31, false), None, "already selected");
        assert_eq!(s.key(&m, 0x38, false), None, "no eighth member");
    }

    #[test]
    fn sort_swaps_sort() {
        let mut store: Vec<Option<Thing>> = vec![None; 10];
        let mk = |id, name: &str, kind| {
            Some(Thing {
                id,
                name: name.into(),
                kind,
                cat: tabs::category_of(kind, 0, 0, false),
                ..Thing::default()
            })
        };
        store[1] = mk(1, "Torch", 0);
        store[2] = Some(Thing {
            id: 5,
            name: "Hunting Shirt".into(),
            place: 3,
            cat: Category::Armour,
            ..Thing::default()
        });
        store[4] = mk(2, "Shirt", 1);
        store[5] = mk(3, "Axe", 2);
        store[9] = mk(4, "Bow", 4);
        let mut s = store.clone();
        for (a, b) in sort_swaps(&store) {
            s.swap(a, b);
        }
        let ids: Vec<u16> = s.iter().map(|t| t.as_ref().map_or(0, |t| t.id)).collect();
        // Weapons (the axe), armour (clothes before armour by kind), the rest (torch, then the missile).
        assert_eq!(ids, vec![3, 5, 2, 1, 4, 0, 0, 0, 0, 0]);
        assert!(sort_swaps(&s).is_empty(), "sorted stays put");
    }

    #[test]
    fn category_tab_gathers_and_drops_on_real_slots() {
        let mut m = model();
        m.store = vec![None; 100];
        let pot = |id, name: &str| Thing {
            id,
            name: name.into(),
            cat: Category::Potions,
            ..Thing::default()
        };
        m.store[0] = Some(thing(1, "Axe", 6));
        m.store[40] = Some(pot(2, "Cure"));
        m.store[70] = Some(pot(3, "Heal"));
        let mut s = State {
            held: Some(Src::Cell(70)),
            ..Default::default()
        };
        let h = hits_for(&m, &s);
        let (x, y) = centre(&h, Hit::View(View::Only(Category::Potions)));
        s.left_down(h.at(x, y));
        s.left_up(&m, h.at(x, y));
        assert_eq!(s.view, View::Only(Category::Potions));
        assert_eq!(
            s.held,
            Some(Src::Cell(70)),
            "a tab click keeps the carried item"
        );
        s.held = None;
        // The first cells show the potions; the third the first empty slot (1); the axe isn't shown.
        let h = hits_for(&m, &s);
        let cell = |k: i32| {
            let (x0, y0) = centre(&h, Hit::Cell(40));
            (x0 + k * (GRID_CELL + GRID_GAP), y0)
        };
        assert_eq!(h.at(cell(0).0, cell(0).1), Some(Hit::Cell(40)));
        assert_eq!(h.at(cell(1).0, cell(1).1), Some(Hit::Cell(70)));
        assert_eq!(h.at(cell(2).0, cell(2).1), Some(Hit::Cell(1)));
        assert!(
            !h.0.iter().any(|r| r.4 == Hit::Cell(0)),
            "the axe is in another tab"
        );
        // Dragging the second potion onto the third cell moves it to the real empty slot 1.
        s.left_down(Some(Hit::Cell(70)));
        assert_eq!(
            s.left_up(&m, h.at(cell(2).0, cell(2).1)),
            Some(Action::Swap(70, 1))
        );
    }

    #[test]
    fn spells_tab_picks_school_and_spell() {
        let mut m = model();
        m.schools = (0..13).map(|i| format!("S{i}")).collect();
        let sp = |id, school| Spell {
            id,
            name: format!("Spell {id}"),
            school,
            cost: 3,
            when: "both",
            title: String::new(),
            body: "Text.\n!Accent line.\n- A note.".into(),
        };
        m.spells = vec![sp(10, 4), sp(11, 2), sp(12, 4)];
        let mut s = State::on(Tab::Spells);
        assert_eq!(s.shown_school(&m), 2);
        assert_eq!(s.shown_spell(&m).map(|x| x.id), Some(11));
        let h = hits_for(&m, &s);
        let (x, y) = centre(&h, Hit::School(4));
        s.left_down(h.at(x, y));
        s.left_up(&m, h.at(x, y));
        assert_eq!(s.shown_spell(&m).map(|x| x.id), Some(10));
        let h = hits_for(&m, &s);
        let (x, y) = centre(&h, Hit::Spell(12));
        s.left_down(h.at(x, y));
        s.left_up(&m, h.at(x, y));
        assert_eq!(s.shown_spell(&m).map(|x| x.id), Some(12));
        // A new character starts at its first school again.
        s.key(&m, 0x32, false);
        assert_eq!(s.school, 0);
    }

    #[test]
    fn split_button_and_key() {
        // PLAN 2.114: SPLIT then a stack; SPLIT while carrying; the split-stack key + click; disarming.
        let m = model();
        let mut s = State::default();
        let h = hits_for(&m, &s);
        let (bx, by) = centre(&h, Hit::Split);
        assert_eq!(h.tip_at(bx, by), Some(Tip::Grid(2)));
        let click = |s: &mut State, hit: Hit| {
            s.left_down(Some(hit));
            s.left_up(&m, Some(hit))
        };
        assert_eq!(click(&mut s, Hit::Split), None);
        assert!(s.splitting());
        // An empty cell disarms, nothing happens.
        assert_eq!(click(&mut s, Hit::Cell(50)), None);
        assert!(!s.splitting());
        click(&mut s, Hit::Split);
        assert_eq!(click(&mut s, Hit::Cell(7)), Some(Action::Split(7)));
        assert!(!s.splitting() && s.held.is_none());
        // Right-click and Esc disarm without closing.
        click(&mut s, Hit::Split);
        assert_eq!(s.right(&m, Some(Hit::Cell(7))), None);
        assert!(!s.splitting());
        click(&mut s, Hit::Split);
        assert_eq!(s.key(&m, 0x1B, false), None);
        assert!(!s.splitting());
        // Arming JUNK clears SPLIT, and SPLIT clears JUNK.
        click(&mut s, Hit::Split);
        click(&mut s, Hit::Mark(Mark::Junk));
        assert!(!s.splitting() && s.marking().is_some());
        click(&mut s, Hit::Split);
        assert!(s.splitting() && s.marking().is_none());
        click(&mut s, Hit::Split);
        // SPLIT with a stack carried splits that one.
        click(&mut s, Hit::Cell(3));
        assert_eq!(s.held, Some(Src::Cell(3)));
        assert_eq!(click(&mut s, Hit::Split), Some(Action::Split(3)));
        assert_eq!(s.held, None);
        // The key + click splits; not on an empty cell, not with an item carried or a mark armed.
        s.split_key = true;
        assert_eq!(click(&mut s, Hit::Cell(7)), Some(Action::Split(7)));
        assert_eq!(click(&mut s, Hit::Cell(50)), None);
        s.held = Some(Src::Cell(3));
        assert_eq!(click(&mut s, Hit::Cell(7)), Some(Action::Swap(3, 7)));
        s.mark = Some(Mark::Lock);
        assert!(matches!(
            click(&mut s, Hit::Cell(7)),
            Some(Action::Mark { .. })
        ));
        s.split_key = false;
        // Not on the Stats tab (no grid).
        let mut st = State::on(Tab::Stats);
        st.split = true;
        assert!(!st.splitting());
    }

    #[test]
    fn split_part_carried() {
        let m = model();
        let click = |s: &mut State, hit: Hit| {
            s.left_down(Some(hit));
            s.left_up(&m, Some(hit))
        };
        let carrying = || State {
            held: Some(Src::Cell(9)),
            parted: Some((7, 9)),
            ..State::default()
        };
        let mut s = carrying();
        assert!(s.carrying_part());
        // + / - and the keypad's.
        for (vk, more) in [(0xBB, true), (0x6B, true), (0xBD, false), (0x6D, false)] {
            assert_eq!(s.key(&m, vk, false), Some(Action::SplitMore(more)));
        }
        // SPLIT again while carrying the part: nothing.
        assert_eq!(click(&mut s, Hit::Split), None);
        assert_eq!(s.held, Some(Src::Cell(9)));
        // Right-click and Esc put it back.
        assert_eq!(s.right(&m, None), Some(Action::Unsplit));
        assert!(s.held.is_none() && s.parted.is_none());
        let mut s = carrying();
        assert_eq!(s.key(&m, 0x1B, false), Some(Action::Unsplit));
        // Dropped on its stack or another cell: a move the screen turns into a join where it can.
        let mut s = carrying();
        assert_eq!(click(&mut s, Hit::Cell(7)), Some(Action::Swap(9, 7)));
        // Its own cell: put down there, nothing to do.
        let mut s = carrying();
        assert_eq!(click(&mut s, Hit::Cell(9)), None);
        assert!(!s.carrying_part());
        // + / - mean nothing with an ordinary item carried.
        let mut s = State {
            held: Some(Src::Cell(3)),
            ..State::default()
        };
        assert_eq!(s.key(&m, 0xBB, false), None);
        assert_eq!(s.right(&m, None), None);
    }

    #[test]
    fn stats_review_and_grid_buttons() {
        let m = model();
        let h = hits_for(&m, &State::on(Tab::Stats));
        let (x, y) = centre(&h, Hit::OpenReview);
        let mut s = State::on(Tab::Stats);
        s.left_down(h.at(x, y));
        assert_eq!(s.left_up(&m, h.at(x, y)), Some(Action::OpenReview));
        let mut s = State::default();
        let h = hits_for(&m, &s);
        let (x, y) = centre(&h, Hit::Sort);
        s.left_down(h.at(x, y));
        assert_eq!(s.left_up(&m, h.at(x, y)), Some(Action::Sort));
        let (x, y) = centre(&h, Hit::AutoStack);
        s.left_down(h.at(x, y));
        assert_eq!(s.left_up(&m, h.at(x, y)), Some(Action::AutoStack));
        // An item picked up is let go (it stays in its slot) before AUTO-STACK runs.
        s.held = Some(Src::Cell(2));
        s.left_down(h.at(x, y));
        assert_eq!(s.left_up(&m, h.at(x, y)), Some(Action::AutoStack));
        assert_eq!(s.held, None);
        let (x, y) = centre(&h, Hit::View(View::Only(Category::Scrolls)));
        s.left_down(h.at(x, y));
        s.left_up(&m, h.at(x, y));
        assert_eq!(s.view, View::Only(Category::Scrolls));
    }

    #[test]
    fn wrap_fits() {
        let c = Rec::default();
        let l = wrap(&c, "one two three four five six", Font::Small, 70);
        assert!(l.iter().all(|x| x.chars().count() <= 10), "{l:?}");
        assert_eq!(l.join(" "), "one two three four five six");
    }

    #[test]
    fn cell_lines_wrap_and_cut() {
        let fits = |s: &str| s.chars().count() <= 6;
        assert_eq!(cell_lines("Long Sword", fits), vec!["Long", "Sword"]);
        assert_eq!(cell_lines("Ring of Joy", fits), vec!["Ring", "of Joy"]);
        assert_eq!(cell_lines("Caduceus", fits), vec!["Caduce"]);
        assert_eq!(cell_lines("a b c d e f g h i j k l m n o", fits).len(), 3);
    }

    fn shop_model(station: u8, flags: u32) -> Model {
        let mut m = model();
        m.shop = Shop {
            station,
            may_merge: true,
        };
        m.snap.flags = flags;
        m.names.skills = vec![String::new(); 50];
        m.names.skills[49] = "Metallurgy".into();
        m.snap.skills[49].value = 30;
        let mut sword = thing(2, "Long Sword", 6);
        sword.accepts = 0b0010;
        m.store[3] = Some(sword);
        let mut herb = thing(4, "Nightshade", 0);
        herb.recipes = vec![Recipe {
            partner: 5,
            partner_name: "Arsenic".into(),
            skill: 1,
            need: 20,
        }];
        m.store[10] = Some(herb);
        m.store[11] = Some(thing(5, "Arsenic", 0));
        m
    }

    #[test]
    fn crafts_follow_station_and_craft_bits() {
        // At no bench only MERGE; FORGE wants a forge and the craft bit (24).
        let m = shop_model(0, 1 << 24);
        assert!(!craft_state(&m, 1).live);
        assert_eq!(craft_state(&m, 1).why, "Only at a forge.");
        assert!(craft_state(&m, 5).live);
        let m = shop_model(1, 0);
        assert_eq!(craft_state(&m, 1).why, "M0 hasn't learnt it.");
        let m = shop_model(1, 1 << 24);
        let cs = craft_state(&m, 1);
        assert!(cs.live, "{cs:?}");
        assert!(cs.needs.starts_with("Metallurgy 30 of 12"));
        assert_eq!(
            craft_state(&m, 3).why,
            "Only at a hearth or an alchemy bench or cauldron."
        );
    }

    #[test]
    fn workshop_clicks_craft_and_merge() {
        let m = shop_model(1, 1 << 25);
        let mut s = State::on(Tab::Workshop);
        // A dead button arms nothing and says why.
        s.left_down(Some(Hit::Craft(1)));
        assert_eq!(s.left_up(&m, Some(Hit::Craft(1))), None);
        assert_eq!(s.craft, None);
        assert_eq!(s.message, "M0 hasn't learnt it.");
        // SHARPEN armed: a click on an item works it, a drag still moves.
        s.left_down(Some(Hit::Craft(2)));
        s.left_up(&m, Some(Hit::Craft(2)));
        assert_eq!(s.craft, Some(2));
        s.left_down(Some(Hit::Cell(3)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(3))),
            Some(Action::Craft { k: 2, slot: 3 })
        );
        s.left_down(Some(Hit::Cell(3)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(40))),
            Some(Action::Swap(3, 40))
        );
        // MERGE: first item, then the second; a drag does the same.
        s.left_down(Some(Hit::Craft(5)));
        s.left_up(&m, Some(Hit::Craft(5)));
        s.left_down(Some(Hit::Cell(10)));
        assert_eq!(s.left_up(&m, Some(Hit::Cell(10))), None);
        assert_eq!(s.held, Some(Src::Cell(10)));
        s.left_down(Some(Hit::Cell(11)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(11))),
            Some(Action::Merge(10, 11))
        );
        s.left_down(Some(Hit::Cell(11)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Cell(10))),
            Some(Action::Merge(11, 10))
        );
        assert!(combines(
            m.store[10].as_ref().unwrap(),
            m.store[11].as_ref().unwrap()
        ));
        // Esc: stop the craft first, then close.
        assert_eq!(s.key(&m, 0x1B, false), None);
        assert_eq!(s.craft, None);
        assert_eq!(s.key(&m, 0x1B, false), Some(Action::Close));
        // Painted: the buttons are where the clicks go.
        let h = hits_for(&m, &State::on(Tab::Workshop));
        let (bx, by) = centre(&h, Hit::Craft(5));
        assert_eq!(h.at(bx, by), Some(Hit::Craft(5)));
        assert!(h.0.iter().any(|r| r.4 == Hit::Cell(99)));
        assert!(h.0.iter().any(|r| r.4 == Hit::OpenWorkshop));
    }

    #[test]
    fn wide_layout_and_bars() {
        let mut m = model();
        m.store[3].as_mut().unwrap().wearers = 0b0101;
        // Wide: no strip in the picture, every tab inside it.
        for (t, _) in TABS {
            let s = State {
                tab: t,
                wide: true,
                ..State::default()
            };
            let mut c = Rec::default();
            let h = paint(&mut c, &m, &s);
            assert!(!h.0.iter().any(|r| matches!(r.4, Hit::Member(_))), "{t:?}");
        }
        // The left bar: a card per member; carrying an item, a card takes it.
        let mut s = State {
            wide: true,
            held: Some(Src::Cell(3)),
            ..State::default()
        };
        for (w, h) in [(405, 768), (170, 768)] {
            let mut c = Rec::default();
            let hits = paint_left(&mut c, &m, &s, w, h);
            for (x, y, txt) in &c.texts {
                assert!(
                    *x >= 0 && *x < w && *y >= 0 && *y < h,
                    "{txt} at {x},{y} in {w}"
                );
            }
            assert_eq!(
                hits.0
                    .iter()
                    .filter(|r| matches!(r.4, Hit::Member(_)))
                    .count(),
                4
            );
            let mut c = Rec::default();
            paint_right(&mut c, &m, &s, w, h);
        }
        assert_eq!(
            s.left_up(&m, Some(Hit::Member(2))),
            None,
            "no press: nothing"
        );
        s.left_down(Some(Hit::Member(2)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Member(2))),
            Some(Action::Give { ch: 2, slot: 3 })
        );
        // A drag from a cell onto a card.
        s.left_down(Some(Hit::Cell(7)));
        assert_eq!(
            s.left_up(&m, Some(Hit::Member(1))),
            Some(Action::Give { ch: 1, slot: 7 })
        );
        s.say("one".into());
        assert_eq!(s.log, vec!["one".to_string()]);
    }

    #[test]
    fn search_box_and_gathered_view() {
        let mut m = model();
        m.store[50] = Some(thing(4, "Long Bow", 6));
        m.store[50].as_mut().unwrap().facts.sellable = true;
        for wide in [false, true] {
            let mut s = State {
                wide,
                ..State::default()
            };
            // Click the box, type: keys go to the box, not to the roster, tabs or the close key.
            let h = hits_for(&m, &s);
            let (x, y) = centre(&h, Hit::Search);
            s.left_down(h.at(x, y));
            assert_eq!(s.left_up(&m, h.at(x, y)), None);
            assert!(s.typing);
            for vk in [0x32, 0x27, 0x25, 0x49] {
                assert_eq!(s.key(&m, vk, false), None);
            }
            assert_eq!(s.tab, Tab::Equipment);
            "lon".chars().for_each(|ch| s.typed(ch));
            assert_eq!(s.query.text, "lon");
            // The matches gather at the front, as their real slots.
            let h = hits_for(&m, &s);
            assert!(
                h.0.iter()
                    .all(|r| r.0 >= 0 && r.0 + r.2 <= W && r.1 + r.3 <= H)
            );
            let cells: Vec<Hit> =
                h.0.iter()
                    .filter(|r| matches!(r.4, Hit::Cell(_)))
                    .map(|r| r.4)
                    .collect();
            assert_eq!(cells[..3], [Hit::Cell(3), Hit::Cell(50), Hit::Cell(0)]);
            // The count.
            let mut c = Rec::default();
            paint(&mut c, &m, &s);
            assert!(c.texts.iter().any(|t| t.2 == "2 OF 3"), "{:?}", c.texts);
            // Esc clears, Esc again leaves the box, the next Esc closes.
            assert_eq!(s.key(&m, 0x1B, false), None);
            assert!(s.query.text.is_empty() && s.typing);
            assert_eq!(s.key(&m, 0x1B, false), None);
            assert!(!s.typing);
            // A filter and the search combine; a drag from the gathered view to the hand puts it on.
            s.query.text = "long".into();
            let h = hits_for(&m, &s);
            let (x, y) = centre(&h, Hit::Flag(find::Flag::Sellable));
            s.left_down(h.at(x, y));
            s.left_up(&m, h.at(x, y));
            assert!(s.query.on(find::Flag::Sellable));
            let h = hits_for(&m, &s);
            let first = h.0.iter().find(|r| matches!(r.4, Hit::Cell(_))).unwrap();
            assert_eq!(first.4, Hit::Cell(50));
            let (px, py) = centre(&h, Hit::Place(6));
            s.left_down(h.at(first.0 + 5, first.1 + 5));
            assert_eq!(
                s.left_up(&m, h.at(px, py)),
                Some(Action::PutOn { slot: 50 })
            );
            // An empty cell of the view is a real empty slot.
            let second =
                h.0.iter()
                    .filter(|r| matches!(r.4, Hit::Cell(_)))
                    .nth(1)
                    .unwrap();
            assert_eq!(second.4, Hit::Cell(0));
            assert_eq!(s.key(&m, 0x1B, false), Some(Action::Close));
        }
    }
}
