//! **Merging two stacks of charged items lost uses** (`charged_stacks`; community B11: "7 rods of
//! resurrection + 5 gives 2", "fruit 1 + 3 gives 2", Caduceus "two 7-charge ones make one 2-charge one").
//! Notes: docs/re/items.md ("Merging").
//!
//! The merge routine 0x53F7D0 (thiscall: the item merged into, the other item, out word; `ret 8`; every merge
//! goes through it: the item bar 0x599860, the workshop's MERGE 0x61D240, and 0x53FE70, which adds an item to an
//! item list (called from 0x4FCF30, the attack routine 0x5CF0F0, the new-game routine 0x5DBDC0 and shop stock
//! 0x5E26B0; which lists those are [?]): it merges into the first entry of the same id and puts what is left in a free entry. The party's
//! TAKE (0x5F5770, 0x5F5830) never merges)
//! adds charges (+2) when the definition word +0x20 has bit 15, else quantities (+3) when word +0 has bit 9.
//! Items with bits 6 and 9 that are not ammunition (the Caduceus of Life, Elysium Berries, rations, cookies,
//! Baldercake, Bone Biscuits, Hot Chili Sardines) are a stack of items that each hold charges: using one takes a
//! charge (0x53F590), and at 0 charges the stack loses one and the next gets a fresh count, random between the
//! definition's +0x65 and +0x66. Only the top item's charges are stored, so a stack (c, q) holds c uses plus q - 1
//! fresh items. Merging two such stacks:
//! - bit 9 only (Caduceus, berries, cookies ...): adds the quantities and drops the merged stack's own charges
//!   (7 + 5 charges: two staves shown as "2", the second worth a fresh roll, not its 5; berries with 3 + 1: 2);
//! - bit 15 too (Iron Rations, Baldercake): adds the charges and drops the merged stack's quantity (rations 1/10
//!   from treasure merged into 1/7: 2 charges and 7 rations, 9 uses lost).
//!
//! The fix replaces the merge for those items and keeps every use ([`merge`]): with a fixed refill k (+0x65 =
//! +0x66: rations, berries, cookies, biscuits) the uses c1 + c2 + (q1 + q2 - 2)·k are written back as a full
//! stack (berries 3/1 + 1/1 → 4 berries); with a random refill (Caduceus 7..27, Baldercake 3..6) the two top
//! charges are added on the one top item and the fresh items kept (7 + 5 → one staff of 12). The 254 caps stay:
//! what doesn't fit stays in the other item. Everything else (ammunition, charge-only items like wands, items of
//! another id) merges as the game has it. A full stack that takes nothing answers "not merged", as the game's
//! own merge does (the bar then swaps the two items).

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
use std::sync::atomic::AtomicUsize;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicBool, Ordering};

/// The merge routine (thiscall: item merged into, other item, out word; returns AL = merged). Its prologue
/// `push ebp; mov ebp, esp; push -1`.
const MERGE: u32 = 0x0053_F7D0;
const MERGE_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Clears an item record (thiscall on the record), as the merge does with an emptied one.
const CLEAR_ITEM: u32 = 0x0040_6082;

static MERGE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CLEAR_VA: AtomicUsize = AtomicUsize::new(0);
/// The game object (party, the store at +0x48F0): `more_stacks` merges only into the party's store slots.
static GAME_VA: AtomicUsize = AtomicUsize::new(0);
/// `charged_stacks` is on (the hook may be in place for `more_stacks` alone).
static CHARGED_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "x86")]
static LOGGED: AtomicBool = AtomicBool::new(false);
#[cfg(target_arch = "x86")]
static PLAIN_LOGGED: AtomicBool = AtomicBool::new(false);

/// Most a charges or quantity byte holds after a merge (the game's cap).
pub const CAP: u32 = 254;

/// Definition word +0 bits: 6 = used up at 0 charges (fresh count for the next), 9 = stacks by quantity.
const DEF_USED_UP: u16 = 1 << 6;

/// A stack of charged items: the top item's charges and the number of items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub charges: u8,
    pub quantity: u8,
}

/// How the next item of a stack gets its charges: a fixed count, or a random one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refill {
    Fixed(u8),
    Random,
}

/// Whether item definition (word +0, class byte +6, attack mask +0x2D) is a stack of charged items whose merge
/// [`merge`] replaces: bits 6 and 9, not ammunition (`ammo_stacks`' test: class 4 or missile mask bit 5).
pub fn is_charged_stack(w0: u16, class: u8, attacks: u8) -> bool {
    w0 & super::DEF_STACK_QTY != 0
        && w0 & DEF_USED_UP != 0
        && class != super::CLASS_AMMO
        && attacks & super::ATTACK_MISSILE == 0
}

/// A full stack holding `uses` uses with refill `k` (1 ≤ charges ≤ k), capped at [`CAP`] items: (stack, uses
/// left over).
fn fill(uses: u32, k: u32) -> (Stack, u32) {
    let c = (uses - 1) % k + 1;
    let q = (uses - c) / k + 1;
    if q <= CAP {
        return (
            Stack {
                charges: c as u8,
                quantity: q as u8,
            },
            0,
        );
    }
    let full = Stack {
        charges: k as u8,
        quantity: CAP as u8,
    };
    (full, uses - CAP * k)
}

/// `other` merged into `into`: (the item merged into, what stays in the other item, `None` = nothing), or `None`
/// to leave the merge to the game (an empty stack, a quantity of 0, a refill above the cap, or for a random
/// refill more than [`CAP`] items together).
pub fn merge(into: Stack, other: Stack, refill: Refill) -> Option<(Stack, Option<Stack>)> {
    if into.quantity == 0 || other.quantity == 0 {
        return None;
    }
    let (c1, c2) = (into.charges as u32, other.charges as u32);
    let hidden = into.quantity as u32 + other.quantity as u32 - 2;
    match refill {
        Refill::Fixed(k) => {
            let k = k as u32;
            if k == 0 || k > CAP {
                return None;
            }
            let uses = c1 + c2 + hidden * k;
            if uses == 0 {
                return None;
            }
            let (to, rest) = fill(uses, k);
            if rest == 0 {
                return Some((to, None));
            }
            // More than two full stacks only with charges above the refill (odd data): the game's merge.
            let (stays, over) = fill(rest, k);
            (over == 0).then_some((to, Some(stays)))
        }
        Refill::Random => {
            let top = c1 + c2;
            if top == 0 || hidden + 1 > CAP {
                return None;
            }
            let c = top.min(CAP);
            let to = Stack {
                charges: c as u8,
                quantity: (hidden + 1) as u8,
            };
            let rest = (top > c).then(|| Stack {
                charges: (top - c) as u8,
                quantity: 1,
            });
            Some((to, rest))
        }
    }
}

/// Whether `charged_stacks` is on this run (the hook on 0x53F7D0 is in place): merges of charged stacks keep
/// every use. The character screen's AUTO-STACK leaves those stacks alone when it is off.
pub fn active() -> bool {
    CHARGED_ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the `charged_stacks` merge takes `other` (charges, quantity) into `into` itself for an item whose
/// refill is `lo..=hi` (definition +0x65..+0x66): false where [`merge`] leaves it to the game's merge, which loses
/// uses (a quantity of 0, a refill above the cap, more than [`CAP`] items, charges above a fixed refill).
pub fn keeps_uses(into: (u8, u8), other: (u8, u8), lo: u8, hi: u8) -> bool {
    let s = |(charges, quantity)| Stack { charges, quantity };
    let refill = if lo == hi {
        Refill::Fixed(lo)
    } else {
        Refill::Random
    };
    merge(s(into), s(other), refill).is_some()
}

/// Whether a [`merge`] result leaves both items as they were (the item merged into is already full).
pub fn unchanged(into: Stack, other: Stack, r: (Stack, Option<Stack>)) -> bool {
    r == (into, Some(other))
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// A party item record (8 bytes).
    #[repr(C)]
    pub struct Item {
        pub id: u16,
        pub charges: u8,
        pub quantity: u8,
        pub flags: u32,
    }

    type MergeFn = unsafe extern "thiscall" fn(*mut Item, *mut Item, *mut u32) -> u32;
    type ClearFn = unsafe extern "thiscall" fn(*mut Item);

    /// Whether `p` is one of the party's 100 store records.
    fn in_store(p: *const Item) -> bool {
        let g = GAME_VA.load(Ordering::Relaxed);
        if g == 0 {
            return false;
        }
        // SAFETY: the game object pointer's global.
        let game = unsafe { *(g as *const usize) };
        let store = game + 0x48F0;
        game != 0
            && (store..store + 100 * 8).contains(&(p as usize))
            && (p as usize - store).is_multiple_of(8)
    }

    /// `more_stacks`: same-id copies of a plain item add their quantities; `None` = not ours.
    unsafe fn plain(into: *mut Item, other: *mut Item, out: *mut u32) -> Option<u32> {
        if into.is_null() || other.is_null() || out.is_null() || !in_store(into) {
            return None;
        }
        // SAFETY: the two item records the game passes.
        let (a, b) = unsafe { (&mut *into, &mut *other) };
        if a.id == 0 || a.id != b.id || !crate::plain::is_plain(a.id) {
            return None;
        }
        if !crate::plain::flags_compatible(a.flags, b.flags) {
            return None;
        }
        let (to, rest) = crate::plain::merge((a.charges, a.quantity), (b.charges, b.quantity))?;
        let before = (a.quantity, b.quantity);
        a.quantity = to;
        if rest == 0 {
            let clear: ClearFn = unsafe { std::mem::transmute(CLEAR_VA.load(Ordering::Relaxed)) };
            // SAFETY: the game's own clear of an item record, as its merge calls it.
            unsafe { clear(other) };
        } else {
            b.quantity = rest;
        }
        // SAFETY: the caller's out word; 1 = quantities added.
        unsafe { *out = 1 };
        if !PLAIN_LOGGED.swap(true, Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "{}: first more_stacks merge this run: item {} {} + {} -> {}{}",
                super::super::ID,
                a.id,
                before.0,
                before.1,
                to,
                if rest > 0 {
                    format!(", {rest} stays")
                } else {
                    String::new()
                }
            ));
        }
        Some(1)
    }

    /// The merge for charged stacks; `None` = the game's own merge.
    unsafe fn charged(into: *mut Item, other: *mut Item, out: *mut u32) -> Option<u32> {
        if into.is_null() || other.is_null() || out.is_null() || !active() {
            return None;
        }
        // SAFETY: the two item records the game passes.
        let (a, b) = unsafe { (&mut *into, &mut *other) };
        if a.id == 0 || a.id != b.id {
            return None;
        }
        let def = super::super::item_def(a.id);
        if def.is_null() {
            return None;
        }
        // SAFETY: a 0x72-byte definition record.
        let (w0, class, attacks, lo, hi) = unsafe {
            (
                (def as *const u16).read_unaligned(),
                *def.add(super::super::DEF_CLASS),
                *def.add(super::super::DEF_ATTACKS),
                *def.add(0x65),
                *def.add(0x66),
            )
        };
        if !is_charged_stack(w0, class, attacks) {
            return None;
        }
        let refill = if lo == hi {
            Refill::Fixed(lo)
        } else {
            Refill::Random
        };
        let s = |i: &Item| Stack {
            charges: i.charges,
            quantity: i.quantity,
        };
        let (before_a, before_b) = (s(a), s(b));
        let (to, rest) = merge(before_a, before_b, refill)?;
        if unchanged(before_a, before_b, (to, rest)) {
            // A full stack takes nothing: "not merged", as the game answers for a full stack (the bar then
            // swaps the two).
            // SAFETY: the caller's out word.
            unsafe { *out = 0 };
            return Some(0);
        }
        a.charges = to.charges;
        a.quantity = to.quantity;
        match rest {
            Some(r) => {
                b.charges = r.charges;
                b.quantity = r.quantity;
            }
            None => {
                let clear: ClearFn =
                    unsafe { std::mem::transmute(CLEAR_VA.load(Ordering::Relaxed)) };
                // SAFETY: the game's own clear of an item record, as its merge calls it.
                unsafe { clear(other) };
            }
        }
        // 2 = "charges merged" (the game's sound and line for a charge merge), 1 = quantities.
        let kind = if to.quantity == 1 { 2 } else { 1 };
        // SAFETY: the caller's out word.
        unsafe { *out = kind };
        if !LOGGED.swap(true, Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "{}: first charged-stack merge this run: item {} {}/{} + {}/{} (charges/quantity) -> {}/{}{}",
                super::super::ID,
                a.id,
                before_a.charges,
                before_a.quantity,
                before_b.charges,
                before_b.quantity,
                to.charges,
                to.quantity,
                rest.map(|r| format!(", {}/{} stays", r.charges, r.quantity))
                    .unwrap_or_default()
            ));
        }
        Some(1)
    }

    pub unsafe extern "thiscall" fn merge_detour(
        into: *mut Item,
        other: *mut Item,
        out: *mut u32,
    ) -> u32 {
        let orig: MergeFn = unsafe { std::mem::transmute(MERGE_TRAMP.load(Ordering::Relaxed)) };
        // SAFETY: the game's arguments, passed on unchanged.
        let mine = guard::call_or(
            super::super::ID,
            || unsafe { plain(into, other, out).or_else(|| charged(into, other, out)) },
            || None,
        );
        match mine {
            Some(r) => r,
            None => unsafe { orig(into, other, out) },
        }
    }
}

/// Puts the hook on the game's merge for `charged_stacks` and/or `more_stacks`.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx, charged: bool, more: bool) -> Result<(), String> {
    if !charged && !more {
        return Ok(());
    }
    super::RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    CLEAR_VA.store(ctx.va(CLEAR_ITEM), Ordering::Relaxed);
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    // SAFETY: the detour has the merge's thiscall signature; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            MERGE,
            &MERGE_PROLOGUE,
            detours::merge_detour as *const () as usize,
        )?
    };
    MERGE_TRAMP.store(t, Ordering::Relaxed);
    if charged {
        CHARGED_ON.store(true, Ordering::Relaxed);
        ctx.log("merging stacks of charged items (Caduceus, berries, rations) keeps every use");
    }
    if more {
        crate::plain::enable();
        ctx.log("more_stacks: scrolls, spellbooks, keys, powders, treasure and the like stack too");
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx, _: bool, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(charges: u8, quantity: u8) -> Stack {
        Stack { charges, quantity }
    }

    /// Uses of a stack with a fixed refill k.
    fn uses(s: Stack, k: u32) -> u32 {
        s.charges as u32 + (s.quantity as u32 - 1) * k
    }

    /// Fixed refill: total uses are kept, every result is a well-formed stack.
    fn check_fixed(a: Stack, b: Stack, k: u8) -> (Stack, Option<Stack>) {
        let r = merge(a, b, Refill::Fixed(k)).unwrap();
        let kk = k as u32;
        let after = uses(r.0, kk) + r.1.map_or(0, |s| uses(s, kk));
        assert_eq!(after, uses(a, kk) + uses(b, kk), "{a:?} + {b:?} k {k}");
        for s in [Some(r.0), r.1].into_iter().flatten() {
            assert!(s.charges >= 1 && s.charges as u32 <= kk && s.quantity >= 1);
        }
        r
    }

    #[test]
    fn reported_cases() {
        // Berries (1..1) with 3 charges (a map or treasure leftover) + 1: four berries, shown "4".
        assert_eq!(check_fixed(st(1, 1), st(3, 1), 1), (st(1, 4), None));
        // Iron Rations from treasure (1/10) merged into 1/7: 17 rations, not 7 with 2 charges.
        assert_eq!(check_fixed(st(1, 7), st(1, 10), 1), (st(1, 17), None));
        // Caduceus of Life (7..27): 7 + 5 → one staff of 12.
        assert_eq!(
            merge(st(7, 1), st(5, 1), Refill::Random),
            Some((st(12, 1), None))
        );
        // Two 7-charge ones: 14, not one of 2.
        assert_eq!(
            merge(st(7, 1), st(7, 1), Refill::Random),
            Some((st(14, 1), None))
        );
    }

    #[test]
    fn fixed_refill_keeps_uses() {
        for k in [1u8, 3, 6] {
            for c1 in 0..=k + 2 {
                for c2 in 0..=k + 2 {
                    for (q1, q2) in [(1, 1), (2, 5), (200, 100), (254, 254), (1, 254)] {
                        let (a, b) = (st(c1, q1 as u8), st(c2, q2 as u8));
                        if c1 as u32 + c2 as u32 + (q1 + q2 - 2) * k as u32 == 0 {
                            assert_eq!(merge(a, b, Refill::Fixed(k)), None);
                        } else if merge(a, b, Refill::Fixed(k)).is_some() {
                            check_fixed(a, b, k);
                        } else {
                            // Only when even two full stacks can't hold the uses.
                            assert!(uses(a, k as u32) + uses(b, k as u32) > 2 * CAP * k as u32);
                        }
                    }
                }
            }
        }
        // Bone Biscuit (3..3): 2/5 split into 2/3 and 3/2 merges back to 2/5.
        assert_eq!(check_fixed(st(2, 3), st(3, 2), 3), (st(2, 5), None));
        // The quantity cap: what doesn't fit stays in the other item.
        assert_eq!(
            check_fixed(st(1, 200), st(1, 100), 1),
            (st(1, 254), Some(st(1, 46)))
        );
    }

    #[test]
    fn random_refill() {
        // Fresh items kept, the two tops added: 10/3 + 5/2 → 15 on top, 3 fresh below.
        assert_eq!(
            merge(st(10, 3), st(5, 2), Refill::Random),
            Some((st(15, 4), None))
        );
        // The charges cap: the rest stays in the other item (uses kept: 254 + 46 = 200 + 100).
        assert_eq!(
            merge(st(200, 2), st(100, 1), Refill::Random),
            Some((st(254, 2), Some(st(46, 1))))
        );
        // More than 254 items together: the game's merge.
        assert_eq!(merge(st(10, 200), st(5, 100), Refill::Random), None);
        assert_eq!(merge(st(0, 1), st(0, 1), Refill::Random), None);
    }

    #[test]
    fn full_stack_takes_nothing() {
        // Dropping the 46 left over back onto the full 254: nothing moves, reported as not merged.
        let (a, b) = (st(254, 1), st(46, 1));
        assert!(unchanged(a, b, merge(a, b, Refill::Random).unwrap()));
        let (a, b) = (st(1, 254), st(1, 46));
        assert!(unchanged(a, b, merge(a, b, Refill::Fixed(1)).unwrap()));
        // Room left: something moves.
        let (a, b) = (st(200, 1), st(100, 1));
        assert!(!unchanged(a, b, merge(a, b, Refill::Random).unwrap()));
    }

    #[test]
    fn degenerate() {
        assert_eq!(merge(st(1, 0), st(1, 1), Refill::Fixed(1)), None);
        assert_eq!(merge(st(0, 1), st(0, 1), Refill::Fixed(1)), None);
        assert_eq!(merge(st(1, 1), st(1, 1), Refill::Fixed(0)), None);
        assert_eq!(merge(st(1, 1), st(1, 1), Refill::Fixed(255)), None);
    }

    #[test]
    fn which_items() {
        // Caduceus of Life 0x660 class 5, berries / rations 0x260 class 0.
        assert!(is_charged_stack(0x0660, 5, 0));
        assert!(is_charged_stack(0x0260, 0, 0));
        // Arrows, stone bullets (class 4), power cells (mask bit 5): ammunition, the game's merge.
        assert!(!is_charged_stack(0x32f0, 4, 0x20));
        assert!(!is_charged_stack(0x0660, 4, 0));
        assert!(!is_charged_stack(0x2262, 5, 0x20));
        // Bit 9 without bit 6, or charge-only items.
        assert!(!is_charged_stack(0x0220, 0, 0));
        assert!(!is_charged_stack(0x0060, 0, 0));
    }
}
