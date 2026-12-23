//! The descriptions. Every number and formula comes from the exe (docs/re/character.md, combat.md, skills.md,
//! item-stats.md); what is not decoded says so in words, never as a guessed number.
//!
//! Body markup (overlay::paragraphs): a line starting with `!` is drawn in the accent colour (this character's
//! numbers), one starting with `-` as a dimmer note.

use crate::review::{self, Topic};
use crate::snap::Snap;

/// A character record in the game's memory (0x43C bytes from [0x6C34B0]).
pub struct Record {
    base: usize,
}

impl Record {
    pub fn new(base: usize) -> Self {
        Self { base }
    }
    pub fn u8(&self, off: usize) -> u8 {
        // SAFETY: `base` is a live character record and `off` is inside it.
        unsafe { ((self.base + off) as *const u8).read_unaligned() }
    }
    pub fn name(&self) -> String {
        let b: Vec<u8> = (0..16)
            .map(|i| self.u8(4 + i))
            .take_while(|&c| c != 0)
            .collect();
        grim_runtime::text::decode(&b)
    }
}

pub const ATTR_FULL: [&str; 11] = [
    "Intelligence",
    "Wisdom",
    "Willpower",
    "Strength",
    "Constitution",
    "Speed",
    "Agility",
    "Fellowship",
    "Devotion",
    "Metabolism",
    "Destiny",
];

/// Chance in percent that random 1..a >= random 1..n (the game's usual opposed roll, 0x5F1260 with a random
/// threshold).
pub fn chance_ge(a: i32, n: i32) -> f64 {
    if a < 1 || n < 1 {
        return if n < 1 { 100.0 } else { 0.0 };
    }
    let (a, n) = (f64::from(a), f64::from(n));
    // Sum over thresholds t = 1..n of P(roll >= t) = (a - t + 1)/a, clamped at 0.
    let mut s = 0.0;
    for t in 1..=(n as i64) {
        let p = ((a - t as f64 + 1.0) / a).max(0.0);
        s += p;
    }
    100.0 * s / n
}

/// Chance in percent that random 1..a >= a threshold drawn from lo..=hi.
pub fn chance_ge_range(a: i32, lo: i32, hi: i32) -> f64 {
    if a < 1 || hi < lo {
        return 0.0;
    }
    let mut s = 0.0;
    for t in lo..=hi {
        s += (f64::from(a - t + 1) / f64::from(a)).clamp(0.0, 1.0);
    }
    100.0 * s / f64::from(hi - lo + 1)
}

pub fn pct(p: f64) -> String {
    if p >= 10.0 || p == 0.0 {
        format!("{:.0}%", p)
    } else {
        format!("{:.1}%", p)
    }
}

/// Attacks per round with a FIGHT order (0x5F03F0): max(1, 2 × SPE / 100).
pub fn attacks(spe: i32) -> i32 {
    (2 * spe / 100).max(1)
}

/// (title, body) for a topic.
pub fn describe(t: Topic, s: &Snap) -> Option<(String, String)> {
    match t {
        Topic::Attr(i) => attr(usize::from(i), s),
        Topic::Field(i) => field(usize::from(i), s),
        Topic::Icon(i) => icon(usize::from(i), s),
        Topic::Bonus => Some(bonus(s)),
        Topic::Skill(n) => crate::skills::describe(usize::from(n), s),
        Topic::Resist(i) => crate::combat::resist(usize::from(i) + 1, s),
        Topic::Cond(i) => crate::combat::condition_row(usize::from(i), s),
        Topic::Armour(i) => crate::combat::armour(usize::from(i), s),
        Topic::Slot(i) => crate::combat::slot(usize::from(i), s),
        Topic::SkillRow(_) => None,
    }
}

fn attr(i: usize, s: &Snap) -> Option<(String, String)> {
    let name = *ATTR_FULL.get(i)?;
    let base = i32::from(s.attr_base[i]);
    let cur = s.attr(i);
    let mut b = String::new();
    if cur != base {
        b += &format!("!{name} now {cur} (base {base}).\n");
    }
    b += &crate::temp::attr_lines(i, s);
    let v = cur;
    match i {
        0 => {
            b += &format!(
                "Learning from success: a climb that works trains only if d{v} reaches d50: {} for {}.\n",
                pct(chance_ge(v, 50)),
                s.name
            );
            if [
                "train_sorcery",
                "train_litany",
                "train_alchemistry",
                "train_necromancy",
            ]
            .into_iter()
            .any(grim_mod_training::on)
            {
                b += &format!(
                    "A cast that works trains only if d{v} reaches d100: {}.\n",
                    pct(chance_ge(v, 100))
                );
            }
            b += &format!(
                "Level-up: Mental skill points +INT/10 when INT is 25 or more{}.\n",
                if v >= 25 {
                    format!(" (+{} now)", v / 10)
                } else {
                    " (none now)".into()
                }
            );
            b += "Locks: Inspection + INT/4 goes to the lock screen.\n";
            b += "- The game's text about illusions and sages: not found in the code (may be in scripts).";
        }
        1 => {
            b += &format!(
                "Learning from failure: after a fizzle, a failed climb, a missed blow or a failed robbery the skill trains only if d{v} beats d250: {} for {}.\n",
                pct(chance_ge(v, 250)),
                s.name
            );
            b += "- Fear and suggestion use resistances (Mental, Mesmeric), not WIS: no WIS use found there.";
        }
        2 => {
            b += &format!(
                "Breaking free of control (Beholden): each round d{v} must reach the controller's WIL + d100.\n"
            );
            b += "Summoning: Invisible Stalker needs a WIL check against power x 14; Raise Dead a WIL check against the body.\n";
            b += "A controller keeps its victim with its own WIL as the attack.";
        }
        3 => {
            b += &format!(
                "!Max load {} lbs = 1.5 x STR (carrying is STR, not CON).\n",
                s.max_load
            );
            b += &format!(
                "!Effective strength {} = STR x current Vitality / 100 (10..200).\n",
                s.eff_str
            );
            b += "Effective strength drives weapon force (damage, see combat) and forcing doors: the sum of d(eff. STR) of up to two characters must beat 2 x the door's strength; each try costs 10% of Vitality.\n";
            b += "- Females start with 25% less STR (the game's text says 20%). Past old age STR drops 10% a year.";
        }
        4 => {
            b += "Slows the Vitality burn: every Vitality period is 12% of CON longer.\n";
            b += &format!(
                "{}: d{v} against d100 or fall asleep ({} to stay awake).\n",
                if fixes_on(&grim_mod_game_fixes::vitality::COLLAPSE_ON) {
                    "At 0 Vitality, or on a fall below 10% of its maximum"
                } else {
                    "At 0 Vitality"
                },
                pct(chance_ge(v, 100))
            );
            b += &format!(
                "After every save the party makes: d{v} against 50..249; on success that resistance's base +1 (up to 60 and the race's cap): {} a save.\n",
                pct(chance_ge_range(v, 50, 249))
            );
            b += &format!(
                "Vitality at level-up: CON x 80% + STR x 30% = {} before the level scaling.\n",
                (i32::from(s.attr_base[4]) * 80 + i32::from(s.attr_base[3]) * 30) / 100
            );
            b += "- Each raise from death costs 10 CON. Carrying capacity is STR, not CON.";
        }
        5 => {
            b += &format!(
                "!Attacks per round with FIGHT: {} (max(1, 2 x SPE / 100): 2 from 100, 3 from 150, 4 at 200).\n",
                attacks(v)
            );
            b += "Initiative: the order's base (fight 200, cast 300, power 175) minus (SPE + d(SPE/2)); lower acts first.\n";
            b += &format!(
                "Dodging: the defence roll is d(the higher of SPE and AGI) = d{}.\n",
                v.max(s.attr(6))
            );
            b += "- Fleeing: no SPE use found; RETREAT needs Encumbrance of 90 or less.";
        }
        6 => {
            b += "To-hit: AGI + weapon skill + to-hit bonuses is the attack roll's range (see combat).\n";
            b += &format!(
                "Dodging: the defence roll is d(the higher of SPE and AGI) = d{}.\n",
                v.max(s.attr(5))
            );
            b += &format!(
                "Locks: Lockpicking + AGI/4 (+{}). Climbing: Climbing/10 + AGI/20 + d(Climbing) + d(AGI) against 6 x the climb's difficulty.\n",
                v / 4
            );
            b += "Gets past a guard's SHIELD (AGI check against the guard's Shield skill); resists backstabs (d(AGI) against d(Backstabbing)).";
        }
        7 => {
            b += "Recruiting: an NPC joins only if the speaker's FEL is at least what the NPC asks.\n";
            b += &format!(
                "Negotiating: the roll is d(Diplomacy + FEL) = d{}.\n",
                s.skills[17].value + v
            );
            b += "- Females start with 20% more FEL. No FEL use found in prices (that is Barter).";
        }
        8 => {
            b += &format!(
                "!Magic gained at level-up: ({} x 6 / 100 + 1)d6 = {}d6, less 1% per level.\n",
                s.attr_base[8],
                i32::from(s.attr_base[8]) * 6 / 100 + 1
            );
            b += "Terror: monsters that frighten make a DEV check; on failure Spirit is lost and Fear set.\n";
            b += "Tutoring a Martial skill checks DEV.\n";
            b +=
                "- Skill training speed is set by class, not DEV (the game's text says otherwise).";
        }
        9 => {
            b += "No effect in the game's code: regeneration and Vitality burn come from race, class and CON.\n";
            b += "- Only scripts might test it. Past old age it drops 10% a year.";
        }
        10 => {
            let d = v;
            let cheat = f64::from((d - 1).clamp(0, 100));
            let ignored = cheat * f64::from((d - 1).clamp(0, 100)) / 100.0;
            b += &format!(
                "A blow that would kill: if d100 < DES the blow is cheated ({} now) and DES drops by 1 for good.\n",
                pct(cheat)
            );
            b += &format!(
                "Then a second d100 < DES ignores the blow entirely ({} overall), otherwise you keep 1 hitpoint.\n",
                pct(ignored)
            );
            b += "Also saves against petrification and lycanthropy (1 DES each).";
        }
        _ => return None,
    }
    Some((format!("{} ({})", name.to_uppercase(), cur), b))
}

fn cond_line(s: &Snap, n: usize) -> String {
    let c = s.cond[n];
    format!("{} of {}", c.cur, c.max)
}

fn regen(s: &Snap, n: usize, verb: &str) -> String {
    let c = s.cond[n];
    let step = (c.cur / 10).max(2);
    if c.period == 0 {
        return String::new();
    }
    format!(
        "!{verb} max(10% of current, 2) = {step} every {} game minutes (this character's race and class rate).\n",
        c.period
    )
}

fn field(i: usize, s: &Snap) -> Option<(String, String)> {
    let (label, _) = *review::FIELDS.get(i)?;
    let mut b = String::new();
    match label {
        "Name" => return None,
        "Race" => {
            b += "Sets attribute limits, the racial power (Special), resistance caps, skill points and regeneration rates.\n";
            if fixes_on(&grim_mod_game_fixes::conditions::OLD_AGE_ON) {
                b += "- Old age by race: Rhattu 40, Saurian 50, Wolfin 60, Human 70, Leonar 80, Drow 180, Barrower 500, Feyfolk 800, Giant 900, Naga 1200, Drake 2000, Aeorb 9000, Durendil 10000, Vamphyr 16000 (game-fixes old_age; the unfixed game gives every race but Giants 90).";
            } else {
                b += "- Old age: the game means it to differ by race, but a bug gives every race 90 (Giants 900).";
            }
        }
        "Class" => {
            b += "Sets hitpoint dice, the three automatic attribute raises per level, skill points per category, how fast each skill trains, crafts and spells.\n";
            b += "- Prev Voc lists the classes held before.";
        }
        "Sex" => {
            b += "At creation females get STR -25% and FEL +20% (the game's text says -20% STR).";
        }
        "Level" => {
            b += &format!(
                "!{} experience to the next level ({} of {}).\n",
                s.next.saturating_sub(s.exp),
                s.exp,
                s.next
            );
            b += "Each level: hitpoints (class dice), Vitality (STR x 30% + CON x 80%), Magic ((DEV x 6/100 + 1)d6), each 1% less per level; three attribute raises by class; 1d6 BONUS points; skill points by category; new skills, crafts and spells.";
            b += if fixes_on(&grim_mod_game_fixes::skill_points::SKILL_POINTS_ON) {
                " Unspent BONUS, skill and spell points carry over to later levels."
            } else {
                " Unspent BONUS and spell points carry over; unspent skill points are lost at the next level."
            };
            if fixes_on(&grim_mod_game_fixes::levelup::LEVELUP_ON_DEMAND) {
                b += " Levels wait until you take them: open the character's review screen (portrait click).";
            }
        }
        "Life/Age" => {
            b += &format!(
                "!Life {}: times raised from death + 1. Age {}.\n",
                s.life, s.age
            );
            b += &format!(
                "Each raise from death costs 10 CON. Past old age ({}) STR, CON, SPE, AGI and MET lose 10% each year.",
                s.old_age
            );
        }
        "Days Dead" => {
            b += "Counts game days while dead, up to 7. After 6 days a raise fails.";
        }
        "Experience" | "Next Level" => {
            b += &format!(
                "!{} of {}: {} to go.\n",
                s.exp,
                s.next,
                s.next.saturating_sub(s.exp)
            );
            b += "Battle experience is split evenly over the living party members. Each level's step comes from the class table and grows 5% per level past 9.";
        }
        "Title" => {
            b += "The class's title for this level (changes up to level 8). No effect on play."
        }
        "Patron" => b += "The class's patron deity. Text only: no effect found in the code.",
        "Hitpoints" => {
            b += &format!("!{}.\n", cond_line(s, 1));
            b += &regen(s, 1, "Regains");
            b += "Regeneration grows with what you have left: a badly hurt character heals slowly.\n";
            b += "A blow to 0 or below kills, unless Destiny cheats it (see DES).";
        }
        "Spirit" => {
            b += &format!("!{}.\n", cond_line(s, 2));
            b += &regen(s, 2, "On a safe haven regains");
            b += "Comes back only while the party stands on a safe haven it has found (Scout finds them), resting or not; resting elsewhere does not restore it. Lost to terror (failed DEV checks) and spirit-draining attacks.";
        }
        "Vitality" => {
            b += &format!("!{}.\n", cond_line(s, 3));
            b += &regen(s, 3, "While awake burns");
            b += if fixes_on(&grim_mod_game_fixes::vitality::COLLAPSE_ON) {
                "Rises instead while asleep or resting. Scales effective strength (STR x Vitality / 100). At 0, and on each fall below 10% of the maximum: CON check or fall asleep. Forcing doors costs 10%."
            } else {
                "Rises instead while asleep or resting. Scales effective strength (STR x Vitality / 100). At 0: CON check or fall asleep. Forcing doors costs 10%."
            };
        }
        "Magic" => {
            b += &format!("!{}.\n", cond_line(s, 4));
            b += &regen(s, 4, "Regains");
            b += "Spells cost magic. Each cast also raises the maximum by the spell's power. Level-up adds (DEV x 6/100 + 1)d6.";
        }
        "Special" => {
            b += "The racial power, cast with USE POWER; it costs Vitality.\n";
            b += "- Its strength depends on the racial skill (game-fixes racial_power / racial_skill_training change how).";
        }
        "Max Load" => {
            b += &format!(
                "!Carrying {} of {} lbs (1.5 x STR; only worn items count).\n",
                s.load, s.max_load
            );
            b += "Over the limit, Encumbrance = the % over. Encumbrance over 90 blocks RETREAT.\n";
            if fixes_on(&grim_mod_game_fixes::turnloss::TURNS_ON) {
                b += "At 60 or more each combat turn is lost with a chance of the Encumbrance % (game-fixes curse_encumbrance_turns; unfixed: every turn).\n";
            }
            if fixes_on(&grim_mod_game_fixes::conditions::MODIFIERS_ON) {
                b += "- Encumbrance halves SPE and AGI (game-fixes condition_modifiers; the unfixed game halves CON instead).";
            } else {
                b += "- Meant to halve SPE and AGI; a bug halves CON instead.";
            }
        }
        "Killed #" => b += "Monsters this character has killed.",
        "Killed %" => {
            let p = if s.party_kills > 0 {
                f64::from(s.kills) * 100.0 / f64::from(s.party_kills)
            } else {
                0.0
            };
            b += &format!(
                "!{} of the party's {} kills ({}).",
                s.kills,
                s.party_kills,
                pct(p)
            );
        }
        "Retainer" => b += "Set to 100 when an NPC joins. No other use found in the code.",
        "Prev Voc" => b += "Classes this character held before a change of profession.",
        "Crafts" => {
            b += "The six boxes: crafts this character knows (FORGE, SHARPEN, POISON, ENCHANT, MERGE ...), learned from the class at set levels. Unknown ones show \"?\".";
        }
        _ => return None,
    }
    Some((label.to_uppercase(), b))
}

fn icon(i: usize, s: &Snap) -> Option<(String, String)> {
    let (t, what) = match i {
        0 => (
            "SKILL POINTS",
            "skill points, the three pools together (Martial, Physical, Mental: the next icons).",
        ),
        1 => (
            "MARTIAL SKILL POINTS",
            "points for Martial skills, gained at level-up by class.",
        ),
        2 => (
            "PHYSICAL SKILL POINTS",
            "points for Physical skills, gained at level-up by class.",
        ),
        3 => (
            "MENTAL SKILL POINTS",
            "points for Mental skills, gained at level-up by class; +INT/10 with INT 25+.",
        ),
        _ => return None,
    };
    Some((
        t.to_string(),
        format!(
            "!{} left.\nUnspent {what} Each point raises a skill's base by 1 (to 100).",
            if i == 0 {
                s.pools[1..]
                    .iter()
                    .map(|&p| i32::from(p.max(0)))
                    .sum::<i32>()
            } else {
                i32::from(s.pools[i])
            }
        ),
    ))
}

fn bonus(s: &Snap) -> (String, String) {
    (
        "BONUS".to_string(),
        format!(
            "!{} attribute points left.\nEach level gives 1d6 (no more than the room left below 100). Each point raises an attribute's base by 1, MET and DES included.",
            s.pools[0]
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances() {
        assert!((chance_ge(100, 100) - 50.5).abs() < 0.01);
        assert!((chance_ge(40, 100) - 20.5).abs() < 0.6);
        assert_eq!(chance_ge_range(45, 50, 249), 0.0);
        assert!(chance_ge_range(200, 50, 249) > 28.0 && chance_ge_range(200, 50, 249) < 29.0);
        assert_eq!(attacks(99), 1);
        assert_eq!(attacks(100), 2);
        assert_eq!(attacks(150), 3);
        assert_eq!(attacks(200), 4);
    }
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod all_topics {
    use super::*;
    use crate::snap::{Cond, Skill};

    fn sample() -> Snap {
        let mut s = Snap {
            name: "FLINT".into(),
            class: 2,
            level: 1,
            ..Default::default()
        };
        s.attr_base = [40, 40, 40, 40, 45, 40, 40, 40, 45, 40, 10];
        s.attr_cur = [40, 40, 40, 40, 45, 40, 40, 40, 45, 40, 10];
        for n in 1..5 {
            s.cond[n] = Cond {
                cur: 8,
                max: 8,
                period: 155,
                level: 0,
            };
        }
        s.cond[17] = Cond {
            cur: 30,
            max: 100,
            period: 40,
            level: 0,
        };
        for n in 0..50 {
            s.skills[n] = Skill {
                base: 7,
                item: 0,
                other: 0,
                flags: 1 | 3 << 2,
                value: 7,
                threshold: 9,
                cast_threshold: 0,
            };
        }
        s.resist = [10; 17];
        s.armour = [14, 4, 10, 0, 0, 0];
        let mut def = vec![0u8; 0x72];
        def[6] = 2;
        def[8] = 13;
        def[0xA] = 6;
        def[0x2B] = 1;
        def[0x2C] = 4;
        def[0x2D] = 2;
        def[0x22] = 10;
        s.worn[6] = Some(crate::items::Item {
            copy: [0x87, 0, 0, 1, 0, 0, 0, 2],
            def,
            name: "KNIFE".into(),
            super_id: false,
            spells: Default::default(),
        });
        s
    }

    #[test]
    fn every_topic_renders() {
        let s = sample();
        let mut n = 0;
        let mut topics = vec![Topic::Bonus];
        for i in 0..11 {
            topics.push(Topic::Attr(i));
        }
        for i in 0..22 {
            topics.push(Topic::Field(i));
        }
        for i in 0..50 {
            topics.push(Topic::Skill(i));
        }
        for i in 0..16 {
            topics.push(Topic::Resist(i));
        }
        for i in 0..17 {
            topics.push(Topic::Cond(i));
        }
        for i in 0..6 {
            topics.push(Topic::Armour(i));
        }
        for i in 0..9 {
            topics.push(Topic::Slot(i));
        }
        for i in 0..4 {
            topics.push(Topic::Icon(i));
        }
        for t in topics {
            if let Some((title, body)) = describe(t, &s) {
                assert!(!title.is_empty() && !body.is_empty(), "{t:?}");
                // No unfilled format argument; no blank line in a skill's text.
                assert!(!body.contains('{'), "{t:?}: {body}");
                assert!(
                    !matches!(t, Topic::Skill(_)) || !body.contains("\n\n"),
                    "{t:?}: {body}"
                );
                n += 1;
            }
        }
        // Everything but the Name field has a text.
        assert!(n >= 1 + 11 + 21 + 50 + 16 + 17 + 6 + 9 + 4, "{n}");
        for p in [
            crate::explore::Part::Bars,
            crate::explore::Part::Resist,
            crate::explore::Part::Conditions,
            crate::explore::Part::Hand(7),
            crate::explore::Part::Hand(8),
            crate::explore::Part::Portrait,
            crate::explore::Part::Action,
            crate::explore::Part::Arrow(3),
            crate::explore::Part::Small,
            crate::explore::Part::Name,
        ] {
            for mode in [0, 2] {
                assert!(crate::explore::describe(p, &s, mode).is_some());
            }
        }
        for c in [
            crate::explore::Ctl::Rest,
            crate::explore::Ctl::Gold,
            crate::explore::Ctl::Floor,
            crate::explore::Ctl::BarArrow(-9),
        ] {
            let (t, b) = crate::explore::control(c, &crate::explore::PartyNow::default());
            assert!(!t.is_empty() && !b.is_empty());
        }
        let (_, knife) = describe(Topic::Slot(6), &s).unwrap();
        assert!(knife.contains("Damage 1d4"), "{knife}");
    }
}

/// Whether a game-fixes fix is in this run.
pub fn fixes_on(f: &std::sync::atomic::AtomicBool) -> bool {
    f.load(std::sync::atomic::Ordering::Relaxed)
}
