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
}
