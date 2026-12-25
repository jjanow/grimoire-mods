//! What FIX casts next and when a rest may end: plain logic over the party's numbers (no game memory), so the
//! host tests cover it.
//!
//! The spells and their amounts come from their scripts (SLICE = 14, docs/re/spell-scripts.md): Cure Light Wounds
//! heals 4 HP per power, Cure Heavy Wounds 14, Refresh 28 Vitality, the cures lower their conditions by 14 per
//! power (Cure Light Cond by 14 less up to the power: 13 counted). Powers 1..6; the cost is SPELLDAT +7 × power.
//! Miracle (party, combat-sized cost) and Resurrection (raises the dead) are left to the player.

/// Condition numbers (`@CONDITIONS` order, docs/re/combat.md).
pub const HITPOINTS: usize = 1;
pub const SPIRIT: usize = 2;
pub const VITALITY: usize = 3;
pub const MAGIC: usize = 4;
pub const BEHOLDEN: usize = 6;
pub const UNCONSCIOUS: usize = 7;
pub const SLEEP: usize = 8;
pub const SILENCE: usize = 9;
pub const FEAR: usize = 10;
pub const CONFUSION: usize = 11;
pub const IRRITATION: usize = 12;
pub const BERSERK: usize = 13;
pub const NAUSEA: usize = 14;
pub const BLINDNESS: usize = 15;
pub const POISON: usize = 17;
pub const CHARM: usize = 18;
pub const DISEASE: usize = 19;
pub const INSANE: usize = 20;
pub const PETRIFIED: usize = 21;
pub const PARALYZED: usize = 22;

/// Harmful conditions a rest wears off (regeneration 0x5F28F0; Curse, Disease, Petrification and Lycanthropy
/// stay, Encumbrance follows the load, Sleep is the rest's own).
pub const REST_WEARS_OFF: [usize; 13] = [
    BEHOLDEN,
    UNCONSCIOUS,
    SILENCE,
    FEAR,
    CONFUSION,
    IRRITATION,
    BERSERK,
    NAUSEA,
    BLINDNESS,
    POISON,
    CHARM,
    INSANE,
    PARALYZED,
];

/// What a spell restores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Lowers these conditions.
    Cure(&'static [usize]),
    Hitpoints,
    Vitality,
}

/// A spell FIX may cast: id, what it restores, amount per power.
#[derive(Clone, Copy, Debug)]
pub struct Spell {
    pub id: u8,
    pub kind: Kind,
    pub per_power: i32,
}

pub const SPELLS: [Spell; 9] = [
    Spell {
        id: 93,
        kind: Kind::Cure(&[
            UNCONSCIOUS,
            SLEEP,
            INSANE,
            FEAR,
            CONFUSION,
            CHARM,
            BERSERK,
            BEHOLDEN,
        ]),
        per_power: 14,
    },
    Spell {
        id: 124,
        kind: Kind::Cure(&[PARALYZED]),
        per_power: 14,
    },
    Spell {
        id: 28,
        kind: Kind::Cure(&[PETRIFIED]),
        per_power: 14,
    },
    Spell {
        id: 82,
        kind: Kind::Cure(&[POISON]),
        per_power: 14,
    },
    Spell {
        id: 24,
        kind: Kind::Cure(&[DISEASE]),
        per_power: 14,
    },
    Spell {
        id: 26,
        kind: Kind::Cure(&[BLINDNESS, NAUSEA, IRRITATION, SILENCE]),
        per_power: 13,
    },
    Spell {
        id: 27,
        kind: Kind::Hitpoints,
        per_power: 4,
    },
    Spell {
        id: 25,
        kind: Kind::Hitpoints,
        per_power: 14,
    },
    Spell {
        id: 8,
        kind: Kind::Vitality,
        per_power: 28,
    },
];

/// The order cures are looked for in: the ones that keep a character from acting first.
pub const CURE_ORDER: [usize; 18] = [
    UNCONSCIOUS,
    SLEEP,
    PARALYZED,
    PETRIFIED,
    INSANE,
    CHARM,
    BERSERK,
    BEHOLDEN,
    FEAR,
    CONFUSION,
    SILENCE,
    BLINDNESS,
    POISON,
    DISEASE,
    NAUSEA,
    IRRITATION,
    0,
    0,
];

pub const MAX_POWER: i32 = 6;

/// One party member as FIX sees it.
#[derive(Clone, Debug, Default)]
pub struct Member {
    /// In the party and alive.
    pub alive: bool,
    /// May cast now (the AUTOHEAL gate: not asleep, unconscious, paralysed, petrified, berserk, morphed; silence
    /// with game-fixes).
    pub can_cast: bool,
    /// (current, maximum) of conditions 0..30.
    pub cond: [(i32, i32); 31],
    /// The FIX spells this member knows (ids).
    pub knows: Vec<u8>,
}

impl Member {
    fn cur(&self, n: usize) -> i32 {
        self.cond[n].0
    }
    fn deficit(&self, n: usize) -> i32 {
        (self.cond[n].1 - self.cond[n].0).max(0)
    }
    fn percent(&self, n: usize) -> i32 {
        let (c, m) = self.cond[n];
        if m <= 0 { 100 } else { c * 100 / m }
    }
}

/// A cast: who, on whom, which spell, which power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub caster: usize,
    pub target: usize,
    pub spell: u8,
    pub power: i32,
}

/// The best cast of `spells` for a need of `need` points, from the members able to cast: the cheapest one that
/// covers it, else the one that restores most (then the cheaper); ties go to the caster with more magic.
fn best(
    party: &[Member],
    spells: &[&Spell],
    need: i32,
    target: usize,
    cost: &dyn Fn(u8) -> i32,
) -> Option<Cast> {
    // (covers, amount, cost, caster magic, cast)
    let mut found: Option<(bool, i32, i32, i32, Cast)> = None;
    for s in spells {
        let per = cost(s.id);
        if per <= 0 {
            continue;
        }
        for (c, m) in party.iter().enumerate() {
            if !m.alive || !m.can_cast || !m.knows.contains(&s.id) {
                continue;
            }
            let magic = m.cur(MAGIC);
            let pmax = (1..=MAX_POWER)
                .filter(|p| per * p <= magic)
                .max()
                .unwrap_or(0);
            if pmax == 0 {
                continue;
            }
            let p_need = ((need + s.per_power - 1) / s.per_power).max(1);
            let (covers, power) = if p_need <= pmax {
                (true, p_need)
            } else {
                (false, pmax)
            };
            let cand = (
                covers,
                s.per_power * power,
                per * power,
                magic,
                Cast {
                    caster: c,
                    target,
                    spell: s.id,
                    power,
                },
            );
            let better = match &found {
                None => true,
                Some(f) => match (cand.0, f.0) {
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) => cand.2 < f.2 || (cand.2 == f.2 && cand.3 > f.3),
                    (false, false) => {
                        cand.1 > f.1
                            || (cand.1 == f.1 && (cand.2 < f.2 || (cand.2 == f.2 && cand.3 > f.3)))
                    }
                },
            };
            if better {
                found = Some(cand);
            }
        }
    }
    found.map(|f| f.4)
}

/// The next cast: cures first (in `CURE_ORDER`, member by member), then hitpoints (the lowest share first, as
/// AUTOHEAL picks), then vitality. None when nothing more can be cast.
pub fn next_cast(party: &[Member], cost: &dyn Fn(u8) -> i32) -> Option<Cast> {
    for &n in CURE_ORDER.iter().filter(|&&n| n != 0) {
        for (t, m) in party.iter().enumerate() {
            if !m.alive || m.cur(n) <= 0 {
                continue;
            }
            let spells: Vec<&Spell> = SPELLS
                .iter()
                .filter(|s| matches!(s.kind, Kind::Cure(cs) if cs.contains(&n)))
                .collect();
            // A spell that lowers several conditions is sized for the worst of them.
            let need = spells
                .iter()
                .flat_map(|s| match s.kind {
                    Kind::Cure(cs) => cs.to_vec(),
                    _ => vec![],
                })
                .map(|c| m.cur(c))
                .max()
                .unwrap_or(0);
            if let Some(c) = best(party, &spells, need, t, cost) {
                return Some(c);
            }
        }
    }
    for (kind, n) in [(Kind::Hitpoints, HITPOINTS), (Kind::Vitality, VITALITY)] {
        let spells: Vec<&Spell> = SPELLS.iter().filter(|s| s.kind == kind).collect();
        let mut hurt: Vec<usize> = (0..party.len())
            .filter(|&t| party[t].alive && party[t].deficit(n) > 0)
            .collect();
        hurt.sort_by_key(|&t| (party[t].percent(n), t));
        if let Some(&t) = hurt.first()
            && let Some(c) = best(party, &spells, party[t].deficit(n), t, cost)
        {
            return Some(c);
        }
    }
    None
}

/// Everyone alive is restored: hitpoints, vitality and magic full, spirit too where it comes back (a safe
/// haven), and none of the conditions a rest wears off left.
pub fn restored(party: &[Member], spirit_counts: bool) -> bool {
    party.iter().filter(|m| m.alive).all(|m| {
        [HITPOINTS, VITALITY, MAGIC]
            .iter()
            .all(|&n| m.deficit(n) == 0)
            && (!spirit_counts || m.deficit(SPIRIT) == 0)
            && REST_WEARS_OFF.iter().all(|&n| m.cur(n) <= 0)
    })
}

/// Conditions that keep a healer from casting after the rest (the AUTOHEAL gate) and that a rest wears off. Sleep
/// is not here: the mod wakes the party when it ends a rest. (Silence blocks with game-fixes' silence fix; without
/// it a silenced healer just rests until it has worn off.)
const BLOCKS_CASTING: [usize; 4] = [UNCONSCIOUS, PARALYZED, BERSERK, SILENCE];

/// What one spell kind is still needed for (anyone alive with that need). Sleep is no need: everyone sleeps
/// during a rest.
fn needed(party: &[Member], kind: Kind) -> bool {
    party.iter().filter(|m| m.alive).any(|m| match kind {
        Kind::Hitpoints => m.deficit(HITPOINTS) > 0,
        Kind::Vitality => m.deficit(VITALITY) > 0,
        Kind::Cure(cs) => cs.iter().any(|&c| c != SLEEP && m.cur(c) > 0),
    })
}

/// During FIX's rest: the casters are back for another round. True when at least one living member knows a FIX
/// spell that is still needed and could pay for it, and every such member's magic is full with nothing left that
/// keeps them from casting (asleep or not: everyone sleeps while resting). A petrified healer isn't waited for.
pub fn casters_ready(party: &[Member], cost: &dyn Fn(u8) -> i32) -> bool {
    let useful: Vec<&Member> = party
        .iter()
        .filter(|m| {
            m.alive
                && m.cur(PETRIFIED) <= 0
                && SPELLS.iter().any(|s| {
                    m.knows.contains(&s.id)
                        && needed(party, s.kind)
                        && (1..=m.cond[MAGIC].1).contains(&cost(s.id))
                })
        })
        .collect();
    !useful.is_empty()
        && useful
            .iter()
            .all(|m| m.deficit(MAGIC) == 0 && BLOCKS_CASTING.iter().all(|&n| m.cur(n) <= 0))
}

/// How a rest began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestStart {
    /// Someone to restore.
    Hurt,
    /// Everyone restored: a rest to pass time.
    Restored,
    /// Someone to restore and the casters ready, though they had just found nothing to cast: another round
    /// wouldn't help, so only "everyone restored" ends the rest.
    CastersStuck,
}

/// Whether a healer sleeps before a rest: ending the rest wakes them, so "casters ready" may end it at once.
pub fn healer_asleep(party: &[Member]) -> bool {
    party
        .iter()
        .any(|m| m.alive && m.cur(SLEEP) > 0 && !m.knows.is_empty())
}

pub fn rest_start(done: bool, ready: bool, healer_asleep: bool) -> RestStart {
    match (done, ready && !healer_asleep) {
        (true, _) => RestStart::Restored,
        (_, true) => RestStart::CastersStuck,
        _ => RestStart::Hurt,
    }
}

/// Why the mod ends a rest now: 0 it doesn't, 1 everyone restored, 2 the casters are ready (FIX's rest only).
pub fn rest_end(start: RestStart, fix: bool, done: bool, ready: bool) -> u8 {
    if done && (fix || start != RestStart::Restored) {
        1
    } else if fix && !done && ready && start == RestStart::Hurt {
        2
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(hp: (i32, i32), magic: (i32, i32), knows: &[u8]) -> Member {
        let mut m = Member {
            alive: true,
            can_cast: true,
            knows: knows.to_vec(),
            ..Default::default()
        };
        m.cond[HITPOINTS] = hp;
        m.cond[VITALITY] = (50, 50);
        m.cond[MAGIC] = magic;
        m
    }

    /// SPELLDAT +7 of the FIX spells (rig data).
    fn cost(id: u8) -> i32 {
        match id {
            27 => 2,
            25 => 8,
            8 => 10,
            82 => 10,
            24 => 8,
            26 => 4,
            93 => 6,
            124 => 14,
            28 => 16,
            _ => 0,
        }
    }

    #[test]
    fn cheapest_heal_that_covers() {
        let p = vec![
            member((10, 13), (40, 40), &[27, 25]),
            member((20, 20), (0, 0), &[]),
        ];
        // 3 HP: Cure Light Wounds power 1 (4 HP, 2 magic) beats Cure Heavy Wounds power 1 (14 HP, 8 magic).
        assert_eq!(
            next_cast(&p, &cost),
            Some(Cast {
                caster: 0,
                target: 0,
                spell: 27,
                power: 1
            })
        );
        let p = vec![
            member((10, 40), (40, 40), &[27, 25]),
            member((20, 20), (0, 0), &[]),
        ];
        // 30 HP: CLW tops out at 24 (power 6, 12 magic); CHW power 3 covers it for 24 magic.
        assert_eq!(
            next_cast(&p, &cost),
            Some(Cast {
                caster: 0,
                target: 0,
                spell: 25,
                power: 3
            })
        );
    }

    #[test]
    fn the_most_it_can_when_nothing_covers() {
        let p = vec![member((1, 200), (20, 40), &[27, 25])];
        // 20 magic: CHW power 2 (28 HP, 16 magic) beats CLW power 6 (24 HP, 12 magic).
        assert_eq!(
            next_cast(&p, &cost),
            Some(Cast {
                caster: 0,
                target: 0,
                spell: 25,
                power: 2
            })
        );
        let p = vec![member((1, 200), (1, 40), &[27, 25])];
        assert_eq!(next_cast(&p, &cost), None);
    }

    #[test]
    fn cures_before_heals_and_the_lowest_share_first() {
        let mut a = member((5, 10), (40, 40), &[27, 82]);
        let mut b = member((5, 50), (0, 0), &[]);
        b.cond[POISON] = (20, 100);
        assert_eq!(
            next_cast(&[a.clone(), b.clone()], &cost),
            Some(Cast {
                caster: 0,
                target: 1,
                spell: 82,
                power: 2
            })
        );
        b.cond[POISON] = (0, 100);
        a.cond[HITPOINTS] = (5, 10);
        // 50 % against 10 %: b first.
        assert_eq!(next_cast(&[a, b], &cost).map(|c| c.target), Some(1));
    }

    #[test]
    fn asleep_casters_wait_and_sound_mind_wakes() {
        let mut a = member((10, 10), (40, 40), &[93, 27]);
        a.can_cast = false;
        let mut b = member((5, 10), (40, 40), &[93]);
        b.cond[SLEEP] = (0, 100);
        a.cond[SLEEP] = (30, 100);
        // b casts Sound Mind on a (sleep 30: power 3).
        assert_eq!(
            next_cast(&[a, b], &cost),
            Some(Cast {
                caster: 1,
                target: 0,
                spell: 93,
                power: 3
            })
        );
    }

    #[test]
    fn restored_and_ready() {
        let mut a = member((10, 10), (40, 40), &[27]);
        let b = member((10, 10), (0, 0), &[]);
        assert!(restored(&[a.clone(), b.clone()], false));
        a.cond[SLEEP] = (50, 100); // the rest's own sleep doesn't count
        assert!(restored(&[a.clone(), b.clone()], false));
        a.cond[SPIRIT] = (5, 10);
        assert!(restored(&[a.clone(), b.clone()], false));
        assert!(!restored(&[a.clone(), b.clone()], true));
        a.cond[POISON] = (1, 100);
        assert!(!restored(&[a.clone(), b.clone()], false));
        a.cond[POISON] = (0, 100);
        a.cond[DISEASE] = (40, 100); // a rest can't cure it: not waited for
        assert!(restored(&[a.clone(), b.clone()], false));

        // Casters ready: b hurt, a (the healer) full.
        let mut b = b;
        b.cond[HITPOINTS] = (5, 10);
        assert!(casters_ready(&[a.clone(), b.clone()], &cost));
        a.cond[MAGIC] = (30, 40);
        assert!(!casters_ready(&[a.clone(), b.clone()], &cost));
        // Nobody knows a spell for the need: never "ready" (the rest runs to restored).
        a.knows = vec![82];
        assert!(!casters_ready(&[a, b], &cost));
    }

    #[test]
    fn the_rests_own_sleep_is_no_need() {
        // Everyone healed and asleep, the Sound Mind caster's magic full, another's not: no reason to stop.
        let mut a = member((10, 10), (40, 40), &[93]);
        let mut b = member((10, 10), (10, 40), &[]);
        a.cond[SLEEP] = (100, 100);
        b.cond[SLEEP] = (100, 100);
        assert!(!casters_ready(&[a.clone(), b.clone()], &cost));
        b.cond[FEAR] = (10, 100);
        assert!(casters_ready(&[a, b], &cost));
    }

    #[test]
    fn when_a_rest_ends() {
        use RestStart::*;
        // Casters ready from the start: they had nothing to cast, only "restored" ends it.
        let s = rest_start(false, true, false);
        assert_eq!(s, CastersStuck);
        assert_eq!(rest_end(s, true, false, true), 0);
        assert_eq!(rest_end(s, true, true, false), 1);
        // ... unless a healer was asleep: the rest ends at once and wakes them.
        let s = rest_start(false, true, true);
        assert_eq!(s, Hurt);
        assert_eq!(rest_end(s, true, false, true), 2);
        // Magic to recover first: ends once it is back; a plain rest only once everyone is restored.
        let s = rest_start(false, false, false);
        assert_eq!(rest_end(s, true, false, false), 0);
        assert_eq!(rest_end(s, true, false, true), 2);
        assert_eq!(rest_end(s, false, false, true), 0);
        assert_eq!(rest_end(s, false, true, false), 1);
        // A plain rest begun with everyone restored passes time.
        let s = rest_start(true, false, false);
        assert_eq!(rest_end(s, false, true, false), 0);

        let mut a = member((10, 10), (40, 40), &[27]);
        assert!(!healer_asleep(&[a.clone()]));
        a.cond[SLEEP] = (30, 100);
        assert!(healer_asleep(&[a.clone()]));
        a.knows.clear();
        assert!(!healer_asleep(&[a]));
    }

    #[test]
    fn a_healer_who_could_not_cast_is_not_ready() {
        let mut a = member((10, 10), (40, 40), &[27]);
        let b = member((5, 10), (0, 0), &[]);
        for n in BLOCKS_CASTING {
            a.cond[n] = (20, 100);
            assert!(!casters_ready(&[a.clone(), b.clone()], &cost));
            a.cond[n] = (0, 100);
        }
        a.cond[PETRIFIED] = (20, 100);
        assert!(!casters_ready(&[a.clone(), b.clone()], &cost));
        a.cond[PETRIFIED] = (0, 100);
        assert!(casters_ready(&[a.clone(), b.clone()], &cost));
        // One magic at most never pays for Cure Light Wounds (2).
        a.cond[MAGIC] = (1, 1);
        assert!(!casters_ready(&[a, b], &cost));
    }
}
