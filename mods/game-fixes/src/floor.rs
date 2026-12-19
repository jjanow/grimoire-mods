//! **The floor wipes an item's flags** (2.108, s103; found s102 by 2.103's lane; notes: docs/re/item-marks.md,
//! "The floor keeps the flags"). A floor item is a 12-byte map record (kind 10, id +3, quantity +5, charges +6,
//! tag +7 = 0x21) in the world map (records at map +0x72B7C, cell heads at +0x62E5C); the item copy's flags
//! dword is not kept there. Picking it up rebuilds the flags (0x5711B0: owner = the area, origin 1, identified
//! only when the party knows the type, critical from the type), so a drop and pick-up lost the enchantments
//! (bits 11..19, 23), a copy's identification (25), the junk and lock marks (26, 27) and the item's origin
//! (bits 0..9: "taken in this area" is what CHKPTTHIEF, map action 104, looks for).
//!
//! - **Every put** goes through 0x5710C0 (thiscall screen; record, cell, tag; `ret 0xC`): the floor drop
//!   0x599E90 (floor button, quick-equip's and the character screen's DROP), TAKE / TAKE ALL / LEAVE overflow
//!   0x5720C0, the shop's 0x572710 and 0x572F70. It appends a record at the end of the party's cell (0x560400)
//!   and clears the 8-byte copy. Hooked at its start: the copy is read first, the new record is the cell's tail
//!   after the call (a different one than before it).
//! - **The flags are kept in the game's container list** (the save's list of bag contents, explore screen
//!   +0x4E5, written and read whole by the save and the load; docs/re/inventory-pages.md), one 8-byte entry per
//!   floor record, of kind 48 (flags bits 26..31; bags use 1..16, inventory pages 60..63): word +0 the item id,
//!   word +2 the record's index (14 bits) with the junk and lock marks in bits 14 and 15, dword +4 the flags'
//!   bits 0..25 and the kind. A save made without the mod keeps them (the game writes the list back as read);
//!   a save without them (v3.2.0 and older) loads as before, and floor items without one pick up as before.
//! - **The record carries a mark** (byte +2 = 0xEE, which the put leaves 0 for a floor item): only a record
//!   the hook made counts, so an index the game reused while the mod was off (the put rewrites all 12 bytes)
//!   never gets another item's flags. Byte +2 is the action of event records (1..129); the readers of it that
//!   don't look at the kind first (every `[map + 0x72B7E + 12·n]` in the exe, outside the map editor) are the
//!   walks 0x59B930 (tests 2 and 61), 0x59BF40 and 0x59CD80 (switches over 11..116), so 0xEE, no action, takes
//!   their default; the only writer besides the put is the editor. In GLOBAL.MAP every kind-10 record has
//!   +2 = 0.
//! - **The pick-up** that rebuilds a floor item's flags: the floor button (0x599E90, its 0x5711B0 call at
//!   0x59A067, on the first kind-10 tag-0x21 record of the party's cell) goes to [`picked`], which runs the
//!   game's rebuild and then puts back the kept flags, with bits 10, 24 and 25 also set when the rebuild sets
//!   them (the definition's bit, a type that became critical, a type the party learnt meanwhile). The only other
//!   floor pick-up, the map action LOADITEM (0x5719F0: up to 20 kind-10 records of the action's tag on a cell
//!   into the TAKE window, rebuilt at 0x571BB1), takes only its own tag: every LOADITEM in GLOBAL.MAP names a
//!   tag of 35..90, never 0x21 (33) or 0 (any), so it never takes an item put by 0x5710C0. Left alone.
//! - Entries whose record is gone (unlinked, tag 0; another kind; another id; no mark) are dropped at each put
//!   and pick-up: Ctrl+Z (character, 2.103) and scripts unlink records without the pick-up.
//! - The map editor routine 0x52C840 also adds records (0x560400) but nothing calls it.
//!
//! Plain bug, fixed outright (no setting).

use grim_runtime::ModCtx;
use std::sync::atomic::AtomicBool;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;

/// The entry's kind (flags bits 26..31) in the container list.
pub const KIND: u32 = 48;
const KIND_SHIFT: u32 = 26;
const KIND_MASK: u32 = 0x3F << KIND_SHIFT;
const JUNK: u32 = 1 << 26;
const LOCK: u32 = 1 << 27;
/// Set again by the pick-up's own rebuild: definition bit, critical, identified.
const REBUILT: u32 = 1 << 10 | 1 << 24 | 1 << 25;
/// Byte +2 of a floor record the hook made.
pub const MARK: u8 = 0xEE;
/// Map records (0x3000) and the index bits.
const RECORDS: u16 = 0x3000;
const INDEX_MASK: u16 = 0x3FFF;

/// Set once the fix is in (the character mod's drop hint reads it).
pub static ON: AtomicBool = AtomicBool::new(false);

/// The container-list entry keeping `flags` for floor record `index` holding item `id`.
pub fn entry(index: u16, id: u16, flags: u32) -> [u8; 8] {
    let w = (index & INDEX_MASK)
        | u16::from(flags & JUNK != 0) << 14
        | u16::from(flags & LOCK != 0) << 15;
    let f = flags & !KIND_MASK | KIND << KIND_SHIFT;
    let [a, b] = id.to_le_bytes();
    let [c, d] = w.to_le_bytes();
    let [e, g, h, i] = f.to_le_bytes();
    [a, b, c, d, e, g, h, i]
}

/// (record index, item id, flags) of an entry, `None` for any other record of the list.
pub fn read_entry(e: &[u8; 8]) -> Option<(u16, u16, u32)> {
    let f = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
    if f >> KIND_SHIFT != KIND {
        return None;
    }
    let w = u16::from_le_bytes([e[2], e[3]]);
    let mut flags = f & !KIND_MASK;
    if w & 1 << 14 != 0 {
        flags |= JUNK;
    }
    if w & 1 << 15 != 0 {
        flags |= LOCK;
    }
    Some((w & INDEX_MASK, u16::from_le_bytes([e[0], e[1]]), flags))
}

/// The flags after a pick-up: the kept ones, plus what the game's rebuild sets of bits 10, 24 and 25.
pub fn restore(kept: u32, rebuilt: u32) -> u32 {
    kept | rebuilt & REBUILT
}

/// A floor record (12 bytes) is this item put there by the hook: kind 10, linked (tag ≠ 0), the mark, the id,
/// quantity and charges.
pub fn record_is(rec: &[u8; 12], id: u16, charges: u8, quantity: u8) -> bool {
    rec[0] == 10
        && rec[7] & 0x7F != 0
        && rec[2] == MARK
        && u16::from_le_bytes([rec[3], rec[4]]) == id
        && rec[5] == quantity
        && rec[6] == charges
}

/// An entry still names a live floor record of its item (`rec`: that record).
pub fn entry_live(rec: Option<&[u8; 12]>, id: u16) -> bool {
    rec.is_some_and(|r| {
        r[0] == 10 && r[7] & 0x7F != 0 && r[2] == MARK && u16::from_le_bytes([r[3], r[4]]) == id
    })
}

/// The first record of a cell's chain the game's finder 0x55FCF0(cell, 10, tag) takes: kind 10 and, for a tag
/// above 0, `+7 & 0x7F == tag`. `chain`: (index, record) first to last.
pub fn first_match(chain: &[(u16, [u8; 12])], tag: u8) -> Option<u16> {
    chain
        .iter()
        .find(|(_, r)| r[0] == 10 && ((tag as i8) < 1 || r[7] & 0x7F == tag))
        .map(|&(i, _)| i)
}

#[cfg(target_arch = "x86")]
mod live {
    use super::*;
    use grim_runtime::{guard, va};
    use std::sync::atomic::AtomicUsize;

    const ID: &str = crate::ID;
    /// The exploring screen (global), its map object and container list (std::vector: begin, end, capacity).
    const SCREEN_PTR: u32 = 0x006C_36B8;
    const SCR_MAP: usize = 0x4E9;
    const SCR_LIST: usize = 0x4E5;
    const MAP_HEADS: usize = 0x62E5C;
    const MAP_RECS: usize = 0x72B7C;
    const CELLS: i32 = 180 * 180;
    /// The game object and the party's cell (y·180 + x).
    const GAME_PTR: u32 = 0x006C_34B0;
    const G_CELL: usize = 0xA37F;
    /// The list's push_back (thiscall: vector, &record).
    const PUSH: u32 = 0x005B_5610;
    /// The flags rebuild 0x5711B0, through its thunk (thiscall screen; copy, owner, origin; `ret 0xC`).
    pub const REBUILD: u32 = 0x0040_46E2;

    pub static PUT_TRAMP: AtomicUsize = AtomicUsize::new(0);

    type PutFn = unsafe extern "thiscall" fn(usize, *mut u8, i32, u32);
    type RebuildFn = unsafe extern "thiscall" fn(usize, *mut u8, u32, u32);
    type PushFn = unsafe extern "thiscall" fn(usize, *const [u8; 8]);

    fn read<T: Copy>(addr: usize) -> T {
        // SAFETY: callers pass live game addresses.
        unsafe { (addr as *const T).read_unaligned() }
    }

    fn screen() -> usize {
        read(va(SCREEN_PTR))
    }

    fn map() -> usize {
        let s = screen();
        if s == 0 { 0 } else { read(s + SCR_MAP) }
    }

    fn party_cell() -> i32 {
        let g: usize = read(va(GAME_PTR));
        if g == 0 {
            -1
        } else {
            i32::from(read::<i16>(g + G_CELL))
        }
    }

    fn record(map: usize, index: u16) -> Option<[u8; 12]> {
        (map != 0 && 0 < index && index < RECORDS)
            .then(|| read(map + MAP_RECS + usize::from(index) * 12))
    }

    /// A cell's records, first to last.
    fn chain(map: usize, cell: i32) -> Vec<(u16, [u8; 12])> {
        let mut v = Vec::new();
        if map == 0 || !(0..CELLS).contains(&cell) {
            return v;
        }
        let mut i: i16 = read(map + MAP_HEADS + 2 * cell as usize);
        while i > 0 && (i as u16) < RECORDS && v.len() < 4096 {
            let r: [u8; 12] = read(map + MAP_RECS + i as usize * 12);
            v.push((i as u16, r));
            i = i16::from_le_bytes([r[10], r[11]]);
        }
        v
    }

    /// The container list's vector (begin, end, capacity), or 0.
    fn vector() -> usize {
        let s = screen();
        if s == 0 { 0 } else { read(s + SCR_LIST) }
    }

    fn list<'a>() -> &'a mut [[u8; 8]] {
        let v = vector();
        if v == 0 {
            return &mut [];
        }
        let [b, e, _]: [*mut [u8; 8]; 3] = read(v);
        if b.is_null() || e < b {
            return &mut [];
        }
        // SAFETY: begin..end of the game's vector of 8-byte records.
        unsafe { std::slice::from_raw_parts_mut(b, e.offset_from(b) as usize) }
    }

    fn erase(i: usize) {
        let v = vector();
        let l = list();
        if v == 0 || i >= l.len() {
            return;
        }
        l.copy_within(i + 1.., i);
        // SAFETY: the vector's end pointer, one record back (plain data, as character's pages erase).
        unsafe {
            let end = (v + 4) as *mut *mut [u8; 8];
            *end = (*end).sub(1);
        }
    }

    /// Drops the entries for `index` and those whose record is gone.
    fn prune(map: usize, index: u16) {
        let mut i = 0;
        while i < list().len() {
            let gone = match read_entry(&list()[i]) {
                Some((at, id, _)) => at == index || !entry_live(record(map, at).as_ref(), id),
                None => false,
            };
            if gone {
                erase(i);
            } else {
                i += 1;
            }
        }
    }

    /// What 0x5710C0 is about to put: the copy and the party cell's last record before.
    struct Put {
        copy: [u8; 8],
        cell: i32,
        tail: Option<u16>,
    }

    fn before_put(copy: *const u8) -> Option<Put> {
        let m = map();
        let cell = party_cell();
        if m == 0 || copy.is_null() || cell < 0 {
            return None;
        }
        Some(Put {
            copy: read(copy as usize),
            cell,
            tail: chain(m, cell).last().map(|&(i, _)| i),
        })
    }

    fn after_put(p: Put) {
        let m = map();
        let Some(&(index, rec)) = chain(m, p.cell).last() else {
            return;
        };
        let id = u16::from_le_bytes([p.copy[0], p.copy[1]]);
        let (charges, quantity) = (p.copy[2], p.copy[3]);
        let flags = u32::from_le_bytes([p.copy[4], p.copy[5], p.copy[6], p.copy[7]]);
        let mut marked = rec;
        marked[2] = MARK;
        if Some(index) == p.tail || !record_is(&marked, id, charges, quantity) {
            grim_runtime::log(&format!(
                "{ID}: floor put of item {id}: no new record on cell {} (flags {flags:08X} not kept)",
                p.cell
            ));
            return;
        }
        // SAFETY: byte +2 of the record the put just made (0 for a floor item; the save writes it raw).
        unsafe { *((m + MAP_RECS + usize::from(index) * 12 + 2) as *mut u8) = MARK };
        prune(m, index);
        let e = entry(index, id, flags);
        let v = vector();
        if v == 0 {
            return;
        }
        // SAFETY: the list's own push_back (reallocates through the game's allocator).
        unsafe { std::mem::transmute::<usize, PushFn>(va(PUSH))(v, &e) };
        grim_runtime::log(&format!(
            "{ID}: floor keeps item {id} x{quantity} flags {flags:08X} (record {index}, cell {})",
            p.cell
        ));
    }

    /// 0x5710C0 (hooked at its start).
    pub unsafe extern "thiscall" fn put(scr: usize, copy: *mut u8, cell: i32, tag: u32) {
        let p = guard::call_or(ID, || before_put(copy), || None);
        // SAFETY: the next hook or the game's put, same arguments.
        unsafe {
            std::mem::transmute::<usize, PutFn>(PUT_TRAMP.load(Ordering::Relaxed))(
                scr, copy, cell, tag,
            )
        };
        if let Some(p) = p {
            guard::call(ID, || after_put(p));
        }
    }

    /// After the game's rebuild of `copy` from the first record of `cell` with `tag`: the kept flags back.
    fn restore_copy(copy: *mut u8, cell: i32, tag: u8) {
        let m = map();
        if m == 0 || copy.is_null() {
            return;
        }
        let c: [u8; 8] = read(copy as usize);
        let id = u16::from_le_bytes([c[0], c[1]]);
        let Some(index) = first_match(&chain(m, cell), tag) else {
            return;
        };
        let Some(rec) = record(m, index) else { return };
        if !record_is(&rec, id, c[2], c[3]) {
            prune(m, 0);
            return;
        }
        let found = list()
            .iter()
            .position(|e| read_entry(e).is_some_and(|(at, eid, _)| at == index && eid == id));
        let Some(pos) = found else {
            prune(m, 0);
            return;
        };
        let Some((_, _, kept)) = read_entry(&list()[pos]) else {
            return;
        };
        let rebuilt = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        let flags = restore(kept, rebuilt);
        // SAFETY: the copy's flags dword (the caller's 8-byte record).
        unsafe { ((copy as usize + 4) as *mut u32).write_unaligned(flags) };
        erase(pos);
        prune(m, 0);
        grim_runtime::log(&format!(
            "{ID}: floor pick-up of item {id} (record {index}): flags {flags:08X} (game's rebuild {rebuilt:08X})"
        ));
    }

    fn rebuild(scr: usize, copy: *mut u8, owner: u32, origin: u32) {
        // SAFETY: the game's rebuild (thunk), same arguments.
        unsafe { std::mem::transmute::<usize, RebuildFn>(va(REBUILD))(scr, copy, owner, origin) };
    }

    /// The floor button's rebuild call (0x59A067).
    pub unsafe extern "thiscall" fn picked(scr: usize, copy: *mut u8, owner: u32, origin: u32) {
        rebuild(scr, copy, owner, origin);
        guard::call(ID, || restore_copy(copy, party_cell(), 0x21));
    }
}

/// The put 0x5710C0: `push ebp; mov ebp, esp; sub esp, 0x1C`.
const PUT: u32 = 0x0057_10C0;
const PUT_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x1C];
/// The rebuild call (`call 0x4046E2`) in the floor button 0x599E90.
const PICK_CALL: u32 = 0x0059_A067;
const PICK_CALL_OLD: [u8; 5] = [0xE8, 0x76, 0xA6, 0xE6, 0xFF];

/// The `call rel32` at `at` to `target` (both live).
#[cfg(target_arch = "x86")]
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

/// Always installed with game-fixes (no option).
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact signatures of what they replace and call the next in the chain.
    unsafe {
        let t = ctx.hook(PUT, &PUT_PROLOGUE, live::put as *const () as usize)?;
        live::PUT_TRAMP.store(t, Ordering::Relaxed);
    }
    let at = ctx.va(PICK_CALL);
    ctx.patch(
        PICK_CALL,
        &PICK_CALL_OLD,
        &call_bytes(at, live::picked as *const () as usize),
    )?;
    ctx.log("an item put on the floor keeps its flags (enchantments, identification, marks) when picked up");
    ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_reach_the_rebuild() {
        // The floor button's rebuild call (and LOADITEM's, left alone) go to the thunk of 0x5711B0.
        for (at, b) in [
            (PICK_CALL, PICK_CALL_OLD),
            (0x0057_1BB1, [0xE8, 0x2C, 0x2B, 0xE9, 0xFF]),
        ] {
            let rel = i32::from_le_bytes([b[1], b[2], b[3], b[4]]);
            assert_eq!((at + 5).wrapping_add(rel as u32), 0x0040_46E2);
        }
    }

    #[test]
    fn entries_round_trip() {
        for flags in [
            0u32,
            0x0280_0000,
            0x0200_0101,
            0x0680_0000,
            0x0A00_0000,
            0x0E80_7A3F,
            0x03FF_FFFF,
        ] {
            let e = entry(0x2FFF, 973, flags);
            assert_eq!(read_entry(&e), Some((0x2FFF, 973, flags)));
            // Kind 48: no bag (1..16), not a page (bits 28..31 all set), not a quest bag (< 32).
            let f = u32::from_le_bytes([e[4], e[5], e[6], e[7]]);
            assert_eq!(f >> 26, 48);
            assert_ne!(f & 0xF000_0000, 0xF000_0000);
            assert_eq!(u16::from_le_bytes([e[0], e[1]]), 973);
        }
        // Page bits never ride along (a page item comes to page 1 before it drops).
        assert_eq!(
            read_entry(&entry(5, 1, 0xF280_0000)),
            Some((5, 1, 0x0280_0000))
        );
        // Other list records are not entries.
        let bag = [1, 0, 1, 1, 0, 0, 0, 0x04]; // kind 1
        assert_eq!(read_entry(&bag), None);
        let page = [1, 0, 1, 1, 0, 0, 0, 0xF0];
        assert_eq!(read_entry(&page), None);
    }

    #[test]
    fn restore_keeps_and_adds() {
        // The s102 rig case: enchanted Longsword 0x02800000 came back 0x02000101.
        assert_eq!(restore(0x0280_0000, 0x0200_0101), 0x0280_0000);
        // Unidentified copy of a type learnt meanwhile: identified now.
        assert_eq!(restore(0x0080_0000, 0x0200_0101), 0x0280_0000);
        // Junk and lock marks kept.
        assert_eq!(restore(0x0E00_0000, 0x0200_0101), 0x0E00_0000);
        // A type that became critical.
        assert_eq!(restore(0x0200_0000, 0x0300_0101), 0x0300_0000);
    }

    #[test]
    fn finds_what_the_game_takes() {
        let rec = |kind: u8, tag: u8| {
            let mut r = [0u8; 12];
            r[0] = kind;
            r[7] = tag;
            r
        };
        let chain = vec![
            (7, rec(9, 0x21)),
            (8, rec(10, 0x30)),
            (9, rec(10, 0xA1)),
            (10, rec(10, 0x21)),
        ];
        assert_eq!(first_match(&chain, 0x21), Some(9));
        assert_eq!(first_match(&chain, 0x30), Some(8));
        assert_eq!(first_match(&chain, 0), Some(8));
        assert_eq!(first_match(&chain, 0x80), Some(8));
        assert_eq!(first_match(&[], 0x21), None);
    }

    #[test]
    fn records_and_entries_match() {
        let mut r = [10, 0, MARK, 0x2C, 0x01, 1, 0, 0x21, 0, 0, 0, 0];
        assert!(record_is(&r, 300, 0, 1));
        assert!(!record_is(&r, 300, 0, 2));
        assert!(entry_live(Some(&r), 300));
        assert!(!entry_live(Some(&r), 301));
        assert!(!entry_live(None, 300));
        r[2] = 0; // put while the mod was off
        assert!(!record_is(&r, 300, 0, 1));
        assert!(!entry_live(Some(&r), 300));
        r[2] = MARK;
        r[7] = 0; // unlinked
        assert!(!entry_live(Some(&r), 300));
    }
}
