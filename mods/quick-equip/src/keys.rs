//! Keys on locks (PLAN 2.90; docs/re/quick-equip.md "Keys on locks").
//!
//! In the game a key opens a lock only one way: held on the pointer while the party's PICK LOCK action
//! (0x591FA0) runs, with the lock on the party's cell and its door or chest in view. USE on a key that no place
//! event takes says nothing happens, and a click on the door or chest only runs its events. This module adds,
//! each by its setting and each through the game's own PICK LOCK (sound, trap first, the key used up, the
//! puzzle for a key that does not fit):
//!
//! - `use_key`: USE on a key (the action icon, the bar's menu, the character screen) with a lock in front
//!   tries the key there, by the character using it. The place's own item events still come first.
//! - `click_lock`: a click on a locked door or chest in the view tries the held key on it; with nothing held
//!   the party's items are searched for the key the lock names and that one is used. Done by the party member
//!   best at picking locks (Lockpicking + Agility / 4, as the game's puzzle counts it). Once the lock is open
//!   the click goes on to the door or chest as the game's click does. No fitting key and nothing held: the
//!   click is the game's.
//!
//! PICK LOCK itself is untouched.

use std::sync::atomic::AtomicBool;

/// The settings `use_key` and `click_lock`.
pub static ON_USE: AtomicBool = AtomicBool::new(false);
pub static ON_CLICK: AtomicBool = AtomicBool::new(false);

/// Lock records are map records of kind 0xE: +2 'V' for a vault, word +3 the key's item id (0 or less: none),
/// +5 level, +6 trap, +7 tag & 0x7F (docs/re/skills.md).
pub const KIND_LOCK: u8 = 0xE;
pub const LOCK_KEY: usize = 3;
pub const REC_TAG: usize = 7;
/// An in-view record's byte +6 holds its lock's tag (PICK LOCK's test).
pub const VIEW_LOCK_TAG: usize = 6;
/// Item class (definition +7) 41, `@ITEMCLASSES` "Key".
pub const CLASS_KEY: u8 = 41;
/// Records of the map: 12 bytes, i16 next at +10; 0x3000 of them.
pub const REC_SIZE: usize = 12;
pub const REC_NEXT: usize = 10;
pub const REC_COUNT: i16 = 0x3000;
pub const MAP_CELLS: usize = 180 * 180;

/// The first record of `kind` on a cell whose tag (+7 & 0x7F) is `tag`, any tag when `tag` (as a signed byte)
/// is 0 or less: 0x55FCF0's rule. `head` is the cell's first record index, `rec(i)` a record's 12 bytes. 0 =
/// none. Bounded at 256 steps.
pub fn first(head: i16, kind: u8, tag: u8, rec: impl Fn(i16) -> [u8; REC_SIZE]) -> i16 {
    let mut i = head;
    let mut n = 0;
    while i > 0 && i < REC_COUNT && n < 256 {
        let r = rec(i);
        if r[0] == kind && ((tag as i8) < 1 || r[REC_TAG] & 0x7F == tag) {
            return i;
        }
        i = i16::from_le_bytes([r[REC_NEXT], r[REC_NEXT + 1]]);
        n += 1;
    }
    0
}

/// What PICK LOCK would act on: the cell's first lock and, for each of the two things in view (kind, tag),
/// whether it is that lock's door or chest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub lock: i16,
    /// The key item id the lock names (0: none).
    pub key: u16,
    pub view: [bool; 2],
}

/// PICK LOCK's test (0x591FA0): the first lock on the party's cell, then for each view slot the first record
/// of its kind and tag on the same cell, which must carry the lock's tag at +6.
pub fn front(head: i16, view: [(u8, u8); 2], rec: impl Fn(i16) -> [u8; REC_SIZE]) -> Option<Front> {
    let lock = first(head, KIND_LOCK, 0, &rec);
    if lock == 0 {
        return None;
    }
    let l = rec(lock);
    let tag = l[REC_TAG] & 0x7F;
    let mut seen = [false; 2];
    for (n, &(kind, vtag)) in view.iter().enumerate() {
        if kind == 0 {
            continue;
        }
        let v = first(head, kind, vtag, &rec);
        seen[n] = v != 0 && rec(v)[VIEW_LOCK_TAG] == tag;
    }
    let key = i16::from_le_bytes([l[LOCK_KEY], l[LOCK_KEY + 1]]);
    Some(Front {
        lock,
        key: if key > 0 { key as u16 } else { 0 },
        view: seen,
    })
}

/// The pick value the lock puzzle uses: Lockpicking + Agility / 4 (toward zero).
pub fn pick_value(lockpicking: i32, agility: i32) -> i32 {
    lockpicking + agility / 4
}

/// The best picker of (slot, pick value): the highest value, the first slot on a tie.
pub fn best(cands: &[(usize, i32)]) -> Option<usize> {
    cands
        .iter()
        .fold(None::<(usize, i32)>, |b, &(s, v)| match b {
            Some((_, bv)) if bv >= v => b,
            _ => Some((s, v)),
        })
        .map(|(s, _)| s)
}

#[cfg(target_arch = "x86")]
pub(crate) mod game {
    use super::*;
    use crate::game::*;
    use crate::{ID, Item, STORE, STORE_SLOTS, guard, in_party, party, record, store_get};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// USE 0x5925E0's two calls of the use-item routine 0x56E7B0 (through its thunk 0x401FD7; thiscall with
    /// the exploring screen in ECX, then character record and item; `ret 8`): the bar's item at 0x592A05, the
    /// held item at 0x592A42. Redirected here, as call sites, because game-fixes hooks 0x56E7B0 itself.
    pub const USE_BAR_CALL: u32 = 0x0059_2A05;
    pub const USE_BAR_OLD: [u8; 5] = [0xE8, 0xCD, 0xF5, 0xE6, 0xFF];
    pub const USE_HELD_CALL: u32 = 0x0059_2A42;
    pub const USE_HELD_OLD: [u8; 5] = [0xE8, 0x90, 0xF5, 0xE6, 0xFF];
    pub static USE_ORIG: AtomicUsize = AtomicUsize::new(0);

    /// The click on a thing in the view (0x59A110: thiscall, screen; slot 0 or 1; `ret 4`), from the
    /// exploring pass when the view (screen +0x4F9) reports the slot clicked (+0xA1). It runs the thing's events
    /// (kind and tag of the slot) and the kind-9 events with its tag.
    pub const VIEW_CLICK: u32 = 0x0059_A110;
    pub const VIEW_CLICK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];
    pub static VIEW_TRAMP: AtomicUsize = AtomicUsize::new(0);

    /// PICK LOCK (thiscall: screen, character; `ret 4`).
    const PICK_LOCK: u32 = 0x0059_1FA0;
    /// The place's item events for the held item (thiscall: screen; 0x21; AL = taken), as USE runs them first.
    const PLACE_EVENTS: u32 = 0x0058_F4A0;
    const PLACE_ITEM_TAG: u32 = 0x21;
    /// Capability gate (thiscall: record; capability; AL), PICK LOCK's capability; skill and current attribute
    /// (thiscall: record; number, 0; `ret 8`), Lockpicking 28 and Agility 7.
    const GATE: u32 = 0x005F_3EC0;
    const CAP_PICK_LOCK: u32 = 0x13;
    const SKILL: u32 = 0x005F_0020;
    const ATTR: u32 = 0x005F_0280;
    const LOCKPICKING: i32 = 0x1C;
    const AGILITY: i32 = 7;

    /// Exploring screen: the item on the pointer, the map object, the two view slots (cell word, tag, kind;
    /// 5 bytes each). Party block: the party's cell, the play mode (0 exploring, 1 a sub-screen, 2 combat).
    const SCR_HELD: usize = 0x28;
    const SCR_MAP: usize = 0x4E9;
    const SCR_VIEW: usize = 0x1E0;
    const MAP_HEADS: usize = 0x6_2E5C;
    const MAP_RECS: usize = 0x7_2B7C;
    const PARTY_CELL: usize = 0xA37F;
    const PLAY_MODE: usize = 0x4C10;

    type PickFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
    type PlaceFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type GateFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    type Get2 = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
    type UseFn = unsafe extern "thiscall" fn(usize, usize, usize) -> u64;
    type ViewFn = unsafe extern "thiscall" fn(usize, i32) -> u64;

    fn exploring() -> bool {
        let p = party();
        // SAFETY: the party block's play mode.
        p != 0 && matches!(unsafe { *((p + PLAY_MODE) as *const i16) }, 0 | 1)
    }

    pub fn is_key(id: u16) -> bool {
        def(id).is_some_and(|d| d.class == CLASS_KEY)
    }

    /// The lock in front of the party, as PICK LOCK finds it.
    pub fn lock_front(screen: usize) -> Option<Front> {
        let p = party();
        if screen == 0 || p == 0 {
            return None;
        }
        // SAFETY: the map object the screen holds, read inside its fixed tables (cell and indices checked).
        unsafe {
            let map = *((screen + SCR_MAP) as *const usize);
            let cell = usize::from(*((p + PARTY_CELL) as *const u16));
            if map == 0 || cell >= MAP_CELLS {
                return None;
            }
            let head = *((map + MAP_HEADS + cell * 2) as *const i16);
            let rec = |i: i16| {
                let mut r = [0u8; REC_SIZE];
                std::ptr::copy_nonoverlapping(
                    (map + MAP_RECS + i as usize * REC_SIZE) as *const u8,
                    r.as_mut_ptr(),
                    REC_SIZE,
                );
                r
            };
            let slot = |n: usize| {
                let b = (screen + SCR_VIEW + n * 5) as *const u8;
                (*b.add(3), *b.add(2))
            };
            front(head, [slot(0), slot(1)], rec)
        }
    }

    fn pick_lock(screen: usize, ch: usize) {
        // SAFETY: the PICK LOCK handler, as the action dispatcher 0x594370 calls it.
        unsafe { f::<PickFn>(PICK_LOCK)(screen, ch as u32) };
    }

    fn place_took(screen: usize) -> bool {
        // SAFETY: USE's own first step with the item on the pointer.
        unsafe { f::<PlaceFn>(PLACE_EVENTS)(screen, PLACE_ITEM_TAG) & 0xFF != 0 }
    }

    /// The member best at picking locks of those able to (PICK LOCK's capability).
    fn best_picker() -> Option<usize> {
        let mut c = Vec::with_capacity(8);
        for ch in (0..8).filter(|&ch| in_party(ch)) {
            let r = record(ch);
            // SAFETY: the game's gate, skill and attribute routines on a party record.
            unsafe {
                if f::<GateFn>(GATE)(r, CAP_PICK_LOCK) & 0xFF == 0 {
                    continue;
                }
                c.push((
                    ch,
                    pick_value(
                        f::<Get2>(SKILL)(r, LOCKPICKING, 0),
                        f::<Get2>(ATTR)(r, AGILITY, 0),
                    ),
                ));
            }
        }
        best(&c)
    }

    fn held(screen: usize) -> Item {
        // SAFETY: the item on the pointer.
        unsafe { *((screen + SCR_HELD) as *const Item) }
    }

    /// Replaces the use-item call at both USE sites: a key, a lock in front → PICK LOCK with the key on the
    /// pointer, by the character using it; anything else → the game's use.
    pub unsafe extern "thiscall" fn use_site(screen: usize, rec: usize, item: usize) -> u64 {
        let done = guard::call_or(
            ID,
            || {
                let p = party();
                if !ON_USE.load(Ordering::Relaxed) || p == 0 || item == 0 || !exploring() {
                    return false;
                }
                // SAFETY: the item record the game passes.
                let it = unsafe { *(item as *const Item) };
                if !is_key(it.id) || lock_front(screen).is_none_or(|f| f.view == [false; 2]) {
                    return false;
                }
                let ch = rec.wrapping_sub(p) / crate::RECORD_SIZE;
                if ch >= 8 {
                    return false;
                }
                let name = item_name(screen, it.id);
                if item == screen + SCR_HELD {
                    // The place's events already had the held key (USE runs them first).
                    pick_lock(screen, ch);
                } else {
                    let slot = item.wrapping_sub(p + STORE) / 8;
                    if slot >= STORE_SLOTS {
                        return false;
                    }
                    with_held(screen, slot, || {
                        if !place_took(screen) {
                            pick_lock(screen, ch);
                        }
                    });
                }
                grim_runtime::log(&format!("{ID}: USE {name}: tried on the lock in front"));
                true
            },
            || false,
        );
        if done {
            return 0;
        }
        // SAFETY: the original call, as the site made it.
        unsafe {
            std::mem::transmute::<usize, UseFn>(USE_ORIG.load(Ordering::Relaxed))(screen, rec, item)
        }
    }

    /// What a click on view slot `n` becomes. True: done (the game's click is not run, or already was).
    fn click(screen: usize, n: i32, next: impl Fn()) -> bool {
        if !ON_CLICK.load(Ordering::Relaxed) || !exploring() || !(0..2).contains(&n) {
            return false;
        }
        let Some(fr) = lock_front(screen) else {
            return false;
        };
        if !fr.view[n as usize] {
            return false;
        }
        let h = held(screen);
        let key_slot = if h.id != 0 {
            if !is_key(h.id) {
                return false;
            }
            None
        } else {
            match (0..STORE_SLOTS).find(|&s| fr.key != 0 && store_get(s).id == fr.key) {
                Some(s) => Some(s),
                None => return false,
            }
        };
        let Some(who) = best_picker() else {
            return false;
        };
        let id = key_slot.map_or(h.id, |s| store_get(s).id);
        let name = item_name(screen, id);
        match key_slot {
            None => pick_lock(screen, who),
            Some(s) => {
                with_held(screen, s, || pick_lock(screen, who));
                bar(screen);
            }
        }
        let open = lock_front(screen).is_none_or(|f| f.lock != fr.lock);
        grim_runtime::log(&format!(
            "{ID}: click on a lock: {name} ({}) by member {who}: {}",
            if key_slot.is_some() {
                "found in the party's items"
            } else {
                "held"
            },
            if open { "open" } else { "still locked" }
        ));
        if open {
            next();
        }
        true
    }

    /// Detour of 0x59A110 (the click on a thing in the view).
    pub unsafe extern "thiscall" fn view_click(screen: usize, n: i32) -> u64 {
        // SAFETY: the next hook or the original, with the same arguments.
        let next = || unsafe {
            std::mem::transmute::<usize, ViewFn>(VIEW_TRAMP.load(Ordering::Relaxed))(screen, n)
        };
        let done = guard::call_or(
            ID,
            || {
                click(screen, n, || {
                    next();
                })
            },
            || false,
        );
        if done { 0 } else { next() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recs(list: &[(i16, [u8; REC_SIZE])]) -> impl Fn(i16) -> [u8; REC_SIZE] + '_ {
        move |i| {
            list.iter()
                .find(|(j, _)| *j == i)
                .map_or([0; REC_SIZE], |(_, r)| *r)
        }
    }

    fn r(kind: u8, b6: u8, tag: u8, key: i16, next: i16) -> [u8; REC_SIZE] {
        let mut x = [0u8; REC_SIZE];
        x[0] = kind;
        x[LOCK_KEY..LOCK_KEY + 2].copy_from_slice(&key.to_le_bytes());
        x[6] = b6;
        x[7] = tag;
        x[REC_NEXT..REC_NEXT + 2].copy_from_slice(&next.to_le_bytes());
        x
    }

    #[test]
    fn first_follows_kind_and_tag() {
        let l = [
            (5, r(9, 0, 3, 0, 7)),
            (7, r(KIND_LOCK, 0, 0x85, 973, 9)),
            (9, r(4, 5, 2, 0, 0)),
        ];
        assert_eq!(first(5, KIND_LOCK, 0, recs(&l)), 7);
        assert_eq!(first(5, 4, 2, recs(&l)), 9);
        assert_eq!(first(5, 4, 3, recs(&l)), 0);
        assert_eq!(first(5, 9, 0xF0, recs(&l)), 5, "a negative tag means any");
        assert_eq!(first(0, KIND_LOCK, 0, recs(&l)), 0);
    }

    #[test]
    fn front_matches_view_slots() {
        // Lock tag 0x85 & 0x7F = 5; the chest record (kind 4, tag 2) carries 5 at +6.
        let l = [
            (5, r(9, 0, 3, 0, 7)),
            (7, r(KIND_LOCK, 0, 0x85, 973, 9)),
            (9, r(4, 5, 2, 0, 0)),
        ];
        let f = front(5, [(4, 2), (0, 0)], recs(&l)).unwrap();
        assert_eq!(
            f,
            Front {
                lock: 7,
                key: 973,
                view: [true, false]
            }
        );
        let f = front(5, [(9, 3), (4, 2)], recs(&l)).unwrap();
        assert_eq!(f.view, [false, true]);
        assert_eq!(front(9, [(4, 2), (0, 0)], recs(&l)), None);
        let nokey = [(1, r(KIND_LOCK, 0, 1, -1, 0))];
        assert_eq!(front(1, [(0, 0); 2], recs(&nokey)).unwrap().key, 0);
    }

    #[test]
    fn best_picker_rule() {
        assert_eq!(pick_value(10, 15), 13);
        assert_eq!(best(&[(0, 5), (2, 9), (3, 9)]), Some(2));
        assert_eq!(best(&[]), None);
    }
}
