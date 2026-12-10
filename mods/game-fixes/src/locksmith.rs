//! **The Locksmith's Key as a skeleton key** (`locksmith_key`; user decision s45). Notes: docs/re/items.md ("Keys
//! and locks").
//!
//! In the game a key opens a lock only when the lock's key word (+3) names it: PICK LOCK (0x591FA0) with the key
//! held on the pointer (screen +0x28) plays sound 0x16, takes one from the held stack (0x56D700(1): a key is used
//! up) and unlinks the lock record (0x5602F0). A trapped lock goes off before that test. The Locksmith's Key (973)
//! fits nine locks; its identified text says it "opens many chests and doors everywhere with a single click with
//! no risk at all of setting off a trap".
//!
//! With `locksmith_key`, PICK LOCK with the Locksmith's Key held sends a lock that qualifies straight to the
//! game's own key branch (0x592257): the lock opens, its trap never runs, the key is used up as before. The hook
//! sits on the trap test (0x5921E5), after the lock and its in-view record were found, so it comes before the
//! trap and before `trap_disarm`. A lock that does not qualify goes on exactly as in the game (a vault keyed to
//! 973, (109, 139), still opens by the game's own key test). Not qualified:
//! - **vault locks** (record +2 = 'V', the game's own mark: the vault puzzle 0x574A80 and the vault bump 0x573B40
//!   use it; 38 of the 198 locks in `GLOBAL.MAP`);
//! - **level-0 locks** ("LOCK CANNOT BE PICKED!"): the eight Perk Key (972) locks at (143..146, 141..142), the
//!   only non-vault ones; made to open with their own key only;
//! - **the temple guardians' scene** while it is armed (the three Tabernacle chests, `traps::temple_guardian_scene`;
//!   user decision s41: the guardians always come). Once the scene has run (trap byte cleared) the chests are plain
//!   locks and the key opens them.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicU32, AtomicUsize};

/// The Locksmith's Key.
pub const LOCKSMITH_KEY: u16 = 973;
/// 0x591FA0 after the in-view check: `cmp dword [ebp-0x6C], 0; je 0x59223A` (the lock's trap byte; 0 → the key
/// test). The game's key branch starts at 0x592257: `push 1; push 0x16; call 0x402FEA` (sound), then 0x56D700(1)
/// and the unlink, all from the frame ([ebp-0x10] the screen, [ebp-0x48] the lock's index).
const TRAP_TEST: u32 = 0x0059_21E5;
const TRAP_TEST_OLD: [u8; 6] = [0x83, 0x7D, 0x94, 0x00, 0x74, 0x4F];
const KEY_OPEN: u32 = 0x0059_2257;
const KEY_OPEN_OLD: [u8; 9] = [0x6A, 0x01, 0x6A, 0x16, 0xE8, 0x8A, 0x0D, 0xE7, 0xFF];
/// Screen +0x28: the item id held on the pointer.
const SCREEN_HELD: usize = 0x28;
/// Lock record: +2 'V' vault, +5 level, +6 trap.
const LOCK_VAULT: usize = 2;
const VAULT: u8 = b'V';
const LOCK_LEVEL: usize = 5;
const LOCK_TRAP: usize = 6;
const GAME_PTR: u32 = 0x006C_34B0;
/// The party's cell (y × 180 + x): word at game +0xA37F.
const PARTY_CELL: usize = 0xA37F;

static KEY_OPEN_VA: AtomicUsize = AtomicUsize::new(0);
static TRAMP: AtomicUsize = AtomicUsize::new(0);
static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Does the Locksmith's Key open this lock (vault mark, level, trap byte; `scene`: the trap is the temple
/// guardians' scene)? The game's own key test is left to the game.
pub fn opens(vault: u8, level: u8, trap: u8, scene: bool) -> bool {
    vault != VAULT && level != 0 && !(scene && trap != 0 && trap != 0xFF)
}

/// 1 = open with the key now (the stub jumps to the game's key branch), 0 = the game's way.
#[cfg(target_arch = "x86")]
extern "C" fn skeleton(screen: usize, lock: *const u8) -> u32 {
    guard::call_or(
        ID,
        || {
            if screen == 0 || lock.is_null() {
                return 0;
            }
            // SAFETY: the live exploring screen and the lock record 0x591FA0 holds in its frame.
            unsafe {
                if *((screen + SCREEN_HELD) as *const u16) != LOCKSMITH_KEY {
                    return 0;
                }
                let (vault, level, trap) = (
                    *lock.add(LOCK_VAULT),
                    *lock.add(LOCK_LEVEL),
                    *lock.add(LOCK_TRAP),
                );
                let party = *(GAME_PTR_VA.load(Ordering::Relaxed) as *const usize);
                let cell = if party == 0 {
                    usize::MAX
                } else {
                    *((party + PARTY_CELL) as *const u16) as usize
                };
                let scene = trap != 0
                    && trap != 0xFF
                    && super::traps::temple_guardian_scene(screen, cell, trap);
                let ok = opens(vault, level, trap, scene);
                if LOGGED.fetch_add(1, Ordering::Relaxed) < 16 {
                    let key = *(lock.add(3) as *const u16);
                    grim_runtime::log(&format!(
                        "{ID}: Locksmith's Key on a lock at ({}, {}): level {level}, trap {trap}, key word {key}, \
                         {} -> {}",
                        cell % 180,
                        cell / 180,
                        if vault == VAULT {
                            "vault"
                        } else {
                            "not a vault"
                        },
                        if ok {
                            "opened, trap skipped"
                        } else {
                            "left to the game"
                        }
                    ));
                }
                ok as u32
            }
        },
        || 0,
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// Replaces the trap test at 0x5921E5. EBP is 0x591FA0's frame ([ebp-0x10] the screen, [ebp-0x2c] the lock).
    #[unsafe(naked)]
    pub extern "C" fn stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp-0x2c]",
            "push dword ptr [ebp-0x10]",
            "call {f}",
            "add esp, 8",
            "test eax, eax",
            "popad",
            "jnz 2f",
            "popfd",
            "jmp dword ptr [{t}]",
            "2:",
            "popfd",
            "jmp dword ptr [{open}]",
            f = sym skeleton,
            t = sym TRAMP,
            open = sym KEY_OPEN_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // The game's key branch must hold what the stub jumps into.
    ctx.patch(KEY_OPEN, &KEY_OPEN_OLD, &KEY_OPEN_OLD)?;
    KEY_OPEN_VA.store(ctx.va(KEY_OPEN), Ordering::Relaxed);
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; it either runs the replaced compare and jump
    // (trampoline) or jumps to the game's key branch of the same frame.
    let t = unsafe {
        ctx.hook(
            TRAP_TEST,
            &TRAP_TEST_OLD,
            detours::stub as *const () as usize,
        )?
    };
    TRAMP.store(t, Ordering::Relaxed);
    ctx.log(
        "the Locksmith's Key, held on PICK LOCK, opens any lock but vaults and level-0 locks, without its trap \
         (used up as before)",
    );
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
    fn which_locks() {
        // Plain chest, trapped door (110, 55): opened.
        assert!(opens(0, 5, 0, false));
        assert!(opens(0, 9, 65, false));
        // Jammed: opened.
        assert!(opens(0, 6, 0xFF, false));
        // Vaults and level 0: the game's way.
        assert!(!opens(b'V', 8, 0, false));
        assert!(!opens(b'V', 12, 90, false));
        assert!(!opens(0, 0, 82, false));
        // The temple scene while armed; after it ran, a plain lock.
        assert!(!opens(0, 15, 90, true));
        assert!(opens(0, 15, 0, false));
    }
}
