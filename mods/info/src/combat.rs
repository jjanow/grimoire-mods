//! Resistances, conditions, armour values, equipment slots and combat skills: docs/re/combat.md (and
//! character.md for the condition modifier bug).

use crate::explore::{CONDITION_NAMES, RESIST_NAMES};
use crate::snap::Snap;
use crate::texts::pct;

/// The review screen's condition rows (UNCONS ... PARALY, PROTEC) as condition numbers.
pub const COND_ROWS: [usize; 17] = [
    7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 26,
];

const RESIST_USE: [&str; 17] = [
    "",
    "Lethal Blow, waking from stone, Nausea, Disease, Black Plague, Slow, Knockout, life and vitality drains.",
    "Death Gaze, Finger of Death, Banish Undead, Holy Word, Polymorph.",
    "Magic Missile, Silence, Fizzle Field, AntiMagic, Magic Drain.",
    "Shrill Sound.",
    "Fear, Confusion, Insanity, Mind Flay, Dread; keeping control while Berserk.",
    "Sleep, Charm, Phantasm, Rainbow Rays, Lycanthrope fits.",
    "Blindness, Blinding Flash, Solar Flare, Midnight Sphere.",
    "Poison: spells, poisoned weapons and the poison damage each step.",
    "Fire spells (Fireball ...).",
    "Cold spells (Cone of Cold ...).",
    "Air spells (Stinking Cloud, Suffocate ...).",
    "Water spells (Wither ...).",
    "Earth spells (Flesh to Stone, Earthquake ...).",
    "Acid Cloud, Insect Swarm, Irritation.",
    "Lightning spells (Lightning Bolt ...).",
    "Paralysis and the Hold spells; breaking free when hit.",
];

/// Chance in percent that rand(1..x) < rand(1..y): the penetration and parry contests (combat.md).
pub fn below(x: i32, y: i32) -> f64 {
    if x < 1 || y < 1 {
        return 0.0;
    }
    let (x, y) = (f64::from(x), f64::from(y));
    100.0
        * if y <= x {
            (y - 1.0) / (2.0 * x)
        } else {
            1.0 - (x + 1.0) / (2.0 * y)
        }
}

pub fn resist(n: usize, s: &Snap) -> Option<(String, String)> {
    let name = RESIST_NAMES.get(n)?;
    let v = s.resist[n];
    let mut b = format!("!{v}");
    if v >= 240 {
        b += ": immune (240 or more always saves).\n";
    } else {
        b += &format!(
            ": an attack of 50 with no bonus lands {} of the time.\n",
            pct(crate::combat::save_fail(v, 0, 50))
        );
    }
    b += &format!(
        "!{}.\n",
        crate::temp::resist_line(n, &|k| crate::skills::SKILL_NAMES[k].to_string(), s)
    );
    if let Some((name, x)) = crate::temp::resist_effect(n, s) {
        b += &format!("!Temporary: {name} adds {x} on top against spells (whole party).\n");
    }
    b += "Save: the effect lands when d(resistance + its bonus) rolls below its attack (spells: power x 30 x caster skill / 100).\n";
    b += "Many damage spells also cut the damage by the resistance in percent (all of that part at 100).\n";
    b += &format!("Used against: {}\n", RESIST_USE[n]);
    match n {
        4..=6 => {
            b += &format!(
                "Meditation multiplies it: x(1 + {}/100).\n",
                s.skills[31].value
            )
        }
        7 => {
            b += &format!(
                "Astral Vision multiplies it: x(1 + {}/100).\n",
                s.skills[7].value
            )
        }
        8 => {
            b += &format!(
                "Mephistics multiplies it: x(1 + {}/100).\n",
                s.skills[30].value
            )
        }
        _ => {}
    }
    b += "- After a save, a CON check may add 1 for good (up to 60). The bar is full at 100; saves keep improving to 239.";
    Some((format!("{} RESISTANCE", name.to_uppercase()), b))
}

/// Chance in percent that an attack lands: rand(resistance + bonus) < attack.
pub fn save_fail(res: i32, bonus: i32, attack: i32) -> f64 {
    if attack < 1 {
        return 0.0;
    }
    if res >= 240 {
        return 0.0;
    }
    let r = (res + bonus).max(1);
    100.0 * f64::from((attack - 1).clamp(0, r)) / f64::from(r)
}

fn cond_text(n: usize) -> &'static str {
    match n {
        7 => "Loses every turn and can't dodge. Wears off by a tenth (at least 2) each period.",
        8 => {
            if crate::texts::fixes_on(&grim_mod_game_fixes::vitality::COLLAPSE_ON) {
                "Loses every turn and can't dodge. A hit usually wakes the sleeper. Vitality falling to 0, or below 10% of its maximum, can put you to sleep (CON check)."
            } else {
                "Loses every turn and can't dodge. A hit usually wakes the sleeper. Falling to 0 Vitality can put you to sleep."
            }
        }
        9 => {
            if crate::texts::fixes_on(&grim_mod_game_fixes::silence::SILENCE_ON) {
                "Can't talk or cast: SPELL and Autoheal are greyed on the action icon and in its list for a silenced party member, in combat and outside (game-fixes silence_blocks_spells). Stops monsters' spells. Wears off."
            } else {
                "Can't talk. Stops monsters' spells; party casting is not checked for it in this version. Wears off."
            }
        }
        10 => "At 50 or more: a Mental save each turn or the turn is lost. Wears off.",
        11 => {
            "At 25 or more: a Mental save each turn or the turn is lost; may also act on its own."
        }
        12 => "At 60 or more: a Caustic save each turn or the turn is lost.",
        13 => {
            "Attack skill halved; with Berserking the frenzy (MELEE) attack opens; a Mental save keeps you under control. Can't hide, shield, use or equip."
        }
        14 => "At 30 or more: a System save each turn or the turn is lost.",
        15 => "At 75 or more: a Luma save each turn or the turn is lost. Can't hide or shield.",
        16 => {
            if crate::texts::fixes_on(&grim_mod_game_fixes::turnloss::TURNS_ON) {
                "Armour +50. Never wears off by itself; at 10 or more it may bring Disease (System save).\nEach turn it is lost with a chance of the Curse value (game-fixes curse_encumbrance_turns)."
            } else {
                "Armour +50. Never wears off by itself; at 10 or more it may bring Disease (System save).\n- As coded, a cursed character loses every turn unless it passes a save it can hardly ever pass."
            }
        }
        17 => {
            "Each step at 1 or more: a Toxin save or lose 4d6 hitpoints; at 90 or more a Toxin save each turn or the turn is lost. Wears off."
        }
        18 => "A Mesmeric save each turn or the turn is lost; may act for the charmer.",
        19 => {
            "Never wears off by itself. At 20 or more it may bring Blindness, Insanity, Paralysis or Irritation (saves); at 90 or more a System save each turn or the turn is lost."
        }
        20 => "At 75 or more: a Mental save each turn or the turn is lost; may act on its own.",
        21 => {
            "Loses every turn; armour +175. Never wears off by itself; a hit may break it (System save). Destiny may stop it setting in."
        }
        22 => "Loses every turn; armour +125. A hit may break it (Paralytic save). Wears off.",
        26 => {
            "Guards against one kind of foe: its attacks miss when your d(Protection) is at least their attack roll."
        }
        _ => "",
    }
}

pub fn condition_row(row: usize, s: &Snap) -> Option<(String, String)> {
    let n = *COND_ROWS.get(row)?;
    let c = s.cond[n];
    let mut b = String::new();
    if c.cur > 0 {
        b += &format!("!Now {} (bar full at 100).\n", c.cur);
    } else {
        b += "Not affected now.\n";
    }
    b += cond_text(n);
    b += "\n";
    if c.cur > 0 && c.period > 0 && !matches!(n, 16 | 19 | 21) {
        b += &format!(
            "Wears off {} every {} game minutes.\n",
            (c.cur / 10).max(2),
            c.period
        );
    }
    if matches!(n, 17..=22)
        && !crate::texts::fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON)
    {
        b += &format!(
            "- Game bug (as the code reads; game-fixes condition_modifiers fixes it): while active, its number is written over {}'s known/training byte, which can make that skill known or unknown.",
            crate::skills::SKILL_NAMES[n - 17]
        );
    }
    Some((CONDITION_NAMES[n].to_uppercase(), b))
}

pub fn armour(i: usize, s: &Snap) -> Option<(String, String)> {
    let v = *s.armour.get(i)?;
    // What a blow meets: Armorplate counts on top of TAC, past its limit of 125.
    let tac = s.armour[0] + s.armorplate();
    let plate = if s.armorplate() > 0 {
        format!(
            "!Temporary: Armorplate {} on top (whole party): {tac} against blows.\n",
            s.armorplate()
        )
    } else {
        String::new()
    };
    let (title, text) = match i {
        0 => (
            "TAC: TOTAL ARMOUR",
            format!(
                "!{v} = NAC + BAC + CAC + IAC + MAC (-125..125).\nArmour never lowers damage: it stops whole hits. A blow that isn't dodged or parried is stopped when d(attacker's strike) rolls below d(TAC + the armour of the piece struck against that kind of attack).\nStrike = STR x Vitality/100 + d(weapon skill).\nThe party's Armorplate counts on top of TAC; casts add up, and it drops by 1 with each attack, round or step.\n{plate}!Against strike 60: {} stopped; strike 100: {}.",
                pct(below(60, tac)),
                pct(below(100, tac))
            ),
        ),
        1 => (
            "IAC: ITEM ARMOUR",
            format!(
                "!{v}: the sum of the numbers by each slot (the item's armour plus its forge level).\nEvery worn piece counts, wherever the hit lands. Each hit on a forged piece uses up one forge level."
            ),
        ),
        2 => (
            "NAC: NATURAL ARMOUR",
            format!(
                "!{v}: your race's hide (Drake 22, Feyfolk and Naga 20, Saurian 16, Rhattu and Vamphyr 12, most 10, Durendil 5, Aeorb 0). Counts in TAC."
            ),
        ),
        3 => (
            "BAC: BASE ARMOUR",
            format!(
                "!{v}: from your class (Jester and Assassin 20; Warrior, Ranger, Rogue, Templar, Berserker, Metalsmith, Pirate 10; casters and Bard 0). Counts in TAC."
            ),
        ),
        4 => (
            "CAC: CONDITION ARMOUR",
            format!(
                "!{v}: temporary, from current conditions (Curse +50, Paralysis +125, Petrification +175). Counts in TAC."
            ),
        ),
        5 => (
            "MAC: MAGIC ARMOUR",
            format!(
                "!{v}: temporary, from Bless. It fades: 10% is lost each time game time passes.\nArmorplate is not in here: it counts on top of TAC."
            ),
        ),
        _ => return None,
    };
    Some((title.to_string(), text))
}

/// Review slot labels (HEAD, UPPER, ARMS, LOWER, FEET, ADORN, PRIME, ALTER, RING) as `@EQUIP` locations.
pub const SLOT_LOCATIONS: [u8; 9] = [1, 3, 2, 4, 5, 9, 6, 7, 8];

pub fn slot(i: usize, s: &Snap) -> Option<(String, String)> {
    let loc = usize::from(*SLOT_LOCATIONS.get(i)?);
    let name = crate::review::SLOTS[i];
    let mut b = String::new();
    match s.worn.get(loc).and_then(|w| w.as_ref()) {
        Some(item) => b += &crate::items::describe(item),
        None => b += "Nothing worn here.\n",
    }
    b += &format!(
        "\n!This slot adds {} to IAC.\n",
        s.slot_armour.get(loc).copied().unwrap_or(0)
    );
    b += "- The piece struck by a hit adds its armour against that attack once more: for most races the LOWER piece (UPPER on weak rolls); HEAD, ARMS and FEET are never the piece struck.";
    Some((name.to_string(), b))
}

/// Combat skills (everything skills.rs does not cover).
pub fn skill_text(n: usize, s: &Snap) -> String {
    let v = s.skills[n].value;
    let agi = s.attr(6);
    match n {
        8 | 13 | 20 | 26 | 29 | 37 | 44 | 10 | 5 | 38 => format!(
            "Weapon skill for weapons that name it.\nTo-hit: added in full to AGI + to-hit bonuses.\nStrike: d{v} is added to STR x Vitality/100 (beats parries and armour).\n{}\nHalved in frenzy (MELEE) or while Berserk.",
            if crate::texts::fixes_on(&grim_mod_game_fixes::attack::HIT_LOCATIONS_ON) {
                format!("Hit location on monsters: d{v} + d(AGI) (blows on the party land by a fixed spread: Upper 30%, Lower 30%, Arms 15%, Feet 15%, Head 10%).")
            } else {
                format!("Hit location: d{v} + d(AGI).")
            }
        ),
        47 => "The skill of every THROW attack, whatever the item names. Used as the weapon skill (to-hit, strike, hit location).".to_string(),
        35 => format!("Added to the weapon skill for THROW and SHOOT attacks (+{v}), so it counts in to-hit, strike and hit location."),
        42 => "Weapon skill for fists and natural attacks. Ninjitsu and Iron Hands add extra damage dice to them.".to_string(),
        3 => format!(
            "Bare hands only. Each round an AGI check against d50 ({} for you) gives {} extra sets of all attacks (4 x skill / 100, max 4).\nFist hits get 4 x the dice count in extra dice, each landing when d{v} beats d100.",
            pct(crate::texts::chance_ge(agi, 50)),
            (4 * v.min(100) / 100)
        ),
        40 => format!(
            "Fist hits get 8 x the dice count in extra dice, each landing when d{v} beats d100.\nWith something in the left hand (not Berserk): 4 x d{v}/100 extra sets of attacks (0..4)."
        ),
        25 => format!(
            "Opens the frenzy (MELEE) attack: 2 x the dice count in extra dice, each landing when d({v} + to-hit) beats d100.\nHelps the Mental save that keeps a Berserk character under control.\n{}",
            if crate::texts::fixes_on(&grim_mod_game_fixes::combat::BERSERK_SETS_ON) {
                "While Berserk with something in the left hand: an AGI check against d50 each round gives 1..2 extra sets of attacks, a failed one 4 x d(Berserking)/100 (0..4)."
            } else {
                "- The Berserk extra-attack branch reads inverted in the code."
            }
        ),
        9 => format!(
            "While you are hidden or invisible and the foe is not: d{v} beating d(foe's AGI) doubles the weapon dice; winning a second roll triples them."
        ),
        27 => lethal_text(v),
        16 => format!("When a foe parries your blow with a FRAGILE item: d{v} above its toughness + 1 shatters it."),
        14 => "While holding a weapon or shield it adds to your parry: a blow is parried when d(parry) beats the attacker's strike.".to_string(),
        41 => format!(
            "SHIELD the ally beside you (your row of portraits; the order holds for no one else): attackers who fail an AGI check against {v} hit you instead.\nShield yourself: AGI + {v} = {} joins your parry (needs something in hand).",
            agi + v
        ),
        21 => {
            if crate::texts::fixes_on(&grim_mod_game_fixes::combat::EVASION_ON) {
                format!(
                    "While you RETREAT, a foe can strike you only if your d(AGI + Evasion) falls short of its AGI (you: {agi} + {v})."
                )
            } else {
                "Has no effect in this version of the game: it is stored when retreating but never used.".to_string()
            }
        }
        12 => format!(
            "HIDE (needs another standing party member): hidden if d({v} + 2 x standing allies) >= d100. Hidden, you can backstab; foes test their IQ against {} to see you.",
            v + 1
        ),
        _ => String::new(),
    }
}

/// Lethal Blow as it plays, with the lethal-blow mod's options in force.
fn lethal_text(v: i32) -> String {
    use grim_mod_lethal_blow as lb;
    if let Some(tu) = lb::tuning() {
        return lethal_tuned(v, tu);
    }
    let on = |f: &std::sync::atomic::AtomicBool| crate::texts::fixes_on(f);
    let pct = if on(&lb::PRE_HIT_ON) {
        "hitpoint % before the hit"
    } else {
        "hitpoint %"
    };
    let mut t = format!(
        "With a LETHAL weapon (or an Assassin or Jester bare-handed at 75+): after a hit, if d{v} beats the foe's {pct} it must make a System save or die outright."
    );
    if on(&lb::DIFFICULTY_ON) {
        t.push_str(&format!(
            "\nEach DIFFICULTY LEVEL above NOVICE adds {} to the foe's save.",
            lb::per_level()
        ));
    }
    if on(&lb::ONCE_ON) {
        t.push_str("\nOne try per round, however many hits land.");
    }
    t
}

/// Lethal Blow with the lethal-blow mod's tuning mode in force: your blows on foes as tuned (or as the game has
/// them when the tuning covers only the party), then a line on foes' blows on you.
fn lethal_tuned(v: i32, tu: &grim_mod_lethal_blow::Tuning) -> String {
    use grim_mod_lethal_blow::Side;
    let mine = tu.targets.covers(false);
    let l = if mine { tu.skill(v) } else { v };
    let pct = if mine && tu.before {
        "hitpoint % before the hit"
    } else {
        "hitpoint %"
    };
    let mut t = if l < 1 {
        "With a LETHAL weapon: no lethal blows (the tuning counts none of your skill).".to_string()
    } else {
        format!(
            "With a LETHAL weapon (or an Assassin or Jester bare-handed at 75+): after a hit, if d{l} beats the foe's {pct} it must make a System save or die outright."
        )
    };
    if mine && l >= 1 {
        if tu.skill_percent != 100 {
            t.push_str(&format!(
                "\nTuning counts {}% of your skill ({v}).",
                tu.skill_percent
            ));
        }
        if tu.save_bonus > 0 {
            t.push_str(&format!("\nThe foe's save gets +{}.", tu.save_bonus));
        }
        if tu.difficulty_bonus > 0 && tu.difficulty_side.covers(false) {
            t.push_str(&format!(
                "\nEach DIFFICULTY LEVEL above NOVICE adds {} to the foe's save.",
                tu.difficulty_bonus
            ));
        }
        if tu.max_chance < 100 {
            t.push_str(&format!(
                "\nAt most a {}% kill chance per hit.",
                tu.max_chance
            ));
        }
        if tu.tries > 0 {
            t.push_str(&format!(
                "\n{} per round, however many hits land.",
                if tu.tries == 1 {
                    "One try".to_string()
                } else {
                    format!("{} tries", tu.tries)
                }
            ));
        }
    }
    t.push_str(match tu.targets {
        Side::Both => "\nFoes' lethal blows on you follow the same tuning.",
        Side::Foes => "\nFoes' lethal blows on you are as the game has them.",
        Side::Party => {
            "\nThe tuning applies to foes' lethal blows on you; yours are as the game has them."
        }
    });
    t
}
