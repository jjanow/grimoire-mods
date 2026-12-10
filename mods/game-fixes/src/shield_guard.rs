//! **A dead or disabled shielder still shields** (community B18: "if the shielder dies, the shielded character
//! stays shielded"). The SHIELD order (type 7) puts the guard's id in the shielded character's +0x3BD and the
//! target's id in the guard's +0x39D. When a blow comes in, the attack routine 0x5CF0F0 looks the guard up
//! (0x56BFD0, at 0x5CF93B) and checks only that the guard still points back. A character guarding itself must be
//! able to (capability 0x14, 0x5F3EC0 at 0x5CF9F2); another guard is never asked: the attacker rolls against the
//! guard's Shield skill (0x5F1260(7, Shield) at 0x5CFAAC) and on a failed roll the blow goes to the guard,
//! "DEFENDS", whether the guard is dead, asleep or paralysed. The fix asks the other guard the same capability
//! first; one who can't leaves the blow on the target, as the self path does (no line, on to 0x5CFB26).
//!
//! **The eighth character's order is never re-checked before the orders screen** (community B18: "shield orders
//! persist oddly"). Before each orders screen the combat loop 0x5C5FB0 runs 0x5C5F40, which asks the order check
//! 0x5D2D30 about each party member, but it stops at seven (`cmp [ebp-0xC], 7` at 0x5C5F70; the party has eight
//! records, which the fight's end 0x5D3810 and every other party loop walk). So the eighth character's order kept
//! its "valid" bit from the last check: a SHIELD order whose target the fight's end had cleared (0x5D3810 zeroes
//! +0x39D) showed as given in the next fight, BATTLE lit, and the guard did nothing that round; the same for a
//! spell the magic no longer covers or an item that is gone. The fix makes the loop count to eight.

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicUsize, Ordering};

/// 0x5CF0F0, the other-guard branch: `push 0; push 0; push 0x29` (the Shield skill read 0x5F0020(0x29, 0) on the
/// guard [ebp-0x44], then the attacker's roll).
#[cfg(target_arch = "x86")]
const OTHER_GUARD: u32 = 0x005C_FA98;
#[cfg(target_arch = "x86")]
const OTHER_GUARD_OLD: [u8; 6] = [0x6A, 0x00, 0x6A, 0x00, 0x6A, 0x29];
/// The instruction after them: `mov ecx, [ebp-0x44]` (the guard).
#[cfg(target_arch = "x86")]
const OTHER_GUARD_BACK: u32 = 0x005C_FA9E;
#[cfg(target_arch = "x86")]
const OTHER_GUARD_BACK_BYTES: [u8; 3] = [0x8B, 0x4D, 0xBC];
/// Where the self path goes when the target can't guard itself: `mov eax, [ebp-0x3c]` (after the shield block).
#[cfg(target_arch = "x86")]
const NO_SHIELD: u32 = 0x005C_FB26;
#[cfg(target_arch = "x86")]
const NO_SHIELD_BYTES: [u8; 3] = [0x8B, 0x45, 0xC4];
/// Thunk of the capability test 0x5F3EC0 (thiscall on the combatant, one argument, `ret 4`; returns a byte).
#[cfg(target_arch = "x86")]
const CAPABLE: u32 = 0x0040_20B3;
#[cfg(target_arch = "x86")]
const CAPABLE_BYTES: [u8; 5] = [0xE9, 0x08, 0x1E, 0x1F, 0x00];

/// 0x5C5F40: `cmp dword [ebp-0xC], 7` (the party members whose orders are checked before the orders screen).
#[cfg(target_arch = "x86")]
const CHECK_ALL: u32 = 0x005C_5F70;
#[cfg(target_arch = "x86")]
const CHECK_ALL_OLD: [u8; 4] = [0x83, 0x7D, 0xF4, 0x07];
#[cfg(target_arch = "x86")]
const CHECK_ALL_NEW: [u8; 4] = [0x83, 0x7D, 0xF4, 0x08];

#[cfg(target_arch = "x86")]
static BACK_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static NO_SHIELD_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static CAPABLE_VA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn other_guard_stub() {
    core::arch::naked_asm!(
        // EAX, ECX and EDX are free here: the branch reloads what it needs.
        "mov ecx, dword ptr [ebp-0x44]",
        "push 0x14",
        "call dword ptr [{capable}]",
        "test al, al",
        "jnz 2f",
        "jmp dword ptr [{none}]",
        "2:",
        "push 0",
        "push 0",
        "push 0x29",
        "jmp dword ptr [{back}]",
        capable = sym CAPABLE_VA,
        none = sym NO_SHIELD_VA,
        back = sym BACK_VA,
    )
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // The stub's call and jump targets must hold what it expects.
    ctx.patch(CAPABLE, &CAPABLE_BYTES, &CAPABLE_BYTES)?;
    ctx.patch(NO_SHIELD, &NO_SHIELD_BYTES, &NO_SHIELD_BYTES)?;
    ctx.patch(
        OTHER_GUARD_BACK,
        &OTHER_GUARD_BACK_BYTES,
        &OTHER_GUARD_BACK_BYTES,
    )?;
    CAPABLE_VA.store(ctx.va(CAPABLE), Ordering::Relaxed);
    NO_SHIELD_VA.store(ctx.va(NO_SHIELD), Ordering::Relaxed);
    BACK_VA.store(ctx.va(OTHER_GUARD_BACK), Ordering::Relaxed);
    // SAFETY: the stub tests the guard with the game's own capability call, then either does the three replaced
    // pushes and jumps back after them, or leaves through the self path's own exit; same frame, the trampoline
    // is not used.
    unsafe {
        ctx.hook(
            OTHER_GUARD,
            &OTHER_GUARD_OLD,
            other_guard_stub as *const () as usize,
        )?
    };
    ctx.log("SHIELD: a guard who can't act (dead, asleep, paralysed) no longer takes blows for the shielded one");
    ctx.patch(CHECK_ALL, &CHECK_ALL_OLD, &CHECK_ALL_NEW)?;
    ctx.log("orders: the eighth character's order is checked before each orders screen, as the others' are");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}
