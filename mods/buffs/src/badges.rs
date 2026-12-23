//! What is temporary on one character, and how long it lasts: plain logic over the record's bytes (host tests).
//!
//! The game keeps no timers for these, only amounts that shrink with the clock step 0x5F28F0 (one per game minute,
//! which is one step on foot, and one per round), so the time left is played forward here:
//! - a condition waits `period` steps (countdown +7), then loses max(10 %, 2); Curse, Disease, Petrification and
//!   Lycanthropy never move by themselves;
//! - a spell's bonus to armour, to-hit, resistances and skills keeps 90 % a step, rounded toward 0 (0x5F3080);
//! - a spell's percent on an attribute moves 10 toward 100 a step and is dropped inside 90..110.

use grim_mod_info::explore::CONDITION_NAMES;

/// The temporary bytes of a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raw {
    /// Conditions 0..31: amount (+0), period (+6), countdown (+7).
    pub cond: [(i32, u8, u8); 31],
    /// Spell bonus to MAC (+0x3B) and to-hit (+0x3D).
    pub mac: i32,
    pub hit: i32,
    /// Magic part of resistances 1..16 (+0x1C7 + 4n) and skills 0..49 (+0x20B + 4n).
    pub resist: [i32; 17],
    pub skills: [i32; 50],
    /// A spell's percent on attributes 0 = INT .. 10 = DES (+0x196 + 4(n + 1)); 0 = none.
    pub attrs: [i32; 11],
}

impl Default for Raw {
    fn default() -> Self {
        Raw {
            cond: [(0, 0, 0); 31],
            mac: 0,
            hit: 0,
            resist: [0; 17],
            skills: [0; 50],
            attrs: [0; 11],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    /// At most three letters.
    pub code: &'static str,
    pub good: bool,
    /// Steps left; None: it lasts until it is cured.
    pub left: Option<u32>,
    pub title: String,
    pub body: String,
}

/// Steps until a condition is gone.
pub fn condition_left(n: usize, (mut cur, period, mut wait): (i32, u8, u8)) -> Option<u32> {
    if matches!(n, 16 | 19 | 21 | 24) {
        return None;
    }
    let mut t = 0;
    while cur > 0 {
        t += 1;
        if wait == 0 {
            cur -= (cur * 10 / 100).max(2);
            wait = period;
        } else {
            wait -= 1;
        }
    }
    Some(t)
}

/// Steps until a bonus that keeps 90 % a step is gone.
pub fn bonus_left(mut v: i32) -> u32 {
    let mut t = 0;
    while v != 0 {
        v = v * 90 / 100;
        t += 1;
    }
    t
}

/// Steps until a spell's percent on an attribute is gone.
pub fn percent_left(mut p: i32) -> u32 {
    let mut t = 0;
    while p != 0 {
        t += 1;
        if p > 90 && p < 110 {
            p = 0;
        } else {
            p += if p < 100 { 10 } else { -10 };
        }
    }
    t
}

/// Badge letters of conditions 5..30 ("" = none: Encumbrance follows the load), and whether each one helps.
const CODES: [(&str, bool); 26] = [
    ("", false),
    ("BEH", false),
    ("KO", false),
    ("SLP", false),
    ("SIL", false),
    ("FEA", false),
    ("CNF", false),
    ("IRR", false),
    ("BRK", false),
    ("NAU", false),
    ("BLD", false),
    ("CUR", false),
    ("PSN", false),
    ("CHM", false),
    ("DIS", false),
    ("INS", false),
    ("PET", false),
    ("PAR", false),
    ("BLK", true),
    ("LYC", false),
    ("INV", true),
    ("PRO", true),
    ("MOR", false),
    ("MSH", true),
    ("MIS", true),
    ("FIZ", false),
];

const ATTRS: [(&str, &str); 11] = [
    ("INT", "Intelligence"),
    ("WIS", "Wisdom"),
    ("WIL", "Willpower"),
    ("STR", "Strength"),
    ("CON", "Constitution"),
    ("SPD", "Speed"),
    ("AGI", "Agility"),
    ("FEL", "Fellowship"),
    ("DEV", "Devotion"),
    ("MET", "Metabolism"),
    ("DES", "Destiny"),
];

/// The line about the time left. A cure or a rest can end a condition sooner.
fn lasts(left: Option<u32>) -> String {
    match left {
        None => "Never wears off by itself: it needs a cure.".into(),
        Some(1) => "Gone after the next step, round or minute of rest.".into(),
        Some(n) => format!("Gone after about {n} more steps, rounds or minutes of rest."),
    }
}

/// One badge for a group of fading bonuses (resistances, skills): lit as long as the largest lasts.
fn group(
    code: &'static str,
    title: &str,
    who: impl Iterator<Item = (String, i32)>,
) -> Option<Badge> {
    let mut v: Vec<(String, i32)> = who.filter(|x| x.1 != 0).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1.abs()));
    let first = v.first()?;
    let left = Some(bonus_left(first.1));
    let good = first.1 > 0;
    let mut names: Vec<String> = v
        .iter()
        .take(6)
        .map(|(n, a)| format!("{n} {a:+}"))
        .collect();
    if v.len() > 6 {
        names.push(format!("{} more", v.len() - 6));
    }
    Some(Badge {
        code,
        good,
        left,
        title: title.into(),
        body: format!(
            "!From a spell: {}.\n{}\nIt loses a tenth each time.",
            names.join(", "),
            lasts(left)
        ),
    })
}

/// Everything temporary on a character: what harms first, then what helps, each with the shortest time first and
/// what never ends at the front.
pub fn badges(
    r: &Raw,
    resist_name: &dyn Fn(usize) -> String,
    skill_name: &dyn Fn(usize) -> String,
) -> Vec<Badge> {
    let mut out = Vec::new();
    for n in 5..31 {
        let (code, good) = CODES[n - 5];
        if r.cond[n].0 <= 0 || code.is_empty() {
            continue;
        }
        let left = condition_left(n, r.cond[n]);
        out.push(Badge {
            code,
            good,
            left,
            title: CONDITION_NAMES[n].to_uppercase(),
            body: format!(
                "!Strength {} ({}).\n{}",
                r.cond[n].0,
                if good { "helps" } else { "harms" },
                lasts(left)
            ),
        });
    }
    for (i, &p) in r.attrs.iter().enumerate() {
        if p == 0 || p == 100 {
            continue;
        }
        let left = Some(percent_left(p));
        out.push(Badge {
            code: ATTRS[i].0,
            good: p > 100,
            left,
            title: ATTRS[i].1.to_uppercase(),
            body: format!(
                "!From a spell: {} is at {p}% of its lasting value.\n{}",
                ATTRS[i].1,
                lasts(left)
            ),
        });
    }
    let one = |v: i32, n: &str| std::iter::once((n.to_string(), v));
    out.extend(group("MAC", "MAGIC ARMOUR", one(r.mac, "MAC and TAC")));
    out.extend(group("HIT", "TO-HIT BONUS", one(r.hit, "to-hit")));
    out.extend(group(
        "RES",
        "RESISTANCES",
        (1..17).map(|n| (resist_name(n), r.resist[n])),
    ));
    out.extend(group(
        "SKL",
        "SKILLS",
        (0..50).map(|n| (skill_name(n), r.skills[n])),
    ));
    // 21 Petrification: the game stops the member's own clocks (0x5F28F0).
    if r.cond[21].0 > 0 {
        for b in out.iter_mut().filter(|b| b.left.is_some()) {
            b.body += "\nIt stands still while the petrification lasts.";
        }
    }
    out.sort_by_key(|b| (b.good, b.left.unwrap_or(0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_follow_the_games_steps() {
        // 5: 2 off at once, then every 11th step: 5, 3, 1, gone.
        assert_eq!(condition_left(17, (5, 10, 0)), Some(1 + 11 + 11));
        assert_eq!(condition_left(17, (5, 10, 4)), Some(4 + 23));
        // A tenth of 100 is more than 2.
        assert_eq!(condition_left(10, (100, 0, 0)), Some(27));
        for n in [16, 19, 21, 24] {
            assert_eq!(condition_left(n, (50, 10, 0)), None);
        }
        assert_eq!(bonus_left(0), 0);
        assert_eq!(bonus_left(1), 1);
        // 12, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0.
        assert_eq!(bonus_left(12), 11);
        assert_eq!(bonus_left(-12), 11);
        // 150 .. 110 in 4 steps, 100 on the fifth, dropped on the sixth.
        assert_eq!(percent_left(150), 6);
        assert_eq!(percent_left(50), 6);
        assert_eq!(percent_left(100), 1);
    }

    #[test]
    fn harm_first_then_the_shortest() {
        let mut r = Raw::default();
        r.cond[5].0 = 30; // Encumbrance has no badge.
        r.cond[16] = (20, 10, 0);
        r.cond[17] = (5, 10, 0);
        r.cond[25] = (4, 0, 0);
        r.attrs[3] = 150;
        r.attrs[5] = 100;
        r.resist[9] = 28;
        r.resist[2] = 10;
        let b = badges(&r, &|n| format!("R{n}"), &|n| format!("S{n}"));
        let codes: Vec<_> = b.iter().map(|b| (b.code, b.good, b.left)).collect();
        assert_eq!(
            codes,
            [
                ("CUR", false, None),
                ("PSN", false, Some(23)),
                ("INV", true, Some(2)),
                ("STR", true, Some(6)),
                ("RES", true, Some(bonus_left(28))),
            ]
        );
        assert!(b[4].body.contains("R9 +28, R2 +10"), "{}", b[4].body);
        assert!(badges(&Raw::default(), &|_| String::new(), &|_| String::new()).is_empty());
    }
}
