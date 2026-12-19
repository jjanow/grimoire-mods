//! **Inventory pages beyond the 100 slots** (PLAN 2.94, user s99/s100; notes: docs/re/inventory-pages.md).
//!
//! Page 1 is the game's own 100 slots (game +0x48F0). Every further item lives in the game's container list (the
//! std::vector at explore screen +0x4E5 that holds the bags' contents) as a record whose flags bits 28..31 are all
//! set: a kind (bits 26..31) of 60..63, which no bag has (item definitions use kinds 1..15). Bits 26 and 27 stay
//! the item's own (the junk and lock marks of 2.97/2.98) while it is on a page. The game itself saves such a
//! record (0x58D220), loads it (0x58DA30), keeps it through saves made without the mod and shows it nowhere (the
//! bag window lists only records whose kind equals its bag's). The page items are those records in list order,
//! 100 to a page; pages grow as items arrive and an emptied page goes.
//!
//! - **Pickup with page 1 full** (`pages`): the game asks 0x5F5770 for a free slot on every pickup path (loot,
//!   TAKE ALL, buying, script and map gifts, pickpocketing). When it finds none, the hook names the last page-1
//!   cell whose item may leave; when the game then stores into that cell (0x5F5830 / 0x5F58F0), that item steps
//!   onto the pages for the moment, the game stores the newcomer, and the **newcomer** goes to the end of the
//!   pages while the old item returns to its cell. A quest item, key or bag as newcomer keeps the cell instead
//!   (it stays on page 1) and the item it displaced stays on the pages. A path that asks and stores nothing
//!   (a failed theft, a refused purchase) moves nothing. Page 1 holding nothing but quest items, keys and bags:
//!   the game's "INVENTORY FULL!" stands.
//! - **What stays on page 1:** critical (quest) items (copy bit 24 or definition word +0 bit 0), keys (class 41)
//!   and bags (container kind, definition +9). The screen refuses to move them to a page, and nothing evicts them.
//! - **The treasure count** 0x5F57C0 (its one caller 0x571CF0 returns items taken = used after − used before)
//!   counts the page items too, so an item that went to the pages still counts as taken.
//! - **Recharge** 0x5F6BC0 (the clock's per-tick pass over the 100 slots) runs the same rule over the page items:
//!   period definition short +0x68 (not 0 or −1), tick % (period + 1) == period, charges < definition byte +0x66.
//! - **The game's searches see the pages** (option A): the party item search 0x5F6530 (scripts' `FindItem` and
//!   `TakeItem`, map actions 15 and 125, `ItemIsEquipped`, who wears it) brings a page item with the id asked
//!   for into page 1 when the 100 slots miss it (a free cell, else the last cell whose item may leave swaps
//!   places with it) and searches again, so every caller gets a real slot. The property search 0x5F7400 (map
//!   action 104) answers "found" for a page item. `UnlockItem` (0x5F5CA0) clears bit 24 on page copies too.
//! - **The bar picker** 0x56C7C0 (SELL, USE, ASSAY, the item spells and the other "pick an item" actions):
//!   while it waits, PgDn / PgUp turn the item bar's pages: the page-1 cells whose items may leave show the next
//!   page's items. On a pick the pages go back as they were and the picked item is in page 1 (a free cell, or
//!   in place of the last such cell's item, which takes the picked item's place on its page); on a cancel
//!   everything goes back.
//! - **Weight** (`page_weight`, off by default): the game's load counts only what the characters wear, so page
//!   1's items weigh nothing and the pages, as off, add nothing. On, each present character's load counts an
//!   equal share of the page items' weight (definition short +0x22 × quantity).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

/// A page record: flags bits 28..31 all set (kinds 60..63 of bits 26..31; bags use 1..15). Bits 26 and 27 are the
/// item's own marks (2.97/2.98) and stay as they are.
const PAGE_SHIFT: u32 = 28;
pub const PAGE_MASK: u32 = 0xF << PAGE_SHIFT;
/// Items on a page (page 1 is the game's 100 slots).
pub const PAGE: usize = 100;
/// Copy flags bit 24: critical.
pub const CRITICAL: u32 = 1 << 24;
/// `@ITEMCLASSES` 41: keys.
const KEY_CLASS: u8 = 41;

pub static ON: AtomicBool = AtomicBool::new(true);
pub static WEIGHT: AtomicBool = AtomicBool::new(false);

/// An 8-byte item record (party slot, pointer, container list).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rec {
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

impl Rec {
    /// As a page record: bits 28..31 set.
    pub fn paged(self) -> Rec {
        Rec {
            flags: self.flags | PAGE_MASK,
            ..self
        }
    }
    /// Out of the list: bits 28..31 cleared (26 and 27, the marks, kept).
    pub fn unpaged(self) -> Rec {
        Rec {
            flags: self.flags & !PAGE_MASK,
            ..self
        }
    }
    pub fn is_paged(&self) -> bool {
        self.flags & PAGE_MASK == PAGE_MASK
    }
    pub fn empty(&self) -> bool {
        self.id == 0
    }
}

/// What stays on page 1: a critical copy or type, a key, a bag.
pub fn pinned(flags: u32, def_critical: bool, class: u8, container: u8) -> bool {
    flags & CRITICAL != 0 || def_critical || class == KEY_CLASS || container != 0
}

/// The page-1 cell that makes room: the last one whose item may leave.
pub fn room_cell(may_leave: &[bool]) -> Option<usize> {
    may_leave.iter().rposition(|&b| b)
}

/// Pages in all (page 1 included) for `n` page items.
pub fn page_count(n: usize) -> usize {
    1 + n.div_ceil(PAGE)
}

/// The game's recharge rule (0x5F6BC0) for one copy.
pub fn recharges(tick: i32, period: i16, charges: u8, max: u8) -> bool {
    let p = i32::from(period);
    period != 0 && period != -1 && tick.checked_rem(p + 1) == Some(p) && charges < max
}

/// Where an item dropped on page tab `page` (1 = the first page after page 1) goes in a page list of `n`: the
/// end of that page, or its last cell when it is full (the rest moves on by one).
pub fn insert_at(page: usize, n: usize) -> usize {
    let end = page.max(1) * PAGE;
    if n >= end { end - 1 } else { n.min(end) }
}

/// The bar picker's page `j` (0 = as it is): `cells` = what the movable page-1 cells hold, in cell order;
/// `pages` = the page items. Page j ≥ 1 shows the j-th run of `cells.len()` page items in those cells; the cells'
/// own items go to the front of the pages meanwhile. Returns (cells, pages).
pub fn arrange(cells: &[Option<Rec>], pages: &[Rec], j: usize) -> (Vec<Option<Rec>>, Vec<Rec>) {
    let m = cells.len();
    if m == 0 || j == 0 {
        return (cells.to_vec(), pages.to_vec());
    }
    let a = ((j - 1) * m).min(pages.len());
    let b = (j * m).min(pages.len());
    let mut shown: Vec<Option<Rec>> = pages[a..b].iter().copied().map(Some).collect();
    shown.resize(m, None);
    let mut rest: Vec<Rec> = cells.iter().flatten().copied().collect();
    rest.extend_from_slice(&pages[..a]);
    rest.extend_from_slice(&pages[b..]);
    (shown, rest)
}

/// Picker pages for `m` movable cells and `n` page items (page 0 included).
pub fn picker_pages(m: usize, n: usize) -> usize {
    if m == 0 { 1 } else { 1 + n.div_ceil(m) }
}

/// The end of a pick made on picker page `j` in movable cell `t` (None: cancelled): starting from the state before
/// the picker (`cells`, `pages`), the picked page item goes to page 1 (the first empty movable cell, else the
/// last movable cell, whose item takes the picked one's place in the pages). Returns (cells, pages, the movable
/// cell index the item is in). A pick on page 0, or of an empty cell, changes nothing (index = `t` / None).
pub fn settle(
    cells: &[Option<Rec>],
    pages: &[Rec],
    j: usize,
    t: Option<usize>,
) -> (Vec<Option<Rec>>, Vec<Rec>, Option<usize>) {
    let (mut c, mut p) = (cells.to_vec(), pages.to_vec());
    let m = c.len();
    let Some(t) = t else { return (c, p, None) };
    if j == 0 || m == 0 {
        return (c, p, Some(t));
    }
    let at = (j - 1) * m + t;
    if t >= m || at >= p.len() {
        return (c, p, None);
    }
    let picked = p[at];
    if let Some(e) = c.iter().position(|x| x.is_none()) {
        p.remove(at);
        c[e] = Some(picked);
        return (c, p, Some(e));
    }
    let k = m - 1;
    let old = c[k].take().unwrap_or_default();
    p[at] = old;
    c[k] = Some(picked);
    (c, p, Some(k))
}

/// Moves page item `from` to `to` (an index in the list after the removal, clamped to its end).
pub fn move_in(list: &mut Vec<Rec>, from: usize, to: usize) {
    if from < list.len() {
        let r = list.remove(from);
        list.insert(to.min(list.len()), r);
    }
}

// ---- in the game ----

/// The explore screen (0x6C36B8) and its container list pointer (+0x4E5: begin, end, capacity).
const SCREEN_PTR: u32 = 0x006C_36B8;
const SCREEN_LIST: usize = 0x4E5;
/// The message box of the explore screen (fix's `say`).
const SCREEN_BOX: usize = 0x4FD;
const GAME_PTR: u32 = 0x006C_34B0;
const GAME_SLOTS: usize = 0x48F0;
/// The list's push_back (thiscall: vector, &record).
const PUSH: u32 = 0x005B_5610;

const FREE: u32 = 0x005F_5770;
const USED: u32 = 0x005F_57C0;
const STORE: u32 = 0x005F_5830;
const STORE_ID: u32 = 0x005F_58F0;
const FIND: u32 = 0x005F_6530;
const RECHARGE: u32 = 0x005F_6BC0;
const FIND_PROP: u32 = 0x005F_7400;
const UNLOCK: u32 = 0x005F_5CA0;
const PICKER: u32 = 0x0056_C7C0;
const PICKED: u32 = 0x005B_3170;
const LOAD: u32 = 0x005F_3B40;
/// The encumbrance from the load (fastcall: record), and the load short in the record.
const ENCUMBRANCE: u32 = 0x005F_3510;
const LOAD_AT: usize = 0x26;
const P_SUB8: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
const P_SUBC: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
const P_SUB24: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x24];
const P_SEH: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
const P_PICKED: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];

static T_FREE: AtomicUsize = AtomicUsize::new(0);
static T_USED: AtomicUsize = AtomicUsize::new(0);
static T_STORE: AtomicUsize = AtomicUsize::new(0);
static T_STORE_ID: AtomicUsize = AtomicUsize::new(0);
static T_FIND: AtomicUsize = AtomicUsize::new(0);
static T_RECHARGE: AtomicUsize = AtomicUsize::new(0);
static T_PROP: AtomicUsize = AtomicUsize::new(0);
static T_UNLOCK: AtomicUsize = AtomicUsize::new(0);
static T_PICKER: AtomicUsize = AtomicUsize::new(0);
static T_PICKED: AtomicUsize = AtomicUsize::new(0);
static T_LOAD: AtomicUsize = AtomicUsize::new(0);
/// The cell the free-slot hook named with page 1 full (−1: none).
static PENDING: AtomicI32 = AtomicI32::new(-1);

#[cfg(target_arch = "x86")]
pub use live::*;

#[cfg(target_arch = "x86")]
mod live {
    use super::*;
    use crate::ID;
    use grim_mod_quick_equip::api;
    use grim_runtime::{guard, va};
    use std::sync::Mutex;

    pub fn screen() -> usize {
        // SAFETY: the game's global (0 before a world exists).
        unsafe { *(va(SCREEN_PTR) as *const usize) }
    }

    fn game() -> usize {
        // SAFETY: the game's global.
        unsafe { *(va(GAME_PTR) as *const usize) }
    }

    /// The container list's vector, or null.
    fn vector() -> *mut [*mut Rec; 3] {
        let s = screen();
        if s == 0 {
            return std::ptr::null_mut();
        }
        // SAFETY: the screen's list pointer (allocated by the screen's constructor 0x56A390).
        unsafe { ((s + SCREEN_LIST) as *const *mut [*mut Rec; 3]).read_unaligned() }
    }

    /// The whole container list (bags' records and page records).
    fn list<'a>() -> &'a mut [Rec] {
        let v = vector();
        if v.is_null() {
            return &mut [];
        }
        // SAFETY: begin..end of the game's vector of 8-byte records.
        unsafe {
            let [b, e, _] = *v;
            if b.is_null() || e < b {
                return &mut [];
            }
            std::slice::from_raw_parts_mut(b, e.offset_from(b) as usize)
        }
    }

    fn push(r: Rec) -> bool {
        let v = vector();
        if v.is_null() {
            return false;
        }
        type PushFn = unsafe extern "thiscall" fn(*mut [*mut Rec; 3], *const Rec);
        // SAFETY: the list's own push_back (it reallocates through the game's allocator).
        unsafe {
            let f: PushFn = std::mem::transmute(va(PUSH));
            f(v, &r);
        }
        true
    }

    /// Removes list record `i` (plain data: the rest moves down one, the end pointer with it).
    fn erase(i: usize) {
        let v = vector();
        let l = list();
        if v.is_null() || i >= l.len() {
            return;
        }
        l.copy_within(i + 1.., i);
        // SAFETY: the vector's end pointer, one record back.
        unsafe { (*v)[1] = (*v)[1].sub(1) };
    }

    /// The party's 100 slots (page 1), or None before a game exists.
    pub fn slots<'a>() -> Option<&'a mut [Rec; PAGE]> {
        let g = game();
        // SAFETY: 100 consecutive records in the game object.
        (g != 0).then(|| unsafe { &mut *((g + GAME_SLOTS) as *mut [Rec; PAGE]) })
    }

    /// The page items in order (bits 28..31 cleared).
    pub fn items() -> Vec<Rec> {
        list()
            .iter()
            .filter(|r| r.is_paged())
            .map(|r| r.unpaged())
            .collect()
    }

    /// The page items' records in the game's memory, in order (for reading facts in place).
    pub fn item_addrs() -> Vec<usize> {
        list()
            .iter_mut()
            .filter(|r| r.is_paged())
            .map(|r| r as *mut Rec as usize)
            .collect()
    }

    /// Makes the page items exactly `want` (records added at the end or removed from the end; then every page
    /// record rewritten in order). Bags' records keep their places.
    pub fn set_items(want: &[Rec]) -> bool {
        if vector().is_null() {
            return false;
        }
        // Not while the bar picker shuffles page items through page 1 for show (its lock held, or a pick open):
        // only its final write, after the pick, is a real move.
        let picking = PICK.try_lock().map_or(true, |p| p.is_some());
        let before = (WEIGHT.load(Ordering::Relaxed) && !picking).then(share);
        let ok = write_items(want);
        if before.is_some_and(|b| b != share()) {
            reweigh();
        }
        ok
    }

    /// With `page_weight`, the members' loads (and Encumbrance) worked out again through the game's 0x5F3B40,
    /// so a page move counts at once and not only at the next equipment change (PLAN 2.104, s102).
    fn reweigh() {
        for ch in (0..8).filter(|&c| api::present(c)) {
            let rec = api::record_of(ch);
            if rec != 0 {
                // SAFETY: the game's load routine (our hook at its entry) on a party member's record.
                unsafe { std::mem::transmute::<usize, LoadFn>(va(LOAD))(rec) };
            }
        }
    }

    fn write_items(want: &[Rec]) -> bool {
        let mut n = list().iter().filter(|r| r.is_paged()).count();
        while n < want.len() {
            if !push(Rec::default().paged()) {
                return false;
            }
            n += 1;
        }
        while n > want.len() {
            if let Some(i) = list().iter().rposition(|r| r.is_paged()) {
                erase(i);
            }
            n -= 1;
        }
        let mut w = want.iter();
        for r in list().iter_mut().filter(|r| r.is_paged()) {
            if let Some(x) = w.next() {
                *r = x.paged();
            }
        }
        true
    }

    /// May this copy leave page 1?
    pub fn may_leave(r: &Rec) -> bool {
        if r.empty() {
            return false;
        }
        match api::definition_bytes(r.id) {
            Some(d) => !pinned(r.flags, d[0] & 1 != 0, d[7], d[9]),
            None => false,
        }
    }

    /// The cell whose item makes room on page 1, if any.
    pub fn room() -> Option<usize> {
        let s = slots()?;
        let ok: Vec<bool> = s.iter().map(may_leave).collect();
        room_cell(&ok)
    }

    /// Page item `pos` into page 1: into cell `to` if it is empty, else the first empty cell, else in place of
    /// the room cell's item (which takes its place on the page). Returns the cell.
    pub fn bring(pos: usize, to: Option<usize>) -> Result<usize, &'static str> {
        let s = slots().ok_or("")?;
        let mut v = items();
        let r = *v.get(pos).ok_or("")?;
        let free = to
            .filter(|&c| c < PAGE && s[c].empty())
            .or_else(|| s.iter().position(Rec::empty));
        let cell = match free {
            Some(c) => {
                v.remove(pos);
                c
            }
            None => {
                let c = room().ok_or("Page 1 holds only quest items, keys and bags.")?;
                v[pos] = s[c];
                c
            }
        };
        if !set_items(&v) {
            return Err("");
        }
        s[cell] = r.unpaged();
        Ok(cell)
    }

    /// Page-1 slot `slot`'s item onto the pages at `pos` (None: the end).
    pub fn send(slot: usize, pos: Option<usize>) -> Result<(), &'static str> {
        let s = slots().ok_or("")?;
        let r = *s.get(slot).ok_or("")?;
        if r.empty() {
            return Ok(());
        }
        if !may_leave(&r) {
            return Err("Quest items, keys and bags stay on page 1.");
        }
        let mut v = items();
        let at = pos.unwrap_or(v.len()).min(v.len());
        v.insert(at, r);
        if !set_items(&v) {
            return Err("");
        }
        s[slot] = Rec::default();
        Ok(())
    }

    /// Page-1 slot `slot` and page item `pos` change places.
    pub fn exchange(slot: usize, pos: usize) -> Result<(), &'static str> {
        let s = slots().ok_or("")?;
        let mut v = items();
        if pos >= v.len() || slot >= PAGE {
            return Err("");
        }
        let r = s[slot];
        if r.empty() {
            return bring(pos, Some(slot)).map(|_| ());
        }
        if !may_leave(&r) {
            return Err("Quest items, keys and bags stay on page 1.");
        }
        let p = v[pos];
        v[pos] = r;
        if !set_items(&v) {
            return Err("");
        }
        s[slot] = p.unpaged();
        Ok(())
    }

    /// Page item `pos` gets the copy flags `flags` (the junk and lock marks); it stays a page record.
    pub fn set_flags(pos: usize, flags: u32) {
        let mut v = items();
        if let Some(r) = v.get_mut(pos) {
            r.flags = flags & !PAGE_MASK;
            set_items(&v);
        }
    }

    /// Two page items change places, or `a` moves to the end when `b` is past it.
    pub fn swap_items(a: usize, b: usize) {
        let mut v = items();
        if a >= v.len() || a == b {
            return;
        }
        if b < v.len() {
            v.swap(a, b);
        } else {
            let end = v.len();
            move_in(&mut v, a, end);
        }
        set_items(&v);
    }

    /// Moves page item `pos` to the end of page tab `page` (≥ 1).
    pub fn to_page(pos: usize, page: usize) {
        let mut v = items();
        if pos >= v.len() {
            return;
        }
        let r = v.remove(pos);
        let at = insert_at(page, v.len());
        v.insert(at, r);
        set_items(&v);
    }

    // ---- messages ----

    /// A line in the exploring screen's message box.
    pub fn say(msg: &str) {
        static TEXT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
        let s = screen();
        if s == 0 {
            return;
        }
        let Ok(mut t) = TEXT.lock() else { return };
        *t = msg.bytes().filter(|&b| b != 0).collect();
        t.push(0);
        type ThisFn = unsafe extern "thiscall" fn(usize);
        type ShowFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32);
        // SAFETY: the screen's message box and the game's calls, as fix's `say` makes them.
        unsafe {
            let bx = *((s + SCREEN_BOX) as *const usize);
            if bx == 0 {
                return;
            }
            std::mem::transmute::<usize, ThisFn>(va(0x0061_0C90))(bx);
            std::mem::transmute::<usize, ThisFn>(va(0x0061_13B0))(bx);
            std::mem::transmute::<usize, ShowFn>(va(0x0061_18B0))(
                bx,
                t.as_ptr() as usize,
                0x15,
                1,
                1,
                0xC,
            );
        }
    }

    // ---- pickup ----

    type FreeFn = unsafe extern "fastcall" fn(usize) -> i32;
    type StoreFn = unsafe extern "thiscall" fn(usize, *const Rec, i32);
    type StoreIdFn = unsafe extern "thiscall" fn(usize, u32, i32) -> u64;

    /// 0x5F5770: the first empty slot; with none, the cell that makes room.
    unsafe extern "fastcall" fn free(g: usize) -> i32 {
        // SAFETY: the game's scan with its own argument.
        let r = unsafe { std::mem::transmute::<usize, FreeFn>(T_FREE.load(Ordering::Relaxed))(g) };
        PENDING.store(-1, Ordering::Relaxed);
        if r != -1 || !ON.load(Ordering::Relaxed) || vector().is_null() {
            return r;
        }
        guard::call_or(
            ID,
            || match room() {
                Some(c) => {
                    PENDING.store(c as i32, Ordering::Relaxed);
                    c as i32
                }
                None => -1,
            },
            || -1,
        )
    }

    /// Before a store into the named cell: its item steps onto the pages (so the game finds the cell empty).
    /// Returns the old item.
    fn before_store(slot: i32) -> Option<Rec> {
        if slot < 0 || PENDING.load(Ordering::Relaxed) != slot {
            return None;
        }
        PENDING.store(-1, Ordering::Relaxed);
        let s = slots()?;
        let old = s[slot as usize];
        if old.empty() || !push(old.paged()) {
            return None;
        }
        s[slot as usize] = Rec::default();
        Some(old)
    }

    /// After it: the newcomer goes to the pages in the old item's place, the old item back to its cell; a
    /// newcomer that must stay on page 1 keeps the cell.
    fn after_store(slot: i32, old: Rec) {
        after_store_items(slot, old);
        // An item went to the pages here (written in place, not through `set_items`).
        if WEIGHT.load(Ordering::Relaxed) {
            reweigh();
        }
    }

    fn after_store_items(slot: i32, old: Rec) {
        let Some(s) = slots() else { return };
        let new = s[slot as usize];
        let name = |id: u16| api::label(screen(), id);
        if new.empty() || !may_leave(&new) {
            if !new.empty() {
                grim_runtime::log(&format!(
                    "character: pages: {} stays on page 1; {} went to the pages",
                    name(new.id),
                    name(old.id)
                ));
            }
            return;
        }
        if let Some(r) = list().iter_mut().rev().find(|r| r.is_paged()) {
            *r = new.paged();
            s[slot as usize] = old;
            grim_runtime::log(&format!(
                "character: pages: {} went to the pages (page 1 full)",
                name(new.id)
            ));
        }
    }

    unsafe extern "thiscall" fn store(g: usize, item: *const Rec, slot: i32) {
        let old = guard::call_or(ID, || before_store(slot), || None);
        // SAFETY: the game's store with its own arguments.
        unsafe {
            std::mem::transmute::<usize, StoreFn>(T_STORE.load(Ordering::Relaxed))(g, item, slot)
        };
        if let Some(o) = old {
            guard::call(ID, || after_store(slot, o));
        }
    }

    unsafe extern "thiscall" fn store_id(g: usize, id: u32, slot: i32) -> u64 {
        let old = guard::call_or(ID, || before_store(slot), || None);
        // SAFETY: the game's store with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, StoreIdFn>(T_STORE_ID.load(Ordering::Relaxed))(g, id, slot)
        };
        if let Some(o) = old {
            guard::call(ID, || after_store(slot, o));
        }
        r
    }

    /// 0x5F57C0: used slots, page items included (the treasure count's before/after difference).
    unsafe extern "fastcall" fn used(g: usize) -> i32 {
        // SAFETY: the game's count with its own argument.
        let r = unsafe { std::mem::transmute::<usize, FreeFn>(T_USED.load(Ordering::Relaxed))(g) };
        r + guard::call_or(
            ID,
            || list().iter().filter(|x| x.is_paged() && !x.empty()).count() as i32,
            || 0,
        )
    }

    // ---- recharge ----

    type RechargeFn = unsafe extern "thiscall" fn(usize, i32) -> u64;

    unsafe extern "thiscall" fn recharge(g: usize, tick: i32) -> u64 {
        // SAFETY: the game's pass with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, RechargeFn>(T_RECHARGE.load(Ordering::Relaxed))(g, tick)
        };
        guard::call(ID, || {
            for x in list().iter_mut().filter(|x| x.is_paged() && !x.empty()) {
                if let Some(d) = api::definition_bytes(x.id) {
                    let period = i16::from_le_bytes([d[0x68], d[0x69]]);
                    if recharges(tick, period, x.charges, d[0x66]) {
                        x.charges += 1;
                    }
                }
            }
        });
        r
    }

    // ---- the game's searches (option A) ----

    type FindFn = unsafe extern "thiscall" fn(usize, u32, *mut i32, *mut i32) -> u32;
    type OneFn = unsafe extern "thiscall" fn(usize, u32) -> u32;

    /// 0x5F6530: equipment and the 100 slots; a miss brings a page copy of the id into page 1 and searches again.
    unsafe extern "thiscall" fn find(g: usize, id: u32, slot: *mut i32, eq: *mut i32) -> u32 {
        let f: FindFn = unsafe { std::mem::transmute(T_FIND.load(Ordering::Relaxed)) };
        // SAFETY: the game's search with its own arguments.
        let r = unsafe { f(g, id, slot, eq) };
        if r & 0xFF != 0 || id == 0 || id > 0xFFFF {
            return r;
        }
        let brought = guard::call_or(
            ID,
            || {
                let pos = items().iter().position(|x| u32::from(x.id) == id)?;
                bring(pos, None).ok()
            },
            || None,
        );
        match brought {
            // SAFETY: as above.
            Some(_) => unsafe { f(g, id, slot, eq) },
            None => r,
        }
    }

    /// 0x5F7400 (map action 104): an item whose flags bits 8..9 = 1 and low byte = n; page items count.
    unsafe extern "thiscall" fn find_prop(g: usize, n: u32) -> u32 {
        // SAFETY: the game's search with its own arguments.
        let r =
            unsafe { std::mem::transmute::<usize, OneFn>(T_PROP.load(Ordering::Relaxed))(g, n) };
        if r & 0xFF != 0 || (n as i32) <= 0 {
            return r;
        }
        let hit = guard::call_or(
            ID,
            || {
                items()
                    .iter()
                    .any(|x| !x.empty() && x.flags >> 8 & 3 == 1 && x.flags & 0xFF == n)
            },
            || false,
        );
        if hit { (r & !0xFF) | 1 } else { r }
    }

    /// 0x5F5CA0 (`UnlockItem`, action 52): page copies lose bit 24 too.
    unsafe extern "thiscall" fn unlock(g: usize, id: u32) -> u32 {
        // SAFETY: the game's unlock with its own arguments.
        let r =
            unsafe { std::mem::transmute::<usize, OneFn>(T_UNLOCK.load(Ordering::Relaxed))(g, id) };
        guard::call(ID, || {
            for x in list()
                .iter_mut()
                .filter(|x| x.is_paged() && u32::from(x.id) == id)
            {
                x.flags &= !CRITICAL;
            }
        });
        r
    }

    // ---- the bar picker ----

    /// The picker's state: the movable cells, what they and the pages held when it began, the page shown.
    struct Pick {
        cells: Vec<usize>,
        start: Vec<Option<Rec>>,
        pages: Vec<Rec>,
        j: usize,
        keys: [bool; 2],
    }
    static PICK: Mutex<Option<Pick>> = Mutex::new(None);

    fn show(p: &Pick) {
        let (c, v) = arrange(&p.start, &p.pages, p.j);
        if let Some(s) = slots() {
            for (k, &cell) in p.cells.iter().enumerate() {
                s[cell] = c[k].map(Rec::unpaged).unwrap_or_default();
            }
        }
        set_items(&v);
        api::refresh_bar(screen());
        let n = picker_pages(p.cells.len(), p.pages.len());
        say(&format!("PAGE {} OF {}  (PGUP / PGDN)", p.j + 1, n));
    }

    type PickerFn = unsafe extern "thiscall" fn(usize, u32, i32) -> u64;
    type PickedFn = unsafe extern "fastcall" fn(usize) -> i32;

    unsafe extern "thiscall" fn picker(s: usize, msg: u32, id: i32) -> u64 {
        let begun = guard::call_or(
            ID,
            || {
                let sl = slots()?;
                let n = items().len();
                if n == 0 || !ON.load(Ordering::Relaxed) {
                    return None;
                }
                let cells: Vec<usize> = (0..PAGE)
                    .filter(|&i| sl[i].empty() || may_leave(&sl[i]))
                    .collect();
                let start = cells
                    .iter()
                    .map(|&i| (!sl[i].empty()).then_some(sl[i]))
                    .collect();
                *PICK.lock().ok()? = Some(Pick {
                    cells,
                    start,
                    pages: items(),
                    j: 0,
                    keys: [true; 2],
                });
                Some(())
            },
            || None,
        );
        // SAFETY: the game's picker with its own arguments.
        let r = unsafe {
            std::mem::transmute::<usize, PickerFn>(T_PICKER.load(Ordering::Relaxed))(s, msg, id)
        };
        if begun.is_none() {
            return r;
        }
        let cell = r as u32 as i32;
        let out = guard::call_or(
            ID,
            || {
                let p = PICK.lock().ok()?.take()?;
                if p.j == 0 {
                    return Some(cell);
                }
                let t = p.cells.iter().position(|&c| c as i32 == cell);
                let (c, v, k) = settle(&p.start, &p.pages, p.j, t);
                grim_runtime::log(&format!(
                    "character: pages: picker page {} cell {cell}: movable {:?}, to cell {:?}",
                    p.j + 1,
                    t,
                    k.map(|k| p.cells[k])
                ));
                let sl = slots()?;
                for (i, &cl) in p.cells.iter().enumerate() {
                    sl[cl] = c[i].map(Rec::unpaged).unwrap_or_default();
                }
                set_items(&v);
                // The shuffles for show skipped the reweigh: compare with the pages as the pick began.
                if WEIGHT.load(Ordering::Relaxed) && share_of(&p.pages) != share() {
                    reweigh();
                }
                api::refresh_bar(screen());
                Some(match (t, k) {
                    (None, _) => cell,
                    (Some(_), Some(k)) => p.cells[k] as i32,
                    (Some(_), None) => -1,
                })
            },
            || Some(cell),
        );
        let cell = out.unwrap_or(cell);
        (r & !0xFFFF_FFFF) | u64::from(cell as u32)
    }

    fn key_down(vk: i32) -> bool {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetAsyncKeyState(vk: i32) -> i16;
        }
        // SAFETY: a plain key-state query.
        unsafe { GetAsyncKeyState(vk) < 0 }
    }

    /// 0x5B3170, asked every turn of the picker's loop: PgDn / PgUp turn the bar's pages meanwhile.
    unsafe extern "fastcall" fn picked(s: usize) -> i32 {
        guard::call(ID, || {
            let Ok(mut g) = PICK.lock() else { return };
            let Some(p) = g.as_mut() else { return };
            let now = [key_down(0x22), key_down(0x21)];
            let n = picker_pages(p.cells.len(), p.pages.len());
            let mut turn = None;
            if now[0] && !p.keys[0] {
                turn = Some((p.j + 1) % n);
            } else if now[1] && !p.keys[1] {
                turn = Some((p.j + n - 1) % n);
            }
            p.keys = now;
            if let Some(j) = turn {
                p.j = j;
                show(p);
            }
        });
        // SAFETY: the game's getter with its own argument.
        unsafe { std::mem::transmute::<usize, PickedFn>(T_PICKED.load(Ordering::Relaxed))(s) }
    }

    // ---- weight (`page_weight`) ----

    type LoadFn = unsafe extern "thiscall" fn(usize) -> u64;
    type EncFn = unsafe extern "fastcall" fn(usize);

    /// 0x5F3B40 (thiscall: a character record): sums the worn items' weight into the load (record short +0x26),
    /// then the encumbrance 0x5F3510 from it. With `page_weight`, the load gains an equal share of the page items'
    /// weight and the encumbrance is worked out again.
    unsafe extern "thiscall" fn load(rec: usize) -> u64 {
        // SAFETY: the game's routine with its own argument.
        let r =
            unsafe { std::mem::transmute::<usize, LoadFn>(T_LOAD.load(Ordering::Relaxed))(rec) };
        guard::call(ID, || {
            let add = share();
            if add > 0 && rec != 0 {
                // SAFETY: the record's load short, and the game's encumbrance on the same record.
                unsafe {
                    let at = (rec + LOAD_AT) as *mut i16;
                    let v = i32::from(at.read_unaligned()) + add;
                    at.write_unaligned(v.clamp(0, i32::from(i16::MAX)) as i16);
                    std::mem::transmute::<usize, EncFn>(va(ENCUMBRANCE))(rec);
                }
            }
        });
        r
    }

    fn share() -> i32 {
        share_of(&items())
    }

    fn share_of(items: &[Rec]) -> i32 {
        let total: i32 = items
            .iter()
            .filter_map(|x| {
                let d = api::definition_bytes(x.id)?;
                Some(
                    i32::from(i16::from_le_bytes([d[0x22], d[0x23]]))
                        * i32::from(x.quantity.max(1)),
                )
            })
            .sum();
        let n = (0..8).filter(|&c| api::present(c)).count().max(1) as i32;
        total / n
    }

    pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
        let hooks: [(u32, &[u8], usize, &AtomicUsize); 10] = [
            (FREE, &P_SUB8, free as *const () as usize, &T_FREE),
            (STORE, &P_SUB8, store as *const () as usize, &T_STORE),
            (
                STORE_ID,
                &P_SEH,
                store_id as *const () as usize,
                &T_STORE_ID,
            ),
            (USED, &P_SUBC, used as *const () as usize, &T_USED),
            (
                RECHARGE,
                &P_SEH,
                recharge as *const () as usize,
                &T_RECHARGE,
            ),
            (FIND, &P_SUB8, find as *const () as usize, &T_FIND),
            (FIND_PROP, &P_SUBC, find_prop as *const () as usize, &T_PROP),
            (UNLOCK, &P_SEH, unlock as *const () as usize, &T_UNLOCK),
            (PICKER, &P_SUB24, picker as *const () as usize, &T_PICKER),
            (PICKED, &P_PICKED, picked as *const () as usize, &T_PICKED),
        ];
        for (at, expect, detour, tramp) in hooks {
            // SAFETY: each detour has its function's convention and arguments (module notes) and calls on.
            let t = unsafe { ctx.hook(at, expect, detour)? };
            tramp.store(t, Ordering::Relaxed);
        }
        if WEIGHT.load(Ordering::Relaxed) {
            // SAFETY: as above.
            let t = unsafe { ctx.hook(LOAD, &P_SEH, load as *const () as usize)? };
            T_LOAD.store(t, Ordering::Relaxed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: u16) -> Rec {
        Rec {
            id,
            charges: 1,
            quantity: 1,
            flags: 1 << 25,
        }
    }

    #[test]
    fn page_bits_keep_the_marks() {
        let p = r(5).paged();
        assert!(p.is_paged());
        assert_eq!(p.flags, 1 << 25 | 0xF << 28);
        assert_eq!(p.unpaged(), r(5));
        assert!(!r(5).is_paged());
        // Junk and lock marks (bits 26, 27) survive a page.
        let marked = Rec {
            flags: 3 << 26 | 1 << 25,
            ..r(5)
        };
        assert_eq!(marked.paged().flags >> 26, 63);
        assert_eq!(marked.paged().unpaged(), marked);
        assert!(
            Rec {
                flags: 60 << 26,
                ..r(5)
            }
            .is_paged()
        );
        // Bag records (kinds 1..15) are not page records.
        assert!(
            !Rec {
                flags: 10 << 26,
                ..r(5)
            }
            .is_paged()
        );
        assert!(
            !Rec {
                flags: 15 << 26,
                ..r(5)
            }
            .is_paged()
        );
    }

    #[test]
    fn pinned_items() {
        assert!(pinned(CRITICAL, false, 0, 0));
        assert!(pinned(0, true, 0, 0));
        assert!(pinned(0, false, 41, 0));
        assert!(pinned(0, false, 0, 10));
        assert!(!pinned(1 << 25, false, 5, 0));
    }

    #[test]
    fn room_is_the_last_movable_cell() {
        assert_eq!(room_cell(&[true, false, true, false]), Some(2));
        assert_eq!(room_cell(&[false, false]), None);
    }

    #[test]
    fn counts_and_inserts() {
        assert_eq!(page_count(0), 1);
        assert_eq!(page_count(1), 2);
        assert_eq!(page_count(100), 2);
        assert_eq!(page_count(101), 3);
        assert_eq!(insert_at(1, 30), 30);
        assert_eq!(insert_at(1, 150), 99);
        assert_eq!(insert_at(2, 150), 150);
        assert_eq!(insert_at(3, 150), 150);
    }

    #[test]
    fn recharge_rule() {
        assert!(recharges(9, 9, 0, 3));
        assert!(!recharges(8, 9, 0, 3));
        assert!(!recharges(9, 9, 3, 3));
        assert!(!recharges(0, 0, 0, 3));
        assert!(!recharges(5, -1, 0, 3));
        assert!(recharges(19, 9, 2, 3));
    }

    #[test]
    fn picker_pages_turn_and_settle() {
        let cells = [Some(r(1)), None, Some(r(2))];
        let pages: Vec<Rec> = (10..15).map(r).collect();
        assert_eq!(picker_pages(3, 5), 3);
        let (c, p) = arrange(&cells, &pages, 1);
        assert_eq!(c, vec![Some(r(10)), Some(r(11)), Some(r(12))]);
        assert_eq!(p, vec![r(1), r(2), r(13), r(14)]);
        let (c, p) = arrange(&cells, &pages, 2);
        assert_eq!(c, vec![Some(r(13)), Some(r(14)), None]);
        assert_eq!(p, vec![r(1), r(2), r(10), r(11), r(12)]);
        // Every item is somewhere on each page.
        for j in 0..3 {
            let (c, p) = arrange(&cells, &pages, j);
            assert_eq!(c.iter().flatten().count() + p.len(), 7);
        }
        // Picked item 11 on page 1: back as before, 11 in the empty cell 1.
        let (c, p, k) = settle(&cells, &pages, 1, Some(1));
        assert_eq!(k, Some(1));
        assert_eq!(c, vec![Some(r(1)), Some(r(11)), Some(r(2))]);
        assert_eq!(p, vec![r(10), r(12), r(13), r(14)]);
        // No empty cell: the last cell's item takes the picked one's place.
        let full = [Some(r(1)), Some(r(2))];
        let (c, p, k) = settle(&full, &pages, 2, Some(0));
        assert_eq!(k, Some(1));
        assert_eq!(c, vec![Some(r(1)), Some(r(12))]);
        assert_eq!(p, vec![r(10), r(11), r(2), r(13), r(14)]);
        // Cancel, page 0, an empty cell.
        assert_eq!(settle(&cells, &pages, 1, None).2, None);
        assert_eq!(settle(&cells, &pages, 0, Some(2)).2, Some(2));
        assert_eq!(settle(&cells, &pages, 2, Some(2)).2, None);
    }

    #[test]
    fn moves_in_the_list() {
        let mut v: Vec<Rec> = (1..5).map(r).collect();
        move_in(&mut v, 0, 9);
        assert_eq!(v.iter().map(|x| x.id).collect::<Vec<_>>(), [2, 3, 4, 1]);
    }
}
