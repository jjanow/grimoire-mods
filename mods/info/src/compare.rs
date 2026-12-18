//! Gear comparison (PLAN 2.86): an item against what a character wears in its place. The numbers follow the
//! recompute 0x5F3B40 (docs/re/item-stats.md "Comparison"): a place adds armour + forged levels (clamped to
//! -125..125) to IAC, every worn item's to-hit (definition +0x27) adds up, and the load is the worn items' weight
//! x quantity. A two-handed weapon for the Prime hand sends the Alter hand's item into the pack (game-fixes
//! `twohand`, PLAN 2.87; the game alone left it worn), so its armour, to-hit and weight leave with it.
//!
//! Shown only for an identified item, and only what the game would show for both items: to-hit (and the bonuses
//! that make an item "special") come from the Super ID page. A better / worse verdict only where armour (armour,
//! shields) or damage (weapons, missiles) decides and neither item has special effects.

use crate::items::{Item, LOCATIONS};
use crate::snap::Snap;

/// What one item brings to its place.
#[derive(Clone, Debug, PartialEq)]
struct Stats {
    /// The place's armour: definition +0x25 + forged levels, clamped as 0x5F3B40 does.
    armour: i32,
    /// Average damage (sharpened: one die more), for an item with damage dice.
    avg: Option<f64>,
    /// Definition to-hit, None while Super ID hides it; 32 when enchanted (shown once identified).
    to_hit: Option<i32>,
    enchant: i32,
    /// Weight x quantity, tenths of a pound.
    weight: i32,
    /// No spells, magic, lethal, poison, enchantment or Super ID bonuses: armour or damage alone decide.
    plain: bool,
}

fn stats(it: &Item) -> Stats {
    let forge = it.level(14) as i32;
    let armour = (i32::from(it.sw(0x25)) + forge).clamp(-125, 125);
    let (n, sides) = (i32::from(it.b(0x2B)), i32::from(it.b(0x2C)));
    let sharp = it.level(11);
    let avg = (n > 0 && sides > 0).then(|| crate::items::avg_dice(n + i32::from(sharp > 0), sides));
    let enchant = if it.flags() >> 23 & 1 == 1 { 32 } else { 0 };
    let to_hit = it.super_id.then(|| i32::from(it.sw(0x27)));
    let qty = i32::from(it.copy[3]).max(1);
    let weight = i32::from(it.sw(0x22)) * qty;
    let w0 = it.w(0);
    let spells = it.spells.iter().any(|s| !s.is_empty()) || (0x5B..0x60).any(|o| it.b(o) != 0);
    let bonuses = it.super_id
        && ((it.b(0x10) != 0 && it.sw(0x11) != 0)
            || (it.b(0x13) != 0 && it.sw(0x14) != 0)
            || (it.b(0x16) != 0 && it.b(0x17) != 0)
            || it.sw(0x29) != 0
            || it.sw(0x27) != 0);
    let plain = !spells
        && !bonuses
        && w0 & 2 == 0
        && w0 & 1 << 15 == 0
        && it.level(17) == 0
        && enchant == 0;
    Stats {
        armour,
        avg,
        to_hit,
        enchant,
        weight,
        plain,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Worse,
    Same,
}

/// The item against what one character wears.
#[derive(Clone, Debug, PartialEq)]
pub struct Cmp {
    pub who: String,
    pub place: usize,
    /// The worn item's name, None for an empty place.
    pub worn: Option<String>,
    /// Armour change of the place (and so of IAC), and IAC after.
    pub armour: i32,
    pub iac_after: i32,
    /// Average damage: this item, the worn one.
    pub dmg: Option<(Option<f64>, Option<f64>)>,
    /// To-hit change; None when Super ID hides one of the two (then `enchant` is the known part).
    pub to_hit: Option<i32>,
    pub enchant: i32,
    /// Weight change and the load after, tenths of a pound; the limit in pounds.
    pub weight: i32,
    pub load_after: i32,
    pub max_load: i32,
    /// What decides and how it comes out.
    pub verdict: Option<(&'static str, Verdict)>,
    /// A two-handed weapon for the Prime hand while the Alter hand holds this (it goes into the pack).
    pub alter_off: Option<String>,
}

/// Why there is no comparison.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// Not worn anywhere, or not identified (the game shows nothing to compare).
    Nothing,
    /// The worn item isn't identified.
    WornUnknown(String),
}

/// Compare `it` with what `s` wears in its place.
pub fn compare(it: &Item, s: &Snap) -> Result<Cmp, No> {
    let place = usize::from(it.b(0xA));
    if !it.identified() || place == 0 || place >= LOCATIONS.len() {
        return Err(No::Nothing);
    }
    let worn = s.worn.get(place).and_then(|w| w.as_ref());
    // (A worn item's own panel leaves its wearer out: two copies of one item have the same 8 bytes.)
    if let Some(w) = worn
        && !w.identified()
    {
        return Err(No::WornUnknown(w.name.clone()));
    }
    let new = stats(it);
    let old = worn.map(stats);
    let alter = (place == 6 && it.w(0) & 4 != 0)
        .then(|| s.worn.get(7).and_then(|w| w.as_ref()))
        .flatten();
    let off = alter.map(stats);
    let armour =
        new.armour - old.as_ref().map_or(0, |o| o.armour) - off.as_ref().map_or(0, |o| o.armour);
    let weight =
        new.weight - old.as_ref().map_or(0, |o| o.weight) - off.as_ref().map_or(0, |o| o.weight);
    let enchant = new.enchant - old.as_ref().map_or(0, |o| o.enchant);
    // The Alter item's to-hit leaves too; unknown without Super ID (enchantment counts only for the weapon used).
    let off_hit = match &off {
        None => Some(0),
        Some(o) => o.to_hit,
    };
    let to_hit = match (&new.to_hit, old.as_ref().map(|o| o.to_hit), off_hit) {
        (Some(a), None, Some(c)) => Some(a - c + enchant),
        (Some(a), Some(Some(b)), Some(c)) => Some(a - b - c + enchant),
        _ => None,
    };
    let old_avg = old.as_ref().and_then(|o| o.avg);
    let dmg = (new.avg.is_some() || old_avg.is_some()).then_some((new.avg, old_avg));
    let ty = it.b(6);
    let plain = new.plain && old.as_ref().is_none_or(|o| o.plain);
    let verdict = if !plain || (8..=10).contains(&place) {
        None
    } else if matches!(ty, 1 | 3) {
        Some(("armour", sign(f64::from(armour))))
    } else if matches!(ty, 2 | 4) {
        // An empty hand fights with fists (Hand-to-Hand), not with nothing: no verdict against it.
        match (new.avg, old_avg) {
            (Some(a), Some(b)) => Some(("damage", sign(a - b))),
            _ => None,
        }
    } else {
        None
    };
    Ok(Cmp {
        who: s.name.clone(),
        place,
        worn: worn.map(|w| w.name.clone()),
        armour,
        iac_after: s.armour[1] + armour,
        dmg,
        to_hit,
        enchant,
        weight,
        load_after: s.load_tenths + weight,
        max_load: s.max_load,
        verdict,
        alter_off: alter.map(|w| w.name.clone()),
    })
}

fn sign(d: f64) -> Verdict {
    if d > 0.0 {
        Verdict::Better
    } else if d < 0.0 {
        Verdict::Worse
    } else {
        Verdict::Same
    }
}

fn lbs(t: i32) -> String {
    format!("{}.{}", t / 10, (t % 10).abs())
}

fn signed_lbs(t: i32) -> String {
    format!(
        "{}{}.{}",
        if t < 0 { "-" } else { "+" },
        t.abs() / 10,
        t.abs() % 10
    )
}

fn place_name(p: usize) -> &'static str {
    LOCATIONS.get(p).copied().unwrap_or("")
}

fn verdict_text(c: &Cmp) -> Option<String> {
    let (what, v) = c.verdict?;
    Some(match v {
        Verdict::Better => format!("Better: more {what}."),
        Verdict::Worse => format!("Worse: less {what}."),
        Verdict::Same => format!("Same {what}."),
    })
}

/// Encumbrance after (0x5F3510: (load - max) x 100 / max, load in whole pounds), when over the limit.
fn over(c: &Cmp) -> Option<i32> {
    let load = c.load_after / 10;
    (c.max_load > 0 && load > c.max_load).then(|| (load - c.max_load) * 100 / c.max_load)
}

/// The block for one character (workshop, equipment screen).
pub fn block(r: &Result<Cmp, No>, who: &str) -> String {
    let c = match r {
        Ok(c) => c,
        Err(No::Nothing) => return String::new(),
        Err(No::WornUnknown(n)) => {
            return format!("{who} wears {n} there, not identified: nothing to compare.\n");
        }
    };
    let mut b = match &c.worn {
        Some(n) => format!("!Against {}'s {n}:\n", c.who),
        None => format!(
            "!Against {}'s empty {} place:\n",
            c.who,
            place_name(c.place)
        ),
    };
    if c.armour != 0 || c.verdict.is_some_and(|(w, _)| w == "armour") {
        b += &format!("Armour {:+} (IAC {}).\n", c.armour, c.iac_after);
    }
    if let Some((new, old)) = c.dmg {
        let f = |v: Option<f64>| v.map_or("none".to_string(), |v| format!("{v:.1}"));
        b += &match (new, old) {
            (Some(a), Some(o)) => format!("Average damage {a:.1}, worn {o:.1} ({:+.1}).\n", a - o),
            _ => format!("Average damage {}, worn {}.\n", f(new), f(old)),
        };
    }
    match c.to_hit {
        Some(0) => {}
        Some(t) => b += &format!("To-hit {t:+}.\n"),
        None if c.enchant != 0 => {
            b += &format!(
                "To-hit {:+} from enchantment (other to-hit bonuses show with Super ID).\n",
                c.enchant
            )
        }
        None => {}
    }
    b += &format!(
        "Weight {} lbs: load {} of {} lbs",
        signed_lbs(c.weight),
        lbs(c.load_after),
        c.max_load
    );
    b += &match over(c) {
        Some(e) => format!(", Encumbrance {e}%.\n"),
        None => ".\n".to_string(),
    };
    if let Some(n) = &c.alter_off {
        b += &format!("Two-handed: {n} goes from the Alter hand into the pack (counted above).\n");
    }
    if let Some(v) = verdict_text(c) {
        b += &format!("!{v}\n");
    }
    b
}

/// One line for one member (exploring: everyone who can wear it).
pub fn line(r: &Result<Cmp, No>, who: &str) -> Option<String> {
    let c = match r {
        Ok(c) => c,
        Err(No::Nothing) => return None,
        Err(No::WornUnknown(n)) => return Some(format!("{who} ({n}, not identified): -")),
    };
    let mut parts = Vec::new();
    if c.armour != 0 {
        parts.push(format!("armour {:+}", c.armour));
    }
    if let Some((new, old)) = c.dmg {
        match (new, old) {
            (Some(a), Some(o)) => parts.push(format!("damage {:+.1}", a - o)),
            (Some(a), None) => parts.push(format!("damage {a:.1}")),
            (None, Some(o)) => parts.push(format!("damage -{o:.1}")),
            _ => {}
        }
    }
    if let Some(t) = c.to_hit.or(Some(c.enchant)).filter(|&t| t != 0) {
        parts.push(format!("to-hit {t:+}"));
    }
    parts.push(format!(
        "{} lbs (load {}/{}{})",
        signed_lbs(c.weight),
        c.load_after / 10,
        c.max_load,
        over(c).map_or(String::new(), |e| format!(", Enc {e}%"))
    ));
    if let Some(n) = &c.alter_off {
        parts.push(format!("{n} to the pack"));
    }
    let worn = c.worn.as_deref().unwrap_or("nothing");
    let mut l = format!("{} ({worn}): {}", c.who, parts.join(", "));
    l += match c.verdict {
        Some((_, Verdict::Better)) => ". Better.",
        Some((_, Verdict::Worse)) => ". Worse.",
        Some((_, Verdict::Same)) => ". Same.",
        None => ".",
    };
    Some(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, ty: u8, place: u8, ac: i16, dice: (u8, u8), wt: i16) -> Item {
        let mut def = vec![0u8; 0x72];
        def[6] = ty;
        def[0xA] = place;
        def[0x25..0x27].copy_from_slice(&ac.to_le_bytes());
        def[0x2B] = dice.0;
        def[0x2C] = dice.1;
        def[0x22..0x24].copy_from_slice(&wt.to_le_bytes());
        Item {
            copy: [
                name.bytes()
                    .fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(b)),
                1,
                0,
                1,
                0,
                0,
                0,
                2,
            ],
            def,
            name: name.into(),
            super_id: false,
            spells: Default::default(),
        }
    }

    fn flint() -> Snap {
        let mut s = Snap {
            name: "Flint".into(),
            max_load: 90,
            load_tenths: 600,
            ..Default::default()
        };
        s.armour[1] = 10;
        s.worn[6] = Some(item("Knife", 2, 6, 0, (1, 4), 10));
        s.worn[3] = Some(item("Shirt", 1, 3, 1, (0, 0), 20));
        s
    }

    #[test]
    fn better_weapon() {
        let sword = item("Sword", 2, 6, 0, (2, 6), 40);
        let r = compare(&sword, &flint());
        let c = r.as_ref().unwrap();
        assert_eq!(c.dmg, Some((Some(7.0), Some(2.5))));
        assert_eq!(c.weight, 30);
        assert_eq!(c.load_after, 630);
        assert_eq!(c.verdict, Some(("damage", Verdict::Better)));
        let b = block(&r, "Flint");
        assert!(b.contains("Against Flint's Knife"), "{b}");
        assert!(b.contains("Average damage 7.0, worn 2.5 (+4.5)"), "{b}");
        assert!(b.contains("Weight +3.0 lbs: load 63.0 of 90 lbs."), "{b}");
        assert!(b.contains("Better: more damage"), "{b}");
        let l = line(&r, "Flint").unwrap();
        assert_eq!(
            l,
            "Flint (Knife): damage +4.5, +3.0 lbs (load 63/90). Better."
        );
    }

    #[test]
    fn worse_armour_and_over_load() {
        let mut s = flint();
        s.load_tenths = 890;
        let plate = item("Rag", 1, 3, 0, (0, 0), 50);
        let r = compare(&plate, &s);
        let c = r.as_ref().unwrap();
        assert_eq!(c.armour, -1);
        assert_eq!(c.iac_after, 9);
        assert_eq!(c.verdict, Some(("armour", Verdict::Worse)));
        let b = block(&r, "Flint");
        assert!(b.contains("Armour -1 (IAC 9)"), "{b}");
        assert!(b.contains("load 92.0 of 90 lbs, Encumbrance 2%"), "{b}");
    }

    #[test]
    fn empty_place_and_rings() {
        let helm = item("Helm", 1, 1, 3, (0, 0), 30);
        let c = compare(&helm, &flint()).unwrap();
        assert_eq!(c.worn, None);
        assert_eq!(c.verdict, Some(("armour", Verdict::Better)));
        let ring = item("Ring", 5, 8, 2, (0, 0), 1);
        let c = compare(&ring, &flint()).unwrap();
        assert_eq!(c.verdict, None);
        assert_eq!(c.armour, 2);
        // A weapon into an empty hand: fists aren't nothing, no verdict.
        let mut s = flint();
        s.worn[6] = None;
        let c = compare(&item("Sword", 2, 6, 0, (2, 6), 40), &s).unwrap();
        assert_eq!(c.verdict, None);
    }

    #[test]
    fn special_effects_numbers_only() {
        let mut sword = item("Sword", 2, 6, 0, (2, 6), 40);
        sword.def[0] = 2; // magical
        assert_eq!(compare(&sword, &flint()).unwrap().verdict, None);
        let mut sword = item("Sword", 2, 6, 0, (2, 6), 40);
        sword.copy[6] |= 1 << 7; // enchanted (bit 23)
        let c = compare(&sword, &flint()).unwrap();
        assert_eq!(c.enchant, 32);
        assert!(block(&Ok(c), "Flint").contains("To-hit +32 from enchantment"));
        assert_eq!(compare(&sword, &flint()).unwrap().verdict, None);
    }

    #[test]
    fn hidden_and_unidentified() {
        let mut sword = item("Sword", 2, 6, 0, (2, 6), 40);
        sword.copy[7] = 0;
        assert_eq!(compare(&sword, &flint()), Err(No::Nothing));
        assert_eq!(block(&compare(&sword, &flint()), "Flint"), "");
        let mut s = flint();
        s.worn[6].as_mut().unwrap().copy[7] = 0;
        let sword = item("Sword", 2, 6, 0, (2, 6), 40);
        assert_eq!(compare(&sword, &s), Err(No::WornUnknown("Knife".into())));
        // To-hit: Super ID on the new item only, the worn one hides its part.
        let mut sword = item("Sword", 2, 6, 0, (2, 6), 40);
        sword.super_id = true;
        sword.def[0x27] = 5;
        let c = compare(&sword, &flint()).unwrap();
        assert_eq!(c.to_hit, None);
        assert!(!block(&Ok(c), "Flint").contains("To-hit"));
        let mut s = flint();
        s.worn[6].as_mut().unwrap().super_id = true;
        assert_eq!(compare(&sword, &s).unwrap().to_hit, Some(5));
        // An identical copy of the worn one compares as equal, not as "the same item".
        let knife = flint().worn[6].clone().unwrap();
        let c = compare(&knife, &flint()).unwrap();
        assert_eq!(c.verdict, Some(("damage", Verdict::Same)));
    }

    #[test]
    fn two_handed_sends_the_shield_to_the_pack() {
        let mut s = flint();
        s.worn[7] = Some(item("Buckler", 3, 7, 2, (0, 0), 30));
        let mut big = item("Claymore", 2, 6, 0, (3, 6), 80);
        big.def[0] = 4;
        let r = compare(&big, &s);
        let c = r.as_ref().unwrap();
        assert_eq!(c.alter_off.as_deref(), Some("Buckler"));
        assert_eq!(c.armour, -2);
        assert!(block(&r, "Flint").contains("Buckler goes from the Alter hand into the pack"));
        assert!(line(&r, "Flint").unwrap().contains("Buckler to the pack"));
    }

    #[test]
    fn stacks_weigh_by_quantity() {
        let mut s = flint();
        s.worn[7] = Some(item("Balls", 4, 7, 0, (1, 3), 1));
        s.worn[7].as_mut().unwrap().copy[3] = 32;
        let mut more = item("Stones", 4, 7, 0, (1, 4), 2);
        more.copy[3] = 10;
        let c = compare(&more, &s).unwrap();
        assert_eq!(c.weight, 20 - 32);
        assert_eq!(signed_lbs(c.weight), "-1.2");
    }
}
