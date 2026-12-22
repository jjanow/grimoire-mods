//! Training rules (item 2.77, user s78): skills the game never lets improve by use get a way to train.
//!
//! **What the game does.** Every training event calls the learn routine 0x5F35E0(skill, reason) (thiscall on the
//! character, `ret 8`). It looks the reason up in the skill's GPC.DBS record (seven reason bytes at +0x13A0 +
//! skill × 0x78; points = slot + 1, 0x552BE0), adds them to the 5-bit counter (flag byte +0x20C + 4 × skill, bits
//! 2..6), and while the counter reaches the class's number per +1 (record +0x18 + class, capped 30, 0x552B70)
//! raises the base by 1 below 100. A threshold of 0 never trains. Party characters (class < 16) with the skill
//! known only. Notes: docs/re/skills.md "Training", guide/content/skills.md "Training by use".
//!
//! **The slips this fixes** (s78 call-site read): a weapon hit passes Hit Monster (33), which no list holds (the
//! weapon lists carry Used Weapon 16, never passed); a backstab passes Backstabbed Foe (30), not in Backstabbing's
//! list; a shatter passes Shattered Weapon (23), not in Iajitsu's list; Astral Vision, Deflection, Iajitsu,
//! Meditation and Firearms have 0 for every class; Shield, Deflection, Evasion, Accuracy, Ninjitsu, Iron Hands,
//! Mephistics, Metallurgy, Ancient History and Barter have no event at all.
//!
//! **Design (contract shared by the lanes).**
//! - The learn routine's entry is game-fixes' (its `racial_skill_training` hooks 0x5F35E0 for skill 0), so this
//!   mod replaces the learn routine's one call of the reason lookup 0x552BE0(skill, reason) -> points or -1 (at
//!   0x5F36A0; 0x552BE0 has no other caller): for a (skill, reason) pair in [`RULES`] whose setting is on it
//!   returns the rule's points after the gate (-1 when the gate fails), else the game's answer. The character
//!   for the gate is the learn routine's `this` (its frame, [ebp-0x10]). The game's own loop then applies the
//!   threshold. Skill 0 (the racial skill) always goes to the game.
//! - Thresholds the user's choices change are written into the loaded GPC.DBS skill records ([`THRESHOLDS`],
//!   bytes checked first), so the game, the teachers' lessons and the info mod's training line all read them.
//! - New events (parries, dodges, ranged kills, fist bonuses, workshop successes, identify helpers, saves, rests,
//!   trades) call [`learn`] with a reason from the `R_*` list below; the hook applies the rules. Reasons from 40
//!   up are ours (the game's `@SKILLADVANCE` list ends at 34).
//!
//! Settings: one per change (user s78: "each of these items ... individually able to be enabled or disabled").

/// The learn routine (thiscall: character; skill, reason; `ret 8`). Calls through its entry go through our hook.
pub const LEARN: u32 = 0x005F_35E0;

// Skills (`@SKILLS` numbers).
pub const ALCHEMISTRY: u8 = 1;
pub const ANCIENT_HISTORY: u8 = 2;
pub const NINJITSU: u8 = 3;
pub const ASTRAL_VISION: u8 = 7;
pub const BACKSTABBING: u8 = 9;
pub const DEFLECTION: u8 = 14;
pub const IAJITSU: u8 = 16;
pub const INSPECTION: u8 = 18;
pub const BARTER: u8 = 19;
pub const EVASION: u8 = 21;
pub const NATURE_LORE: u8 = 22;
pub const BERSERKING: u8 = 25;
pub const LETHAL_BLOW: u8 = 27;
pub const MEPHISTICS: u8 = 30;
pub const MEDITATION: u8 = 31;
pub const NECROMANCY: u8 = 34;
pub const ACCURACY: u8 = 35;
pub const FIREARMS: u8 = 38;
pub const IRON_HANDS: u8 = 40;
pub const SHIELD: u8 = 41;
pub const SORCERY: u8 = 43;
pub const LITANY: u8 = 46;
pub const METALLURGY: u8 = 49;
/// Weapon skills: Archery, Axe&Scimitar, Slings&Bolas, Bladesmanship, Hammer&Mace, Lash&Chain, Swordsmanship,
/// Spear&Lance, Firearms, Hand-to-Hand, Staff&Rod, Throwing.
pub const WEAPON_SKILLS: [u8; 12] = [5, 8, 10, 13, 20, 26, 29, 37, 38, 42, 44, 47];

// Reasons the game passes (`@SKILLADVANCE`).
pub const R_ASSAYED: u8 = 6;
/// Successful Merge: in Alchemistry's own list (3 points), never sent by the game; trade.rs sends it for Wizards.
pub const R_MERGE: u8 = 19;
pub const R_HYPNOSIS: u8 = 21;
pub const R_PSI: u8 = 22;
pub const R_SHATTERED: u8 = 23;
pub const R_DEFLECTED: u8 = 24;
/// Cast: in the casting skills' own lists, but the game never gets to send it (cast.rs does).
pub const R_CAST: u8 = 25;
pub const R_DODGED: u8 = 32;
pub const R_BACKSTABBED: u8 = 30;
pub const R_HIT: u8 = 33;
/// Tutored By NPC: a paid lesson on a skill the character knows (script `LearnSkill`, 0x4D5440).
pub const R_TUTORED: u8 = 34;
// Reasons only our code passes.
/// A foe parried the character's blow (Iajitsu was rolled).
pub const R_PARRY_TRY: u8 = 40;
/// A thrown or shot attack killed its target.
pub const R_RANGED_KILL: u8 = 41;
/// A fist hit dealt damage (Ninjitsu, Iron Hands), whether or not their extra damage landed.
pub const R_FIST_HIT: u8 = 42;
/// Evasion kept a retreating character from being struck.
pub const R_RETREAT_SAVE: u8 = 43;
/// The character resisted a hostile spell (any save type).
pub const R_SPELL_SAVE: u8 = 44;
/// The character resisted a Luma attack.
pub const R_LUMA_SAVE: u8 = 45;
/// The party rested.
pub const R_REST: u8 = 46;
/// A shop purchase or sale (Barter).
pub const R_TRADE: u8 = 47;
/// A workshop craft or merge that used the skill succeeded.
pub const R_CRAFT: u8 = 48;
/// The skill helped identify an item.
pub const R_ID_HELP: u8 = 49;

/// A gate before the points are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Always.
    None,
    /// One chance in `n`.
    OneIn(u16),
    /// A roll of 1..Wisdom reaches a roll of 1..`n`.
    Wisdom(u16),
    /// A roll of 1..Intelligence reaches a roll of 1..`n`.
    Intelligence(u16),
}

/// One training rule: when `setting` is on, `learn(skill, reason)` gives `points` after `gate`.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub setting: &'static str,
    pub skill: u8,
    pub reason: u8,
    pub points: u8,
    pub gate: Gate,
}

const fn rule(setting: &'static str, skill: u8, reason: u8, points: u8, gate: Gate) -> Rule {
    Rule {
        setting,
        skill,
        reason,
        points,
        gate,
    }
}

/// The rules (weapon hits are expanded over [`WEAPON_SKILLS`] by the hook). Gates on frequent events are
/// starting values, tuned on the rig (lanes record the measured pace in docs/plan/done.md 2.77).
pub const RULES: &[Rule] = &[
    // Weapon hits: 1 point (user s78: half the data's Used Weapon 2). Skill = the attack's skill.
    rule("train_weapon_hits", 0, R_HIT, 1, Gate::None),
    rule(
        "train_backstabbing",
        BACKSTABBING,
        R_BACKSTABBED,
        3,
        Gate::None,
    ),
    rule("train_iajitsu", IAJITSU, R_PARRY_TRY, 1, Gate::None),
    rule("train_iajitsu", IAJITSU, R_SHATTERED, 3, Gate::None),
    rule("train_deflection", DEFLECTION, R_DEFLECTED, 1, Gate::None),
    rule("train_shield", SHIELD, R_DEFLECTED, 1, Gate::None),
    rule("train_evasion", EVASION, R_DODGED, 1, Gate::OneIn(3)),
    rule("train_evasion", EVASION, R_RETREAT_SAVE, 3, Gate::None),
    // NPC21 (Drak Serat) sells an Evasion lesson, but Evasion's list lacks Tutored By NPC: the paid lesson did nothing.
    rule("train_evasion", EVASION, R_TUTORED, 4, Gate::None),
    rule("train_accuracy", ACCURACY, R_RANGED_KILL, 3, Gate::None),
    // A flat chance per fist hit (2.129): before s116 a point came whenever the extra damage landed, which happens
    // more often the higher the skill, so both ran away from about 30 on.
    rule("train_ninjitsu", NINJITSU, R_FIST_HIT, 1, Gate::OneIn(4)),
    rule(
        "train_iron_hands",
        IRON_HANDS,
        R_FIST_HIT,
        1,
        Gate::OneIn(4),
    ),
    rule("train_mephistics", MEPHISTICS, R_CRAFT, 2, Gate::None),
    rule("train_metallurgy", METALLURGY, R_CRAFT, 2, Gate::None),
    rule("train_metallurgy", METALLURGY, R_ID_HELP, 1, Gate::None),
    rule(
        "train_ancient_history",
        ANCIENT_HISTORY,
        R_ID_HELP,
        1,
        Gate::None,
    ),
    rule("train_nature_lore", NATURE_LORE, R_ID_HELP, 1, Gate::None),
    rule("train_inspection", INSPECTION, R_ID_HELP, 1, Gate::None),
    rule(
        "train_astral_vision",
        ASTRAL_VISION,
        R_SPELL_SAVE,
        1,
        Gate::None,
    ),
    rule(
        "train_astral_vision",
        ASTRAL_VISION,
        R_LUMA_SAVE,
        3,
        Gate::None,
    ),
    // Meditation's saves already pass 21 (2 points) and 22 (3 points); only its thresholds change.
    rule(
        "train_meditation_rest",
        MEDITATION,
        R_REST,
        1,
        Gate::Wisdom(100),
    ),
    rule("train_barter", BARTER, R_TRADE, 1, Gate::None),
    // A cast that works (2.128): the points of the skills' own lists and the gate of the game's unreachable branch.
    rule("train_sorcery", SORCERY, R_CAST, 2, Gate::Intelligence(100)),
    rule("train_litany", LITANY, R_CAST, 2, Gate::Intelligence(100)),
    rule(
        "train_alchemistry",
        ALCHEMISTRY,
        R_CAST,
        2,
        Gate::Intelligence(100),
    ),
    rule(
        "train_necromancy",
        NECROMANCY,
        R_CAST,
        1,
        Gate::Intelligence(100),
    ),
];

/// Per-class numbers per +1 (index = class 1..15; 0 unused) written into GPC.DBS when the setting is on.
/// `None` in a slot keeps the game's value. Starting values (s78), tuned on the rig.
pub struct Thresholds {
    pub setting: &'static str,
    pub skill: u8,
    pub per_class: [Option<u8>; 16],
    /// The shipped row (GPC.DBS skill record +0x18..+0x28, class 0..15): the overlay writes only over these bytes.
    pub orig: [u8; 16],
}

const fn all(v: u8) -> [Option<u8>; 16] {
    let mut a = [Some(v); 16];
    a[0] = None;
    a
}

/// `main` for the classes whose shipped row has a number (the classes that have the skill), `other` (slower) for
/// the rest, who can only get the skill from a teacher or an event.
const fn split(orig: [u8; 16], main: u8, other: u8) -> [Option<u8>; 16] {
    let mut a = [Some(other); 16];
    a[0] = None;
    let mut c = 1;
    while c < 16 {
        if orig[c] != 0 {
            a[c] = Some(main);
        }
        c += 1;
    }
    a
}

const SHIELD_ORIG: [u8; 16] = [0, 1, 0, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0];
const FIST_ORIG: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0];
const METALLURGY_ORIG: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1];

/// Classes: 1 Warrior, 2 Wizard, 3 Cleric, 4 Thaumaturge, 5 Necromancer, 6 Ranger, 7 Thief, 8 Templar,
/// 9 Berserker, 10 Jester, 11 Bard, 12 Metalsmith, 13 Pirate, 14 Assassin, 15 Sage.
pub const THRESHOLDS: &[Thresholds] = &[
    // Archery's numbers; classes without Archery 18.
    Thresholds {
        setting: "train_firearms",
        skill: FIREARMS,
        per_class: [
            None,
            Some(9),
            Some(18),
            Some(18),
            Some(18),
            Some(18),
            Some(6),
            Some(11),
            Some(9),
            Some(11),
            Some(9),
            Some(9),
            Some(9),
            Some(9),
            Some(9),
            Some(18),
        ],
        orig: [0; 16],
    },
    Thresholds {
        setting: "train_meditation",
        skill: MEDITATION,
        per_class: all(6),
        orig: [0; 16],
    },
    Thresholds {
        setting: "train_astral_vision",
        skill: ASTRAL_VISION,
        per_class: all(4),
        orig: [0; 16],
    },
    Thresholds {
        setting: "train_deflection",
        skill: DEFLECTION,
        per_class: all(10),
        orig: [0; 16],
    },
    Thresholds {
        setting: "train_iajitsu",
        skill: IAJITSU,
        per_class: all(6),
        orig: [0; 16],
    },
    // Already 1 for the classes that have them (placeholders): raised so frequent events don't give +1 each;
    // classes without the skill in the shipped row train at half that pace (split).
    Thresholds {
        setting: "train_shield",
        skill: SHIELD,
        per_class: split(SHIELD_ORIG, 6, 12),
        orig: SHIELD_ORIG,
    },
    Thresholds {
        setting: "train_evasion",
        skill: EVASION,
        per_class: all(8),
        orig: [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    },
    Thresholds {
        setting: "train_barter",
        skill: BARTER,
        per_class: all(8),
        orig: [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    },
    Thresholds {
        setting: "train_ninjitsu",
        skill: NINJITSU,
        per_class: split(FIST_ORIG, 4, 8),
        orig: FIST_ORIG,
    },
    Thresholds {
        setting: "train_iron_hands",
        skill: IRON_HANDS,
        per_class: split(FIST_ORIG, 4, 8),
        orig: FIST_ORIG,
    },
    Thresholds {
        setting: "train_metallurgy",
        skill: METALLURGY,
        per_class: split(METALLURGY_ORIG, 3, 6),
        orig: METALLURGY_ORIG,
    },
    // Class zeros (user s78: numbers too, at a slow rate): twice the slowest main class, at most 30.
    Thresholds {
        setting: "train_berserking_classes",
        skill: BERSERKING,
        per_class: [
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(6),
            None,
            None,
            Some(6),
            Some(6),
            None,
        ],
        orig: [0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0],
    },
    Thresholds {
        setting: "train_lethal_blow_thief",
        skill: LETHAL_BLOW,
        per_class: [
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(24),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        orig: [0, 0, 0, 0, 0, 0, 12, 0, 0, 8, 6, 0, 12, 8, 6, 0],
    },
    Thresholds {
        setting: "train_nature_lore_classes",
        skill: NATURE_LORE,
        per_class: [
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(8),
            None,
            None,
            Some(8),
            None,
        ],
        orig: [0, 0, 0, 0, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 4],
    },
    Thresholds {
        setting: "train_alchemistry_wizard",
        skill: ALCHEMISTRY,
        per_class: [
            None,
            None,
            Some(28),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        orig: [0, 0, 0, 0, 6, 0, 8, 10, 0, 12, 0, 0, 10, 0, 14, 0],
    },
];

/// Every training setting, all on by default (the list the defaults and the test check).
pub const SETTINGS: &[&str] = &[
    "train_weapon_hits",
    "train_backstabbing",
    "train_iajitsu",
    "train_deflection",
    "train_shield",
    "train_evasion",
    "train_accuracy",
    "train_ninjitsu",
    "train_iron_hands",
    "train_firearms",
    "train_mephistics",
    "train_metallurgy",
    "train_ancient_history",
    "train_nature_lore",
    "train_inspection",
    "train_astral_vision",
    "train_meditation",
    "train_meditation_rest",
    "train_barter",
    "barter_shops",
    "train_berserking_classes",
    "train_lethal_blow_thief",
    "train_nature_lore_classes",
    "train_alchemistry_wizard",
    "train_sorcery",
    "train_litany",
    "train_alchemistry",
    "train_necromancy",
];

/// The learn routine's address in this process (set by `init`).
pub static LEARN_VA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Give `ch` a training event: calls the game's learn routine, whose reason lookup this mod's hook answers
/// from [`RULES`]. `ch` is a character record; the routine itself checks party member and known skill.
///
/// # Safety
/// `ch` must point to a live character record (game thread only).
#[cfg(target_arch = "x86")]
pub unsafe fn learn(ch: usize, skill: u8, reason: u8) {
    use std::sync::atomic::Ordering;
    let va = LEARN_VA.load(Ordering::Relaxed);
    if va == 0 || ch == 0 {
        return;
    }
    // SAFETY: 0x5F35E0 is thiscall (ECX character; skill, reason; `ret 8`), as traps.rs in game-fixes calls it.
    unsafe {
        let f: unsafe extern "thiscall" fn(usize, i32, i32) -> u8 = std::mem::transmute(va);
        f(ch, i32::from(skill), i32::from(reason));
    }
}

/// Host builds (tests): nothing.
///
/// # Safety
/// None needed; unsafe to match the game build's signature.
#[cfg(not(target_arch = "x86"))]
pub unsafe fn learn(_: usize, _: u8, _: u8) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_and_thresholds_name_known_settings() {
        for r in RULES {
            assert!(SETTINGS.contains(&r.setting), "{}", r.setting);
            assert!(r.points > 0 && r.points <= 7);
        }
        for t in THRESHOLDS {
            assert!(SETTINGS.contains(&t.setting), "{}", t.setting);
            assert!(t.per_class.iter().flatten().all(|&v| (1..=30).contains(&v)));
        }
    }
}
