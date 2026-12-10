//! **LEAVE follows CRITICAL ITEM LOCK** (`leave_follows_lock`, an option, on by default; user decision s52).
//! Notes: docs/re/critical-items.md.
//!
//! The TAKE/LEAVE window 0x5720C0 (treasure, loot and items handed over: a list of up to 20 item records built
//! for the window, on its caller's stack) refuses LEAVE for a critical item (copy flags bit 24, set from the
//! party's critical-type bitset by 0x5711B0 when the list is made): sound 0x41 and "CRITICAL!" as the window's
//! caption, whatever CRITICAL ITEM LOCK (game.cfg field 9, 0x6C34E4: 0 ALWAYS, 1 NONE, 2 ADAPTIVE) says, while
//! the floor drop (0x599EF8) lets a critical item go with NONE.
//!
//! LEAVE itself (case 1, 0x57242C) only clears the chosen record (0x53F540): the item is not put anywhere, so a
//! left item is gone for good (the list dies with the window; no caller reads it back). With the option, the
//! bit-24 test at 0x5723F4 also asks for the setting: with NONE a critical item goes to the floor of the party's
//! square, as TAKE does with a full pack (0x5710C0(record, square [game +0xA37F], 0x21), which also clears the
//! record; the window says "CRITICAL ITEM DROPPED" (`@GUI` 117, [ebp−0x4C]) when it closes), so it can be picked
//! up again; then LEAVE goes on as for any item. With ALWAYS and ADAPTIVE the game's refusal stays. Other items
//! are left as the game has it (gone). Selling is not touched (it refuses whatever the setting).
//!
//! **Leave all** (`leave_all`, an option, on by default; s54, community R16): Shift + click on LEAVE ITEM leaves
//! every item still in the window. LEAVE is live only with an item selected and when the window lets items be
//! left (a single item handed over can only be taken: LEAVE stays grey, and so does this). The window's loop
//! asks its update 0x4FF670 (thiscall window; 1 TAKE, 2 LEAVE, 3 TAKE ALL, 4 another item selected) once a pass;
//! the call at 0x5722C1 goes through a stub that, once Shift + LEAVE started a run, answers LEAVE with the next
//! item selected (window +0x76, and +0x7A so no "selection changed" follows), one item a pass, each of the 20
//! records once. So each item goes through the game's own LEAVE (case 1) with all its rules: a quest item is
//! refused (or, with `leave_follows_lock` and NONE, goes to the floor) exactly as a single LEAVE would treat it,
//! and the window closes the game's way when the last item is gone.

use grim_runtime::ModCtx;
use std::sync::atomic::AtomicUsize;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;

/// CRITICAL ITEM LOCK (game.cfg +0x24): 0 ALWAYS, 1 NONE, 2 ADAPTIVE.
const LOCK: u32 = 0x006C_34E4;
const NONE: u32 = 1;
/// LEAVE's test, after `mov ecx,[eax+edx*8+4]` (the record's flags): `shr ecx,0x18; and ecx,1`, then
/// `jz 0x57242C` (leave it) or the refusal.
const TEST: u32 = 0x0057_23F4;
const TEST_OLD: [u8; 6] = [0xC1, 0xE9, 0x18, 0x83, 0xE1, 0x01];
/// Item onto the floor (thiscall screen; record, square, 0x21; `ret 0xC`), as TAKE calls it at 0x5723BB.
const DROP: u32 = 0x0057_10C0;
/// The window's frame: [ebp+0xC] the list, [ebp−0x58] the chosen index, [ebp−0x10] the screen, [ebp−0x4C] the
/// message shown at the close (117 "CRITICAL ITEM DROPPED").
const DROPPED_MSG: u32 = 0x75;

static LOCK_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static DROP_VA: AtomicUsize = AtomicUsize::new(0);

/// In the window 0x5720C0: `call 0x401212` (the thunk of the window's update 0x4FF670, ECX = the window).
const UPDATE_CALL: u32 = 0x0057_22C1;
const UPDATE_CALL_OLD: [u8; 5] = [0xE8, 0x4C, 0xEF, 0xE8, 0xFF];
const UPDATE_THUNK: u32 = 0x0040_1212;
/// Window: LEAVE greyed (byte), the selected record (−1 none), the selection last reported.
const W_LEAVE_GREY: usize = 0x71;
const W_SELECTED: usize = 0x76;
const W_REPORTED: usize = 0x7A;
/// The update's answers.
const UPD_LEAVE: i32 = 2;
/// Records in the window's list (8 bytes each; item id word at +0, 0 = empty).
const RECORDS: usize = 20;

static UPDATE_VA: AtomicUsize = AtomicUsize::new(0);
/// A run: the list it works on (0 = none) and the next record to visit.
static RUN_LIST: AtomicUsize = AtomicUsize::new(0);
static RUN_NEXT: AtomicUsize = AtomicUsize::new(0);

/// One pass of a leave-all run. `ids[i]`: record i's item id (0 = empty). `start`: Shift + LEAVE this pass (and
/// LEAVE is live). Returns the record to leave this pass, or `None`; updates the run (`next`: the next record to
/// visit; `None` when the run is over).
fn step(ids: &[u16; RECORDS], next: Option<usize>, start: bool) -> (Option<usize>, Option<usize>) {
    let from = match (next, start) {
        (Some(n), _) => n,
        (None, true) => 0,
        (None, false) => return (None, None),
    };
    let Some(j) = (from..RECORDS).find(|&i| ids[i] != 0) else {
        return (None, None);
    };
    // The last record with an item ends the run now: the window may close after this LEAVE, and no later pass
    // must find a run still going.
    let more = (j + 1..RECORDS).any(|i| ids[i] != 0);
    (Some(j), more.then_some(j + 1))
}

/// The `call rel32` at `at` to `target` and a NOP, in place of the 6-byte test.
fn test_bytes(at: usize, target: usize) -> [u8; 6] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3], 0x90]
}

#[cfg(target_arch = "x86")]
mod live {
    use super::*;

    /// In place of `shr ecx,0x18; and ecx,1` (ECX = the record's flags): ECX = refused (0 or 1), ZF set when
    /// not, as `and` left it for the `jz` that follows. A critical record with NONE goes to the floor first.
    /// Other registers and the stack kept.
    #[unsafe(naked)]
    pub extern "C" fn test() {
        core::arch::naked_asm!(
            "shr ecx, 0x18",
            "and ecx, 1",
            "jz 2f",
            "push eax",
            "mov eax, dword ptr [{lock}]",
            "cmp dword ptr [eax], {none}",
            "pop eax",
            "jne 2f",
            "pushad",
            "push 0x21",
            "mov ecx, dword ptr [{game}]",
            "mov ecx, dword ptr [ecx]",
            "movsx ecx, word ptr [ecx + 0xA37F]",
            "push ecx",
            "mov ecx, dword ptr [ebp + 0xC]",
            "mov edx, dword ptr [ebp - 0x58]",
            "lea ecx, [ecx + edx * 8]",
            "push ecx",
            "mov ecx, dword ptr [ebp - 0x10]",
            "call dword ptr [{drop}]",
            "mov dword ptr [ebp - 0x4C], {msg}",
            "popad",
            "xor ecx, ecx",
            "2:",
            "ret",
            lock = sym LOCK_VA,
            game = sym GAME_VA,
            drop = sym DROP_VA,
            none = const NONE,
            msg = const DROPPED_MSG,
        )
    }
}

#[cfg(target_arch = "x86")]
mod all {
    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    const VK_SHIFT: i32 = 0x10;

    /// After the window's update: `result` its answer, `window` and `list` from the window's frame.
    pub extern "C" fn after_update(window: *mut u8, list: *mut u8, result: i32) -> i32 {
        grim_runtime::guard::call_or("game-fixes", || pass(window, list, result), || result)
    }

    fn pass(window: *mut u8, list: *mut u8, result: i32) -> i32 {
        if window.is_null() || list.is_null() {
            return result;
        }
        let run = RUN_LIST.load(Ordering::Relaxed);
        let next = (run == list as usize).then(|| RUN_NEXT.load(Ordering::Relaxed));
        // SAFETY: the window object (its LEAVE-grey byte and selection fields) and the window's list of 20
        // 8-byte records, both live for the window's loop that called us.
        unsafe {
            let grey = *window.add(W_LEAVE_GREY) != 0;
            // SAFETY: a plain Win32 call.
            let start =
                next.is_none() && result == UPD_LEAVE && !grey && GetAsyncKeyState(VK_SHIFT) < 0;
            let mut ids = [0u16; RECORDS];
            for (i, id) in ids.iter_mut().enumerate() {
                *id = (list.add(i * 8) as *const u16).read_unaligned();
            }
            let (leave, more) = step(&ids, next, start);
            match more {
                Some(n) => {
                    RUN_LIST.store(list as usize, Ordering::Relaxed);
                    RUN_NEXT.store(n, Ordering::Relaxed);
                }
                None => RUN_LIST.store(0, Ordering::Relaxed),
            }
            if start {
                let n = ids.iter().filter(|&&id| id != 0).count();
                grim_runtime::log(&format!("game-fixes: leave all ({n} items in the window)"));
            }
            let Some(j) = leave else {
                return result;
            };
            grim_runtime::log(&format!(
                "game-fixes: leave all: record {j} (item {}){}",
                ids[j],
                if more.is_none() { ", the last" } else { "" }
            ));
            (window.add(W_SELECTED) as *mut i32).write_unaligned(j as i32);
            (window.add(W_REPORTED) as *mut i32).write_unaligned(j as i32);
            UPD_LEAVE
        }
    }

    /// In place of the update's `call`: the update itself, then the run's answer. EAX = the answer; the frame
    /// ([ebp+0xC] the list, [ebp−0x2C] the window) is the window's.
    #[unsafe(naked)]
    pub extern "C" fn update() {
        core::arch::naked_asm!(
            "call dword ptr [{upd}]",
            "push eax",
            "push dword ptr [ebp + 0xC]",
            "push dword ptr [ebp - 0x2C]",
            "call {after}",
            "add esp, 12",
            "ret",
            upd = sym UPDATE_VA,
            after = sym after_update,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install_leave_all(ctx: &mut ModCtx) -> Result<(), String> {
    UPDATE_VA.store(ctx.va(UPDATE_THUNK), Ordering::Relaxed);
    let at = ctx.va(UPDATE_CALL);
    let rel = (all::update as *const () as usize as u32)
        .wrapping_sub(at as u32 + 5)
        .to_le_bytes();
    ctx.patch(
        UPDATE_CALL,
        &UPDATE_CALL_OLD,
        &[0xE8, rel[0], rel[1], rel[2], rel[3]],
    )?;
    ctx.log("TAKE/LEAVE window: Shift + click on LEAVE ITEM leaves every item");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install_leave_all(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    LOCK_VA.store(ctx.va(LOCK), Ordering::Relaxed);
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    DROP_VA.store(ctx.va(DROP), Ordering::Relaxed);
    ctx.patch(
        TEST,
        &TEST_OLD,
        &test_bytes(ctx.va(TEST), live::test as *const () as usize),
    )?;
    ctx.log("LEAVE follows CRITICAL ITEM LOCK (NONE: a quest item left goes to the floor)");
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
    fn replaced_bytes() {
        let b = test_bytes(0x0057_23F4, 0x0057_2400);
        assert_eq!(b, [0xE8, 0x07, 0x00, 0x00, 0x00, 0x90]);
    }

    fn ids(v: &[(usize, u16)]) -> [u16; RECORDS] {
        let mut a = [0; RECORDS];
        for &(i, id) in v {
            a[i] = id;
        }
        a
    }

    #[test]
    fn leave_all_visits_each_record_once() {
        // No run, no start: nothing.
        assert_eq!(step(&ids(&[(0, 9)]), None, false), (None, None));
        // Start with three items (one a refused quest item that stays): 1, then 4, then 7, the last ends the run.
        let a = ids(&[(1, 9), (4, 572), (7, 10)]);
        assert_eq!(step(&a, None, true), (Some(1), Some(2)));
        let b = ids(&[(4, 572), (7, 10)]);
        assert_eq!(step(&b, Some(2), false), (Some(4), Some(5)));
        // 4 refused: still there, but not visited again.
        assert_eq!(step(&b, Some(5), false), (Some(7), None));
        // One item: left and the run is over at once.
        assert_eq!(step(&ids(&[(0, 9)]), None, true), (Some(0), None));
        // Run going but nothing left from `next` on: over.
        assert_eq!(step(&ids(&[(0, 572)]), Some(1), false), (None, None));
    }
}
