//! Skill descriptions: docs/re/skills.md (non-combat and magic skills) and docs/re/combat.md (combat skills).
//! Every panel starts with the value the game uses (0x5F0020: base + item bonus + temporary bonus, 0..200) and
//! this character's training progress (GPC.DBS threshold for the class).

use crate::snap::{Skill, Snap};
use crate::texts::pct;

pub const SKILL_NAMES: [&str; 50] = [
    "Racial power",
    "Alchemistry",
    "Ancient History",
    "Ninjitsu",
    "Arcanum",
    "Archery",
    "Assaying",
    "Astral Vision",
    "Axe&Scimitar",
    "Backstabbing",
    "Slings&Bolas",
    "Climbing",
    "Stealth",
    "Bladesmanship",
    "Deflection",
    "Scout",
    "Iajitsu",
    "Diplomacy",
    "Inspection",
    "Barter",
    "Hammer&Mace",
    "Evasion",
    "Nature Lore",
    "Incantation",
    "Invocation",
    "Berserking",
    "Lash&Chain",
    "Lethal Blow",
    "Lockpicking",
    "Swordsmanship",
    "Mephistics",
    "Meditation",
    "Music",
    "Mythology",
    "Necromancy",
    "Accuracy",
    "Robbery",
    "Spear&Lance",
    "Firearms",
    "Scribe",
    "Iron Hands",
    "Shield",
    "Hand-to-Hand",
    "Sorcery",
    "Staff&Rod",
    "Swimming",
    "Litany",
    "Throwing",
    "Trickery",
    "Metallurgy",
];

const CATEGORY: [&str; 4] = ["", "Martial", "Physical", "Mental"];

fn header(n: usize, s: &Snap) -> String {
    let k = s.skills[n];
    let mut b = String::new();
    if k.item != 0 || k.other != 0 {
        b += &format!(
            "!{} = permanent base {}, worn items {:+}, temporary {:+} (max 200).\n",
            k.value, k.base, k.item, k.other
        );
        if k.other != 0 {
            b += &format!(
                "!The temporary part is from {}; 10% of it is lost each time game time passes.\n",
                crate::temp::skill_spells(n, k.flags & 3)
            );
        }
    } else {
        b += &format!("!{} (base; items and spells can add, max 200).\n", k.value);
    }
    if k.threshold == 0 && k.cast_threshold > 0 && k.base < 100 {
        b += &format!(
            "Training: {} of {} points to the next +1, from casts only ({}).\n",
            k.points(),
            k.cast_threshold,
            CATEGORY[usize::from(k.flags & 3)]
        );
    } else if k.threshold == 0 && k.cast_threshold == 0 {
        b += "Never trains by use for this class.\n";
    } else if k.base >= 100 {
        b += "Base 100: trained to the top.\n";
    } else {
        let casts = if k.cast_threshold > 0 && k.cast_threshold != k.threshold {
            format!("; {} when a cast trains it", k.cast_threshold)
        } else {
            String::new()
        };
        b += &format!(
            "Training: {} of {} points to the next +1{casts} ({}).\n",
            k.points(),
            k.threshold,
            CATEGORY[usize::from(k.flags & 3)]
        );
    }
    b
}

/// The skill's own text: what the code does with it, with `v` = the value the game uses.
fn body(n: usize, s: &Snap) -> String {
    let v = s.skills[n].value;
    let agi = s.attr(6);
    let int = s.attr(0);
    let caster = s.casting_skill == n as u8;
    match n {
        1 | 34 | 43 | 46 => {
            let mut b = String::new();
            if caster {
                b += "!Your class's casting skill.\n";
            } else {
                b += "Casting skill of other classes (Sorcery: Warrior, Wizard, Jester, Bard, Pirate, Sage; Litany: Cleric, Templar; Alchemistry: Thaumaturge, Ranger, Thief, Berserker, Metalsmith, Assassin; Necromancy: Necromancer).\n";
            }
            if s.casting_rule != grim_mod_casting_skill::Rule::Class {
                b += &own_spells(n, s);
            }
            b += &format!(
                "Fizzle: a spell fails when d{v} rolls below its level + power. A power 1 spell of level 3 works {} of the time.\n",
                pct(100.0 - fizzle(v, 4))
            );
            b += &format!(
                "Spell strength: damage and healing = power x 14 x {v}/100; the save attack = power x 30 x {v}/100.\n"
            );
            if n == 1 {
                b += "Also helps identify potions and reagents, and is the skill of most brewing merges (made when d(skill) >= the recipe's need).\n";
            }
            b
        }
        23 | 24 | 32 | 48 => {
            let what = match n {
                23 => "Reading scrolls",
                24 => "Wands, rods, talismans and any magic item without its own skill",
                32 => "Instruments",
                _ => "Trick toys (puppets, cigars, prankstones...)",
            };
            let mut b = format!("{what} in combat: the item's spell fizzles when d{v} rolls below its level + power; its strength is x{v}%.\n");
            if n == 32 {
                b += &format!(
                    "!Instrument power in combat = Music/15 + 1 (max 7): {} now.\n",
                    (v / 15 + 1).clamp(1, 7)
                );
            }
            if n == 48 {
                b += "Also a workshop bonus for MERGE at some benches (preview only).\n";
            }
            b += "Outside combat items always work at full strength.";
            b
        }
        4 => format!(
            "Scribing Spell Tomes: works when d{v} >= the tome's power.\nA failed scribe can drive you mad (6d6 Insanity) unless Meditation or a Mental save holds.\nNot used for casting."
        ),
        39 => format!(
            "Copy a spellbook into your spells (outside combat): works when d{v} >= the book's power. The book's type must be identified.\nCraft books need Scribe at least their level."
        ),
        6 => format!(
            "Identify: {v} + the item's lore skill + Identify spells >= the item's difficulty. No roll: you can or you can't.\nImproved Identify adds its power and opens the Super ID page."
        ),
        2 => "Added to Assaying for artifacts, tablets and old books.\nMap events may test it.".to_string(),
        22 => "Added to Assaying for plants and organic items.\nSkill for some herb merges.".to_string(),
        33 => format!(
            "In combat, names unknown monsters: d({v} + Identify spells + a per-monster bonus) >= the monster's lore level. A named monster type stays known.\nAlso added to Assaying for some items."
        ),
        49 => format!(
            "Added to Assaying for armour.\nFORGE craft: needs Metallurgy 12; the armour gets +{} armour points (7 x skill / 100, 1..7), -1 each time that piece is hit.",
            (7 * v / 100).clamp(1, 7)
        ),
        31 => format!(
            "!Sonic, Mental and Mesmeric resistance x(1 + {v}/100).\nGuards against Spell Tome madness."
        ),
        7 => astral(
            v,
            grim_mod_astral_vision::foes_on(),
            grim_mod_astral_vision::walls_on(),
        ),
        30 => format!(
            "!Toxin resistance x(1 + {v}/100).\nPOISON craft: needs 8; poison level {} (7 x skill / 100, 1..7). Skill for poison merges.",
            (7 * v / 100).clamp(1, 7)
        ),
        19 => format!(
            "{}\nLowers the price of NPC services (training, brewing, forging) by the margin x {v}/100.",
            if grim_mod_training::on("barter_shops") {
                let b = v.clamp(0, 100);
                format!(
                    "!Shops: you buy {}.{}% cheaper and sell for as much more (10% at 100).\nItems a shop offers again at every visit keep their usual prices.",
                    b / 10,
                    b % 10
                )
            } else {
                "Does NOT change shop prices.".to_string()
            }
        ),
        17 => format!(
            "NEGOTIATE: d({v} + FEL) = d{} against two of the NPC's values; the result moves the NPC's mood.\nSome NPCs want Diplomacy 12 or more.",
            v + s.attr(7)
        ),
        28 => format!(
            "Lock puzzle: a wrong pairing strikes unless d(0..{v} + AGI/4 = {}) beats tries x 7 + lock level + 10.\nAfter lock level/3 strikes the trap goes off.",
            v + agi / 4
        ),
        18 => format!(
            "Lock puzzle: inspecting a pin shows its partner if d(0..{v} + INT/4 = {}) beats lock level x 6.\nAdded to Assaying for tools, cloaks and containers.\n{}",
            v + int / 4,
            if crate::texts::fixes_on(&grim_mod_game_fixes::traps::ON) {
                format!(
                    "Disarms a trapped lock on PICK LOCK before it goes off: d({}) above lock level x 5 (game-fixes trap_disarm; not in the original game).",
                    v + int / 4
                )
            } else {
                "- Cannot disarm traps (the game's text says it can).".to_string()
            }
        ),
        36 => format!(
            "STEAL from NPCs: d({v} + AGI/10 = {}) against the NPC's guard (10 or more). Failing may get you caught and sours the NPC.",
            v + agi / 10
        ),
        11 => format!(
            "Each climber rolls d{v} + {v}/10 + d{agi} + AGI/20 (+ Spider Scale); it must reach 6 x the climb's difficulty. One failure fails the climb."
        ),
        15 => format!(
            "!Each step: {} chance to spot secrets and safe havens.\nCan name a lock's trap spell before you pick it.",
            pct(f64::from(v) / 2.0)
        ),
        45 => format!(
            "!Each step in deep water costs {}% of current Vitality (at least 1). At 0 Vitality you drown.\nWater Walking avoids it.",
            100 - v.min(90)
        ),
        0 => "The hidden racial skill used by the racial power (Special). It never shows on the sheet.\n- game-fixes racial_power and racial_skill_training change how it works.".to_string(),
        _ => crate::combat::skill_text(n, s),
    }
}

/// Astral Vision, with what the astral-vision mod adds.
fn astral(v: i32, foes: bool, walls: bool) -> String {
    let mut b = format!("!Luma resistance x(1 + {v}/100).");
    if foes {
        b += &format!(
            "\nSees through a foe's Invisibility or Blink {}% of the time; if not, the usual check follows.",
            v.clamp(0, 100)
        );
    }
    if walls {
        b += &format!(
            "\nIllusory walls of difficulty up to {} turn see-through (1 to 100, fixed for each wall; the party's best counts).",
            v.clamp(0, 100)
        );
    }
    if !foes && !walls {
        b += "\nNo other use found in the code (map events may test it).";
    }
    b
}

/// What trains the skill by use, with the points each event gives (guide/content/skills.md "Training by use";
/// the training mod's rules: mods/training/src/rules.rs). `on` = whether a training setting is in force,
/// `disarm` = game-fixes trap_disarm.
pub fn training(n: usize, on: &dyn Fn(&str) -> bool, disarm: bool) -> String {
    let pick = |setting: &str, with: &str, without: &str| {
        if on(setting) { with } else { without }.to_string()
    };
    const TEACHER: &str = "Use never trains it; a teacher can.";
    const NOTHING: &str = "Nothing trains it: only skill points raise it.";
    match n {
        5 | 8 | 10 | 13 | 20 | 26 | 29 | 37 | 38 | 42 | 44 | 47 => pick(
            "train_weapon_hits",
            "Trains on each hit (1 point) and kill (3), rarely on a miss (1, WIS check).",
            "Trains on each kill (3 points), rarely on a miss (1, WIS check). Hits teach nothing.",
        ),
        // The game never reaches its "it worked" branch (reason 0x19); the training mod does (docs/re/skills.md).
        1 | 43 | 46 => pick(
            cast_setting(n),
            "When your class casts with it: trains on a cast that works (2 points, INT check) or fizzles (1, WIS check).",
            "Trains on a fizzle when your class casts with it (1 point, WIS check). A cast that works teaches nothing.",
        ),
        34 => pick(
            cast_setting(n),
            "Trains on a cast that works when your class casts with it (1 point, INT check). A fizzle teaches nothing.",
            "Casting never trains it: only skill points raise it.",
        ),
        23 | 24 | 32 | 48 => "Trains on each use in combat that doesn't fizzle (1 point).".into(),
        2 => pick(
            "train_ancient_history",
            "Trains when it helps identify an item (1 point), and with a teacher.",
            TEACHER,
        ),
        3 => pick(
            "train_ninjitsu",
            "Trains on fist hits (1 point, one time in four), and with a teacher.",
            TEACHER,
        ),
        40 => pick(
            "train_iron_hands",
            "Trains on fist hits (1 point, one time in four), and with a teacher.",
            TEACHER,
        ),
        4 => "Trains on each Spell Tome scribed (4 points) and on a failure that ends in madness (3).".into(),
        6 => "Trains on each item it identifies (1 point).".into(),
        7 => pick(
            "train_astral_vision",
            "Trains when you resist a foe's spell (1 point; 3 for a Luma one).",
            NOTHING,
        ),
        9 => pick(
            "train_backstabbing",
            "Trains on each backstab (3 points), and with a teacher.",
            TEACHER,
        ),
        11 => "Trains on a climb you pass (3 points, INT check), rarely on one you fail (1, WIS check).".into(),
        12 => "Trains on each successful HIDE (1 point).".into(),
        14 => pick(
            "train_deflection",
            "Trains each time it helps parry a blow (1 point).",
            NOTHING,
        ),
        15 => "Trains on each secret or safe haven you spot while walking (1 point).".into(),
        16 => pick(
            "train_iajitsu",
            "Trains when a foe parries your blow (1 point) and when you shatter an item (3).",
            NOTHING,
        ),
        17 => "Trains on each truce (2 points).".into(),
        18 => match (on("train_inspection"), disarm) {
            (true, true) => {
                "Trains on each trap disarmed and when it helps identify an item (1 point each), and with a teacher.".into()
            }
            (true, false) => {
                "Trains when it helps identify an item (1 point), and with a teacher.".into()
            }
            (false, true) => "Trains on each trap disarmed (1 point), and with a teacher.".into(),
            (false, false) => TEACHER.into(),
        },
        19 => pick(
            "train_barter",
            "Trains on each purchase or sale in a shop (1 point).",
            NOTHING,
        ),
        21 => pick(
            "train_evasion",
            "Trains on a dodged blow (1 point, one time in three), when it saves you on a RETREAT (3), and with a teacher.",
            NOTHING,
        ),
        22 => pick(
            "train_nature_lore",
            "Trains when you use a plant or part in combat (2 points) and when it helps identify an item (1).",
            "Trains when you use a plant or part in combat (2 points).",
        ),
        25 => "Trains on each frenzy hit that adds its damage (1 point).".into(),
        27 => "Trains on each lethal blow (1 point).".into(),
        28 => "Trains on each lock picked (1 point).".into(),
        30 => pick(
            "train_mephistics",
            "Trains on each POISON craft or merge that uses it (2 points), and with a teacher.",
            TEACHER,
        ),
        31 => {
            let mut t =
                "Trains when you resist a Mental (3 points) or Mesmeric (2) attack.".to_string();
            if on("train_meditation_rest") {
                t += " A rest of 4 hours or more may give 1 point (WIS check).";
            }
            t
        }
        33 => "Trains on each new kind of monster you name (1 point).".into(),
        35 => pick(
            "train_accuracy",
            "Trains on each kill with THROW or SHOOT (3 points).",
            NOTHING,
        ),
        36 => "Trains on each successful STEAL (1 point).".into(),
        39 => "Trains on each spellbook copied (1 point).".into(),
        41 => pick(
            "train_shield",
            "Trains when you parry a blow while shielding yourself or another (1 point).",
            NOTHING,
        ),
        45 => "Trains on each step from land into deep water (1 point).".into(),
        49 => pick(
            "train_metallurgy",
            "Trains on each FORGE craft (2 points) and when it helps identify armour (1), and with a teacher.",
            TEACHER,
        ),
        _ => String::new(),
    }
}

/// The training mod's setting for a cast that works with casting skill `n`.
pub fn cast_setting(n: usize) -> &'static str {
    match n {
        1 => "train_alchemistry",
        34 => "train_necromancy",
        43 => "train_sorcery",
        46 => "train_litany",
        _ => "",
    }
}

/// The training mod's cost formula at this skill, when it changes the pace here.
fn cost_line(s: &grim_mod_training::scale::Scale, n: u8, base: i32) -> String {
    let c = s.cost(base);
    if !s.covers(n) || (c - 1.0).abs() < 0.005 {
        return String::new();
    }
    format!("\nTraining cost at this level: x{c:.2} (lessons unchanged).")
}

/// What trains a casting skill the character's class does not cast with (its casts train its own skill): only a
/// Wizard's Alchemistry has a number per +1 here, from the training mod.
fn off_class_casting(n: usize, k: &Skill, on: &dyn Fn(&str) -> bool) -> String {
    let merges = n == 1 && on("train_alchemistry_wizard") && k.threshold > 0;
    if k.cast_threshold > 0 {
        let how = match (n, on(cast_setting(n))) {
            (34, _) => "a spell cast with it that works (1 point, INT check)",
            (_, true) => {
                "a spell cast with it that works (2 points, INT check) or fizzles (1, WIS check)"
            }
            _ => "a fizzled spell cast with it (1 point, WIS check)",
        };
        let mut b = format!("Trains on {how}; {} points per +1.", k.cast_threshold);
        if merges {
            b += " Also on each merge that uses it (3 points), and with a teacher.";
        }
        b
    } else if n == 1 && on("train_alchemistry_wizard") {
        "Trains on each merge that uses it (3 points), and with a teacher.".into()
    } else {
        "Your class doesn't cast with it, so use never trains it.".into()
    }
}

/// Which spells the casting-skill mod casts with this casting skill.
fn own_spells(n: usize, s: &Snap) -> String {
    use grim_mod_casting_skill::Rule;
    let books = match n {
        43 => "Sorcery and Sage",
        46 => "Holy",
        34 => "Unholy",
        _ => "Pagan",
    };
    let when = match s.casting_rule {
        Rule::Higher => " when it is higher than your class's casting skill",
        _ => ", even when your class's casting skill is higher",
    };
    if s.casting_skill == n as u8 {
        match s.casting_rule {
            Rule::Higher => {
                "Casts every spell, unless the skill of a book the spell is in is higher.\n".into()
            }
            _ => format!("Casts {books} spells, and spells whose own skill you don't know.\n"),
        }
    } else {
        format!("If known, casts {books} spells{when}.\n")
    }
}

/// Chance in percent that d(skill) rolls below `need` (a fizzle, 0x5BA190).
pub fn fizzle(skill: i32, need: i32) -> f64 {
    if skill < 1 {
        return 100.0;
    }
    let low = (need - 1).clamp(0, skill);
    100.0 * f64::from(low) / f64::from(skill)
}

pub fn describe(n: usize, s: &Snap) -> Option<(String, String)> {
    let name = SKILL_NAMES.get(n)?;
    let mut b = header(n, s);
    b += body(n, s).trim_end();
    // A class with 0 points per +1 never trains it, whatever happens (the header says so).
    let k = s.skills[n];
    if (k.threshold > 0 || k.cast_threshold > 0) && k.base < 100 {
        let fix = crate::texts::fixes_on(&grim_mod_game_fixes::traps::ON);
        let t = match n {
            1 | 34 | 43 | 46 if s.casting_skill != n as u8 => {
                off_class_casting(n, &k, &grim_mod_training::on)
            }
            _ => training(n, &grim_mod_training::on, fix),
        };
        if !t.is_empty() {
            b += &format!("\n{t}");
            // Not for a skill only a teacher or points can raise.
            if let Some(c) = grim_mod_training::scale_shown().filter(|_| t.starts_with("Trains")) {
                b += &cost_line(c, n as u8, k.base.into());
            }
        }
    }
    Some((
        format!("{} ({})", name.to_uppercase(), s.skills[n].value),
        b,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astral_vision_names_only_what_is_on() {
        assert!(astral(40, false, false).contains("No other use"));
        let t = astral(40, true, false);
        assert!(t.contains("Blink 40%") && !t.contains("wall") && !t.contains("No other use"));
        assert!(astral(130, false, true).contains("up to 100"));
    }

    #[test]
    fn every_skill_says_what_trains_it() {
        for on in [true, false] {
            for (n, name) in SKILL_NAMES.iter().enumerate().skip(1) {
                let t = training(n, &|_| on, on);
                assert!(t.ends_with('.'), "{name}: {t}");
            }
        }
        assert!(off_class_casting(1, &Skill::default(), &|_| true).contains("merge"));
        assert!(!off_class_casting(1, &Skill::default(), &|_| false).contains("merge"));
        assert!(!off_class_casting(43, &Skill::default(), &|_| true).contains("merge"));
        // The racial skill is hidden; game-fixes trains it.
        assert!(training(0, &|_| true, true).is_empty());
    }

    /// A Thaumaturge turned Wizard with the casting-skill mod: which books, the points and what trains.
    #[test]
    fn casting_skill_mod_shows_only_when_on() {
        use crate::snap::Snap;
        use grim_mod_casting_skill::Rule;
        let k = |value| Skill {
            base: value as u8,
            value,
            flags: 3 | 2 << 2,
            ..Skill::default()
        };
        let mut s = Snap {
            casting_skill: 43,
            ..Snap::default()
        };
        s.skills[43] = Skill {
            threshold: 6,
            ..k(10)
        };
        s.skills[1] = k(80);
        let pagan = [0, 0, 0, 3, 0];
        assert_eq!(s.cast_skill(pagan), 43);
        let (_, off) = describe(1, &s).unwrap();
        assert!(
            off.contains("Never trains by use") && !off.contains("Pagan"),
            "{off}"
        );
        s.casting_rule = Rule::Higher;
        s.skills[1].cast_threshold = 6;
        assert_eq!(s.cast_skill(pagan), 1);
        let (_, on) = describe(1, &s).unwrap();
        assert!(
            on.contains("of 6 points to the next +1, from casts only"),
            "{on}"
        );
        assert!(on.contains("casts Pagan spells when it is higher"), "{on}");
        assert!(
            on.contains("Trains on a fizzled spell cast with it"),
            "{on}"
        );
        assert!(!on.contains("Never trains"), "{on}");
        // A class number of its own (the training mod's, for merges) shows next to the casts'.
        s.skills[1].threshold = 28;
        let (_, both) = describe(1, &s).unwrap();
        assert!(
            both.contains("of 28 points to the next +1; 6 when a cast trains it"),
            "{both}"
        );
        // Necromancy casts Unholy spells, but casting never trains it.
        s.skills[34] = k(80);
        let (_, necro) = describe(34, &s).unwrap();
        assert!(
            necro.contains("Unholy") && necro.contains("Never trains by use"),
            "{necro}"
        );
        assert!(!necro.contains("Trains on a fizzled"), "{necro}");
        // With the training mod's switch for the skill, a cast that works trains too; each switch is its own.
        s.skills[34].cast_threshold = 10;
        let on = |x: &str| x == "train_necromancy";
        let t = off_class_casting(34, &s.skills[34], &on);
        assert!(
            t.contains("that works (1 point") && t.contains("10 points per +1"),
            "{t}"
        );
        assert!(!off_class_casting(1, &s.skills[1], &on).contains("that works"));
        assert!(
            off_class_casting(1, &s.skills[1], &|x| x == "train_alchemistry").contains("works (2")
        );
        s.casting_rule = Rule::Strict;
        let (_, strict) = describe(1, &s).unwrap();
        assert!(
            strict.contains("even when your class's casting skill is higher"),
            "{strict}"
        );
    }

    #[test]
    fn cost_line_shows_only_a_changed_pace() {
        use grim_mod_training::scale::{Scale, Scope};
        let s = Scale {
            top: 5,
            scope: Scope::Combat,
            ..Scale::DEFAULT
        };
        assert!(cost_line(&s, 40, 50).contains("x3.00"));
        assert!(cost_line(&s, 40, 0).is_empty());
        assert!(cost_line(&s, 28, 50).is_empty());
        assert!(cost_line(&Scale::DEFAULT, 40, 50).is_empty());
    }

    /// Every training rule changes its skill's line, and names a setting the mod has.
    #[test]
    fn each_training_rule_shows() {
        use grim_mod_training::rules::{R_HIT, RULES, SETTINGS, WEAPON_SKILLS};
        for r in RULES {
            assert!(SETTINGS.contains(&r.setting));
            let skills: Vec<u8> = if r.reason == R_HIT {
                WEAPON_SKILLS.to_vec()
            } else {
                vec![r.skill]
            };
            for k in skills {
                let n = usize::from(k);
                assert_ne!(
                    training(n, &|x| x == r.setting, false),
                    training(n, &|_| false, false),
                    "{} / {}",
                    r.setting,
                    SKILL_NAMES[n]
                );
            }
        }
    }
}
