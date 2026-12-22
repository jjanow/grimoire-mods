//! The spell window ("CHOOSE SPELL" when casting, "SCRIBE" when learning; spelbook.cpp). Everything here is from
//! docs/re/spell-window.md (SPELLDAT fields, the fizzle check 0x5BA190, the cost 0x5B4210) and spells.md (the
//! save gate 0x5BB750); the scripts' lines come from `script`.

use crate::snap::Snap;

/// The window's one pass (thiscall on the window, no arguments, plain `ret`; one caller, the run loop 0x60C3F0).
pub const WINDOW_PASS: u32 = 0x0060_BD50;
pub const WINDOW_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];

/// Window fields.
pub const W_SPELL: usize = 0x30;
pub const W_POWER: usize = 0x34;
pub const W_POINTS: usize = 0x38;
pub const W_MODE: usize = 0x40;
pub const W_SET: usize = 0x44;
pub const W_SCRIBE: usize = 0x4D;
pub const W_GROUND: usize = 0x4E;
pub const W_WATER: usize = 0x4F;
/// Widgets: 12 school buttons, 7 dice, the spell list, the icon row, the POWER LEVEL ball.
pub const W_SCHOOLS: usize = 0x76;
pub const W_DICE: usize = 0xAA;
pub const W_LIST: usize = 0xC6;
pub const W_ICONS: usize = 0xCE;
pub const W_BALL: usize = 0xD2;
/// The caster's known-spell set lies at record +0x35D (cast mode: window +0x44 points there).
pub const KNOWN_SET: usize = 0x35D;

pub const SCHOOLS: [&str; 13] = [
    "",
    "Fire",
    "Frost",
    "Air",
    "Water",
    "Earth",
    "Spirit",
    "Psychic",
    "Astral",
    "Infernal",
    "Necromantic",
    "Arcane",
    "Eliki",
];
const BOOKS: [&str; 5] = ["Sorcery", "Holy", "Unholy", "Pagan", "Sage"];
const TARGETS: [&str; 10] = [
    "the caster",
    "one comrade",
    "the whole party",
    "one enemy",
    "one enemy group",
    "all enemies",
    "special",
    "a lasting party effect",
    "a summoning",
    "an illusion",
];

/// One SPELLDAT.DBS record (16 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dat {
    pub save: u8,
    pub books: [u8; 5],
    pub cost: u8,
    pub school: u8,
    pub target: u8,
    pub fizzle: u8,
    pub backfire: u8,
    pub flags: u32,
}

impl Dat {
    pub fn from(r: &[u8; 16]) -> Self {
        Self {
            save: r[1],
            books: [r[2], r[3], r[4], r[5], r[6]],
            cost: r[7],
            school: r[8],
            target: r[9],
            fizzle: r[10] & 0xF,
            backfire: r[10] >> 4,
            flags: u32::from_le_bytes([r[12], r[13], r[14], r[15]]),
        }
    }
    /// The save bonus (0x60D440): 25 × (k + 1) for each of bits 24 + k (k 0..5) set.
    pub fn bonus(&self) -> i32 {
        (0..6)
            .filter(|k| self.flags >> (24 + k) & 1 == 1)
            .map(|k| 25 * (k + 1))
            .sum()
    }
    pub fn bit(&self, n: u32) -> bool {
        self.flags >> n & 1 == 1
    }
}

/// rand(n) is 1..n (0 when n < 1); the chance that it rolls below `t`.
fn below(n: i32, t: i32) -> f64 {
    if n < 1 {
        return if t > 0 { 1.0 } else { 0.0 };
    }
    (f64::from(t - 1) / f64::from(n)).clamp(0.0, 1.0)
}

/// Chance of a fizzle (0x5BA190 step 7): rand(skill) < d + power + Fizzle Field; d = 0 never fizzles.
pub fn fizzle(d: &Dat, power: i32, skill: i32, field: i32) -> f64 {
    if d.fizzle == 0 {
        0.0
    } else {
        below(skill, i32::from(d.fizzle) + power + field)
    }
}

/// Chance that a fizzle becomes a backfire: a second rand(skill) < b + power.
pub fn backfire(d: &Dat, power: i32, skill: i32) -> f64 {
    if d.backfire == 0 {
        0.0
    } else {
        below(skill, i32::from(d.backfire) + power)
    }
}

/// The save gate's attack: power × 30 × skill / 100.
pub fn attack(power: i32, skill: i32) -> i32 {
    power * 30 * skill / 100
}

/// Chance a target with resistance `res` fails its save: rand(res + bonus) < attack; 240 or more always saves.
pub fn hit(attack: i32, res: i32, bonus: i32) -> f64 {
    if attack < 1 || res >= 240 {
        0.0
    } else {
        below(res + bonus, attack)
    }
}

fn pct(p: f64) -> String {
    format!("{:.0}%", 100.0 * p)
}

/// What the panel knows about the window.
#[derive(Clone, Debug, Default)]
pub struct Win {
    pub spell: Option<u8>,
    pub power: Option<u8>,
    pub points: i32,
    pub mode: i32,
    pub scribe: bool,
    pub water: bool,
    pub ground: bool,
}

/// Where the pointer is in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Row(u8),
    School(u8),
    Die(u8),
    Icon(u8),
    Ball,
}

/// The caster's numbers for the formulas.
pub struct Caster<'a> {
    pub snap: &'a Snap,
    pub skill: i32,
    pub skill_name: &'a str,
    /// A fizzle can train that skill (never Necromancy, which lists no fizzle, nor one without points per +1).
    pub fizzle_trains: bool,
    /// A cast that works can too (the training mod's switch for that skill).
    pub cast_trains: bool,
}

impl<'a> Caster<'a> {
    /// The caster with the skill `d` is cast with; without a spell, the class's casting skill.
    pub fn new(snap: &'a Snap, d: Option<&Dat>) -> Self {
        let k = snap.cast_skill(d.map_or([0; 5], |d| d.books));
        let trains = snap.skills[k].threshold.max(snap.skills[k].cast_threshold) > 0;
        Self {
            snap,
            skill: snap.skills[k].value,
            skill_name: crate::skills::SKILL_NAMES[k],
            fizzle_trains: k != 34 && trains,
            cast_trains: trains && grim_mod_training::on(crate::skills::cast_setting(k)),
        }
    }
}

/// What happens to a terrain spell cast in the wrong place (game-fixes `terrain_spells`).
fn terrain_note() -> &'static str {
    if crate::texts::fixes_on(&grim_mod_game_fixes::terrain::ON) {
        ": elsewhere NOTHING HAPPENS and its points are spent"
    } else {
        ": elsewhere the game says NOTHING HAPPENS, but the spell works anyway"
    }
}

fn where_castable(d: &Dat) -> String {
    let m = d.flags & 0x3F;
    match (m & 1 != 0, m & 4 != 0) {
        (true, true) => "Cast while exploring and in combat.".into(),
        (true, false) => "Cast while exploring only.".into(),
        (false, true) => "Cast in combat only.".into(),
        _ => "Not castable by the party while exploring or in combat [?].".into(),
    }
}

/// The spell's panel: costs, chances, save, where it works, then the script's lines.
pub fn spell(
    id: u8,
    name: &str,
    d: &Dat,
    w: &Win,
    c: Option<&Caster>,
    lines: &[String],
    fixed: bool,
) -> (String, String) {
    let mut b = String::new();
    let school = SCHOOLS.get(usize::from(d.school)).copied().unwrap_or("?");
    let books: Vec<String> = (0..5)
        .filter(|&k| d.books[k] > 0)
        .map(|k| format!("{} {}", BOOKS[k], d.books[k]))
        .collect();
    b += &format!(
        "{school} school; target: {}. Spellbook circle: {}.\n",
        TARGETS.get(usize::from(d.target)).copied().unwrap_or("[?]"),
        if books.is_empty() {
            "none (monsters and items only)".into()
        } else {
            books.join(", ")
        }
    );
    b += &format!("Cost: {} spell points × power (1..7).", d.cost);
    if !w.scribe {
        b += &format!(" You have {}.", w.points);
    }
    b += "\n";
    b += &where_castable(d);
    if d.bit(22) {
        b += &format!(" Works only in water{}.", terrain_note());
        if u32::from(id) == grim_mod_game_fixes::terrain::HURRICANE
            && crate::texts::fixes_on(&grim_mod_game_fixes::terrain::SEA_ON)
        {
            b += " Ship decks count as water for it (the Intrepid and the Snark Mistress).";
        }
    }
    if d.bit(23) {
        b += &format!(
            " Works only on ordinary ground (not in water, not on the hazard floor Fire Walking guards against){}.",
            terrain_note()
        );
    }
    if d.bit(15) {
        b += " In water it is REVERSE CONDUCTED back at the caster.";
    }
    if d.bit(11) {
        b += " Enemy Mirror Mirage can reflect it.";
    }
    b += "\n";
    // Fizzle and save, per power, for this caster.
    if let Some(c) = c {
        let field = c.snap.cond[30].cur;
        let sk = c.skill;
        b += &format!("!{} skill {sk}", c.skill_name);
        if field > 0 {
            b += &format!(", Fizzle Field {field}");
        }
        b += "\n";
        if d.fizzle == 0 {
            b += "!Never fizzles.\n";
        } else {
            let f: Vec<String> = (1..=7).map(|p| pct(fizzle(d, p, sk, field))).collect();
            b += &format!("!Fizzle at power 1..7: {}\n", f.join(" "));
            if d.backfire > 0 {
                b += &format!(
                    "- A fizzle backfires on the caster if a second d(skill) < {} + power.\n",
                    d.backfire
                );
            }
        }
        if d.save > 0 {
            let a: Vec<String> = (1..=7).map(|p| attack(p, sk).to_string()).collect();
            b += &format!("!Save attack at power 1..7: {}\n", a.join(" "));
        }
    }
    if d.fizzle > 0 {
        b += &format!(
            "Fizzles when d(skill) < {} + power (+ Fizzle Field). Points are spent first.{}\n",
            d.fizzle,
            if c.is_none_or(|c| c.fizzle_trains) {
                " A fizzle can train the skill (Wisdom check)."
            } else {
                ""
            }
        );
    }
    if c.is_some_and(|c| c.cast_trains) {
        b += "A cast that works can train the skill (Intelligence check).\n";
    }
    if d.save > 0 {
        let res = crate::explore::RESIST_NAMES
            .get(usize::from(d.save))
            .copied()
            .unwrap_or("?");
        b += &format!(
            "Save vs {res}, bonus +{}: the target resists unless d(its {res} + {}) < power × 30 × skill / 100; 240+ always resists.\n",
            d.bonus(),
            d.bonus()
        );
        if let (Some(c), Some(p)) = (c, w.power) {
            let a = attack(i32::from(p), c.skill);
            b += &format!(
                "!At power {p}: hits {} of targets with {res} 0, {} with 50, {} with 100.\n",
                pct(hit(a, 0, d.bonus())),
                pct(hit(a, 50, d.bonus())),
                pct(hit(a, 100, d.bonus()))
            );
        }
    } else {
        b += "No save.\n";
    }
    if !lines.is_empty() {
        b += "What it does (its script):\n";
        for l in lines {
            b += l;
            b += "\n";
        }
    }
    if fixed {
        b += "- As corrected by game-fixes (spell_scripts): the stored script has a broken line.\n";
    }
    (name.to_uppercase(), b.trim_end().to_string())
}

/// A die: what that power costs and does for the chosen spell.
pub fn die(p: u8, d: Option<(&str, &Dat)>, w: &Win, c: Option<&Caster>) -> (String, String) {
    let title = format!("POWER {p}");
    let Some((name, d)) = d else {
        return (
            title,
            "Choose a spell first. Power multiplies the cost, raises the fizzle threshold by 1 a level, \
             scales the save attack (power × 30 × skill / 100) and is the scripts' POWER."
                .into(),
        );
    };
    let pi = i32::from(p);
    let cost = i32::from(d.cost) * pi;
    let mut b = format!("{name}: {cost} spell points");
    if !w.scribe {
        b += &format!(" (you have {})", w.points);
    }
    b += ".\n";
    if let Some(c) = c {
        let field = c.snap.cond[30].cur;
        b += &format!("!Fizzle {}", pct(fizzle(d, pi, c.skill, field)));
        if d.backfire > 0 && d.fizzle > 0 {
            b += &format!(
                ", backfire {}",
                pct(fizzle(d, pi, c.skill, field) * backfire(d, pi, c.skill))
            );
        }
        b += "\n";
        if d.save > 0 {
            let a = attack(pi, c.skill);
            b += &format!(
                "!Save attack {a}: hits {} at resistance 0, {} at 50, {} at 100.\n",
                pct(hit(a, 0, d.bonus())),
                pct(hit(a, 50, d.bonus())),
                pct(hit(a, 100, d.bonus()))
            );
        }
    }
    b += "- Scripts use POWER for damage, duration and strength.";
    (title, b)
}

pub fn school(k: u8, c: Option<&Caster>) -> (String, String) {
    let name = SCHOOLS.get(usize::from(k)).copied().unwrap_or("?");
    let mut b = format!("Lists the {} spells", name.to_lowercase());
    b += " this character knows (SCRIBE: can learn).\n";
    if k == 12 {
        b += "Eliki is open only to characters with the Eliki flag.\n";
    }
    if let Some(c) = c {
        use grim_mod_casting_skill::Rule;
        let (name, skill) = (c.skill_name, c.skill);
        b += &match c.snap.casting_rule {
            Rule::Class => format!("!Every school is cast with {name} ({skill}).\n"),
            Rule::Higher => format!(
                "!A spell is cast with {name} ({skill}) or the skill of a book it is in, whichever is higher.\n"
            ),
            Rule::Strict => format!(
                "!A spell is cast with the skill of a book it is in; with {name} ({skill}) when you know none.\n"
            ),
        };
    }
    b += "- The school chosen last is remembered per character.";
    (format!("{} SCHOOL", name.to_uppercase()), b)
}

pub fn icon(k: u8, d: Option<&Dat>, w: &Win) -> (String, String) {
    let lit = |n: u32| d.is_some_and(|d| d.bit(n));
    const PICS: [(&str, &str); 5] = [
        ("SPEECH", "most combat and healing spells (spoken?)"),
        ("FIGURE", "most combat and healing spells (gestured?)"),
        (
            "EYE",
            "most mental and detection spells (Charm, Identify, True Seeing ...)",
        ),
        ("LIGHT", "most divination, summoning and travel spells"),
        (
            "HAND",
            "touch spells (Finger of Death, Burning Grasp, Chilling Touch ...)",
        ),
    ];
    let (title, mut b) = match k {
        0..=4 => (
            format!("{} ICON", PICS[usize::from(k)].0),
            format!(
                "Lit from a spell flag (bit {}) that nothing else in the game reads: a picture only, no effect on casting.\n- Lit on {} [?].",
                17 + u32::from(k),
                PICS[usize::from(k)].1
            ),
        ),
        5 => (
            "WATER ICON".into(),
            format!("Lit: the spell works only in water{}.", terrain_note()),
        ),
        6 => (
            "GROUND ICON".into(),
            format!(
                "Lit: the spell works only on ordinary ground, not in water or on the hazard floor{}.",
                terrain_note()
            ),
        ),
        _ => (
            "FLAG: CASTABLE HERE".into(),
            format!(
                "Lit: the spell can be cast {} (always lit when scribing).",
                if w.mode == 2 {
                    "in combat"
                } else {
                    "while exploring"
                }
            ),
        ),
    };
    if d.is_some() {
        let on = if k == 7 {
            None
        } else {
            Some(lit(17 + u32::from(k)))
        };
        if let Some(on) = on {
            b += if on {
                "\n!Lit for this spell."
            } else {
                "\n!Not lit for this spell."
            };
        }
    }
    (title, b)
}

pub fn ball(d: Option<(&str, &Dat)>) -> (String, String) {
    let mut b = "Shows the power chosen with the dice (1..7).".to_string();
    if let Some((n, d)) = d {
        b += &format!("\n!{n}: {} spell points a level.", d.cost);
    }
    ("POWER LEVEL".into(), b)
}

/// The icon (0..7) at x offset `dx` in the icon row of width `w`: FMonoFlag draws eight 16-px glyphs at a pitch
/// of 19, centred in the row (rig s35: glyph centres 317 + 19k in a 224-px row from x 272).
pub fn icon_at(dx: i32, w: i32) -> Option<u8> {
    let start = w / 2 - 4 * 19;
    let k = (dx - start).div_euclid(19);
    (0..8).contains(&k).then_some(k as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fizzle_math() {
        let d = Dat {
            fizzle: 3,
            backfire: 2,
            ..Default::default()
        };
        // rand(20) < 3 + 1: rolls 1..3 of 20.
        assert!((fizzle(&d, 1, 20, 0) - 0.15).abs() < 1e-9);
        assert_eq!(fizzle(&d, 7, 5, 0), 1.0);
        assert_eq!(fizzle(&Dat::default(), 7, 1, 0), 0.0);
        assert!((backfire(&d, 1, 20) - 0.10).abs() < 1e-9);
        assert_eq!(attack(7, 100), 210);
        assert_eq!(hit(210, 240, 0), 0.0);
        assert!((hit(11, 0, 25) - 0.4).abs() < 1e-9);
    }

    #[test]
    fn icons() {
        assert_eq!(icon_at(317 - 272, 224), Some(0));
        assert_eq!(icon_at(355 - 272, 224), Some(2));
        assert_eq!(icon_at(450 - 272, 224), Some(7));
        assert_eq!(icon_at(5, 224), None);
    }

    #[test]
    fn bonus_bits() {
        let d = Dat {
            flags: (1 << 24) | (1 << 26),
            ..Default::default()
        };
        assert_eq!(d.bonus(), 25 + 75);
    }

    #[test]
    fn texts_build() {
        let d = Dat {
            save: 15,
            books: [1, 0, 0, 0, 0],
            cost: 4,
            school: 1,
            target: 3,
            flags: 4,
            ..Default::default()
        };
        let s = Snap::default();
        let c = Caster {
            snap: &s,
            skill: 40,
            skill_name: "Sorcery",
            fizzle_trains: true,
            cast_trains: true,
        };
        let w = Win {
            power: Some(3),
            points: 30,
            mode: 2,
            ..Default::default()
        };
        let (t, b) = spell(1, "Energy Bolt", &d, &w, Some(&c), &["x".into()], false);
        assert_eq!(t, "ENERGY BOLT");
        assert!(b.contains("Never fizzles"), "{b}");
        assert!(b.contains("A cast that works can train"), "{b}");
        assert!(b.contains("Galvanic"), "{b}");
        let (_, b) = die(3, Some(("Energy Bolt", &d)), &w, Some(&c));
        assert!(b.contains("12 spell points"), "{b}");
    }
}
