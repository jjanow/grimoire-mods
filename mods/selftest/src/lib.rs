//! Loader self-test (off by default; for developers). Proves each runtime mechanism in the real game and reports
//! numbers in `mods\loader.log`:
//! - import hook: counts the game's `Sleep` calls, `Sleep(200)` (the music restart's wait) apart;
//! - function hook: counts calls of the "is the music playing?" check at 0x490F10 (a naked stub, so the hooked
//!   function's calling convention doesn't matter);
//! - byte patch, with `skip_music_restart = true`: the `jne` at 0x609604 becomes `jmp`, so the per-frame sound
//!   update never restarts the music (docs: the music stall). Sleep(200) should then drop to zero.
//!
//! Every `report_secs` / 24 seconds it logs the counts since the last line, for `report_secs` seconds.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "selftest",
    about: "Loader self-test for developers: logs music checks and Sleep calls. Leave it off.",
    enabled: false,
    defaults: "skip_music_restart = false\nreport_secs = 120",
    init,
};

static SLEEP_ORIG: AtomicUsize = AtomicUsize::new(0);
static SLEEP_200: AtomicU32 = AtomicU32::new(0);
static SLEEP_OTHER: AtomicU32 = AtomicU32::new(0);
static CHECKS: AtomicU32 = AtomicU32::new(0);
static CHECK_TRAMP: AtomicUsize = AtomicUsize::new(0);

extern "system" fn sleep_detour(ms: u32) {
    if ms == 200 { &SLEEP_200 } else { &SLEEP_OTHER }.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the original `Sleep`, stored before the import slot was swapped.
    let orig: extern "system" fn(u32) =
        unsafe { std::mem::transmute(SLEEP_ORIG.load(Ordering::Relaxed)) };
    orig(ms)
}

/// Counts, then continues in the original function with every register and the stack untouched.
#[unsafe(naked)]
extern "C" fn check_detour() {
    core::arch::naked_asm!(
        "lock inc dword ptr [{n}]",
        "jmp dword ptr [{t}]",
        n = sym CHECKS,
        t = sym CHECK_TRAMP,
    )
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: `Sleep` is `void WINAPI Sleep(DWORD)`, matched by `sleep_detour`.
    let orig =
        unsafe { ctx.hook_import("KERNEL32.dll", "Sleep", sleep_detour as *const () as usize)? };
    SLEEP_ORIG.store(orig, Ordering::Relaxed);
    // push ebp; mov ebp, esp; sub esp, 8
    // SAFETY: the naked stub preserves every register and the stack. The trampoline is stored before the game runs.
    let tramp = unsafe {
        ctx.hook(
            0x0049_0F10,
            &[0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08],
            check_detour as *const () as usize,
        )?
    };
    CHECK_TRAMP.store(tramp, Ordering::Relaxed);
    if ctx.bool("skip_music_restart") {
        // jne 0x60961E -> jmp: skip the restart branch of the per-frame sound update.
        ctx.patch(0x0060_9604, &[0x75, 0x18], &[0xEB, 0x18])?;
        ctx.log("music restart skipped (0x609604 jne -> jmp)");
    }
    let secs = ctx.int("report_secs").unwrap_or(120).clamp(10, 3600) as u64;
    let id = ctx.id();
    // The thread starts once the loader lock is released, after DllMain.
    std::thread::Builder::new()
        .name("grim-selftest".into())
        .spawn(move || {
            let step = Duration::from_secs((secs / 24).max(5));
            let mut last = [0u32; 3];
            let mut t = Duration::ZERO;
            while t.as_secs() < secs {
                std::thread::sleep(step);
                t += step;
                let now = [
                    CHECKS.load(Ordering::Relaxed),
                    SLEEP_200.load(Ordering::Relaxed),
                    SLEEP_OTHER.load(Ordering::Relaxed),
                ];
                let d: Vec<u32> = now.iter().zip(last).map(|(a, b)| a - b).collect();
                last = now;
                grim_runtime::log(&format!(
                    "{id}: last {} s: music checks {}, Sleep(200) {}, other Sleep {}",
                    step.as_secs(),
                    d[0],
                    d[1],
                    d[2]
                ));
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
