//! What BUFF casts next: plain logic over the party's numbers (no game memory), so the host tests cover it.
//!
//! Every spell here adds to a party effect: the amounts come from their scripts (SLICE = 14; docs/re/spell-scripts.md)
//! and don't depend on the casting skill, and none of these spells can fizzle or backfire (SPELLDAT +10 is 0,
//! 0x5BA190): a cast that changes nothing means a place without magic. The effect's value is also its time left, so
//! "below the target" means both weaker and shorter than wanted. Each cast takes 1 off every running effect.

/// A spell BUFF may cast: its id, the party effect it raises (0x5BD9E0's id), how much per power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spell {
    pub id: u8,
    pub name: &'static str,
    pub effect: usize,
    pub per_power: i32,
}

const fn s(id: u8, name: &'static str, effect: usize, per_power: i32) -> Spell {
    Spell {
        id,
        name,
        effect,
        per_power,
    }
}

/// The setup window's spells, in the order it lists them. Only spells that add to a counter the whole party
/// shares; Time Stop, Bless, Haste and Strength are gone in a few steps and left to the player.
pub const SPELLS: [Spell; 10] = [
    s(125, "Armorplate", 16, 14),
    s(74, "Magic Screen", 15, 14),
    s(120, "Enchanted Blade", 14, 14),
    s(140, "Deflection Screen", 12, 14),
    s(158, "Mirror Mirage", 13, 14),
    s(164, "Sonic Shield", 8, 14),
    s(168, "Create Light", 3, 28),
    s(163, "Feather Fall", 4, 28),
    s(7, "Magic Bells", 18, 28),
    s(99, "Spiderscale", 7, 28),
];

pub const MAX_POWER: i32 = 7;

pub fn spell_named(name: &str) -> Option<usize> {
    SPELLS
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name.trim()))
}

/// A list setting ("Armorplate, Magic Screen") as a mask over [`SPELLS`], with the names it doesn't know.
pub fn parse_list(t: &str) -> (u16, Vec<String>) {
    let (mut mask, mut bad) = (0, Vec::new());
    for n in t.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        match spell_named(n) {
            Some(i) => mask |= 1 << i,
            None => bad.push(n.to_string()),
        }
    }
    (mask, bad)
}

pub fn format_list(mask: u16) -> String {
    let names: Vec<&str> = (0..SPELLS.len())
        .filter(|i| mask >> i & 1 != 0)
        .map(|i| SPELLS[i].name)
        .collect();
    names.join(", ")
}

/// A party member as BUFF sees it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Member {
    /// Alive and able to cast (the game's own gate).
    pub can_cast: bool,
    pub magic: i32,
    pub magic_max: i32,
    /// Mask over [`SPELLS`].
    pub knows: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub caster: usize,
    /// Index into [`SPELLS`].
    pub spell: usize,
    pub power: i32,
}

/// What BUFF keeps up, and how far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub list: u16,
    pub target: i32,
    /// Percent of each caster's full magic that is never spent.
    pub reserve: i32,
}

/// The magic `m` may spend.
fn free(m: &Member, reserve: i32) -> i32 {
    // Rounded up, so the reserve is never undercut.
    let keep = (m.magic_max * reserve + 99) / 100;
    if m.can_cast {
        (m.magic - keep).max(0)
    } else {
        0
    }
}

/// The best cast of spell `i` that adds `need`: the caster with the most magic to spare among those who
/// can pay for all of it, else the one who can pay for the most of it.
fn best(party: &[Member], i: usize, need: i32, cost: i32, reserve: i32) -> Option<Cast> {
    let want = ((need + SPELLS[i].per_power - 1) / SPELLS[i].per_power).clamp(1, MAX_POWER);
    party
        .iter()
        .enumerate()
        .filter(|(_, m)| m.knows >> i & 1 != 0)
        .filter_map(|(k, m)| {
            let spare = free(m, reserve);
            let power = (spare / cost.max(1)).min(want);
            (power > 0).then_some((power, spare, k))
        })
        .max_by_key(|&(power, spare, k)| (power, spare, std::cmp::Reverse(k)))
        .map(|(power, _, caster)| Cast {
            caster,
            spell: i,
            power,
        })
}

/// The next cast: the listed spell furthest below the target first.
pub fn next_cast(
    party: &[Member],
    effects: &[i32; 22],
    rule: Rule,
    cost: &dyn Fn(u8) -> i32,
) -> Option<Cast> {
    let mut low: Vec<usize> = low(effects, rule).collect();
    low.sort_by_key(|&i| effects[SPELLS[i].effect]);
    // The casts still to come take a few points off again.
    let slack = rule.list.count_ones() as i32;
    low.into_iter().find_map(|i| {
        let need = rule.target + slack - effects[SPELLS[i].effect];
        best(party, i, need, cost(SPELLS[i].id), rule.reserve)
    })
}

/// The listed spells below the target.
pub fn low(effects: &[i32; 22], rule: Rule) -> impl Iterator<Item = usize> + '_ {
    (0..SPELLS.len())
        .filter(move |&i| rule.list >> i & 1 != 0 && effects[SPELLS[i].effect] < rule.target)
}

/// Why a listed spell stayed below the target.
fn why(party: &[Member], i: usize) -> &'static str {
    if !party.iter().any(|m| m.knows >> i & 1 != 0) {
        "NOBODY KNOWS"
    } else if !party.iter().any(|m| m.knows >> i & 1 != 0 && m.can_cast) {
        "NO CASTER FOR"
    } else {
        "NO MAGIC FOR"
    }
}

/// The message box shows one line of about this many letters.
pub const LINE: usize = 40;

/// One line on what a click did; the numbers stand on the icons.
pub fn summary(
    party: &[Member],
    before: &[i32; 22],
    after: &[i32; 22],
    rule: Rule,
    failed: bool,
) -> String {
    if rule.list == 0 {
        return "EMPTY LIST: RIGHT-CLICK TO CHOOSE SPELLS".into();
    }
    if failed {
        return "THE MAGIC FAILS HERE.".into();
    }
    let up = (0..SPELLS.len())
        .filter(|&i| rule.list >> i & 1 != 0)
        .filter(|&i| after[SPELLS[i].effect] > before[SPELLS[i].effect])
        .count();
    // What is still low, spells nobody knows only when there is nothing else to say.
    let mut miss: Vec<(&str, usize)> = low(after, rule).map(|i| (why(party, i), i)).collect();
    if up > 0 || miss.iter().any(|m| m.0 != "NOBODY KNOWS") {
        miss.retain(|m| m.0 != "NOBODY KNOWS");
    }
    let rest = match miss[..] {
        [] => String::new(),
        [(w, i)] => format!("{w} {}.", SPELLS[i].name.to_uppercase()),
        [(w, _), ..] if miss.iter().all(|m| m.0 == w) => format!("{w} {} SPELLS.", miss.len()),
        _ => format!("{} SPELLS STILL LOW.", miss.len()),
    };
    match (up, rest.is_empty()) {
        (0, true) => "ALL BUFFS ARE UP.".into(),
        (0, false) => rest,
        (1, true) => "1 BUFF CAST.".into(),
        (n, true) => format!("{n} BUFFS CAST."),
        (n, false) => format!("CAST {n}. {rest}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATTLE: Rule = Rule {
        list: 0b1_1111,
        target: 60,
        reserve: 30,
    };

    fn mage(magic: i32, max: i32, knows: u16) -> Member {
        Member {
            can_cast: true,
            magic,
            magic_max: max,
            knows,
        }
    }

    fn cost(_: u8) -> i32 {
        4
    }

    #[test]
    fn tops_up_the_lowest_first() {
        let p = [mage(100, 100, 0b11)];
        let mut e = [0; 22];
        e[16] = 30;
        // Magic Screen at 0 goes first, at the power that reaches 60 and the 5 the other casts may cost.
        let c = next_cast(&p, &e, BATTLE, &cost).unwrap();
        assert_eq!((c.spell, c.power), (1, 5));
        e[15] = 70;
        // Armorplate lacks 30 (35 with the slack): power 3.
        let c = next_cast(&p, &e, BATTLE, &cost).unwrap();
        assert_eq!((c.spell, c.power), (0, 3));
        e[16] = 60;
        assert_eq!(next_cast(&p, &e, BATTLE, &cost), None);
    }

    #[test]
    fn a_batch_ends_with_everything_up() {
        let mut p = [mage(400, 400, 0b1_1111)];
        let mut e = [0; 22];
        let mut n = 0;
        while let Some(c) = next_cast(&p, &e, BATTLE, &cost) {
            e.iter_mut().for_each(|v| *v = (*v - 1).max(0));
            e[SPELLS[c.spell].effect] += SPELLS[c.spell].per_power * c.power;
            p[0].magic -= cost(0) * c.power;
            n += 1;
            assert!(n < 20);
        }
        assert_eq!(low(&e, BATTLE).count(), 0);
        assert_eq!(n, 5);
        assert!(p[0].magic >= 120);
    }

    #[test]
    fn picks_who_can_spare_it_and_keeps_the_reserve() {
        let e = [0; 22];
        let r = Rule { list: 1, ..BATTLE };
        // Both can pay: the one with more to spare.
        let p = [mage(80, 100, 1), mage(100, 100, 1)];
        assert_eq!(next_cast(&p, &e, r, &cost).unwrap().caster, 1);
        // More magic but a bigger reserve: only 10 to spare (power 2), the other pays for all of it.
        let p = [mage(60, 60, 1), mage(310, 1000, 1)];
        let c = next_cast(&p, &e, r, &cost).unwrap();
        assert_eq!((c.caster, c.power), (0, 5));
        // Alone, it casts what it can.
        assert_eq!(next_cast(&p[1..], &e, r, &cost).unwrap().power, 2);
        // 3 over the reserve is less than one power; no reserve spends it all.
        let mut p = [mage(33, 100, 1)];
        assert_eq!(next_cast(&p, &e, r, &cost), None);
        let r = Rule { reserve: 0, ..r };
        assert!(next_cast(&p, &e, r, &cost).is_some());
        p[0].can_cast = false;
        assert_eq!(next_cast(&p, &e, r, &cost), None);
    }

    #[test]
    fn says_what_happened() {
        let p = [mage(31, 100, 0b11)];
        let (b, mut a) = ([0; 22], [0; 22]);
        a[16] = 98;
        assert_eq!(
            summary(&p, &b, &a, BATTLE, false),
            "CAST 1. NO MAGIC FOR MAGIC SCREEN."
        );
        let two = Rule { list: 3, ..BATTLE };
        a[15] = 70;
        assert_eq!(summary(&p, &a, &a, two, false), "ALL BUFFS ARE UP.");
        assert_eq!(summary(&[], &b, &b, two, false), "NOBODY KNOWS 2 SPELLS.");
        assert!(summary(&p, &b, &b, Rule { list: 0, ..two }, false).contains("EMPTY"));
        // The longest line fits the message box.
        let longest = SPELLS.iter().map(|s| s.name.len()).max().unwrap_or(0);
        assert!("CAST 5. NO CASTER FOR .".len() + longest <= LINE);
    }

    #[test]
    fn lists_round_trip() {
        let (m, bad) = parse_list("Armorplate, magic screen,, Nonsense");
        assert_eq!((m, bad), (3, vec!["Nonsense".to_string()]));
        assert_eq!(format_list(m), "Armorplate, Magic Screen");
        assert_eq!(parse_list(&format_list(0x3FF)).0, 0x3FF);
    }
}
