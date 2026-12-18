//! The parts of quick-equip that need no game: item definitions read from bytes, menu labels, the "best item"
//! measure and the game's text placeholders. Tested on the host.

/// Equipment locations (`@EQUIP`, definition byte +0xA): 1 Head .. 10 Quill.
pub const LOCATIONS: u8 = 10;
pub const LOC_PRIME: u8 = 6;
pub const LOC_ALTER: u8 = 7;

/// What quick-equip reads from an item definition (0x72 bytes, docs/re/item-stats.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Def {
    /// Equip location (+0xA); 0 = can't be equipped.
    pub location: u8,
    /// Item type (+6, `@ITEMTYPE`): 1 Armor, 2 Weapon, 3 Shield, ...
    pub kind: u8,
    /// Item class (+7, a character): `,` a container (the workshop's right-click opens it).
    pub class: u8,
    /// Armour (+0x25).
    pub ac: i16,
    /// To-hit (+0x27).
    pub to_hit: i16,
    /// Damage dice (+0x2B count, +0x2C sides).
    pub dice: (u8, u8),
    /// Use kind outside combat (+0x1B); 5 = a spell cast when the item is put on.
    pub use_kind: u8,
    /// The EQUIP spell (+0x5F) and its power (+0x64).
    pub equip_spell: u8,
    pub equip_power: u8,
    /// Sound of that spell (+0x6A).
    pub equip_sound: u8,
    /// Two-handed (word +0 bit 2): worn in the Prime hand, it greys the Alter hand on the panel.
    pub two_handed: bool,
}

impl Def {
    pub fn parse(d: &[u8]) -> Option<Def> {
        if d.len() < 0x72 {
            return None;
        }
        let s = |o: usize| i16::from_le_bytes([d[o], d[o + 1]]);
        Some(Def {
            location: d[0xA],
            kind: d[6],
            class: d[7],
            ac: s(0x25),
            to_hit: s(0x27),
            dice: (d[0x2B], d[0x2C]),
            use_kind: d[0x1B],
            equip_spell: d[0x5F],
            equip_power: d[0x64],
            equip_sound: d[0x6A],
            two_handed: d[0] >> 2 & 1 == 1,
        })
    }

    /// The item casts a spell when it is put on, as the equipment screen does (0x5915A0): use kind 5, a spell
    /// and a power, and `charges` left.
    pub fn casts_on_equip(&self, charges: u8) -> bool {
        self.use_kind == 5 && charges > 0 && self.equip_spell != 0 && self.equip_power != 0
    }

    /// Can be worn somewhere (a location) and is no container.
    pub fn wearable(&self) -> bool {
        self.location != 0 && !self.is_container()
    }

    /// A container (class `,`): the workshop's right-click opens it, so quick-equip leaves that click alone.
    pub fn is_container(&self) -> bool {
        self.class == b','
    }

    /// Average damage of the dice, in tenths (2d6 = 70).
    pub fn damage10(&self) -> i32 {
        let (n, s) = (i32::from(self.dice.0), i32::from(self.dice.1));
        if n == 0 || s == 0 { 0 } else { n * (s + 1) * 5 }
    }

    /// The measure "equip best" compares: weapons in the Prime hand by average damage plus to-hit, everything
    /// else by armour. `None` where the game's numbers say nothing (rings, adornments, quills, and items that
    /// give neither armour nor damage): those slots are left to the player.
    pub fn score(&self) -> Option<i32> {
        match self.location {
            1..=5 | LOC_ALTER if self.ac > 0 => {
                Some(i32::from(self.ac) * 10 + i32::from(self.to_hit))
            }
            LOC_PRIME if self.damage10() > 0 => Some(self.damage10() + i32::from(self.to_hit) * 5),
            _ => None,
        }
    }

    /// A short note of the item's key numbers for the slot picker: "AC 4", "2D6", "2D6 +1".
    pub fn note(&self) -> String {
        let mut parts = Vec::new();
        if self.dice.0 > 0 && self.dice.1 > 0 {
            parts.push(format!("{}D{}", self.dice.0, self.dice.1));
        }
        if self.ac != 0 {
            parts.push(format!("AC {}", self.ac));
        }
        if self.to_hit != 0 {
            parts.push(format!("HIT {:+}", self.to_hit));
        }
        parts.join(" ")
    }
}

/// The game's placeholders: `[sub]` (a character's name) and `[itm]` (an item's name).
/// The place a character panel's hand element stands for (PLAN 2.82): e7 the Prime hand, e8 the Alter hand
/// (rig s34, the info mod). The Alter hand is greyed while a two-handed item is in the Prime hand, which then
/// comes off from either. `alter_worn`: something is in the Alter hand.
pub fn hand_place(element: usize, prime_two_handed: bool, alter_worn: bool) -> Option<u8> {
    match element {
        7 => Some(LOC_PRIME),
        8 if !alter_worn && prime_two_handed => Some(LOC_PRIME),
        8 => Some(LOC_ALTER),
        _ => None,
    }
}

pub fn fill(text: &str, sub: &str, itm: &str) -> String {
    text.replace("[sub]", sub).replace("[itm]", itm)
}

/// An entry of the slot picker: the store slot, its label and whether this character may wear it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub slot: usize,
    pub label: String,
    pub allowed: bool,
    pub score: Option<i32>,
}

/// Most entries a pick box shows (it grows downwards from the centre; more would run off the screen).
pub const MAX_CHOICES: usize = 12;

/// Orders the picker's entries: wearable first, then best first, then store order; cut to [`MAX_CHOICES`].
pub fn order(mut v: Vec<Choice>) -> Vec<Choice> {
    v.sort_by(|a, b| {
        b.allowed
            .cmp(&a.allowed)
            .then(
                b.score
                    .unwrap_or(i32::MIN)
                    .cmp(&a.score.unwrap_or(i32::MIN)),
            )
            .then(a.slot.cmp(&b.slot))
    });
    v.truncate(MAX_CHOICES);
    v
}

/// "Equip best": for each empty location (1..=10, `empty[loc]`), the store slot with the highest score among
/// `items` (store slot, definition, allowed for this character). Each store slot is used once.
pub fn best_fill(
    empty: &[bool; LOCATIONS as usize + 1],
    items: &[(usize, Def, bool)],
) -> Vec<(u8, usize)> {
    let mut out = Vec::new();
    for loc in 1..=LOCATIONS {
        if !empty[loc as usize] {
            continue;
        }
        let best = items
            .iter()
            .filter(|(slot, d, ok)| {
                *ok && d.location == loc && !out.iter().any(|&(_, s)| s == *slot)
            })
            .filter_map(|(slot, d, _)| d.score().map(|s| (s, *slot)))
            .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((_, slot)) = best {
            out.push((loc, slot));
        }
    }
    out
}

/// The bar cell `i` (0..8) as a rectangle (x, y, width, height) in game pixels, on the exploring and equipment
/// screens (cells 37.5 pixels apart from x 323, y 499..536).
pub fn bar_rect(i: usize) -> [i32; 4] {
    let x0 = 323.0 + 37.5 * i as f64;
    let x1 = 323.0 + 37.5 * (i + 1) as f64;
    [x0.ceil() as i32, 499, (x1.floor() - x0.ceil()) as i32, 38]
}

/// For each colour of `pal`, the palette entry nearest to it darkened to `keep` / 8 of its brightness (the grid
/// marks dim a cell this way).
pub fn dim_table(pal: &[[u8; 3]], keep: u32) -> Vec<u8> {
    pal.iter()
        .map(|c| {
            let d = c.map(|v| (u32::from(v) * keep / 8) as u8);
            nearest(pal, d)
        })
        .collect()
}

fn nearest(pal: &[[u8; 3]], c: [u8; 3]) -> u8 {
    let mut best = (u32::MAX, 0u8);
    for (i, p) in pal.iter().enumerate() {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2) as u32;
        let dist = 2 * d(p[0], c[0]) + 4 * d(p[1], c[1]) + 3 * d(p[2], c[2]);
        if dist < best.0 {
            best = (dist, i as u8);
        }
    }
    best.1
}

/// The first click of a double-click, as remembered: the cell (or bar slot), when (milliseconds since some fixed
/// point) and the item it had then (0 if something was already on the pointer, which a click swaps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstClick {
    pub cell: usize,
    pub at_ms: u64,
    pub id: u16,
}

/// Whether a left click is the second of a double-click: on the same cell within the system's double-click time,
/// and the first click picked the cell's item up (it is on the pointer, the cell is empty). The game's window
/// gets no double-click messages (its class has no CS_DBLCLKS), so the two clicks come as plain clicks.
pub fn is_second_click(
    first: Option<FirstClick>,
    cell: usize,
    now_ms: u64,
    double_ms: u64,
    cell_id: u16,
    held_id: u16,
) -> bool {
    first.is_some_and(|f| {
        f.cell == cell
            && f.id != 0
            && now_ms.saturating_sub(f.at_ms) <= double_ms
            && cell_id == 0
            && held_id == f.id
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(location: u8, ac: i16, dice: (u8, u8)) -> Def {
        Def {
            location,
            ac,
            dice,
            ..Def::default()
        }
    }

    #[test]
    fn parse_reads_the_fields() {
        let mut d = vec![0u8; 0x72];
        d[0xA] = 6;
        d[6] = 2;
        d[7] = b'|';
        d[0x25] = 3;
        d[0x27] = 0xFF;
        d[0x28] = 0xFF;
        d[0x2B] = 2;
        d[0x2C] = 6;
        d[0x1B] = 5;
        d[0x5F] = 9;
        d[0x64] = 2;
        d[0] = 0b100;
        let p = Def::parse(&d).unwrap();
        assert!(p.two_handed);
        assert_eq!(
            (p.location, p.kind, p.ac, p.to_hit, p.dice),
            (6, 2, 3, -1, (2, 6))
        );
        assert_eq!(p.class, b'|');
        assert!(p.casts_on_equip(1));
        assert!(!p.casts_on_equip(0));
        assert!(Def::parse(&d[..0x40]).is_none());
    }

    #[test]
    fn hand_places() {
        assert_eq!(hand_place(7, false, true), Some(LOC_PRIME));
        assert_eq!(hand_place(8, false, true), Some(LOC_ALTER));
        assert_eq!(hand_place(8, false, false), Some(LOC_ALTER));
        assert_eq!(hand_place(8, true, false), Some(LOC_PRIME));
        assert_eq!(hand_place(8, true, true), Some(LOC_ALTER));
        assert_eq!(hand_place(2, false, false), None);
    }

    #[test]
    fn containers_and_wearables() {
        let mut d = def(4, 2, (0, 0));
        assert!(d.wearable());
        d.class = b',';
        assert!(d.is_container() && !d.wearable());
        assert!(!def(0, 0, (0, 0)).wearable());
    }

    #[test]
    fn bar_rects_tile_the_bar() {
        assert_eq!(bar_rect(0), [323, 499, 37, 38]);
        let r8 = bar_rect(8);
        assert!(r8[0] + r8[2] <= 661 && r8[0] >= 623);
        for i in 0..8 {
            assert!(bar_rect(i)[0] + bar_rect(i)[2] <= bar_rect(i + 1)[0]);
        }
    }

    #[test]
    fn dim_table_darkens() {
        let pal: Vec<[u8; 3]> = (0..=255u8).map(|v| [v, v, v]).collect();
        let t = dim_table(&pal, 3);
        assert_eq!(t[0], 0);
        assert_eq!(t[255], 95);
        assert_eq!(t[80], 30);
    }

    #[test]
    fn second_clicks() {
        let first = FirstClick {
            cell: 4,
            at_ms: 1000,
            id: 217,
        };
        let f = Some(first);
        assert!(is_second_click(f, 4, 1300, 500, 0, 217));
        assert!(!is_second_click(f, 4, 1600, 500, 0, 217), "too late");
        assert!(!is_second_click(f, 5, 1300, 500, 0, 217), "other cell");
        assert!(!is_second_click(f, 4, 1300, 500, 217, 0), "not picked up");
        assert!(
            !is_second_click(f, 4, 1300, 500, 0, 93),
            "another item held"
        );
        assert!(!is_second_click(None, 4, 1300, 500, 0, 217));
        let swap = Some(FirstClick { id: 0, ..first });
        assert!(
            !is_second_click(swap, 4, 1300, 500, 0, 217),
            "first click was a swap"
        );
    }

    #[test]
    fn scores() {
        assert_eq!(def(6, 0, (2, 6)).score(), Some(70));
        assert_eq!(def(3, 4, (0, 0)).score(), Some(40));
        assert_eq!(def(8, 0, (0, 0)).score(), None);
        assert_eq!(def(8, 2, (0, 0)).score(), None);
        assert_eq!(def(6, 0, (0, 0)).score(), None);
        assert_eq!(def(7, 2, (0, 0)).score(), Some(20));
    }

    #[test]
    fn notes() {
        assert_eq!(def(6, 0, (2, 6)).note(), "2D6");
        assert_eq!(def(3, 4, (0, 0)).note(), "AC 4");
        let mut d = def(6, 0, (1, 8));
        d.to_hit = 1;
        assert_eq!(d.note(), "1D8 HIT +1");
        assert_eq!(def(8, 0, (0, 0)).note(), "");
    }

    #[test]
    fn fills_placeholders() {
        assert_eq!(
            fill("[sub] CANNOT EQUIP THIS ITEM", "FLINT", ""),
            "FLINT CANNOT EQUIP THIS ITEM"
        );
        assert_eq!(
            fill("[itm] IS CURSED!", "", "SHORT SWORD"),
            "SHORT SWORD IS CURSED!"
        );
    }

    #[test]
    fn order_puts_wearable_and_best_first() {
        let c = |slot, allowed, score| Choice {
            slot,
            label: String::new(),
            allowed,
            score,
        };
        let v = order(vec![
            c(5, false, Some(90)),
            c(1, true, Some(10)),
            c(2, true, Some(30)),
            c(3, true, None),
        ]);
        assert_eq!(
            v.iter().map(|c| c.slot).collect::<Vec<_>>(),
            vec![2, 1, 3, 5]
        );
        let many = order((0..20).map(|i| c(i, true, Some(0))).collect());
        assert_eq!(many.len(), MAX_CHOICES);
    }

    #[test]
    fn best_fill_takes_each_item_once() {
        let mut empty = [false; 11];
        empty[3] = true;
        empty[6] = true;
        empty[8] = true;
        let items = vec![
            (0, def(3, 2, (0, 0)), true),
            (1, def(3, 5, (0, 0)), true),
            (2, def(3, 9, (0, 0)), false),
            (3, def(6, 0, (1, 6)), true),
            (4, def(6, 0, (2, 4)), true),
            (5, def(8, 0, (0, 0)), true),
        ];
        assert_eq!(best_fill(&empty, &items), vec![(3, 1), (6, 4)]);
        empty[3] = false;
        assert_eq!(best_fill(&empty, &items), vec![(6, 4)]);
    }
}
