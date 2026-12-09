//! Skill descriptions: docs/re/skills.md (non-combat and magic skills) and docs/re/combat.md (combat skills).
//! Every panel starts with the value the game uses (0x5F0020: base + item bonus + temporary bonus, 0..200) and
//! this character's training progress (GPC.DBS threshold for the class).

use crate::snap::Snap;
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
            "!{} = base {} + items {} + other {} (max 200).\n",
            k.value, k.base, k.item, k.other
        );
    } else {
        b += &format!("!{} (base; items and spells can add, max 200).\n", k.value);
    }
    if k.threshold == 0 {
        b += "Never trains by use for this class.\n";
    } else if k.base >= 100 {
        b += "Base 100: trained to the top.\n";
    } else {
        b += &format!(
            "Training: {} of {} points to the next +1 ({}).\n",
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
            b += "Trains when you cast (2 points) or fizzle (1).";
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
            b += "Outside combat items always work at full strength. +1 training point per use in combat.";
            b
        }
        4 => format!(
            "Scribing Spell Tomes: works when d{v} >= the tome's power.\nA failed scribe can drive you mad (6d6 Insanity) unless Meditation or a Mental save holds.\nNot used for casting."
        ),
        39 => format!(
            "Copy a spellbook into your spells (outside combat): works when d{v} >= the book's power. The book's type must be identified.\nCraft books need Scribe at least their level."
        ),
        6 => format!(
            "Identify: {v} + the item's lore skill + Identify spells >= the item's difficulty. No roll: you can or you can't.\nImproved Identify adds its power and opens the Super ID page.\nTrains on each item identified."
        ),
        2 => "Added to Assaying for artifacts, tablets and old books.\nMap events may test it.\nTrains only with a teacher.".to_string(),
        22 => "Added to Assaying for plants and organic items.\nSkill for some herb merges.".to_string(),
        33 => format!(
            "In combat, names unknown monsters: d({v} + Identify spells + a per-monster bonus) >= the monster's lore level. A named monster type stays known.\nAlso added to Assaying for some items.\n+1 training point per monster named."
        ),
        49 => format!(
            "Added to Assaying for armour.\nFORGE craft: needs Metallurgy 12; the armour gets +{} armour points (7 x skill / 100, 1..7), -1 each time that piece is hit.\nTrains only with a teacher.",
            (7 * v / 100).clamp(1, 7)
        ),
        31 => format!(
            "!Sonic, Mental and Mesmeric resistance x(1 + {v}/100).\nGuards against Spell Tome madness.\nTrains when you resist Mental or Mesmeric attacks."
        ),
        7 => format!(
            "!Luma resistance x(1 + {v}/100).\nNo other use found in the code (map events may test it).\nTrains only with a teacher."
        ),
        30 => format!(
            "!Toxin resistance x(1 + {v}/100).\nPOISON craft: needs 8; poison level {} (7 x skill / 100, 1..7). Skill for poison merges.\nTrains only with a teacher.",
            (7 * v / 100).clamp(1, 7)
        ),
        19 => format!(
            "Does NOT change shop prices.\nLowers the price of NPC services (training, brewing, forging) by the margin x {v}/100.\nNever trains by use."
        ),
        17 => format!(
            "NEGOTIATE: d({v} + FEL) = d{} against two of the NPC's values; the result moves the NPC's mood.\nSome NPCs want Diplomacy 12 or more.\nTrains on a truce.",
            v + s.attr(7)
        ),
        28 => format!(
            "Lock puzzle: a wrong pairing strikes unless d(0..{v} + AGI/4 = {}) beats tries x 7 + lock level + 10.\nAfter lock level/3 strikes the trap goes off.\n+1 training point per lock picked.",
            v + agi / 4
        ),
        18 => format!(
            "Lock puzzle: inspecting a pin shows its partner if d(0..{v} + INT/4 = {}) beats lock level x 6.\nAdded to Assaying for tools, cloaks and containers.\n{}",
            v + int / 4,
            if crate::texts::fixes_on(&grim_mod_game_fixes::traps::ON) {
                format!(
                    "Disarms a trapped lock on PICK LOCK before it goes off: d({}) above lock level x 5 (game-fixes trap_disarm; not in the original game). Trains on each trap disarmed and with a teacher.",
                    v + int / 4
                )
            } else {
                "- Cannot disarm traps (the game's text says it can). Trains only with a teacher.".to_string()
            }
        ),
        36 => format!(
            "STEAL from NPCs: d({v} + AGI/10 = {}) against the NPC's guard (10 or more). Failing may get you caught and sours the NPC.",
            v + agi / 10
        ),
        11 => format!(
            "Each climber rolls d{v} + {v}/10 + d{agi} + AGI/20 (+ Spider Scale); it must reach 6 x the climb's difficulty. One failure fails the climb.\nTrains on success and failure."
        ),
        15 => format!(
            "!Each step: {} chance to spot secrets and safe havens.\nCan name a lock's trap spell before you pick it.\nTrains on each secret found.",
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
    b += &body(n, s);
    Some((
        format!("{} ({})", name.to_uppercase(), s.skills[n].value),
        b,
    ))
}
