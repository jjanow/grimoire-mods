//! The training cost formula (item 2.129, user s116): how much more training a +1 takes as the skill's base rises.
//!
//! cost = base% x (1 + (top - 1) x (skill / 100) ^ curve), "skill" the trained base (no items or spells). A cost
//! of 3 means a training point counts one time in three: the game's counter has five bits, so its points per +1
//! can't be raised past 31, and dividing the points instead needs nothing new in the save. What is left after the
//! division is a chance (5 points at cost 2 = 2 points, and one time in two a third).
//!
//! The defaults (100, 1, 1) make the cost 1 at every skill: the game's own pace. Paid lessons (reason 34), the
//! racial skill (0) and level-up points stay outside it.

use crate::rules::{self, IRON_HANDS, NINJITSU, WEAPON_SKILLS};
use grim_runtime::toml;

const HAND_TO_HAND: u8 = 42;
/// Fighting skills beside the weapon skills ("combat").
const FIGHTING: [u8; 10] = [
    NINJITSU,
    IRON_HANDS,
    rules::BACKSTABBING,
    rules::DEFLECTION,
    rules::IAJITSU,
    rules::EVASION,
    rules::BERSERKING,
    rules::LETHAL_BLOW,
    rules::ACCURACY,
    rules::SHIELD,
];

/// Parts of a point the chance of a leftover fraction is rolled in. Not more: the game's random number is a 15-bit
/// rand() % n, so with 10,000 low rolls come up too often (a third read 0.39 on the rig, s116).
const PARTS: i32 = 1000;

/// Which skills the formula covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Combat,
    Unarmed,
}

/// The formula's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    pub base_percent: i32,
    pub top: i32,
    pub curve: i32,
    pub scope: Scope,
}

impl Scale {
    pub const DEFAULT: Scale = Scale {
        base_percent: 100,
        top: 1,
        curve: 1,
        scope: Scope::All,
    };

    /// The `scale_` settings from the mod's table; numbers out of range are clamped, an unknown word is an error.
    pub fn read(t: &toml::Table) -> Result<Scale, String> {
        let d = Scale::DEFAULT;
        let int = |k: &str, def: i32, lo: i64, hi: i64| {
            t.get(k)
                .and_then(toml::Value::as_integer)
                .map_or(def, |v| v.clamp(lo, hi) as i32)
        };
        Ok(Scale {
            base_percent: int("scale_base_percent", d.base_percent, 25, 1000),
            top: int("scale_top", d.top, 1, 20),
            curve: int("scale_curve", d.curve, 1, 4),
            scope: match t.get("scale_skills").and_then(toml::Value::as_str) {
                None | Some("all") => Scope::All,
                Some("combat") => Scope::Combat,
                Some("unarmed") => Scope::Unarmed,
                Some(v) => {
                    return Err(format!(
                        "scale_skills = \"{v}\" (\"all\", \"combat\" or \"unarmed\")"
                    ));
                }
            },
        })
    }

    /// Whether the cost is 1 at every skill (the game's own pace).
    pub fn neutral(&self) -> bool {
        self.base_percent == 100 && self.top == 1
    }

    pub fn covers(&self, skill: u8) -> bool {
        skill != 0
            && match self.scope {
                Scope::All => true,
                Scope::Combat => WEAPON_SKILLS.contains(&skill) || FIGHTING.contains(&skill),
                Scope::Unarmed => [HAND_TO_HAND, NINJITSU, IRON_HANDS].contains(&skill),
            }
    }

    /// How many times the usual training a +1 takes at `base`.
    pub fn cost(&self, base: i32) -> f64 {
        let v = f64::from(base.clamp(0, 100)) / 100.0;
        f64::from(self.base_percent) / 100.0 * (1.0 + f64::from(self.top - 1) * v.powi(self.curve))
    }

    /// The points an event worth `points` gives at `base`: points / cost, a leftover fraction as a chance.
    /// `roll(n)` = random 1..n. -1 (the lookup's "nothing") when none are left.
    pub fn points(
        &self,
        points: i32,
        skill: u8,
        reason: i32,
        base: i32,
        mut roll: impl FnMut(i32) -> i32,
    ) -> i32 {
        if points < 1
            || self.neutral()
            || reason == i32::from(rules::R_TUTORED)
            || !self.covers(skill)
        {
            return points;
        }
        let parts = (f64::from(points) / self.cost(base) * f64::from(PARTS)).round() as i32;
        let (whole, rest) = (parts / PARTS, parts % PARTS);
        let out = whole + i32::from(rest > 0 && roll(PARTS) <= rest);
        if out > 0 { out } else { -1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIVE: Scale = Scale {
        top: 5,
        ..Scale::DEFAULT
    };

    #[test]
    fn defaults_are_the_games_pace() {
        let s = Scale::read(&toml::Table::new()).unwrap();
        assert_eq!(s, Scale::DEFAULT);
        assert!(s.neutral());
        for b in 0..=100 {
            assert!((s.cost(b) - 1.0).abs() < 1e-9);
            assert_eq!(s.points(3, 13, 12, b, |_| panic!("no roll")), 3);
        }
    }

    #[test]
    fn cost_follows_the_formula() {
        for (b, c) in [(0, 1.0), (25, 2.0), (50, 3.0), (75, 4.0), (100, 5.0)] {
            assert!((FIVE.cost(b) - c).abs() < 1e-9);
        }
        let late = Scale { curve: 2, ..FIVE };
        for (b, c) in [(25, 1.25), (50, 2.0), (75, 3.25), (100, 5.0)] {
            assert!((late.cost(b) - c).abs() < 1e-9);
        }
        let half = Scale {
            base_percent: 50,
            ..FIVE
        };
        assert!((half.cost(50) - 1.5).abs() < 1e-9);
    }

    /// Over every roll the average is points / cost, for slower and faster training.
    #[test]
    fn points_average_out() {
        for (s, p, b) in [
            (FIVE, 1, 50),
            (FIVE, 3, 25),
            (FIVE, 7, 99),
            (
                Scale {
                    base_percent: 25,
                    ..Scale::DEFAULT
                },
                7,
                40,
            ),
        ] {
            let sum: i64 = (1..=PARTS)
                .map(|r| i64::from(s.points(p, 13, 12, b, |_| r).max(0)))
                .sum();
            let mean = sum as f64 / f64::from(PARTS);
            assert!((mean - f64::from(p) / s.cost(b)).abs() < 1e-3, "{s:?} {p}");
        }
    }

    #[test]
    fn lessons_racial_and_uncovered_skills_are_left_alone() {
        let no = |_: i32| -> i32 { panic!("no roll") };
        assert_eq!(FIVE.points(4, 13, 34, 90, no), 4);
        assert_eq!(FIVE.points(1, 0, 12, 90, no), 1);
        assert_eq!(FIVE.points(-1, 13, 12, 90, no), -1);
        let fists = Scale {
            scope: Scope::Unarmed,
            ..FIVE
        };
        assert_eq!(fists.points(3, 13, 12, 90, no), 3);
        assert!(fists.covers(42) && fists.covers(3) && fists.covers(40));
        let combat = Scale {
            scope: Scope::Combat,
            ..FIVE
        };
        assert!(combat.covers(13) && combat.covers(41) && !combat.covers(28) && !combat.covers(43));
    }

    #[test]
    fn settings_are_read_and_checked() {
        let s = Scale::read(
            &"scale_base_percent = 5\nscale_top = 99\nscale_curve = 2\nscale_skills = \"combat\""
                .parse()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            (s.base_percent, s.top, s.curve, s.scope),
            (25, 20, 2, Scope::Combat)
        );
        assert!(Scale::read(&"scale_skills = \"fists\"".parse().unwrap()).is_err());
    }
}
