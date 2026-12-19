//! **More items stack** (`more_stacks`, PLAN 2.110; a taste option, on by default). Notes: docs/re/items.md
//! ("More items stack").
//!
//! The game stacks an item only when its definition says so (word +0 bit 9: quantities; word +0x20 bit 15:
//! charges). Scrolls, spellbooks, keys, treasure, powders and the like never stacked, though the game already
//! handles a record holding several of them everywhere: using one (0x53F590) takes a charge and, for a definition
//! with bit 6, one from the quantity when the charges run out; selling and buying multiply by the quantity, the
//! load is weight × quantity, the hover and the item bar show "QUANTITY (n)", treasure tables already make such
//! records (0x4FD5E0). None of that tests bit 9. So the option leaves the definitions alone (bit 9 would change
//! item creation: 0x501950 and the treasure rolls give bit-9 items a random quantity) and only merges: same-id
//! copies of a [plain](is_plain_def) definition add their quantities in the game's merge 0x53F7D0 (the bar's
//! drop, the workshop's MERGE and the character screen's AUTO-STACK; the character screen's drag swaps, as for
//! arrows), when the item merged into is in the party's 100 store
//! slots (not the loot and shop lists that 0x53FE70 fills through the same merge) and the two copies'
//! flags agree ([`flags_compatible`]).
//!
//! Plain: neither stack bit, no equip location (+0xA), not a container (+9), no recharge period (+0x68), no
//! charges or exactly one that is used up (+0x65 = +0x66 = 0, or both 1 with word +0 bit 6: each item is one
//! use, so a stack of n is exactly n uses), not an armour, weapon or shield (+6 = 1..3), not a map fragment or
//! viewable (+7 `<` or `$`: USE clears the record whole), not made from two of itself (a same-id recipe) and
//! not one of the items quests take with `TakeItem` or map action 125 (those take the whole record). Recipe
//! ingredients (herbs, reagents) are plain: the bar's and the workshop's recipes consume both records whole, so
//! `brew.rs` makes them take one of a stack.

/// Most a quantity byte holds after a merge (the game's cap).
pub const CAP: u8 = 254;

/// Copy flags (+4): bit 25 identified; bits 0..7 the origin's number and bits 8..9 the origin: 0 original issue,
/// 1 taken in area n, 2 belongs to NPC n, 3 made by a recipe.
const IDENTIFIED: u32 = 1 << 25;
const ORIGIN: u32 = 0x3FF;
/// The one area a map record asks about (CHKPTTHIEF, map action 104, 0x5F7400; GLOBAL.MAP has one such record,
/// at the Necropolix's gate (56, 29): an item taken in area 33 means a fight).
const THIEF_AREA: u32 = 33;

/// Items a quest takes whole: `TakeItem` in the NPC scripts (NPC09, NPC10, NPC38, NPC53, NPC54: the tablets
/// 1..8 and 403, Exemplar Codex 368, Pipes Majestyk 256, Signet Ring 92, Havoc Seed 381) and map action 125
/// (items 812, 1023). 92 and 381 are not plain anyway.
const TAKEN: [u16; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 92, 256, 368, 381, 403, 812];
const TAKEN_MAP: u16 = 1023;

/// Whether two copies of one item may become one record: the same flags, or both identified and differing only
/// in where they came from (bits 0..9), unless one of them is an NPC's own (origin 2: assay is free for its
/// owner, 0x58F710, and handing it back at a meeting counts as a gift, 0x5E0A20) or was taken in the area the
/// thief check asks about (origin 1, area 33): those keep their origin and stay apart. The record merged into
/// keeps its own origin. An unidentified copy needs the same flags (its origin can make its assay free).
pub fn flags_compatible(a: u32, b: u32) -> bool {
    if a == b {
        return true;
    }
    if a & b & IDENTIFIED == 0 || (a ^ b) & !ORIGIN != 0 {
        return false;
    }
    let apart = |f: u32| {
        let origin = f >> 8 & 3;
        origin == 2 || (origin == 1 && f & 0xFF == THIEF_AREA)
    };
    !apart(a) && !apart(b)
}

/// The ids a definition's recipes use (the item itself and each partner of a slot with a product).
pub fn recipe_ids(id: u16, d: &[u8]) -> Vec<u16> {
    let s = |o: usize| i16::from_le_bytes([d[o], d[o + 1]]);
    let mut v = Vec::new();
    if d.len() < 0x72 {
        return v;
    }
    for k in 0..4 {
        let (partner, product) = (s(0x43 + 2 * k), s(0x4B + 2 * k));
        if partner > 0 && product > 0 {
            v.push(partner as u16);
            v.push(id);
        }
    }
    v
}

/// Whether a definition (0x72 bytes) of item `id` is plain by its own fields (the recipe ingredients are left
/// out by the caller, from the whole table).
pub fn is_plain_def(id: u16, d: &[u8]) -> bool {
    if d.len() < 0x72 || TAKEN.contains(&id) || id == TAKEN_MAP {
        return false;
    }
    let w = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]);
    let (w0, w20) = (w(0), w(0x20));
    let (lo, hi) = (d[0x65], d[0x66]);
    w0 & (1 << 9) == 0
        && w20 & 0x8000 == 0
        && d[0xA] == 0
        && d[9] == 0
        && w(0x68) == 0
        && !(1..=3).contains(&d[6])
        && d[7] != b'<'
        && d[7] != b'$'
        && (lo == 0 && hi == 0 || lo == 1 && hi == 1 && w0 & (1 << 6) != 0)
}

/// The plain ids of a whole definition table (`def(id)` for ids 1..count). Recipe ingredients are plain too
/// (the recipe hooks, `brew.rs`, take one of a stack); an item with a recipe on its own id (two 25 ft fishing
/// lines make a 50 ft one) is not: two of them must meet the recipe, not the merge.
pub fn plain_set<'a>(count: u16, def: impl Fn(u16) -> Option<&'a [u8]>) -> Vec<bool> {
    let mut plain = vec![false; count as usize];
    for id in 1..count {
        let Some(d) = def(id) else { continue };
        plain[id as usize] = is_plain_def(id, d);
    }
    for id in 1..count {
        let Some(d) = def(id) else { continue };
        for pair in recipe_ids(id, d).chunks(2) {
            if pair[0] == id {
                plain[id as usize] = false;
            }
        }
    }
    plain
}

/// Whether item `a` (definition `da`) and item `b` (definition `db`) make something together: a recipe slot of
/// either names the other as partner and has a product (0x599860 and 0x61D040 look in both).
pub fn recipe_pair(a: u16, da: &[u8], b: u16, db: &[u8]) -> bool {
    let names = |id: u16, d: &[u8], other: u16| recipe_ids(id, d).chunks(2).any(|p| p[0] == other);
    a != b && (names(a, da, b) || names(b, db, a))
}

/// `other` quantity merged into `into` (charges, quantity each): the new (into, other) quantities, or None when
/// the two can't be merged (different charges, `into` already full). A quantity of 0 counts as one item.
pub fn merge(into: (u8, u8), other: (u8, u8)) -> Option<(u8, u8)> {
    let ((c1, q1), (c2, q2)) = (into, other);
    // A non-stacking record with quantity 0 holds one item (the game shows no count for it).
    let (q1, q2) = (q1.max(1), q2.max(1));
    if c1 != c2 || q1 >= CAP {
        return None;
    }
    let total = q1 as u16 + q2 as u16;
    let to = total.min(CAP as u16);
    Some((to as u8, (total - to) as u8))
}

/// Number of item definitions (`RPGITEMS.DBS` holds 1 024 records of 0x72 bytes).
pub const DEFS: u16 = 1024;

#[cfg(target_arch = "x86")]
mod live {
    use super::*;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub static ON: AtomicBool = AtomicBool::new(false);
    static SET: OnceLock<Vec<bool>> = OnceLock::new();

    /// The plain set, built from the definitions on first use (the data pack is open once the game runs); not
    /// kept when no definition could be read.
    pub fn set() -> Option<&'static [bool]> {
        if let Some(s) = SET.get() {
            return Some(s);
        }
        let s = {
            let defs: Vec<Option<Vec<u8>>> = (0..DEFS)
                .map(|id| {
                    if id == 0 {
                        return None;
                    }
                    let p = super::super::item_def(id);
                    // SAFETY: a 0x72-byte definition record from the game's lookup.
                    (!p.is_null()).then(|| unsafe { std::slice::from_raw_parts(p, 0x72) }.to_vec())
                })
                .collect();
            if defs.iter().all(Option::is_none) {
                return None;
            }
            let s = plain_set(DEFS, |id| defs[id as usize].as_deref());
            grim_runtime::log(&format!(
                "{}: more_stacks: {} item kinds stack besides the game's own",
                super::super::ID,
                s.iter().filter(|p| **p).count()
            ));
            s
        };
        Some(SET.get_or_init(|| s))
    }

    pub fn on() -> bool {
        ON.load(Ordering::Relaxed)
    }
}

/// Whether `more_stacks` is on this run.
#[cfg(target_arch = "x86")]
pub fn on() -> bool {
    live::on()
}

#[cfg(not(target_arch = "x86"))]
pub fn on() -> bool {
    false
}

/// Whether item `id` stacks through `more_stacks` (the option is on and its definition is plain).
#[cfg(target_arch = "x86")]
pub fn is_plain(id: u16) -> bool {
    live::on()
        && live::set()
            .and_then(|s| s.get(id as usize).copied())
            .unwrap_or(false)
}

#[cfg(not(target_arch = "x86"))]
pub fn is_plain(_: u16) -> bool {
    false
}

#[cfg(target_arch = "x86")]
pub(crate) fn enable() {
    live::ON.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: u32 = 1 << 25;

    #[test]
    fn origins() {
        // The user's leftovers: Leg of Ham 02000105 / 02000102, True Seeing 02000103 / 02000105, Hold Monsters
        // 02000502 / 02000505 (bit 10 set on both).
        assert!(flags_compatible(0x0200_0105, 0x0200_0102));
        assert!(flags_compatible(0x0200_0103, 0x0200_0105));
        assert!(flags_compatible(0x0200_0502, 0x0200_0505));
        // Original issue (0) next to taken (1), and recipe products (3).
        assert!(flags_compatible(ID, ID | 0x105));
        assert!(flags_compatible(ID | 0x300, ID | 0x105));
        // Bit 10 differs: not provenance.
        assert!(!flags_compatible(ID | 0x400, ID));
        // An NPC's own copy, and one taken in the Necropolix (area 33), keep apart from other origins ...
        assert!(!flags_compatible(ID | 0x207, ID | 0x105));
        assert!(!flags_compatible(ID | 0x105, ID | 0x207));
        assert!(!flags_compatible(ID | 0x121, ID | 0x105));
        assert!(!flags_compatible(ID, ID | 0x121));
        // ... but join an identical copy.
        assert!(flags_compatible(ID | 0x207, ID | 0x207));
        assert!(flags_compatible(ID | 0x121, ID | 0x121));
        // Two NPCs' own copies: apart.
        assert!(!flags_compatible(ID | 0x207, ID | 0x208));
        // Unidentified: the same flags only.
        assert!(!flags_compatible(0x105, 0x102));
        assert!(flags_compatible(0x105, 0x105));
        assert!(!flags_compatible(ID | 0x105, 0x105));
        // Junk / lock marks (bits 26, 27), critical (24), poison (17..19) are not provenance.
        assert!(!flags_compatible(ID | 1 << 26 | 0x105, ID | 0x102));
        assert!(!flags_compatible(ID | 1 << 27, ID));
        assert!(!flags_compatible(ID | 1 << 24 | 0x105, ID | 0x102));
        assert!(!flags_compatible(ID | 1 << 17, ID | 0x102));
    }

    fn def(w0: u16, class: u8, kind: u8, lo: u8, hi: u8) -> Vec<u8> {
        let mut d = vec![0u8; 0x72];
        d[..2].copy_from_slice(&w0.to_le_bytes());
        d[6] = class;
        d[7] = kind;
        d[0x65] = lo;
        d[0x66] = hi;
        d
    }

    #[test]
    fn plain_definitions() {
        // A scroll (0x60, class 6, one use), a spellbook (0x62, one use), a gem (no flags, no charges).
        assert!(is_plain_def(127, &def(0x60, 6, 13, 1, 1)));
        assert!(is_plain_def(614, &def(0x62, 0, 34, 1, 1)));
        assert!(is_plain_def(387, &def(0, 0, 18, 0, 0)));
        // A one-charge item that isn't used up (no bit 6): its charge would be lost in a merge.
        assert!(!is_plain_def(401, &def(1, 0, 63, 1, 1)));
        // Random or several charges.
        assert!(!is_plain_def(68, &def(0x60, 0, 5, 3, 3)));
        assert!(!is_plain_def(648, &def(0x2072, 4, 3, 3, 9)));
        // Already stacking (bit 9; +0x20 bit 15).
        assert!(!is_plain_def(64, &def(0x260, 0, 5, 1, 1)));
        let mut d = def(0x60, 5, 19, 1, 1);
        d[0x21] = 0x80;
        assert!(!is_plain_def(87, &d));
        // Wearable, container, recharge, weapon type, map fragment, viewable.
        let mut d = def(0, 0, 0, 0, 0);
        d[0xA] = 5;
        assert!(!is_plain_def(118, &d));
        let mut d = def(0, 0, 44, 0, 0);
        d[9] = 1;
        assert!(!is_plain_def(170, &d));
        let mut d = def(0x60, 0, 0, 1, 1);
        d[0x68] = 0xFF;
        d[0x69] = 0xFF;
        assert!(!is_plain_def(81, &d));
        assert!(!is_plain_def(423, &def(0, 2, 0, 0, 0)));
        assert!(!is_plain_def(253, &def(0x408, 0, b'<', 0, 0)));
        assert!(!is_plain_def(691, &def(0, 0, b'$', 0, 0)));
        // Quest items taken whole.
        assert!(!is_plain_def(1, &def(0x401, 0, 32, 0, 0)));
        assert!(!is_plain_def(1023, &def(9, 0, 0, 0, 0)));
    }

    #[test]
    fn recipes() {
        // Item 10 makes item 12 with item 11; item 9 makes 12 from two of itself; 13 has a dead slot.
        let mut defs = vec![def(0, 0, 48, 0, 0); 14];
        defs[10][0x43..0x45].copy_from_slice(&11i16.to_le_bytes());
        defs[10][0x4B..0x4D].copy_from_slice(&12i16.to_le_bytes());
        defs[9][0x45..0x47].copy_from_slice(&9i16.to_le_bytes());
        defs[9][0x4D..0x4F].copy_from_slice(&12i16.to_le_bytes());
        defs[13][0x45..0x47].copy_from_slice(&11i16.to_le_bytes());
        let s = plain_set(14, |id| defs.get(id as usize).map(|d| d.as_slice()));
        assert!(s[10] && s[11], "ingredients stack");
        assert!(!s[9], "a same-id recipe");
        assert!(s[12] && s[13]);
        assert!(!s[0]);
        assert!(recipe_pair(10, &defs[10], 11, &defs[11]));
        assert!(
            recipe_pair(11, &defs[11], 10, &defs[10]),
            "either side names it"
        );
        assert!(!recipe_pair(13, &defs[13], 11, &defs[11]), "no product");
        assert!(!recipe_pair(9, &defs[9], 9, &defs[9]));
        assert!(!recipe_pair(10, &defs[10], 12, &defs[12]));
    }

    #[test]
    fn quantity_merge() {
        assert_eq!(merge((1, 3), (1, 2)), Some((5, 0)));
        assert_eq!(merge((0, 1), (0, 1)), Some((2, 0)));
        assert_eq!(merge((1, 200), (1, 100)), Some((254, 46)));
        assert_eq!(merge((1, 254), (1, 3)), None, "full");
        assert_eq!(merge((1, 2), (0, 2)), None, "different charges");
        assert_eq!(
            merge((1, 0), (1, 2)),
            Some((3, 0)),
            "a quantity of 0 is one item"
        );
        assert_eq!(merge((0, 0), (0, 0)), Some((2, 0)));
    }
}
