//! AUTO-STACK (PLAN 2.91): merges every pair of the party's items that the game itself would merge when one is
//! dropped on the other, through the game's own merge (0x53F7D0, the one the item bar's drop 0x599860 calls;
//! game-fixes' `charged_stacks` hook runs first when it is on). Notes: docs/re/character-screen.md, "AUTO-STACK".
//!
//! The game's merge compares the ids only and keeps the flags of the item merged into, so two copies that differ
//! in a flag would lose one copy's flags. Our own checks, before each call:
//! - the same id and flags that agree (game-fixes `plain::flags_compatible`): identified (bit 25), critical (24),
//!   the enchantment and craft levels (bits 11..19, 23: forged, sharpened, poisoned, enchanted) and every other
//!   bit the same, except where two identified copies came from (bits 0..9: found in another area, original
//!   issue, made by a recipe), unless one is an NPC's own or was taken in the Necropolix (the thief check asks
//!   about that area); an unidentified copy never joins an identified one or one of another origin;
//! - the definition merges at all: word +0x20 bit 15 (charges added), word +0 bit 9 (quantities added), or the
//!   item is one game-fixes `more_stacks` stacks (scrolls, spellbooks ...: quantities added by its merge hook);
//! - a charge merge only of single items (quantity 1 each), unless the item is a charged stack that
//!   `charged_stacks` handles: the game's charge merge drops the other item's quantity;
//! - charged stacks (definition bits 6 and 9, not ammunition: Caduceus, berries, rations ...) only while
//!   game-fixes `charged_stacks` is on, and only where its merge takes the pair itself (not a quantity of 0,
//!   more than 254 items together, charges above a fixed refill): otherwise the game's merge loses uses.
//!
//! The caps (254) are the merge's own: what doesn't fit stays in its cell, and that cell is merged into later
//! ones in turn. Only the party's 100 store slots are touched; worn items (ammunition in a hand) never.

use grim_mod_quick_equip::api::Thing;

/// The definition fields AUTO-STACK reads: word +0 (bit 6 used up at 0 charges, bit 9 stacks by quantity),
/// word +0x20 (bit 15: merges by charges), class byte +6 and attack mask +0x2D (ammunition), the refill range
/// +0x65..+0x66; `plain`: game-fixes `more_stacks` is on and stacks this item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kind {
    pub w0: u16,
    pub w20: u16,
    pub class: u8,
    pub attacks: u8,
    pub lo: u8,
    pub hi: u8,
    pub plain: bool,
}

const DEF_STACK_QTY: u16 = 1 << 9;
const DEF_STACK_CHARGES: u16 = 1 << 15;

impl Kind {
    /// From a definition record's raw bytes (0x72).
    pub fn parse(d: &[u8]) -> Option<Kind> {
        let w = |o: usize| Some(u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]));
        Some(Kind {
            w0: w(0)?,
            w20: w(0x20)?,
            class: *d.get(6)?,
            attacks: *d.get(0x2D)?,
            lo: *d.get(0x65)?,
            hi: *d.get(0x66)?,
            plain: false,
        })
    }

    fn charged_stack(self) -> bool {
        grim_mod_quick_equip::api::is_charged_stack(self.w0, self.class, self.attacks)
    }
}

/// Whether `b` may be merged into `a` by AUTO-STACK (`kept`: game-fixes `charged_stacks` is on).
pub fn mergeable(a: &Thing, b: &Thing, k: Kind, kept: bool) -> bool {
    // A locked item (2.98) is left alone; junk (2.97) stacks only with junk: the marks are flags bits too.
    if a.id == 0
        || a.id != b.id
        || !grim_mod_game_fixes::plain::flags_compatible(a.flags, b.flags)
        || crate::marks::is_locked(a.flags)
        || crate::marks::is_locked(b.flags)
    {
        return false;
    }
    if k.plain {
        // game-fixes' merge hook adds the quantities (same charges, both at least one).
        return grim_mod_game_fixes::plain::merge((a.charges, a.quantity), (b.charges, b.quantity))
            .is_some();
    }
    if k.charged_stack() {
        // Only where `charged_stacks` takes the merge itself: elsewhere it hands it to the game's, which loses uses.
        return kept
            && grim_mod_quick_equip::api::charged_merge_keeps_uses(
                (a.charges, a.quantity),
                (b.charges, b.quantity),
                k.lo,
                k.hi,
            );
    }
    if k.w20 & DEF_STACK_CHARGES != 0 {
        return a.quantity <= 1 && b.quantity <= 1;
    }
    k.w0 & DEF_STACK_QTY != 0
}

/// Runs AUTO-STACK over `slots` store slots: each item takes the later ones it may merge with (`merge(into,
/// other)`, the game's merge). Returns the number of merges that moved something.
pub fn auto_stack(
    slots: usize,
    get: impl Fn(usize) -> Thing,
    kind: impl Fn(u16) -> Option<Kind>,
    kept: bool,
    mut merge: impl FnMut(usize, usize),
) -> usize {
    let mut n = 0;
    for i in 0..slots {
        for j in i + 1..slots {
            let (a, b) = (get(i), get(j));
            if a.id == 0 {
                break;
            }
            if b.id != a.id {
                continue;
            }
            let Some(k) = kind(a.id) else {
                break;
            };
            if !mergeable(&a, &b, k, kept) {
                continue;
            }
            merge(i, j);
            if (get(i), get(j)) != (a, b) {
                n += 1;
            }
        }
    }
    n
}

/// The line the screen shows, in the game's message style ("CHARGES STACKED").
pub fn line(n: usize) -> String {
    match n {
        0 => "NOTHING TO STACK".into(),
        1 => "1 STACK MERGED".into(),
        n => format!("{n} STACKS MERGED"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const ARROW: Kind = Kind {
        w0: 1 << 9 | 1 << 6,
        w20: 0,
        class: 4,
        attacks: 0,
        lo: 12,
        hi: 36,
        plain: false,
    };
    const WAND: Kind = Kind {
        w0: 0,
        w20: 1 << 15,
        class: 5,
        attacks: 0,
        lo: 2,
        hi: 7,
        plain: false,
    };
    const CADUCEUS: Kind = Kind {
        w0: 1 << 9 | 1 << 6,
        w20: 0,
        class: 5,
        attacks: 0,
        lo: 7,
        hi: 27,
        plain: false,
    };
    const RATIONS: Kind = Kind {
        w0: 1 << 9 | 1 << 6,
        w20: 1 << 15,
        class: 5,
        attacks: 0,
        lo: 1,
        hi: 1,
        plain: false,
    };
    const SWORD: Kind = Kind {
        w0: 0,
        w20: 0,
        class: 2,
        attacks: 0,
        lo: 0,
        hi: 0,
        plain: false,
    };

    /// A scroll or gem that game-fixes `more_stacks` stacks (no stack bit of its own).
    const SCROLL: Kind = Kind {
        w0: 0x60,
        w20: 0,
        class: 6,
        attacks: 0,
        lo: 1,
        hi: 1,
        plain: true,
    };

    fn t(id: u16, charges: u8, quantity: u8, flags: u32) -> Thing {
        Thing {
            id,
            charges,
            quantity,
            flags,
        }
    }

    fn kind(id: u16) -> Option<Kind> {
        Some(match id {
            1 => ARROW,
            2 => WAND,
            3 => CADUCEUS,
            4 => RATIONS,
            6 => SCROLL,
            _ => SWORD,
        })
    }

    /// The game's merge (0x53F7D0) without the charged-stack hook: charges for bit 15, else quantities, 254 cap.
    fn game_merge(s: &mut [Thing], i: usize, j: usize) {
        let (a, b) = (s[i], s[j]);
        if a.id != b.id {
            return;
        }
        let k = kind(a.id).unwrap();
        if k.plain {
            // game-fixes' `more_stacks` hook.
            if let Some((x, y)) =
                grim_mod_game_fixes::plain::merge((a.charges, a.quantity), (b.charges, b.quantity))
            {
                s[i].quantity = x;
                s[j].quantity = y;
                if y == 0 {
                    s[j] = Thing::default();
                }
            }
            return;
        }
        let (x, y) = if k.w20 & DEF_STACK_CHARGES != 0 {
            (a.charges, b.charges)
        } else if k.w0 & DEF_STACK_QTY != 0 {
            (a.quantity, b.quantity)
        } else {
            return;
        };
        if x >= 254 || y == 0 {
            return;
        }
        let m = y.min(254 - x);
        let (x, y) = (x + m, y - m);
        if k.w20 & DEF_STACK_CHARGES != 0 {
            s[i].charges = x;
            s[j].charges = y;
        } else {
            s[i].quantity = x;
            s[j].quantity = y;
        }
        if y == 0 {
            s[j] = Thing::default();
        }
    }

    fn run(store: Vec<Thing>, kept: bool) -> (Vec<Thing>, usize) {
        let s = RefCell::new(store);
        let len = s.borrow().len();
        let n = auto_stack(
            len,
            |i| s.borrow()[i],
            kind,
            kept,
            |i, j| game_merge(&mut s.borrow_mut(), i, j),
        );
        (s.into_inner(), n)
    }

    #[test]
    fn stacks_arrows_and_keeps_flags_apart() {
        let id = 1 << 25;
        let (s, n) = run(
            vec![
                t(1, 12, 10, id),
                t(5, 0, 1, id),
                t(1, 12, 5, 0),            // unidentified: stays
                t(1, 12, 7, id),           // joins slot 0
                t(1, 12, 3, 0),            // joins slot 2
                t(1, 12, 2, id | 1 << 24), // critical: stays
                t(1, 12, 4, id | 1 << 20), // poisoned: stays
            ],
            true,
        );
        assert_eq!(n, 2);
        assert_eq!(s[0], t(1, 12, 17, id));
        assert_eq!(s[2], t(1, 12, 8, 0));
        assert_eq!(s[3], Thing::default());
        assert_eq!(s[4], Thing::default());
        assert_eq!(s[5].quantity, 2);
        assert_eq!(s[6].quantity, 4);
    }

    #[test]
    fn locked_left_alone_junk_with_junk() {
        use crate::marks::{JUNK, LOCK};
        let id = 1 << 25;
        let (s, n) = run(
            vec![
                t(1, 12, 10, id | LOCK), // locked: stays
                t(1, 12, 5, id | LOCK),  // locked too: stays
                t(1, 12, 4, id | JUNK),
                t(1, 12, 3, id),        // not junk: stays apart
                t(1, 12, 2, id | JUNK), // joins slot 2
            ],
            true,
        );
        assert_eq!(n, 1);
        assert_eq!(s[0].quantity, 10);
        assert_eq!(s[1].quantity, 5);
        assert_eq!(s[2], t(1, 12, 6, id | JUNK));
        assert_eq!(s[3].quantity, 3);
        assert_eq!(s[4], Thing::default());
    }

    #[test]
    fn caps_leave_the_rest() {
        let (s, n) = run(
            vec![t(1, 1, 254, 0), t(1, 1, 200, 0), t(1, 1, 100, 0)],
            true,
        );
        assert_eq!(n, 1);
        assert_eq!(s[0].quantity, 254, "a full stack takes nothing");
        assert_eq!(s[1].quantity, 254);
        assert_eq!(s[2].quantity, 46);
    }

    #[test]
    fn charges_of_single_items_only() {
        let (s, n) = run(vec![t(2, 5, 1, 0), t(2, 3, 1, 0), t(2, 4, 2, 0)], true);
        assert_eq!(n, 1);
        assert_eq!(s[0], t(2, 8, 1, 0));
        assert_eq!(s[1], Thing::default());
        assert_eq!(s[2], t(2, 4, 2, 0), "a quantity would be lost");
    }

    #[test]
    fn charged_stacks_only_with_the_fix() {
        let store = vec![t(3, 7, 1, 0), t(3, 5, 1, 0), t(4, 1, 7, 0), t(4, 1, 10, 0)];
        let (s, n) = run(store.clone(), false);
        assert_eq!((s, n), (store.clone(), 0));
        assert!(mergeable(&store[0], &store[1], CADUCEUS, true));
        assert!(mergeable(&store[2], &store[3], RATIONS, true));
        // Where charged_stacks hands the pair to the game's merge (uses lost), AUTO-STACK leaves it.
        assert!(
            !mergeable(&t(3, 7, 200, 0), &t(3, 5, 100, 0), CADUCEUS, true),
            "over 254 items"
        );
        assert!(
            !mergeable(&t(4, 1, 0, 0), &t(4, 1, 3, 0), RATIONS, true),
            "a quantity of 0"
        );
        assert!(
            !mergeable(&t(4, 9, 254, 0), &t(4, 9, 254, 0), RATIONS, true),
            "charges above the refill, more than two full stacks"
        );
    }

    #[test]
    fn origins_dont_keep_copies_apart() {
        // The user's save (s104): two Legs of Ham, potions, True Seeing x3, scrolls that differ only in where
        // they were found (flags low byte = area, bits 8..9 = 1).
        let (s, n) = run(
            vec![
                t(1, 12, 1, 0x0200_0105),
                t(1, 12, 1, 0x0200_0102),
                t(1, 12, 1, 0x0200_0103),
                t(6, 1, 1, 0x0200_0502),
                t(6, 1, 1, 0x0200_0505),
            ],
            true,
        );
        assert_eq!(n, 3);
        assert_eq!(
            s[0],
            t(1, 12, 3, 0x0200_0105),
            "the first copy keeps its origin"
        );
        assert_eq!(s[3], t(6, 1, 2, 0x0200_0502));
        assert_eq!(s[1], Thing::default());
        assert_eq!(s[4], Thing::default());
    }

    #[test]
    fn origins_that_matter_stay_apart() {
        let id = 1 << 25;
        let (s, n) = run(
            vec![
                t(1, 12, 1, id | 0x105),
                t(1, 12, 1, id | 0x207), // NPC 7's own: stays
                t(1, 12, 1, id | 0x121), // taken in the Necropolix (area 33): stays
                t(1, 12, 1, 0x105),      // unidentified: stays
                t(1, 12, 1, 0x102),      // unidentified, another origin: stays
                t(1, 12, 1, id | 0x121), // joins slot 2
            ],
            true,
        );
        assert_eq!(n, 1);
        assert_eq!(s[0].quantity, 1);
        assert_eq!(s[1].quantity, 1);
        assert_eq!(s[2].quantity, 2);
        assert_eq!(s[3].quantity, 1);
        assert_eq!(s[4].quantity, 1);
        assert_eq!(s[5], Thing::default());
    }

    #[test]
    fn plain_items_stack_by_quantity() {
        let id = 1 << 25;
        let (s, n) = run(
            vec![
                t(6, 1, 1, id | 0x105),
                t(6, 1, 3, id),
                t(6, 1, 1, 0x105), // unidentified: stays
                t(6, 1, 253, id),  // fills slot 0 to 254, 3 stay
            ],
            true,
        );
        assert_eq!(n, 2);
        assert_eq!(s[0], t(6, 1, 254, id | 0x105));
        assert_eq!(s[1], Thing::default());
        assert_eq!(s[2].quantity, 1);
        assert_eq!(s[3].quantity, 3);
        // Without game-fixes' `more_stacks` (plain = false) a scroll is like a sword.
        let off = Kind {
            plain: false,
            ..SCROLL
        };
        assert!(!mergeable(&t(6, 1, 1, id), &t(6, 1, 1, id), off, true));
        // Different charges never merge (a use would be lost or made).
        assert!(!mergeable(&t(6, 1, 1, id), &t(6, 0, 1, id), SCROLL, true));
    }

    #[test]
    fn swords_never() {
        let (_, n) = run(vec![t(9, 0, 1, 0), t(9, 0, 1, 0)], true);
        assert_eq!(n, 0);
        assert_eq!(line(0), "NOTHING TO STACK");
        assert_eq!(line(12), "12 STACKS MERGED");
    }

    #[test]
    fn parses_a_definition() {
        let mut d = vec![0u8; 0x72];
        d[0] = 0x40;
        d[1] = 0x02;
        d[0x21] = 0x80;
        d[6] = 4;
        d[0x2D] = 0x20;
        d[0x65] = 12;
        d[0x66] = 36;
        assert_eq!(
            Kind::parse(&d),
            Some(Kind {
                w0: 0x240,
                w20: 0x8000,
                class: 4,
                attacks: 0x20,
                lo: 12,
                hi: 36,
                plain: false,
            })
        );
        assert_eq!(Kind::parse(&d[..4]), None);
    }
}
