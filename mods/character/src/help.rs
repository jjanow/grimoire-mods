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
}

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
                        "It stops whole hits, never lowers damage: a blow gets through when the attacker's strike beats TAC plus the struck piece's armour.".into(),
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
                            "Condition armour {v}: from Curse, Paralysis and Petrification. Counts in TAC."
                        ),
                        format!("Now: {line}."),
                    ]
                }
                _ => [
                    format!("Magic armour {v}: from spells. Counts in TAC."),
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
    };
    if title.is_empty() {
        title = "?".into();
    }
    body = pre + &body;
    Help { title, body, short }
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
    }

    #[test]
    fn short_lines() {
        assert_eq!(
            lines("!20 of 40.\n- a note\nmore"),
            ["20 of 40.".to_string(), "a note".to_string()]
        );
    }
}
