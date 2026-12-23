//! Hover help for the stats and bars of the character screen (PLAN 2.92, user s99/s100): what a value is and,
//! where it is decoded, how it is built up. The texts are info's review-screen texts (`grim_mod_info::texts`,
//! `combat::armour`) with this screen's breakdowns in front; shown in the right bar (widescreen) or the bottom
//! line (4:3) while the pointer is on the value. Sources: docs/re/combat.md (armour), character.md (fields,
//! conditions, regeneration).

use grim_mod_info::review::{FIELDS, Topic};
use grim_mod_info::snap::Snap;
use grim_mod_info::texts;

use crate::ui::Model;

/// A value on the screen with help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    /// Armour value in the snapshot's order: 0 TAC, 1 IAC, 2 NAC, 3 BAC, 4 CAC, 5 MAC.
    Armour(u8),
    /// Character `.0`'s Hitpoints, Spirit, Vitality or Magic (`.1` = condition 1..4).
    Vital(usize, u8),
    /// The LOAD bar (Max Load and Encumbrance).
    Load,
    /// Attribute 0..10 (the `@ATTRIBUTES` order: INT .. DES).
    Attr(u8),
    /// A record row: its index in info's review `FIELDS`.
    Field(u8),
    /// The TO SPEND box: BONUS and skill points, spells to scribe.
    Spend,
    /// Resistance 1..16 (the `@RESISTANCES` order) on the Conditions tab.
    Resist(u8),
    /// Condition 5..30 (the `@CONDITIONS` order) on the Conditions tab; 1..4 use `Vital`.
    Cond(u8),
    /// Party effect 0..21 (`grim_mod_info::temp::EFFECTS`) on the Conditions tab.
    Effect(u8),
    /// A button under the item grid: 0 AUTO-STACK, 1 SORT, 2 SPLIT (PLAN 2.114).
    Grid(u8),
}

/// The grid buttons' help (title, body; the body's first two lines are the 4:3 bottom line).
pub const GRID: [(&str, &str); 3] = [
    (
        "AUTO-STACK",
        "Joins every pair of the party's items that the game would stack when one is dropped on the other.\n\
         Copies must agree: the same item, both identified or both not, the same craft levels and enchantment.\n\
         - A locked item is left alone; junk joins only junk. Worn items are not touched.\n\
         - What doesn't fit (254 at most) stays in its cell.",
    ),
    (
        "SORT",
        "Orders the party's items by category tab, kind, place on the body and name.\n\
         Only the category tab shown is sorted, on every page; empty cells go last.\n\
         - A locked item keeps its cell.",
    ),
    (
        "SPLIT",
        "Click SPLIT, then a stack: half of it (rounded down) is carried, the larger half stays.\n\
         Wheel or + / - while carrying it: one more or one fewer. Right-click or Esc puts it back.\n\
         split-stack's key (Shift) + click on a stack does the same.\n\
         Put the part in an empty cell, on a character, or on its stack or a like one (they join again).\n\
         - Splits what stacks by count (arrows, darts, lead balls, berries, rations) and what game-fixes' \
         more_stacks stacks (scrolls, spellbooks, keys ...); wands and potions counted by charges only with \
         split-stack's split_charges.\n\
         - A stack of items that each hold charges (Caduceus of Life, berries): the part's top item gets a fresh \
         count, as the game gives the next item of a stack.\n\
         - Both parts keep the junk and lock marks. The part goes to an empty cell of page 1, else to the pages \
         (quest items, keys and bags stay on page 1).",
    ),
];

/// The screen's labels for armour (the snapshot's order) and the vitals 1..4.
pub const ARMOUR: [&str; 6] = ["TAC", "IAC", "NAC", "BAC", "CAC", "MAC"];
pub const VITALS: [&str; 5] = ["", "HPS", "SPI", "VIT", "MAG"];

/// info's `FIELDS` index of a record row label, if it has a text.
pub fn field(label: &str) -> Option<Tip> {
    let key = label.replace(" / ", "/");
    if key == "Name" {
        return None;
    }
    FIELDS
        .iter()
        .position(|(l, _)| *l == key)
        .map(|i| Tip::Field(i as u8))
}

/// Conditions that add to CAC (combat.md: CONDMODS word +0x54): Cursed, Petrified, Paralyzed.
const CAC_CONDS: [(usize, i32); 3] = [(16, 50), (21, 175), (22, 125)];

/// A help text: the title, the right bar's body (info's markers: `!` lines stand out, `-` lines are notes)
/// and the 4:3 bottom line's two lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Help {
    pub title: String,
    pub body: String,
    pub short: [String; 2],
}

/// `parts` joined with " + ", and a note when they don't add up to `total` (the game clamps the sums).
fn parts(total: i32, parts: &[(String, i32)], clamp: i32) -> String {
    let list: Vec<String> = parts.iter().map(|(n, v)| format!("{n} {v}")).collect();
    let sum: i32 = parts.iter().map(|p| p.1).sum();
    let mut s = list.join(" + ");
    if sum != total {
        if total.abs() == clamp {
            s += &format!(" (the game holds it to -{clamp}..{clamp})");
        } else {
            s += &format!(" (other: {})", total - sum);
        }
    }
    s
}

/// The help for `tip`. `s` is the snapshot of the character the value belongs to (for `Vital`, that member;
/// else the selected one).
pub fn text(tip: Tip, m: &Model, s: &Snap) -> Help {
    let mut pre = String::new();
    let short: [String; 2];
    let (mut title, mut body) = match tip {
        Tip::Armour(i) => {
            let i = usize::from(i);
            let a = &s.armour;
            let v = a.get(i).copied().unwrap_or(0);
            short = match i {
                0 => {
                    let p = [2, 3, 4, 1, 5].map(|k| (ARMOUR[k].to_string(), a[k]));
                    pre += &format!("!{v} = {}\n", parts(v, &p, 125));
                    [
                        format!("Total armour {v} = {}.", parts(v, &p, 125)),
                        if s.armorplate() > 0 {
                            format!(
                                "Temporary: Armorplate adds {} on top, {} against blows. It stops whole hits, never lowers damage.",
                                s.armorplate(),
                                v + s.armorplate()
                            )
                        } else {
                            "It stops whole hits, never lowers damage: a blow gets through when the attacker's strike beats TAC plus the struck piece's armour.".into()
                        },
                    ]
                }
                1 => {
                    let p: Vec<(String, i32)> = (0..=10usize)
                        .filter(|&k| s.slot_armour.get(k).copied().unwrap_or(0) != 0)
                        .map(|k| {
                            let name = m.names.places.get(k).map_or("", |n| n.as_str());
                            (name.to_uppercase(), s.slot_armour[k])
                        })
                        .collect();
                    let line = if p.is_empty() {
                        "no worn piece adds armour".to_string()
                    } else {
                        parts(v, &p, 125)
                    };
                    pre += &format!("!Worn: {line}\n");
                    [
                        format!("Item armour {v}: {line}."),
                        "Each worn piece's armour plus its forge level; each hit on a forged piece uses up a level.".into(),
                    ]
                }
                2 => [
                    format!("Natural armour {v}: the race's hide. Counts in TAC."),
                    "Set by the race at creation.".into(),
                ],
                3 => [
                    format!("Base armour {v}: from the class. Counts in TAC."),
                    "Set by the class at creation.".into(),
                ],
                4 => {
                    let p: Vec<(String, i32)> = CAC_CONDS
                        .iter()
                        .filter(|(n, _)| s.cond[*n].cur > 0)
                        .map(|(n, v)| {
                            let name = m.names.conds.get(*n).map_or("", |c| c.as_str());
                            (name.to_uppercase(), *v)
                        })
                        .collect();
                    let line = if p.is_empty() {
                        "none of those conditions now".to_string()
                    } else {
                        parts(v, &p, 127)
                    };
                    pre += &format!("!Now: {line}\n");
                    [
                        format!(
                            "Condition armour {v}: temporary, from Curse, Paralysis and Petrification. Counts in TAC."
                        ),
                        format!("Now: {line}."),
                    ]
                }
                _ => [
                    format!("Magic armour {v}: temporary, from Bless. Counts in TAC."),
                    "It fades: 10% is lost each time game time passes.".into(),
                ],
            };
            let (t, b) = grim_mod_info::combat::armour(i, s).unwrap_or_default();
            // TAC's and IAC's first lines are info's sum and the review figure's slot numbers: the breakdown
            // above says it with this character's numbers.
            let b = if i <= 1 {
                b.split_once('\n')
                    .map_or(String::new(), |(_, r)| r.to_string())
            } else {
                b
            };
            (t, b)
        }
        Tip::Vital(ch, n) => {
            let n = usize::from(n.clamp(1, 4));
            let (t, mut b) = texts::describe(Topic::Field(10 + n as u8), s).unwrap_or_default();
            let c = s.cond[n];
            let name = m
                .members
                .iter()
                .find(|mb| mb.ch == ch)
                .map_or(String::new(), |mb| format!(" ({})", mb.name.to_uppercase()));
            let at0 = match n {
                1 => {
                    "At 0 the character dies, unless Destiny cheats the blow (DES). A raise from death costs 10 CON."
                }
                2 => "No effect of 0 Spirit is known.",
                3 => "At 0: a CON check, or the character falls asleep.",
                _ => "A spell needs its cost in Magic: at 0 nothing can be cast.",
            };
            // info's text says what 0 does for HPS and VIT already.
            match n {
                1 => b += "\nA raise from death costs 10 CON.",
                2 | 4 => {
                    b += "\n";
                    b += at0;
                }
                _ => {}
            }
            short = [
                format!(
                    "{} of {}. {}",
                    c.cur,
                    c.max,
                    match n {
                        1 => "Regained as time passes, faster the fuller it is.",
                        2 => "Regained only while the party stands on a safe haven it has found.",
                        3 =>
                            "Burns while awake, rises asleep or resting; scales effective strength.",
                        _ => "Regained as time passes; each cast raises the maximum by its power.",
                    }
                ),
                at0.to_string(),
            ];
            (format!("{}: {t}{name}", VITALS[n]), b)
        }
        Tip::Load => {
            let enc = s.cond[5].cur;
            if enc > 0 {
                pre += &format!("!ENCUMBRANCE now {enc}.\n");
            }
            let (_, b) = texts::describe(Topic::Field(16), s).unwrap_or_default();
            let b = load_text(&b);
            short = [
                format!(
                    "Carrying {} of {} lbs: worn items only; the limit is 1.5 x STR.",
                    s.load, s.max_load
                ),
                if enc > 0 {
                    format!("Encumbrance now {enc}: the character is over the limit.")
                } else {
                    "Over the limit the character is encumbered.".into()
                },
            ];
            ("LOAD: MAX LOAD".to_string(), b)
        }
        Tip::Attr(i) => {
            let (t, b) = texts::describe(Topic::Attr(i), s).unwrap_or_default();
            short = lines(&b);
            (t, b)
        }
        Tip::Field(i) => {
            let (t, b) = texts::describe(Topic::Field(i), s).unwrap_or_default();
            let b = load_text(&b);
            short = lines(&b);
            (t, b)
        }
        Tip::Grid(n) => {
            let (t, b) = GRID[usize::from(n).min(GRID.len() - 1)];
            short = lines(b);
            (t.to_string(), b.to_string())
        }
        Tip::Spend => {
            let skill: i32 = s.pools[1..].iter().map(|&p| i32::from(p.max(0))).sum();
            let line = format!(
                "{} BONUS points, {skill} skill points (Martial {}, Physical {}, Mental {}), {} spells to scribe.",
                s.pools[0], s.pools[1], s.pools[2], s.pools[3], s.scribe
            );
            pre += &format!("!{line}\n");
            let (_, bonus) = texts::describe(Topic::Bonus, s).unwrap_or_default();
            let (_, pts) = texts::describe(Topic::Icon(0), s).unwrap_or_default();
            let keep = |t: &str| {
                t.lines()
                    .filter(|l| !l.starts_with('!'))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let spend = "All are spent on the game's review screen (the REVIEW SCREEN button; a portrait opens it while points are owed).";
            short = [line, spend.into()];
            (
                "TO SPEND".to_string(),
                format!("{}\n{}\n{spend}", keep(&bonus), keep(&pts)),
            )
        }
        Tip::Resist(n) => {
            let n = usize::from(n.clamp(1, 16));
            let (t, b) = texts::describe(Topic::Resist(n as u8 - 1), s).unwrap_or_default();
            // The breakdown is in info's text; here it also makes the bottom line.
            let line = grim_mod_info::temp::resist_line(
                n,
                &|k| {
                    m.names
                        .skills
                        .get(k)
                        .map_or("skill".into(), |x| x.to_string())
                },
                s,
            );
            // 4:3: the first line sits beside the title (short room), the breakdown gets the full second line.
            let used = b
                .lines()
                .find_map(|l| l.strip_prefix("Used against: "))
                .unwrap_or_default();
            short = [format!("Saves against {used}"), line];
            (t, format!("{b}\n{}", resist_sources()))
        }
        Tip::Effect(n) => {
            let (t, b) = grim_mod_info::temp::effect(usize::from(n), s).unwrap_or_default();
            short = lines(&b);
            (t, b)
        }
        Tip::Cond(n) => {
            let n = usize::from(n.clamp(5, 30));
            let c = s.cond[n];
            let name = m
                .names
                .conds
                .get(n)
                .filter(|x| !x.is_empty())
                .map_or(grim_mod_info::explore::CONDITION_NAMES[n], |x| x.as_str());
            let row = grim_mod_info::combat::COND_ROWS
                .iter()
                .position(|&r| r == n);
            let (t, b) = match (n, row) {
                (5, _) => {
                    let (_, b) = texts::describe(Topic::Field(16), s).unwrap_or_default();
                    (String::new(), load_text(&b))
                }
                (_, Some(r)) => texts::describe(Topic::Cond(r as u8), s).unwrap_or_default(),
                _ => (String::new(), more_conds(n, c.cur)),
            };
            let title = if t.is_empty() { name.to_uppercase() } else { t };
            short = if n == 5 {
                [
                    format!(
                        "Encumbrance {}: how far the worn load is over the limit (1.5 x STR).",
                        c.cur
                    ),
                    "At 60 or more it can cost turns; a heavy Encumbrance blocks RETREAT.".into(),
                ]
            } else {
                lines(&b)
            };
            (title, b)
        }
    };
    if title.is_empty() {
        title = "?".into();
    }
    body = pre + &body;
    Help { title, body, short }
}

/// Where a resistance comes from (combat.md "Resistances", wiki-checks-chars.md: 0x552490, 0x5F0DC0).
fn resist_sources() -> String {
    let mut b = "- Base: set at creation from the race (scaled by the race's class percent, up to 100 and the race's cap); grows by 1 after a save (CON check, up to 60 and that cap).\n".to_string();
    b += "- Items: worn items that name this resistance add to it. Spells add a magic part, 10 % of which fades each upkeep pass.\n";
    if texts::fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON) {
        b += "- Conditions multiply it by their percent, for example: Fear, Confusion, Berserk, Charm, Insanity and Beholden lower Mental or Mesmeric; Poison and Disease System, Paralysis Paralytic, Irritation Caustic; Unconscious, Sleep, Curse and Morphed lower all; Blindness doubles Luma, Petrification raises most.";
    } else {
        b += "- Conditions multiply it by a percent, as coded on the wrong resistance (Berserk halves Earth, Fear cuts Cold to 75 %) and add magic parts (Berserk: System +75); game-fixes condition_modifiers puts them right.";
    }
    b
}

/// Help for the conditions without a review-screen row (combat.md "Conditions", s104): Beholden, Blink,
/// Lycanthropy, Invisibility, Morphed and the three shields. They have no bar on the review screen.
fn more_conds(n: usize, cur: i32) -> String {
    let mut b = if cur > 0 {
        format!("!Now {cur}.\n")
    } else {
        "Not affected now.\n".to_string()
    };
    b += match n {
        6 => {
            "Under another's control: acts for its beholder; can't dodge or RETREAT. Ends when the beholder is gone, or when a hit lands and the character's WIL is below a roll of the Beholden value."
        }
        23 => {
            "Concealment: an attacker tests AGI (plus its side's TRUESEEING) against the value to target the character. As coded the test reads the wrong way round (game-fixes concealment turns it round). Makes a Backstab possible."
        }
        24 => {
            "Never wears off by itself; Destiny may stop it setting in. A Mesmeric save each turn or the character acts on its own; no SPELL, USE POWER or EQUIP. The beast form halves INT, WIS, FEL and DEV and doubles STR, CON, SPE and AGI (when the form sets in is not known)."
        }
        25 => {
            "Concealment: an attacker tests INT (plus its side's TRUESEEING) against the value to target the character. As coded the test reads the wrong way round (game-fixes concealment turns it round). Ends when the character lands a hit. Makes a Backstab possible."
        }
        27 => {
            "Loses every turn and refuses most actions (SPELL, USE, talking, FIGHT); the form is rolled when it starts. Wears off."
        }
        28 => {
            "Blocks a magic-kind spell when a roll of the spell's attack is below the value, and then ends (not where a side has MYSTICSHIELD [?] which side)."
        }
        29 => {
            "Blocks a non-magic thrown or shot missile when its attack roll is below the value, and missile-kind spells when a roll of their attack is below it; ends on a block."
        }
        30 => {
            "Blocks a spell of its kind when a roll of the spell's attack is below the value, then ends. On a caster it raises the chance to fizzle by the value."
        }
        _ => "[?] not decoded.",
    };
    b
}

/// info's Max Load text with its RETREAT line worded without the number: RETREAT needs Encumbrance at 90% of
/// its maximum or less (0x5F13F0, a percent of the maximum), not the value 90 (character-screen.md, s100).
fn load_text(b: &str) -> String {
    b.lines()
        .map(|l| {
            if l.starts_with("Over the limit") {
                "Over the limit the character is encumbered (Encumbrance, by how far over); a heavy Encumbrance blocks RETREAT."
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first two paragraphs of a help body, without their markers.
pub fn lines(body: &str) -> [String; 2] {
    let mut it = body
        .lines()
        .map(|l| l.trim_start_matches('!').trim_start_matches("- ").trim())
        .filter(|l| !l.is_empty());
    [
        it.next().unwrap_or_default().to_string(),
        it.next().unwrap_or_default().to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use grim_mod_info::snap::Cond;

    fn model() -> (Model, Snap) {
        let mut m = Model::default();
        m.names.places = [
            "", "Head", "Arms", "Upper", "Lower", "Feet", "Prime", "Alter", "Ring", "Adorn",
            "Quill",
        ]
        .map(String::from)
        .to_vec();
        m.names.conds = vec![String::new(); 31];
        m.names.conds[16] = "Cursed".into();
        m.members.push(crate::ui::Member {
            ch: 2,
            name: "Flint".into(),
            ..Default::default()
        });
        let mut s = Snap {
            armour: [37, 12, 10, 10, 0, 5],
            ..Default::default()
        };
        s.slot_armour[1] = 4;
        s.slot_armour[3] = 8;
        for c in &mut s.cond[1..5] {
            *c = Cond {
                cur: 20,
                max: 40,
                period: 6,
                level: 0,
            };
        }
        (m, s)
    }

    #[test]
    fn armour_breakdowns() {
        let (m, mut s) = model();
        let h = text(Tip::Armour(0), &m, &s);
        assert!(h.title.starts_with("TAC"), "{}", h.title);
        assert!(
            h.body
                .starts_with("!37 = NAC 10 + BAC 10 + CAC 0 + IAC 12 + MAC 5\n"),
            "{}",
            h.body
        );
        assert!(!h.body.contains("on top: "), "{}", h.body);
        // Armorplate: on top of the shown total, in the text and in the odds (rand(60) < rand(121)).
        s.effects[16] = 84;
        let h = text(Tip::Armour(0), &m, &s);
        assert!(h.body.starts_with("!37 = "), "{}", h.body);
        assert!(
            h.body
                .contains("!Temporary: Armorplate 84 on top (whole party): 121 against blows.\n!Against strike 60: 75%"),
            "{}",
            h.body
        );
        assert!(h.short[1].starts_with("Temporary: Armorplate adds 84 on top, 121"));
        s.effects[16] = 0;
        let h = text(Tip::Armour(1), &m, &s);
        assert!(h.title.starts_with("IAC"), "{}", h.title);
        assert!(
            h.body.starts_with("!Worn: HEAD 4 + UPPER 8\n"),
            "{}",
            h.body
        );
        s.cond[16].cur = 3;
        s.armour[4] = 50;
        let h = text(Tip::Armour(4), &m, &s);
        assert!(h.body.starts_with("!Now: CURSED 50\n"), "{}", h.body);
        // Parts that don't add up: the clamp, or what is left.
        s.cond[21].cur = 1;
        s.armour[4] = 127;
        let h = text(Tip::Armour(4), &m, &s);
        assert!(
            h.short[1].contains("(the game holds it to -127..127)"),
            "{:?}",
            h.short
        );
        s.armour[1] = 15;
        let h = text(Tip::Armour(1), &m, &s);
        assert!(h.short[0].contains("(other: 3)"), "{:?}", h.short);
    }

    #[test]
    fn every_tip_has_text() {
        let (m, s) = model();
        let mut tips = vec![Tip::Load, Tip::Spend];
        tips.extend((0..6).map(Tip::Armour));
        tips.extend((1..5).map(|n| Tip::Vital(2, n)));
        tips.extend((0..11).map(Tip::Attr));
        tips.extend((1..17).map(Tip::Resist));
        tips.extend((5..31).map(Tip::Cond));
        tips.extend((0..22).map(Tip::Effect));
        tips.extend((0..3).map(Tip::Grid));
        for l in [
            "Race",
            "Class",
            "Sex",
            "Level",
            "Life / Age",
            "Experience",
            "Next Level",
            "Max Load",
            "Killed #",
            "Killed %",
        ] {
            tips.push(field(l).unwrap_or_else(|| panic!("{l}")));
        }
        assert_eq!(field("Name"), None);
        for t in tips {
            let h = text(t, &m, &s);
            assert!(h.title != "?" && !h.body.is_empty(), "{t:?}");
            assert!(!h.short[0].is_empty(), "{t:?}");
            assert_eq!(h.title, h.title.to_uppercase(), "{t:?}");
            assert!(!h.body.contains("over 90"), "{t:?}");
        }
        assert_eq!(text(Tip::Vital(2, 2), &m, &s).title, "SPI: SPIRIT (FLINT)");
        for n in 5..31 {
            let b = text(Tip::Cond(n), &m, &s).body;
            assert!(!b.contains("not decoded"), "{n}: {b}");
        }
    }

    #[test]
    fn resistance_breakdown() {
        let (mut m, mut s) = model();
        m.names.skills = vec![String::new(); 50];
        m.names.skills[31] = "Meditation".into();
        s.resist_parts[4] = [20, 5, 10, 50];
        s.skills[31].value = 50;
        // (20 + 5) x 50 % = 12, + 10 = 22, + 50 % = 33.
        s.resist[4] = 33;
        let h = text(Tip::Resist(4), &m, &s);
        assert!(
            h.body.contains(
                "!33 = base 20 + items 5, x 50% (temporary: conditions), + 10 (temporary: "
            ) && h.body.contains("), + 50% (Meditation).\n"),
            "{}",
            h.body
        );
        s.flags |= 1 << 12;
        s.resist[4] = 16;
        assert!(
            text(Tip::Resist(4), &m, &s).short[1].ends_with("halved (temporary: Vamphyr weakness)")
        );
        s.flags = 0;
        // Items below the base and the 200 skill cap: the game's int arithmetic, truncated toward 0.
        s.resist_parts[4] = [3, -8, 0, 0];
        s.skills[31].value = 200;
        s.resist[4] = -15;
        let l = &text(Tip::Resist(4), &m, &s).short[1];
        assert_eq!(l, "-15 = base 3 - items 8, + 200% (Meditation)");
        s.resist[4] = 40;
        assert!(text(Tip::Resist(4), &m, &s).short[1].ends_with("(other: 55)"));
    }

    #[test]
    fn short_lines() {
        assert_eq!(
            lines("!20 of 40.\n- a note\nmore"),
            ["20 of 40.".to_string(), "a note".to_string()]
        );
    }
}
