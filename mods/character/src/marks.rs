//! Junk and lock marks (PLAN 2.97, 2.98) and SELL JUNK. Notes: docs/re/item-marks.md.
//!
//! A mark is a bit of the item copy's flags dword, which the game never reads or writes in the party's slots,
//! worn records or on the pointer: bit 26 junk, bit 27 lock (bits 26..31 are the container kind only inside
//! the container list). So a mark goes wherever the record goes (save and load, equip, moves, splits) and is
//! lost only in a bag (the bag's kind overwrites it) or a game merge into an unmarked stack.
//!
//! - JUNK: refused on a critical item (copy bit 24, or a type in the critical set) and on a locked item.
//! - LOCK: takes a junk mark off (a lock means keep). SORT keeps a locked item in its cell, AUTO-STACK, SELL JUNK
//!   and DROP (the floor drop 0x599E90, every route to it) leave it alone.
//! - SELL JUNK: the meeting's SELL (0x591240) asks first when junk is there; ALL JUNK runs the game's own SELL
//!   once per junk item, with the bar picker (call at 0x5E138C) answered with that slot and the offer (call at
//!   0x5E193F) accepted; the script gate, the refusals, the price and the payment stay the game's. Junk on the
//!   inventory pages (2.94) is sold too: each item comes to page 1 first, and goes back to its page place when
//!   the shop won't take it.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

/// Copy flags bit 26: junk (PLAN 2.97).
pub const JUNK: u32 = 1 << 26;
/// Copy flags bit 27: locked (PLAN 2.98).
pub const LOCK: u32 = 1 << 27;
/// Copy flags bit 24: critical.
const CRITICAL: u32 = 1 << 24;

/// The two marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Junk,
    Lock,
}

/// The mark buttons of the Equipment tab, in their order, with their keys.
pub const MARKS: [(Mark, &str, u32); 2] = [(Mark::Junk, "JUNK", 0x4A), (Mark::Lock, "LOCK", 0x4C)];

pub fn is_junk(flags: u32) -> bool {
    flags & JUNK != 0
}

pub fn is_locked(flags: u32) -> bool {
    flags & LOCK != 0
}

/// Toggles `mark` on an item with copy flags `flags` (`critical_type`: its type is in the party's critical set).
/// Ok: the new flags and the line to show; Err: the refusal.
pub fn toggle(
    flags: u32,
    mark: Mark,
    critical_type: bool,
    name: &str,
) -> Result<(u32, String), String> {
    match mark {
        Mark::Junk if is_junk(flags) => Ok((flags & !JUNK, format!("{name}: no longer junk."))),
        Mark::Junk if is_locked(flags) => Err(format!("{name} is locked: unlock it first.")),
        Mark::Junk if flags & CRITICAL != 0 || critical_type => {
            Err(format!("{name} is a critical item: it can't be junk."))
        }
        Mark::Junk => Ok((flags | JUNK, format!("{name} marked as junk."))),
        Mark::Lock if is_locked(flags) => Ok((flags & !LOCK, format!("{name} unlocked."))),
        Mark::Lock if is_junk(flags) => Ok((
            (flags | LOCK) & !JUNK,
            format!("{name} locked (no longer junk)."),
        )),
        Mark::Lock => Ok((flags | LOCK, format!("{name} locked."))),
    }
}

/// The slots SELL JUNK offers to the shop: junk, not locked, and `sellable` (what the game's sell would not
/// refuse before its price: no critical type, no container, a value above 0). Also the count of junk items
/// left out because the shop won't take them.
pub fn junk_slots(
    slots: usize,
    flags: impl Fn(usize) -> Option<u32>,
    sellable: impl Fn(usize) -> bool,
) -> (Vec<usize>, usize) {
    let mut out = Vec::new();
    let mut kept = 0;
    for s in 0..slots {
        let Some(f) = flags(s) else { continue };
        if !is_junk(f) || is_locked(f) {
            continue;
        }
        if sellable(s) {
            out.push(s);
        } else {
            kept += 1;
        }
    }
    (out, kept)
}

/// The message after SELL JUNK: the total, then what the shop wouldn't take (a line each, as the message box is
/// about 31 letters wide).
pub fn sold_lines(sold: usize, gold: i64, kept: usize) -> Vec<String> {
    let items = |n: usize| if n == 1 { "ITEM" } else { "ITEMS" };
    let mut v = vec![if sold == 0 {
        "NO JUNK SOLD.".to_string()
    } else {
        format!("SOLD {sold} JUNK {}: {gold} GOLD.", items(sold))
    }];
    if kept > 0 {
        v.push(format!("{kept} KEPT: NOT FOR SALE HERE."));
    }
    v
}

#[cfg(target_arch = "x86")]
pub use imp::{install, pick, say};

#[cfg(target_arch = "x86")]
mod imp {
    use super::*;
    use grim_runtime::{ModCtx, guard};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    const ID: &str = "character";

    /// The meeting's SELL action (thiscall: exploring screen, party index; `ret 4`): in play mode 3, unless the
    /// NPC script's event 3 takes it, the sell routine 0x5E1300 for that member.
    const SELL_ACTION: u32 = 0x0059_1240;
    /// `push ebp; mov ebp, esp; sub esp, 8`
    const SELL_ACTION_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
    /// In 0x5E1300: `call 0x4024C3` (the bar picker 0x56C7C0; thiscall: screen, 0, -1; `ret 8`; the slot or -1).
    const PICK_CALL: u32 = 0x005E_138C;
    const PICK_CALL_OLD: [u8; 5] = [0xE8, 0x32, 0x11, 0xE2, 0xFF];
    const PICKER: u32 = 0x0040_24C3;
    /// In 0x5E1300: `call 0x406D34` (the offer box 0x571430; thiscall: screen, three GStrings; `ret 0xC`; AL = 1
    /// accept).
    const OFFER_CALL: u32 = 0x005E_193F;
    const OFFER_CALL_OLD: [u8; 5] = [0xE8, 0xF0, 0x53, 0xE2, 0xFF];
    const OFFER: u32 = 0x0040_6D34;
    /// The floor drop (thiscall: screen; plain `ret`): the held item (screen +0x28) to the floor, or the top
    /// floor item picked up when nothing is held.
    const FLOOR_DROP: u32 = 0x0059_9E90;
    /// `push ebp; mov ebp, esp; push -1`
    const FLOOR_DROP_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
    const SCR_HELD: usize = 0x28;

    const PARTY_PTR: u32 = grim_runtime::addr::PARTY_PTR;
    const PLAY_MODE: usize = 0x4C10;
    const MEETING: i16 = 3;
    const GOLD: usize = 0xA389;
    const STORE: usize = 0x48F0;
    const SLOTS: usize = 100;
    const CRIT_SET: usize = 0x8BE2;

    /// Sound (cdecl: id, 1): 0x41 the refusal.
    const SOUND: u32 = 0x0040_2FEA;
    const SOUND_NO: u32 = 0x41;
    /// The exploring screen's message box (screen +0x4FD): clear, clear, show (box, text, 0x15, 1, 1, 0xC).
    const SCR_BOX: usize = 0x4FD;
    const BOX_CLEAR1: u32 = 0x0061_0C90;
    const BOX_CLEAR2: u32 = 0x0061_13B0;
    const BOX_SHOW: u32 = 0x0061_18B0;

    /// Pick box (Pickbox.cpp, as escape-back and party-orders use it): operator new; build (box, parent, title,
    /// flags, x, y, w, h); add (box, GString label, id, 1, -1); layout; run (the picked id, -1 on Escape);
    /// close; delete (box, 1). Parent: screen +0x170.
    const NEW: u32 = 0x0062_B491;
    const PICK_SIZE: usize = 0x65;
    const PICK_BUILD: u32 = 0x0055_8FE0;
    const PICK_ADD: u32 = 0x0055_91F0;
    const PICK_LAYOUT: u32 = 0x0055_9360;
    const PICK_RUN: u32 = 0x0055_9EE0;
    const PICK_CLOSE: u32 = 0x0055_9E10;
    const PICK_DELETE: u32 = 0x004F_0510;
    const SCREEN_PARENT: usize = 0x170;
    /// GString: construct, set from a C string, destroy (thiscall).
    const GS_NEW: u32 = 0x004F_A340;
    const GS_SET: u32 = 0x004F_A4E0;
    const GS_DROP: u32 = 0x0041_2A40;

    const ANS_JUNK: i32 = 1;
    const ANS_ONE: i32 = 2;

    type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    type ThisRetFn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    type ArgFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type NewFn = unsafe extern "C" fn(usize) -> *mut u8;
    type BuildFn = unsafe extern "thiscall" fn(
        *mut u8,
        *mut u8,
        *const u8,
        u32,
        u32,
        u32,
        u32,
        u32,
    ) -> *mut u8;
    type AddFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, i32, u32, i32);
    type SetFn = unsafe extern "thiscall" fn(*mut u8, *const u8);
    type SellFn = unsafe extern "thiscall" fn(usize, u32);
    type PickFn = unsafe extern "thiscall" fn(usize, u32, i32) -> i32;
    type OfferFn = unsafe extern "thiscall" fn(usize, usize, usize, usize) -> u32;
    type DropFn = unsafe extern "thiscall" fn(usize);
    type SoundFn = unsafe extern "C" fn(u32, u32);
    type BoxShowFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32);

    static SELL_TRAMP: AtomicUsize = AtomicUsize::new(0);
    static DROP_TRAMP: AtomicUsize = AtomicUsize::new(0);
    /// The slot the next picker call in the sell routine answers with (usize::MAX: none, the game's picker).
    static FORCE: AtomicUsize = AtomicUsize::new(usize::MAX);
    /// The sell routine reached its picker (the script gate let it through).
    static REACHED: AtomicBool = AtomicBool::new(false);
    /// SELL JUNK is running: the offer is accepted unseen.
    static SELLING: AtomicBool = AtomicBool::new(false);

    fn f<T: Copy>(addr: u32) -> T {
        let va = grim_runtime::va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&va) }
    }

    fn read<T: Copy>(addr: usize) -> T {
        // SAFETY: callers pass live game addresses.
        unsafe { (addr as *const T).read_unaligned() }
    }

    fn party() -> usize {
        read(grim_runtime::va(PARTY_PTR))
    }

    fn slot_flags(s: usize) -> Option<u32> {
        let at = party() + STORE + 8 * s;
        (read::<u16>(at) != 0).then(|| read::<u32>(at + 4))
    }

    fn type_bit(set: usize, id: u16) -> bool {
        read::<u8>(party() + set + usize::from(id / 8)) >> (id % 8) & 1 != 0
    }

    /// The type of `id` is in the party's critical set (what the sell routine refuses, 0x5F5BD0).
    pub fn critical_type(id: u16) -> bool {
        party() != 0 && type_bit(CRIT_SET, id)
    }

    /// What the sell routine refuses before its price: a critical type, a container (+9), a value of 0 (+0x1E).
    fn sellable(s: usize) -> bool {
        let at = party() + STORE + 8 * s;
        let id = read::<u16>(at);
        let Some(d) = grim_mod_quick_equip::api::definition_bytes(id) else {
            return false;
        };
        let b = |o: usize| d.get(o).copied().unwrap_or(0);
        !critical_type(id) && b(9) == 0 && u16::from_le_bytes([b(0x1E), b(0x1F)]) > 0
    }

    /// Shows `lines` in the exploring screen's message box, one under the other (kept alive as C strings).
    pub fn say(screen: usize, lines: &[&str]) {
        static TEXT: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());
        let Ok(mut t) = TEXT.lock() else { return };
        *t = lines
            .iter()
            .map(|l| l.bytes().filter(|&b| b != 0).chain([0]).collect())
            .collect();
        // SAFETY: the screen's message box and the game's calls, as fix's `say` makes them.
        unsafe {
            let bx = read::<usize>(screen + SCR_BOX);
            if bx == 0 {
                return;
            }
            f::<DropFn>(BOX_CLEAR1)(bx);
            f::<DropFn>(BOX_CLEAR2)(bx);
            for l in t.iter() {
                f::<BoxShowFn>(BOX_SHOW)(bx, l.as_ptr() as usize, 0x15, 1, 1, 0xC);
            }
        }
    }

    /// A game GString on our stack.
    struct GStr([u32; 8]);

    impl GStr {
        fn of(s: &std::ffi::CStr) -> GStr {
            let mut g = GStr([0; 8]);
            // SAFETY: GString's constructor on our buffer (it uses 0x10 bytes), then its setter.
            unsafe {
                f::<ThisFn>(GS_NEW)(g.ptr());
                f::<SetFn>(GS_SET)(g.ptr(), s.as_ptr() as *const u8);
            }
            g
        }
        fn ptr(&mut self) -> *mut u8 {
            self.0.as_mut_ptr() as *mut u8
        }
    }

    impl Drop for GStr {
        fn drop(&mut self) {
            // SAFETY: GString's destructor (frees its buffer).
            unsafe { f::<ThisFn>(GS_DROP)(self.ptr()) };
        }
    }

    /// A question in the game's pick box (as 0x595990 builds ENDGAME's): `title`, then one entry per (label,
    /// id); the box adds its own CANCEL (flags 3), which answers -1 like Escape. The picked id; None if the box
    /// can't be made.
    pub fn pick(screen: usize, title: &str, entries: &[(&str, i32)]) -> Option<i32> {
        let title = std::ffi::CString::new(title).ok()?;
        let mut labels = Vec::new();
        for (l, _) in entries {
            labels.push(GStr::of(&std::ffi::CString::new(*l).ok()?));
        }
        // SAFETY: the game's own pick box sequence on a box from its own allocator, parented as 0x595990 does
        // (screen +0x170); the box copies the title and labels.
        unsafe {
            let parent = read::<usize>(screen + SCREEN_PARENT) as *mut u8;
            let pb = f::<NewFn>(NEW)(PICK_SIZE);
            if pb.is_null() {
                return None;
            }
            f::<BuildFn>(PICK_BUILD)(pb, parent, title.as_ptr() as *const u8, 3, 0, 0, 0, 0);
            for (g, (_, id)) in labels.iter_mut().zip(entries) {
                f::<AddFn>(PICK_ADD)(pb, g.ptr(), *id, 1, -1);
            }
            f::<ThisFn>(PICK_LAYOUT)(pb);
            let r = f::<ThisRetFn>(PICK_RUN)(pb);
            f::<ThisFn>(PICK_CLOSE)(pb);
            f::<ArgFn>(PICK_DELETE)(pb, 1);
            Some(r)
        }
    }

    /// The question before SELL: all junk, or one item (the game's SELL), or the box's CANCEL.
    fn ask(screen: usize, n: usize) -> Option<i32> {
        let all = format!(
            "SELL ALL JUNK ({n} {})",
            if n == 1 { "ITEM" } else { "ITEMS" }
        );
        pick(
            screen,
            "SELL",
            &[(all.as_str(), ANS_JUNK), ("SELL ONE ITEM", ANS_ONE)],
        )
    }

    fn game_sell(screen: usize, idx: u32) {
        // SAFETY: the next hook or the game's SELL action, same arguments.
        unsafe {
            std::mem::transmute::<usize, SellFn>(SELL_TRAMP.load(Ordering::Relaxed))(screen, idx)
        }
    }

    /// One slot through the game's SELL: Some(true) sold, Some(false) kept, None: the game's SELL didn't run.
    fn sell_one(screen: usize, idx: u32, s: usize) -> Option<bool> {
        let id = read::<u16>(party() + STORE + 8 * s);
        FORCE.store(s, Ordering::Relaxed);
        REACHED.store(false, Ordering::Relaxed);
        SELLING.store(true, Ordering::Relaxed);
        game_sell(screen, idx);
        SELLING.store(false, Ordering::Relaxed);
        FORCE.store(usize::MAX, Ordering::Relaxed);
        if !REACHED.load(Ordering::Relaxed) {
            // The NPC's script took SELL (or the meeting ended): the rest stays.
            grim_runtime::log(&format!(
                "{ID}: SELL JUNK stopped: the game's SELL didn't run"
            ));
            return None;
        }
        Some(read::<u16>(party() + STORE + 8 * s) != id)
    }

    /// The junk on the inventory pages (2.94): not locked.
    fn page_junk() -> usize {
        if !crate::pages::ON.load(Ordering::Relaxed) {
            return 0;
        }
        crate::pages::items()
            .iter()
            .filter(|r| is_junk(r.flags) && !is_locked(r.flags))
            .count()
    }

    /// SELL JUNK: each slot through the game's SELL, then the junk on the inventory pages (each brought to page 1
    /// first, sent back to its place when the shop won't take it); one line at the end.
    fn sell_junk(screen: usize, idx: u32, slots: &[usize], mut kept: usize) {
        let gold = || i64::from(read::<i32>(party() + GOLD));
        let before = gold();
        let mut sold = 0;
        let mut stopped = false;
        for &s in slots {
            let Some(fl) = slot_flags(s) else { continue };
            if !is_junk(fl) || is_locked(fl) {
                continue;
            }
            match sell_one(screen, idx, s) {
                Some(true) => sold += 1,
                Some(false) => kept += 1,
                None => {
                    stopped = true;
                    break;
                }
            }
        }
        let mut pos = 0;
        while !stopped && page_junk() > 0 {
            let v = crate::pages::items();
            let Some(r) = v.get(pos) else { break };
            if !is_junk(r.flags) || is_locked(r.flags) {
                pos += 1;
                continue;
            }
            let Ok(s) = crate::pages::bring(pos, None) else {
                break;
            };
            if !sellable(s) {
                kept += 1;
                let _ = crate::pages::send(s, Some(pos));
                pos += 1;
                continue;
            }
            match sell_one(screen, idx, s) {
                Some(true) => sold += 1,
                Some(false) => {
                    kept += 1;
                    let _ = crate::pages::send(s, Some(pos));
                    pos += 1;
                }
                None => {
                    let _ = crate::pages::send(s, Some(pos));
                    stopped = true;
                }
            }
        }
        let g = gold() - before;
        let lines = sold_lines(sold, g, kept);
        grim_runtime::log(&format!("{ID}: SELL JUNK: {}", lines.join(" ")));
        say(
            screen,
            &lines.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }

    unsafe extern "thiscall" fn sell_detour(screen: usize, idx: u32) {
        let asked = guard::call_or(
            ID,
            || {
                let p = party();
                if screen == 0 || p == 0 || read::<i16>(p + PLAY_MODE) != MEETING || idx >= 8 {
                    return None;
                }
                let (slots, kept) = junk_slots(SLOTS, slot_flags, sellable);
                let on_pages = page_junk();
                if slots.is_empty() && on_pages == 0 {
                    return None;
                }
                Some((ask(screen, slots.len() + on_pages)?, slots, kept))
            },
            || None,
        );
        match asked {
            None => game_sell(screen, idx),
            Some((ANS_JUNK, slots, kept)) => {
                guard::call_or(ID, || sell_junk(screen, idx, &slots, kept), || ());
            }
            Some((ANS_ONE, ..)) => game_sell(screen, idx),
            Some(_) => {}
        }
    }

    unsafe extern "thiscall" fn pick_stub(screen: usize, a: u32, b: i32) -> i32 {
        let s = FORCE.swap(usize::MAX, Ordering::Relaxed);
        if s != usize::MAX {
            REACHED.store(true, Ordering::Relaxed);
            return s as i32;
        }
        // SAFETY: the game's picker through its thunk, as the call site called it.
        unsafe { f::<PickFn>(PICKER)(screen, a, b) }
    }

    unsafe extern "thiscall" fn offer_stub(screen: usize, a: usize, b: usize, c: usize) -> u32 {
        if SELLING.load(Ordering::Relaxed) {
            return 1;
        }
        // SAFETY: the game's offer box through its thunk, as the call site called it.
        unsafe { f::<OfferFn>(OFFER)(screen, a, b, c) }
    }

    unsafe extern "thiscall" fn drop_detour(screen: usize) {
        let refuse = guard::call_or(
            ID,
            || {
                screen != 0
                    && read::<u16>(screen + SCR_HELD) != 0
                    && is_locked(read::<u32>(screen + SCR_HELD + 4))
            },
            || false,
        );
        if refuse {
            // SAFETY: the game's sound; the item stays on the pointer, as for a critical one.
            unsafe { f::<SoundFn>(SOUND)(SOUND_NO, 1) };
            // One line, as the game's own "CRITICAL!" (the box holds about 28 letters).
            say(screen, &["ITEM LOCKED!"]);
            return;
        }
        // The question for a valuable item, the drop, UNDO's record (2.103, `drop.rs`).
        crate::drop::floor_drop(screen, || {
            // SAFETY: the next hook or the game's floor drop.
            unsafe {
                std::mem::transmute::<usize, DropFn>(DROP_TRAMP.load(Ordering::Relaxed))(screen)
            }
        });
    }

    fn call_to(ctx: &mut ModCtx, at: u32, old: &[u8; 5], stub: usize) -> Result<(), String> {
        let site = ctx.va(at) as u32;
        let mut new = [0xE8, 0, 0, 0, 0];
        new[1..].copy_from_slice(
            &(stub as u32)
                .wrapping_sub(site.wrapping_add(5))
                .to_le_bytes(),
        );
        ctx.patch(at, old, &new)
    }

    /// The floor drop's lock test, and SELL JUNK (its two call sites first, then the SELL hook). Each part is
    /// on its own: a site whose bytes differ is logged and leaves only that part off (the call-site stubs pass
    /// every call through unless SELL JUNK runs, so a half-installed SELL JUNK changes nothing).
    pub fn install(ctx: &mut ModCtx) {
        // SAFETY: the detours have the exact signatures of what they replace and call the next in the chain.
        let drop = unsafe {
            ctx.hook(
                FLOOR_DROP,
                &FLOOR_DROP_PROLOGUE,
                drop_detour as *const () as usize,
            )
        };
        match drop {
            Ok(t) => DROP_TRAMP.store(t, Ordering::Relaxed),
            Err(e) => ctx.log(&format!("the floor drop's lock test not installed ({e})")),
        }
        let sell = call_to(
            ctx,
            PICK_CALL,
            &PICK_CALL_OLD,
            pick_stub as *const () as usize,
        )
        .and_then(|()| {
            call_to(
                ctx,
                OFFER_CALL,
                &OFFER_CALL_OLD,
                offer_stub as *const () as usize,
            )
        })
        // SAFETY: as above.
        .and_then(|()| unsafe {
            ctx.hook(
                SELL_ACTION,
                &SELL_ACTION_PROLOGUE,
                sell_detour as *const () as usize,
            )
        });
        match sell {
            Ok(t) => SELL_TRAMP.store(t, Ordering::Relaxed),
            Err(e) => ctx.log(&format!("SELL JUNK not installed ({e})")),
        }
    }
}

#[cfg(target_arch = "x86")]
pub use imp::critical_type;

#[cfg(not(target_arch = "x86"))]
pub fn critical_type(_: u16) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_rules() {
        let (f, _) = toggle(0, Mark::Junk, false, "Dagger").unwrap();
        assert_eq!(f, JUNK);
        assert_eq!(toggle(f, Mark::Junk, false, "Dagger").unwrap().0, 0);
        assert!(toggle(CRITICAL, Mark::Junk, false, "Key").is_err());
        assert!(
            toggle(0, Mark::Junk, true, "Key").is_err(),
            "a critical type"
        );
        assert!(toggle(LOCK, Mark::Junk, false, "Sword").is_err(), "locked");
        // Lock takes junk off; unlock leaves the rest.
        let (f, line) = toggle(JUNK | 1 << 25, Mark::Lock, false, "Sword").unwrap();
        assert_eq!(f, LOCK | 1 << 25);
        assert!(line.contains("no longer junk"));
        assert_eq!(toggle(f, Mark::Lock, false, "Sword").unwrap().0, 1 << 25);
        // A critical item may be locked.
        assert_eq!(
            toggle(CRITICAL, Mark::Lock, true, "Key").unwrap().0,
            CRITICAL | LOCK
        );
    }

    #[test]
    fn junk_slots_and_line() {
        let fl = [
            Some(JUNK),
            None,
            Some(0),
            Some(JUNK | LOCK),
            Some(JUNK),
            Some(JUNK),
        ];
        let (s, kept) = junk_slots(fl.len(), |i| fl[i], |i| i != 5);
        assert_eq!(s, vec![0, 4]);
        assert_eq!(kept, 1);
        assert_eq!(
            sold_lines(2, 340, 1),
            ["SOLD 2 JUNK ITEMS: 340 GOLD.", "1 KEPT: NOT FOR SALE HERE."]
        );
        assert_eq!(sold_lines(1, 5, 0), ["SOLD 1 JUNK ITEM: 5 GOLD."]);
        assert_eq!(
            sold_lines(0, 0, 2),
            ["NO JUNK SOLD.", "2 KEPT: NOT FOR SALE HERE."]
        );
        assert!(sold_lines(99, 99_999, 99).iter().all(|l| l.len() <= 31));
    }
}
