//! fast-load: a shorter LOADING screen at launch (docs/findings/startup.md, "Where the loading time goes").
//!
//! The exe is an MSVC debug build. Its assertion routine 0x4CE1C0 (`this` = the log object 0x6C3568; arguments: a
//! condition byte, the source file name, the line; `ret 0xC`; every caller goes through the thunk 0x407AD1, 567
//! call sites) sets up an 800-byte frame filled with 0xCC, a security cookie and the run-time stack-variable check
//! (0x62B299) even when the condition holds, and then does nothing else. Only a failed condition does real work
//! (formats the message, logs it, 0x409160).
//!
//! Behind the LOADING bar, 0x60F0B0 looks up each of the 9 998 narrative entries by name with a linear search
//! (0x565FC0 walking the text directory through 0x565E30 and a string compare per candidate), and each step of
//! that search runs about seven assertions. On the rig the assertion frames alone were about 60 % of the
//! game's CPU samples during the loading screen.
//!
//! With `enabled`, a short stub in front of 0x4CE1C0 returns at once when the condition byte is non-zero, and
//! goes on into the original routine otherwise. A passing assertion had no effect outside its own stack frame
//! (it returns with EAX = the condition byte and EDX unchanged; the stub does the same), so nothing the game loads
//! or does changes; failed assertions are handled as before. The stub doesn't leave the routine's 0xCC-filled
//! frame in the dead stack below the caller: every function of this /RTCs build fills its own locals with 0xCC on
//! entry, so none reads what an earlier call left there. Tried in s22: filling it anyway took the main menu from
//! ~3.4 s back to ~6.1 s (game clock). It applies to every
//! assertion in the game, not only at launch.
//!
//! After each entry the loop (0x4CA8A5..0x4CA965) redraws the LOADING bar and copies the whole screen to the
//! window (0x4CA8D0..0x4CA955): 9 998 screen copies, far more than a monitor shows. `loading_bar_fps` (default 60)
//! lets the bar be redrawn at most that many times a second: between redraws the loop jumps from 0x4CA8D0 straight
//! to its counter at 0x4CA956 (the stack is the same at both points). The registration itself still runs for
//! every entry, and the full bar after the loop (0x4CA96B) is drawn as before. 0 redraws after every entry.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "fast-load",
    about: "Shorter loading screen: internal checks that pass cost nothing (everywhere in the game), and the LOADING bar is redrawn at most 60 times a second.",
    enabled: true,
    defaults: "# Redraw the LOADING bar at most this many times a second (0 = after every entry, as the game does).\n\
               loading_bar_fps = 60",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The assertion routine (thiscall: condition byte, file, line; `ret 0xC`).
const ASSERT: u32 = 0x004C_E1C0;
/// Its prologue: `push ebp; mov ebp, esp; sub esp, 0x320`.
const ASSERT_PROLOGUE: [u8; 9] = [0x55, 0x8B, 0xEC, 0x81, 0xEC, 0x20, 0x03, 0x00, 0x00];

static ASSERT_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// Loading loop: `call 0x404F52` (thunk of 0x4E0460), the first call of the bar redraw.
const BAR_DRAW: u32 = 0x004C_A8D0;
const BAR_DRAW_OLD: [u8; 5] = [0xE8, 0x7D, 0xA6, 0xF3, 0xFF];
/// Loading loop: the entry counter (`mov eax, [ebp-0x80]; add eax, 1`), where the redraw ends.
const LOOP_NEXT: u32 = 0x004C_A956;

static BAR_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOOP_NEXT_VA: AtomicUsize = AtomicUsize::new(0);
/// Minimum time between bar redraws, in microseconds.
static BAR_GAP_US: AtomicU64 = AtomicU64::new(0);
/// When the bar was last drawn (microseconds since `EPOCH`), `u64::MAX` before the first redraw.
static BAR_LAST_US: AtomicU64 = AtomicU64::new(u64::MAX);
static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Whether the bar is due: the first time, then once `BAR_GAP_US` has passed since the last redraw.
extern "C" fn bar_due() -> u32 {
    let now = EPOCH.get_or_init(Instant::now).elapsed().as_micros() as u64;
    let last = BAR_LAST_US.load(Ordering::Relaxed);
    if last == u64::MAX || now.saturating_sub(last) >= BAR_GAP_US.load(Ordering::Relaxed) {
        BAR_LAST_US.store(now, Ordering::Relaxed);
        1
    } else {
        0
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// In front of 0x4CE1C0: a set condition byte returns at once (popping the three arguments, as the routine
    /// does); a clear one goes on into the original with the stack and registers untouched.
    #[unsafe(naked)]
    pub extern "C" fn assert_stub() {
        core::arch::naked_asm!(
            // EAX = the condition byte, as the routine leaves it on this path (callers are void calls; kept anyway).
            "movzx eax, byte ptr [esp + 4]",
            "test eax, eax",
            "je 2f",
            "ret 12",
            "2:",
            "jmp dword ptr [{t}]",
            t = sym ASSERT_TRAMP,
        )
    }

    /// At 0x4CA8D0: the redraw (the replaced call, then on at 0x4CA8D5) when `bar_due`, else on at the counter
    /// 0x4CA956. Registers and the stack are kept either way (popad leaves the flags of the test).
    #[unsafe(naked)]
    pub extern "C" fn bar_stub() {
        core::arch::naked_asm!(
            "pushad",
            "call {f}",
            "test eax, eax",
            "popad",
            "je 2f",
            "jmp dword ptr [{t}]",
            "2:",
            "jmp dword ptr [{n}]",
            f = sym bar_due,
            t = sym BAR_TRAMP,
            n = sym LOOP_NEXT_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
fn init(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the stub keeps the routine's convention (see above); the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            ASSERT,
            &ASSERT_PROLOGUE,
            detours::assert_stub as *const () as usize,
        )?
    };
    ASSERT_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("passing assertions return at once");
    let fps = ctx.int("loading_bar_fps").unwrap_or(60);
    if fps > 0 {
        BAR_GAP_US.store(1_000_000 / fps.min(1000) as u64, Ordering::Relaxed);
        LOOP_NEXT_VA.store(ctx.va(LOOP_NEXT), Ordering::Relaxed);
        // SAFETY: the stub keeps registers and stack; both targets are stored before the game runs.
        let t = unsafe {
            ctx.hook(
                BAR_DRAW,
                &BAR_DRAW_OLD,
                detours::bar_stub as *const () as usize,
            )?
        };
        BAR_TRAMP.store(t, Ordering::Relaxed);
        ctx.log(&format!("loading bar redrawn at most {fps} times a second"));
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn init(_ctx: &mut ModCtx) -> Result<(), String> {
    Err("needs the 32-bit game".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["loading_bar_fps"].as_integer(), Some(60));
    }
}
