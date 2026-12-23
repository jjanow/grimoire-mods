//! Temporary values: what spells, conditions and party effects add to a character's numbers for a while, apart
//! from what is permanent (base) or lasts while an item is worn. The game keeps only the amounts, not which spell
//! set them, so a source is named from the spells and conditions that can write that value (the spell scripts and
//! CONDMODS; docs/re/spell-scripts.md "Lasting changes to the target", character.md, combat.md).

use crate::explore::CONDITION_NAMES;
use crate::snap::Snap;
use crate::texts::fixes_on;

/// A party effect (0x5BD9E0's id is the index): name, the spells that cast it, what the code does with the value.
pub struct Effect {
    pub name: &'static str,
    pub spells: &'static str,
    pub text: &'static str,
}

const fn e(name: &'static str, spells: &'static str, text: &'static str) -> Effect {
    Effect { name, spells, text }
}

pub const ARMORPLATE: usize = 16;
const SONIC: usize = 8;
const MIRAGE: usize = 13;
const BLADE: usize = 14;
const LUCK: usize = 19;

pub const EFFECTS: [Effect; 22] = [
    e(
        "Direction",
        "Direction, Spiritguide",
        "Named for the compass; what the number itself does is not known.",
    ),
    e(
        "Detect Secret",
        "Detect Secret",
        "Named for finding hidden things; what the number itself does is not known.",
    ),
    e(
        "True Seeing",
        "True Seeing, Spiritguide",
        "Added to the party's INT or AGI when it tests whether it sees an invisible, blinking or hidden foe.",
    ),
    e(
        "Light",
        "Create Light, Biophosphor",
        "Magic light while exploring.",
    ),
    e(
        "Feather Fall",
        "Feather Fall",
        "Softens falls: it helps the save and cuts the damage by its value in percent.",
    ),
    e(
        "Fire Walking",
        "Fire Walking",
        "Lets the party cross fire. A new cast replaces the value instead of adding to it.",
    ),
    e(
        "Water Walking",
        "Water Walking",
        "Lets the party cross water. A new cast replaces the value instead of adding to it.",
    ),
    e(
        "Spiderscale",
        "Spiderscale",
        "Added to every party member's score when the party climbs.",
    ),
    e(
        "Sonic Shield",
        "Sonic Shield",
        "Added to Sonic resistance when a party member saves against a Sonic spell.",
    ),
    e(
        "Trap Glue",
        "Trap Glue, Ultraglue",
        "Handed to the lock and trap screen; no use of it there was found.",
    ),
    e(
        "Identify",
        "Identify, Locksleuth",
        "Identifies items and monsters. A new cast replaces the value instead of adding to it.",
    ),
    e(
        "Improved Identify",
        "Improved Identify",
        "Identifies items in full. A new cast replaces the value instead of adding to it.",
    ),
    e(
        "Deflection Screen",
        "Deflection Screen",
        "Turns away non-magic missiles whose attack roll is below the value, and missile spells the same way; each one stopped lowers it.",
    ),
    e(
        "Mirror Mirage",
        "Mirror Mirage, Gaze Reflection",
        "Added to every resistance but Sonic when a party member saves against a spell.",
    ),
    e(
        "Enchanted Blade",
        "Enchanted Blade",
        "Added to every party member's attack roll and to the chance of extra swings; any weapon then hits foes that only magic weapons can hit.",
    ),
    e(
        "Magic Screen",
        "Magic Screen",
        "Stops a magic spell when a roll of the spell's attack is below the value; each one stopped lowers it.",
    ),
    e(
        "Armorplate",
        "Armorplate",
        "Added to every party member's TAC when a blow has to get through the armour. The game's own TAC figure leaves it out.",
    ),
    e(
        "Time Stop",
        "Time Stop",
        "The other side loses its turns while it lasts; each lost turn takes 1 more off.",
    ),
    e(
        "Magic Bells",
        "Magic Bells",
        "Named for an alarm; what the number itself does is not known.",
    ),
    e(
        "Luck Angel",
        "Spiritguardian, Spiritguide",
        "Added to DES when a blow would kill a party member; extra swings always come while it lasts.",
    ),
    e(
        "Scarab of Ra",
        "Scarab Of Ra",
        "Extra swings always come while it lasts.",
    ),
    e("Magic Moth", "Magic Moth", "Identifies items and monsters."),
];

/// The running party effects: (id, value), in the game's order.
pub fn running(s: &Snap) -> Vec<(usize, i32)> {
    (0..EFFECTS.len())
        .filter(|&n| s.effects[n] > 0)
        .map(|n| (n, s.effects[n]))
        .collect()
}

pub fn effect(n: usize, s: &Snap) -> Option<(String, String)> {
    let f = EFFECTS.get(n)?;
    let v = s.effects[n];
    let mut b = if v > 0 {
        format!("!Temporary, whole party: {v} left. From: {}.\n", f.spells)
    } else {
        format!("Not running now. Cast by: {}.\n", f.spells)
    };
    b += f.text;
    b += "\nIt drops by 1 with each attack, round, step or cast; ";
    b += if matches!(n, 5 | 6 | 10 | 11) {
        "at 0 it ends."
    } else {
        "casts add up (1000 at most), whoever casts them."
    };
    Some((f.name.to_uppercase(), b))
}

/// CONDMODS' percents: condition, attributes (0 = INT .. 10 = DES), resistances (1..16; 0 = every one not named).
type Mods = (usize, &'static [(usize, i32)], &'static [(usize, i32)]);
const CONDMODS: [Mods; 18] = [
    (5, &[(5, 50), (6, 50)], &[]),
    (6, &[], &[(5, 50), (6, 50)]),
    (7, &[(5, 1), (6, 1)], &[(1, 25), (0, 50)]),
    (8, &[(5, 1), (6, 1)], &[(1, 25), (0, 50)]),
    (
        10,
        &[(0, 75), (2, 50), (3, 50), (5, 50), (6, 50)],
        &[(5, 75), (6, 75)],
    ),
    (
        11,
        &[(0, 50), (1, 50), (2, 50), (6, 75)],
        &[(5, 50), (6, 50)],
    ),
    (12, &[(0, 80), (3, 80)], &[(14, 75)]),
    (13, &[(3, 150), (5, 150), (6, 75)], &[(5, 50)]),
    (14, &[(2, 75), (3, 60), (5, 40), (6, 50)], &[]),
    (15, &[], &[(7, 200)]),
    (16, &[(5, 50), (6, 50)], &[(0, 25)]),
    (17, &[(3, 50), (4, 50), (5, 50), (6, 50)], &[(1, 80)]),
    (
        18,
        &[(0, 25), (1, 25), (2, 1), (8, 50)],
        &[(5, 40), (6, 50)],
    ),
    (
        19,
        &[(2, 80), (3, 40), (4, 25), (5, 40), (6, 40)],
        &[(1, 50), (8, 50), (16, 75)],
    ),
    (20, &[], &[(5, 20), (6, 20)]),
    (
        21,
        &[(5, 1), (6, 1), (9, 10)],
        &[
            (4, 150),
            (7, 100),
            (8, 200),
            (9, 200),
            (10, 200),
            (11, 200),
            (12, 200),
            (13, 150),
            (14, 200),
            (15, 200),
            (16, 200),
        ],
    ),
    (22, &[(5, 1), (6, 1)], &[(16, 25)]),
    (
        27,
        &[(2, 25), (3, 10), (4, 10), (5, 10), (6, 10), (9, 10)],
        &[(0, 20)],
    ),
];
/// Blink's and Invisibility's single resistance rows.
const CONDMODS_CONCEAL: [(usize, usize, i32); 2] = [(23, 1, 110), (25, 7, 100)];

/// The active conditions that set percent `pc` on an attribute (`res` false) or resistance: the game keeps the
/// smallest. "conditions" when none fits (the unfixed game puts the percents on the wrong stats).
fn conditions(n: usize, res: bool, pc: i32, s: &Snap) -> String {
    let on = |c: usize| s.cond[c].cur > 0;
    let mut who: Vec<&str> = Vec::new();
    if fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON) {
        for (c, at, rs) in &CONDMODS {
            let row = if res { rs } else { at };
            let v = row
                .iter()
                .find(|r| r.0 == n && (!res || n != 0))
                .or_else(|| row.iter().find(|r| res && r.0 == 0));
            if on(*c) && v.is_some_and(|r| r.1 == pc) {
                who.push(CONDITION_NAMES[*c]);
            }
        }
        for (c, r, v) in CONDMODS_CONCEAL {
            if res && on(c) && r == n && v == pc {
                who.push(CONDITION_NAMES[c]);
            }
        }
    }
    if who.is_empty() {
        "conditions".into()
    } else {
        who.join(", ")
    }
}

/// The spells that set attribute `i`'s magic percent.
fn attr_spell(i: usize, pc: i32) -> &'static str {
    match (i, pc > 100) {
        (3, true) => "Strength",
        (3, false) => "Str Drain",
        (5, true) => "Haste",
        (5, false) => "Slow",
        _ => "a spell",
    }
}

/// Attribute `i` with what is worn and nothing temporary.
pub fn attr_lasting(i: usize, s: &Snap) -> i32 {
    (i32::from(s.attr_base[i]) + s.attr_parts[i][0]).clamp(0, 200)
}

/// How much of attribute `i` is temporary.
pub fn attr_temp(i: usize, s: &Snap) -> i32 {
    s.attr_cur[i] - attr_lasting(i, s)
}

/// The breakdown lines of attribute `i` (0x5F0280): permanent, worn, temporary with its sources. Empty when it is
/// its base.
pub fn attr_lines(i: usize, s: &Snap) -> String {
    let [item, magic, cond] = s.attr_parts[i];
    let base = i32::from(s.attr_base[i]);
    let mut b = String::new();
    if item != 0 {
        b += &format!("!Permanent base {base}, worn items {item:+}.\n");
    } else if s.attr_cur[i] != base {
        b += &format!("!Permanent base {base}.\n");
    }
    let mut t: Vec<String> = Vec::new();
    if magic != 0 && magic != 100 {
        t.push(format!("x {magic}% from {}", attr_spell(i, magic)));
    }
    if cond != 0 && cond != 100 {
        t.push(format!("x {cond}% from {}", conditions(i, false, cond, s)));
    }
    if s.flags >> 11 & 1 != 0 && i < 9 {
        let half = matches!(i, 0 | 1 | 7 | 8);
        if half || matches!(i, 3..=6) {
            t.push(format!(
                "{} from the Lycanthrope form",
                if half { "halved" } else { "doubled" }
            ));
        }
    }
    if s.flags >> 12 & 1 != 0 {
        t.push("halved by Vamphyr weakness".into());
    }
    if !t.is_empty() {
        b += &format!("!Temporary {:+}: {}.\n", attr_temp(i, s), t.join("; "));
        if magic != 0 && magic != 100 {
            b += "The spell's percent moves 10 toward 100 each time game time passes.\n";
        }
    }
    if i == 6 && (s.to_hit != 0 || s.effects[BLADE] > 0) {
        b += &format!("!To-hit bonus {} (40 at most)", s.to_hit);
        if s.hit_magic != 0 {
            b += &format!(", with a temporary {:+} from Bless", s.hit_magic);
        }
        if s.effects[BLADE] > 0 {
            b += &format!(
                "; Enchanted Blade adds {} on top (temporary, whole party)",
                s.effects[BLADE]
            );
        }
        b += ".\n";
    }
    if i == 10 && s.effects[LUCK] > 0 {
        b += &format!(
            "!Luck Angel adds {} against killing blows (temporary, whole party; Spiritguardian or Spiritguide).\n",
            s.effects[LUCK]
        );
    }
    b
}

/// The spells that set skill `n`'s temporary part (`cat` = 1 Martial, 2 Physical, 3 Mental).
pub fn skill_spells(n: usize, cat: u8) -> &'static str {
    match (n, cat) {
        (39, _) => "Read Languages, Read Magic or a Law spell",
        (_, 1) => "Martial Law or Universal Law",
        (_, 2) => "Physical Law or Universal Law",
        (_, 3) => "Mental Law or Universal Law",
        _ => "a spell",
    }
}

/// The spells that set resistance `n`'s magic part.
fn resist_spell(n: usize) -> &'static str {
    match n {
        2 => "Bless",
        5 => "Cerebral Shield",
        9 => "Fire Shield",
        10 => "Cold Shield",
        _ => "",
    }
}

/// Does resistance `n` hold a temporary part (magic or a condition's percent)? 1 raised, -1 lowered, 0 none.
pub fn resist_temp(n: usize, s: &Snap) -> i32 {
    let [_, _, magic, pc] = s.resist_parts[n];
    if pc != 0 && pc < 100 || s.flags >> 12 & 1 != 0 {
        -1
    } else {
        i32::from(magic != 0 || pc > 100)
    }
}

/// "33 = base 20 + items 5, x 50% (temporary: Fear), + 10 (temporary: Fire Shield), + 50% (Meditation)":
/// resistance `n`'s parts as 0x5F0DC0 adds them.
pub fn resist_line(n: usize, skill_name: &dyn Fn(usize) -> String, s: &Snap) -> String {
    let v = s.resist[n];
    let [base, item, magic, pc] = s.resist_parts.get(n).copied().unwrap_or_default();
    let mut l = format!("{v} = base {base}");
    if item != 0 {
        l += &format!(" {} items {}", if item < 0 { "-" } else { "+" }, item.abs());
    }
    let mut calc = base + item;
    if pc != 0 {
        l += &format!(", x {pc}% (temporary: {})", conditions(n, true, pc, s));
        calc = calc * pc / 100;
    }
    if magic != 0 {
        let from = match resist_spell(n) {
            "" if !fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON) => "a condition",
            "" => "magic",
            x => x,
        };
        l += &format!(", + {magic} (temporary: {from})");
        calc += magic;
    }
    let skill = match n {
        4..=6 => Some(31usize),
        7 => Some(7),
        8 => Some(30),
        _ => None,
    };
    if let Some(k) = skill {
        let sv = s.skills.get(k).map_or(0, |x| x.value);
        if sv != 0 {
            l += &format!(", + {sv}% ({})", skill_name(k));
            calc += calc * sv / 100;
        }
    }
    if s.flags >> 12 & 1 != 0 {
        l += ", halved (temporary: Vamphyr weakness)";
        calc >>= 1;
    }
    if calc != v {
        l += &format!(" (other: {})", v - calc);
    }
    l
}

/// The party effect that counts on top of resistance `n` in a save against a spell.
pub fn resist_effect(n: usize, s: &Snap) -> Option<(&'static str, i32)> {
    let k = if n == 4 { SONIC } else { MIRAGE };
    (s.effects[k] > 0).then_some((EFFECTS[k].name, s.effects[k]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_name_their_sources() {
        let mut s = Snap::default();
        s.attr_base[3] = 40;
        s.attr_cur[3] = 40;
        assert_eq!(attr_lines(3, &s), "");
        // (40 + 10) x 150% = 75.
        s.attr_parts[3] = [10, 150, 0];
        s.attr_cur[3] = 75;
        assert_eq!(attr_temp(3, &s), 25);
        let l = attr_lines(3, &s);
        assert!(
            l.starts_with(
                "!Permanent base 40, worn items +10.\n!Temporary +25: x 150% from Strength.\n"
            ),
            "{l}"
        );
        s.attr_parts[3] = [0, 50, 0];
        s.attr_cur[3] = 20;
        assert!(attr_lines(3, &s).contains("!Temporary -20: x 50% from Str Drain."));
    }

    #[test]
    fn conditions_are_named_with_the_fix_on() {
        let mut s = Snap::default();
        s.cond[10].cur = 60;
        s.cond[17].cur = 5;
        s.cond[14].cur = 5;
        // Only those that set the percent in force.
        let on = fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON);
        let want = if on {
            format!("{}, {}", CONDITION_NAMES[10], CONDITION_NAMES[17])
        } else {
            "conditions".to_string()
        };
        assert_eq!(conditions(3, false, 50, &s), want);
    }

    #[test]
    fn effects_list_and_text() {
        let mut s = Snap::default();
        assert!(running(&s).is_empty());
        s.effects[ARMORPLATE] = 84;
        assert_eq!(running(&s), [(ARMORPLATE, 84)]);
        let (t, b) = effect(ARMORPLATE, &s).expect("text");
        assert_eq!(t, "ARMORPLATE");
        assert!(b.starts_with("!Temporary, whole party: 84 left."), "{b}");
        s.effects[MIRAGE] = 30;
        assert_eq!(resist_effect(9, &s), Some(("Mirror Mirage", 30)));
        assert_eq!(resist_effect(4, &s), None);
    }
}
