//! **Quest items in the Quest Locker and the Quest Pouch** (user s45, not a bug fix; notes: docs/re/items.md,
//! "Containers and the quest bag").
//!
//! A container's contents leave the party's 100 item slots for one list of 8-byte item records (a std::vector
//! pointed to by screen +0x4E5, screen = [0x6C36B8]); each record's flags hold the container kind in bits
//! 26..31, so contents belong to a kind, not to one container copy. The list is saved and loaded with the game
//! (0x58D220, 0x58DA30). The container window 0x598D60 refuses critical items (copy bit 24), so the Quest
//! Locker (kind 10) and Quest Pouch (kind 1) can't hold the quest items their names promise: the scripts and
//! map events look for items only in the characters' equipment and the 100 slots (0x5F6530), so a quest item in
//! a container would be invisible to them.
//!
//! `quest_bags`:
//! - **The searches see inside containers.** The four calls of 0x5F6530 that look for a quest item (scripts'
//!   `FindItem` 0x4D684D and `TakeItem` 0x4D5F83, map-event actions 15 at 0x580352 and 125 at 0x5842A0) also
//!   search the list, for kinds whose container the party holds (a bar slot or the pointer). A hit there
//!   answers "slot 100 + i".
//! - **Taking from a container.** The two takes after such a search (0x5F5A60 at 0x4D61C2 in `TakeItem`,
//!   0x584341 in action 125) take slot 100 + i out of the list (kind bits cleared). The bar refresh that
//!   follows (0x56DFE0) does nothing for a slot it doesn't show.
//! - **`UnlockItem` / action 52** (0x5F5CA0: an item stops being critical) reach contained copies too.
//! - **A container holding a critical item counts as critical itself**: its own copy (bar slots, pointer) gets
//!   bit 24 while it does, so every test the game has for quest items applies to it (dropping on the floor with
//!   CRITICAL ITEM LOCK on, leaving it in a hoard, putting it in another container). Kept in step after the
//!   container window closes, after a load, a take and an unlock.
//! - **Then the Locker and the Pouch take critical items:** the window's two tests (0x599493, 0x599600) pass
//!   bit 24 for kinds 1 and 10. Every other limit (the Pouch's item classes, capacities) stays.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
use std::sync::atomic::AtomicUsize;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;

/// Global holding the explore screen (0x4CEA00 stores it; `TakeItem` and the bar refresh use it).
const SCREEN_PTR: u32 = 0x006C_36B8;
/// Screen: pointer to the container list (std::vector of item records: begin +0, end +4).
const SCREEN_BAG: usize = 0x4E5;
/// Screen: the item on the pointer (8-byte record).
const SCREEN_HELD: usize = 0x28;
/// Game object: the party's 100 item slots.
const GAME_SLOTS: usize = 0x48F0;
const SLOTS: usize = 100;
/// Item definition: byte +9 = container kind (0 = not a container); word +0 bit 0 = critical.
const DEF_KIND: usize = 9;
const DEF_CRITICAL: u16 = 1;

/// Item flags: bit 24 critical; bits 26..31 the container kind of a contained record.
const CRITICAL: u32 = 1 << 24;
const KIND_SHIFT: u32 = 26;
const KIND_BITS: u32 = 0x3F << KIND_SHIFT;
/// Container kinds that take critical items: Quest Pouch (782), Quest Locker (760).
const QUEST_KINDS: [u32; 2] = [1, 10];

/// Party item search 0x5F6530 (thiscall game, id, &slot, &equipped), through its thunk; the four calls.
const FIND: u32 = 0x0040_6F9B;
const FIND_CALLS: [u32; 4] = [0x004D_684D, 0x004D_5F83, 0x0058_0352, 0x0058_42A0];
/// Slot take 0x5F5A60 (thiscall game, &record, slot), through its thunk; the two calls after a search.
const TAKE: u32 = 0x0040_8E4A;
const TAKE_CALLS: [u32; 2] = [0x004D_61C2, 0x0058_4341];
/// Bar refresh of one slot 0x56DFE0 (thiscall screen, slot), through its thunk: redraws a shown container's
/// "(n/16)" after a take.
const REFRESH: u32 = 0x0040_45E8;
/// Container window 0x598D60 (thiscall screen, item id, flag; ret 8), load 0x58DA30 (thiscall screen, file;
/// ret 4), unlock 0x5F5CA0 (thiscall game, item id; ret 4): `push ebp; mov ebp, esp; push -1`.
const WINDOW: u32 = 0x0059_8D60;
const LOAD: u32 = 0x0058_DA30;
const UNLOCK: u32 = 0x005F_5CA0;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The window's critical tests: `mov edx,[ecx+0x2C]; shr edx,0x18; and edx,1` before `jne` (put in a free
/// cell), and `mov eax,[edx+0x2C]; shr eax,0x18; and eax,1` (swap with a full cell). The kind is at [ebp-0x104].
const TEST_PUT: u32 = 0x0059_9493;
const TEST_PUT_OLD: [u8; 9] = [0x8B, 0x51, 0x2C, 0xC1, 0xEA, 0x18, 0x83, 0xE2, 0x01];
const TEST_SWAP: u32 = 0x0059_9600;
const TEST_SWAP_OLD: [u8; 9] = [0x8B, 0x42, 0x2C, 0xC1, 0xE8, 0x18, 0x83, 0xE0, 0x01];

static SCREEN_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static FIND_VA: AtomicUsize = AtomicUsize::new(0);
static TAKE_VA: AtomicUsize = AtomicUsize::new(0);
static REFRESH_VA: AtomicUsize = AtomicUsize::new(0);
static WINDOW_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOAD_TRAMP: AtomicUsize = AtomicUsize::new(0);
static UNLOCK_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// An item record (party slot, pointer, container list).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rec {
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

/// The container kind of a contained record.
pub fn kind_of(flags: u32) -> u32 {
    flags >> KIND_SHIFT
}

/// Index of the first contained `id` whose kind is in `held` (bit k = the party holds a kind-k container).
pub fn find_in(list: &[Rec], id: u16, held: u32) -> Option<usize> {
    if id == 0 {
        return None;
    }
    list.iter()
        .position(|r| r.id == id && kind_of(r.flags) < 32 && held >> kind_of(r.flags) & 1 != 0)
}

/// Bit k set: the list holds a critical item of kind k.
pub fn critical_kinds(list: &[Rec]) -> u32 {
    list.iter()
        .filter(|r| r.id != 0 && r.flags & CRITICAL != 0 && kind_of(r.flags) < 32)
        .fold(0, |m, r| m | 1 << kind_of(r.flags))
}

/// A container copy's flags: critical while its definition says so or its kind holds a critical item.
pub fn container_flags(flags: u32, def_critical: bool, kind: u32, crit: u32) -> u32 {
    if def_critical || (kind < 32 && crit >> kind & 1 != 0) {
        flags | CRITICAL
    } else {
        flags & !CRITICAL
    }
}

/// The window's test: is this held item refused for being critical in a container of `kind`?
pub fn refused(flags: u32, kind: u32) -> bool {
    flags & CRITICAL != 0 && !QUEST_KINDS.contains(&kind)
}

/// A record taken out of a container: its kind bits cleared.
pub fn taken_out(r: Rec) -> Rec {
    Rec {
        flags: r.flags & !KIND_BITS,
        ..r
    }
}

#[cfg(target_arch = "x86")]
mod live {
    use super::*;

    /// The container list (begin, end), or None before a screen exists.
    unsafe fn bag() -> Option<*mut [*mut Rec; 2]> {
        let at = SCREEN_VA.load(Ordering::Relaxed);
        if at == 0 {
            return None;
        }
        // SAFETY: the game's global; the screen holds the list pointer at +0x4E5 (see the module notes).
        unsafe {
            let screen = *(at as *const usize);
            if screen == 0 {
                return None;
            }
            let v = ((screen + SCREEN_BAG) as *const *mut [*mut Rec; 2]).read_unaligned();
            if v.is_null() { None } else { Some(v) }
        }
    }

    unsafe fn list<'a>() -> &'a mut [Rec] {
        // SAFETY: begin..end of the game's vector of 8-byte records.
        unsafe {
            match bag() {
                Some(v) => {
                    let [b, e] = *v;
                    if b.is_null() || e < b {
                        &mut []
                    } else {
                        std::slice::from_raw_parts_mut(b, e.offset_from(b) as usize)
                    }
                }
                None => &mut [],
            }
        }
    }

    /// Removes record `i` from the list (records are plain data: the rest moves down one).
    unsafe fn erase(i: usize) -> Option<Rec> {
        // SAFETY: as `list`; the end pointer moves down by one record, as the vector's erase does.
        unsafe {
            let v = bag()?;
            let l = list();
            if i >= l.len() {
                return None;
            }
            let r = l[i];
            l.copy_within(i + 1.., i);
            (*v)[1] = (*v)[1].sub(1);
            Some(r)
        }
    }

    fn screen_held() -> *mut Rec {
        let at = SCREEN_VA.load(Ordering::Relaxed);
        // SAFETY: the game's global; null before a screen exists.
        unsafe {
            let s = *(at as *const usize);
            if s == 0 {
                std::ptr::null_mut()
            } else {
                (s + SCREEN_HELD) as *mut Rec
            }
        }
    }

    fn slots() -> *mut Rec {
        // SAFETY: the game's global; null before a game exists.
        unsafe {
            let g = *(GAME_VA.load(Ordering::Relaxed) as *const usize);
            if g == 0 {
                std::ptr::null_mut()
            } else {
                (g + GAME_SLOTS) as *mut Rec
            }
        }
    }

    /// (container kind, definition critical) of an item id; kind 0 = not a container.
    fn def_of(id: u16) -> (u32, bool) {
        if id == 0 {
            return (0, false);
        }
        let d = super::super::item_def(id);
        if d.is_null() {
            return (0, false);
        }
        // SAFETY: an item definition record (0x72 bytes).
        unsafe {
            (
                *d.add(DEF_KIND) as u32,
                d.cast::<u16>().read_unaligned() & DEF_CRITICAL != 0,
            )
        }
    }

    /// Every party copy a container could be in: the 100 slots and the pointer.
    fn copies() -> Vec<*mut Rec> {
        let mut v = Vec::with_capacity(SLOTS + 1);
        let s = slots();
        if !s.is_null() {
            // SAFETY: 100 consecutive records in the game object.
            v.extend((0..SLOTS).map(|i| unsafe { s.add(i) }));
        }
        let h = screen_held();
        if !h.is_null() {
            v.push(h);
        }
        v
    }

    /// Bit k: the party holds a kind-k container.
    fn held_kinds() -> u32 {
        copies()
            .into_iter()
            // SAFETY: records from `copies`.
            .map(|p| def_of(unsafe { (*p).id }).0)
            .filter(|&k| k != 0 && k < 32)
            .fold(0, |m, k| m | 1 << k)
    }

    /// Gives every container copy bit 24 while its kind holds a critical item, and takes it away after.
    pub fn sync() {
        // SAFETY: the game's list.
        let crit = critical_kinds(unsafe { list() });
        for p in copies() {
            // SAFETY: records from `copies`.
            unsafe {
                let (kind, def_crit) = def_of((*p).id);
                if kind != 0 {
                    (*p).flags = container_flags((*p).flags, def_crit, kind, crit);
                }
            }
        }
    }

    type FindFn = unsafe extern "thiscall" fn(*mut u8, u32, *mut i32, *mut i32) -> u32;
    type TakeFn = unsafe extern "thiscall" fn(*mut u8, *mut Rec, i32);
    type WindowFn = unsafe extern "thiscall" fn(*mut u8, u32, u32) -> u32;
    type OneArgFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;
    type RefreshFn = unsafe extern "thiscall" fn(*mut u8, u32);

    /// Redraws the bar cells of the party's kind-`kind` containers (their count label).
    fn refresh(kind: u32) {
        let s = slots();
        let at = SCREEN_VA.load(Ordering::Relaxed);
        if s.is_null() || at == 0 {
            return;
        }
        // SAFETY: the game's global and slots; the game's own refresh, as the take's caller runs it next.
        unsafe {
            let screen = *(at as *const *mut u8);
            if screen.is_null() {
                return;
            }
            let f: RefreshFn = std::mem::transmute(REFRESH_VA.load(Ordering::Relaxed));
            for i in 0..SLOTS {
                if def_of((*s.add(i)).id).0 == kind {
                    f(screen, i as u32);
                }
            }
        }
    }

    /// 0x5F6530, then the containers the party holds: slot 100 + i.
    pub unsafe extern "thiscall" fn find(
        game: *mut u8,
        id: u32,
        slot: *mut i32,
        eq: *mut i32,
    ) -> u32 {
        // SAFETY: the game's search with its own arguments.
        let r = unsafe {
            let f: FindFn = std::mem::transmute(FIND_VA.load(Ordering::Relaxed));
            f(game, id, slot, eq)
        };
        if r & 0xFF != 0 {
            return r;
        }
        guard::call_or(
            ID,
            || {
                // SAFETY: the game's list.
                match find_in(unsafe { list() }, id as u16, held_kinds()) {
                    Some(i) if id <= 0xFFFF => {
                        // SAFETY: the caller's out-arguments.
                        unsafe {
                            *slot = (SLOTS + i) as i32;
                            *eq = 0;
                        }
                        (r & !0xFF) | 1
                    }
                    _ => r,
                }
            },
            || r,
        )
    }

    /// 0x5F5A60, or for slot 100 + i the record out of the container list.
    pub unsafe extern "thiscall" fn take(game: *mut u8, out: *mut Rec, slot: i32) {
        if slot >= SLOTS as i32 {
            let got = guard::call_or(
                ID,
                // SAFETY: the list record the search just named (nothing ran in between but a question).
                || unsafe { erase(slot as usize - SLOTS) },
                || None,
            );
            // SAFETY: the caller's record.
            unsafe { *out = got.map(taken_out).unwrap_or_default() };
            guard::call(ID, || {
                sync();
                if let Some(r) = got {
                    refresh(kind_of(r.flags));
                }
            });
            return;
        }
        // SAFETY: the game's take with its own arguments.
        unsafe {
            let f: TakeFn = std::mem::transmute(TAKE_VA.load(Ordering::Relaxed));
            f(game, out, slot)
        }
    }

    pub unsafe extern "thiscall" fn window(screen: *mut u8, id: u32, flag: u32) -> u32 {
        // SAFETY: the original window with its own arguments.
        let r = unsafe {
            let f: WindowFn = std::mem::transmute(WINDOW_TRAMP.load(Ordering::Relaxed));
            f(screen, id, flag)
        };
        guard::call(ID, sync);
        r
    }

    pub unsafe extern "thiscall" fn load(screen: *mut u8, file: u32) -> u32 {
        // SAFETY: the original load with its own arguments.
        let r = unsafe {
            let f: OneArgFn = std::mem::transmute(LOAD_TRAMP.load(Ordering::Relaxed));
            f(screen, file)
        };
        guard::call(ID, sync);
        r
    }

    pub unsafe extern "thiscall" fn unlock(game: *mut u8, id: u32) -> u32 {
        // SAFETY: the original unlock with its own arguments.
        let r = unsafe {
            let f: OneArgFn = std::mem::transmute(UNLOCK_TRAMP.load(Ordering::Relaxed));
            f(game, id)
        };
        guard::call(ID, || {
            // SAFETY: the game's list.
            for rec in unsafe { list() } {
                if u32::from(rec.id) == id {
                    rec.flags &= !CRITICAL;
                }
            }
            sync();
        });
        r
    }

    /// In place of `mov edx,[ecx+0x2C]; shr edx,0x18; and edx,1`: edx = refused, ZF as `and` left it.
    #[unsafe(naked)]
    pub extern "C" fn test_put() {
        core::arch::naked_asm!(
            "mov edx, [ecx + 0x2C]",
            "shr edx, 0x18",
            "and edx, 1",
            "jz 2f",
            "mov edx, [ebp - 0x104]",
            "cmp edx, 1",
            "je 3f",
            "cmp edx, 10",
            "je 3f",
            "mov edx, 1",
            "test edx, edx",
            "2:",
            "ret",
            "3:",
            "xor edx, edx",
            "ret",
        )
    }

    /// In place of `mov eax,[edx+0x2C]; shr eax,0x18; and eax,1`: eax = refused, ZF as `and` left it.
    #[unsafe(naked)]
    pub extern "C" fn test_swap() {
        core::arch::naked_asm!(
            "mov eax, [edx + 0x2C]",
            "shr eax, 0x18",
            "and eax, 1",
            "jz 2f",
            "mov eax, [ebp - 0x104]",
            "cmp eax, 1",
            "je 3f",
            "cmp eax, 10",
            "je 3f",
            "mov eax, 1",
            "test eax, eax",
            "2:",
            "ret",
            "3:",
            "xor eax, eax",
            "ret",
        )
    }
}

/// The `call rel32` at `at` to `target` (both live).
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

/// A 9-byte test replaced by a call to `stub` and four NOPs.
fn test_bytes(at: usize, stub: usize) -> [u8; 9] {
    let c = call_bytes(at, stub);
    [c[0], c[1], c[2], c[3], c[4], 0x90, 0x90, 0x90, 0x90]
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    SCREEN_VA.store(ctx.va(SCREEN_PTR), Ordering::Relaxed);
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    super::RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    FIND_VA.store(ctx.va(FIND), Ordering::Relaxed);
    TAKE_VA.store(ctx.va(TAKE), Ordering::Relaxed);
    REFRESH_VA.store(ctx.va(REFRESH), Ordering::Relaxed);
    // The original calls, preferred base: checked before anything changes.
    for at in FIND_CALLS {
        ctx.patch(
            at,
            &call_bytes(at as usize, FIND as usize),
            &call_bytes(ctx.va(at), live::find as *const () as usize),
        )?;
    }
    for at in TAKE_CALLS {
        ctx.patch(
            at,
            &call_bytes(at as usize, TAKE as usize),
            &call_bytes(ctx.va(at), live::take as *const () as usize),
        )?;
    }
    // SAFETY: thiscall detours with the hooked functions' arguments; trampolines stored before the game runs.
    unsafe {
        let t = ctx.hook(WINDOW, &PROLOGUE, live::window as *const () as usize)?;
        WINDOW_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(LOAD, &PROLOGUE, live::load as *const () as usize)?;
        LOAD_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(UNLOCK, &PROLOGUE, live::unlock as *const () as usize)?;
        UNLOCK_TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.patch(
        TEST_PUT,
        &TEST_PUT_OLD,
        &test_bytes(ctx.va(TEST_PUT), live::test_put as *const () as usize),
    )?;
    ctx.patch(
        TEST_SWAP,
        &TEST_SWAP_OLD,
        &test_bytes(ctx.va(TEST_SWAP), live::test_swap as *const () as usize),
    )?;
    ctx.log("quest items: scripts and map events see inside containers; the Quest Locker and Pouch take them");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: u16, kind: u32, crit: bool) -> Rec {
        Rec {
            id,
            charges: 0,
            quantity: 1,
            flags: kind << KIND_SHIFT | if crit { CRITICAL } else { 0 } | 1 << 25,
        }
    }

    #[test]
    fn finds_only_in_held_kinds() {
        let l = [rec(973, 10, false), rec(948, 1, true), rec(948, 10, true)];
        assert_eq!(find_in(&l, 948, 1 << 10), Some(2));
        assert_eq!(find_in(&l, 948, 1 << 1 | 1 << 10), Some(1));
        assert_eq!(find_in(&l, 948, 1 << 5), None);
        assert_eq!(find_in(&l, 0, !0), None);
    }

    #[test]
    fn container_copy_follows_its_contents() {
        let l = [rec(973, 10, false), rec(948, 1, true)];
        let crit = critical_kinds(&l);
        assert_eq!(crit, 1 << 1);
        assert_eq!(container_flags(0x0200_0000, false, 1, crit), 0x0300_0000);
        assert_eq!(container_flags(0x0300_0000, false, 10, crit), 0x0200_0000);
        assert_eq!(container_flags(0x0300_0000, true, 10, crit), 0x0300_0000);
    }

    #[test]
    fn only_the_quest_kinds_take_critical_items() {
        assert!(!refused(CRITICAL, 1));
        assert!(!refused(CRITICAL, 10));
        assert!(refused(CRITICAL, 2));
        assert!(!refused(0, 2));
    }

    #[test]
    fn taken_out_loses_the_kind() {
        let r = taken_out(rec(948, 10, true));
        assert_eq!(r.flags, CRITICAL | 1 << 25);
        assert_eq!(r.id, 948);
    }

    #[test]
    fn replaced_bytes() {
        assert_eq!(
            call_bytes(0x004D_684D, FIND as usize),
            [0xE8, 0x49, 0x07, 0xF3, 0xFF]
        );
        assert_eq!(
            call_bytes(0x0058_4341, TAKE as usize),
            [0xE8, 0x04, 0x4B, 0xE8, 0xFF]
        );
        assert_eq!(test_bytes(0x1000, 0x2000)[5..], [0x90; 4]);
    }
}
