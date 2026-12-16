//! cpu-trim: the game uses less CPU for the same picture and the same timing (docs/findings/frame-cost.md,
//! "CPU trim").
//!
//! `sleep_waits`: the game times its pauses (each frame of a step or turn, a bump, the loading screen's
//! pauses) by spinning on its clock, the `GetTickCount` wrapper 0x60D770 (through the thunk 0x407680), until a
//! deadline in a local: `call 0x407680; cmp; jae/jbe out; jmp back`, nothing else in the loop. Holding a move key
//! kept a whole core busy. The 26 loops of that exact form (listed in `WAITS`) become `push deadline; call
//! wait_until`, which returns the same way (the clock's first reading at or past the deadline, in EAX) but
//! sleeps in between: it reads the game's own clock (so fast-combat's stepped animation clock counts) once a
//! millisecond, with a 1 ms `Sleep` between readings. Under Proton Hotfix 11 that clock is not a 1 ms clock: it
//! moves in ~16 ms ticks with an odd smaller update in between (measured, frame-cost.md), so a reading each
//! millisecond returns the same value the spin would, at most about a millisecond later in real time, and the
//! game's next deadline (that value plus N) is the same. Only under Wine: Windows can't be tested here (its
//! `Sleep(1)` also depends on the timer period), so the waits stay as they are there. Loops that do other work
//! while waiting (a redraw or a call per pass) are left alone. A site whose bytes differ (another mod's change)
//! keeps spinning; the log says how many sleep. `spin_waits_for_stats = true` (tests only) makes the patched
//! waits spin like the game's, for comparing `stats_secs` lines.
//!
//! `sky_copy`: the 3D view's scrolling sky layer 0x616EB0 copies its 540×450 image onto the layer each frame,
//! skipping colour 0, shifted right by the scroll offset (object +0xC9) with wrap-around, and computes the
//! wrapped column with a division per pixel. From 0x616F6D its two loops (450 rows of 540 pixels) are replaced by
//! `sky_rows`, the same copy in two straight runs per row; the result is byte for byte the same (unit tests
//! check it against the original loop, `sky_rows_reference`). An offset outside 0..540 (never seen) runs the
//! original arithmetic. `sky_check_frames = N` (not in the defaults; for tests) runs the original loop on a copy
//! of the layer for the first N frames as well and logs how many differed.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use grim_runtime::{ModCtx, ModDef, guard};

pub static MOD: ModDef = ModDef {
    id: "cpu-trim",
    about: "Less CPU use for the same picture and timing: the game's timed pauses sleep instead of keeping a core busy, and the sky is drawn more cheaply.",
    enabled: true,
    defaults: "# The game's timed pauses (each frame of a step or turn, a bump, loading) read the clock once a\n\
               # millisecond and sleep in between instead of keeping a core busy; the timing stays the same.\n\
               # Under Proton/Wine only (on Windows the pauses stay as they are).\n\
               sleep_waits = true\n\
               # Draw the 3D view's scrolling sky without a division per pixel (the same picture).\n\
               sky_copy = true\n\
               # Every N seconds, log the timed pauses: how many, how far past their deadline (0 = off).\n\
               stats_secs = 0",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Thunk of the game's clock 0x60D770 (cdecl, no arguments, the time in EAX).
const CLOCK_THUNK: u32 = 0x0040_7680;

/// A spin wait: `call 0x407680` (`E8` + rel32), then `cmp [ebp+d], eax; jbe out` (39 45/85) or
/// `cmp eax, [ebp+d]; jae out` (3B 45/85), then `jmp` back to the call. Both leave when clock >= [ebp+d]
/// (unsigned). `disp` is the deadline's offset from EBP; `long` marks a 32-bit displacement (15 bytes, else 12).
struct Wait {
    at: u32,
    disp: i32,
    long: bool,
    /// The comparison's opcode: 0x39 (`cmp [m], eax` + `jbe`) or 0x3B (`cmp eax, [m]` + `jae`).
    op: u8,
}

const fn w(at: u32, op: u8, disp: i32, long: bool) -> Wait {
    Wait { at, disp, long, op }
}

/// Every loop of that form in the exe (a scan of .text for the call followed by these bytes); found in the
/// loading screen (0x4CA380, the splash and minimum waits skip-intro shortens), the exploring view's moves (0x597F10,
/// 0x5980A0 the bump, 0x598490 steps, turns, side-steps), and routines not decoded `[?]` (0x4E08A0, 0x570430..0x58BA80,
/// 0x5DFDE0, 0x5E0460; none ran in a fight on the rig).
const WAITS: [Wait; 26] = [
    w(0x004C_A6BE, 0x39, -0xA4, true),
    w(0x004C_A991, 0x39, -0xA4, true),
    w(0x004E_0A57, 0x3B, -0x20, false),
    w(0x0057_0FD9, 0x3B, -0x08, false),
    w(0x0057_8514, 0x3B, -0x20, false),
    w(0x0057_DD48, 0x3B, -0xB0, true),
    w(0x0057_DECD, 0x3B, -0xB0, true),
    w(0x0058_68FC, 0x39, -0x4C, false),
    w(0x0058_69F5, 0x39, -0x4C, false),
    w(0x0058_6BED, 0x39, -0x48, false),
    w(0x0058_B465, 0x3B, -0x30, false),
    w(0x0058_B6E5, 0x3B, -0x30, false),
    w(0x0058_B965, 0x3B, -0x30, false),
    w(0x0058_BA5E, 0x3B, -0x0C, false),
    w(0x0059_7FFD, 0x3B, -0x1C, false),
    w(0x0059_81B8, 0x3B, -0x2C, false),
    w(0x0059_8602, 0x39, -0x08, false),
    w(0x0059_8753, 0x39, -0x08, false),
    w(0x0059_8828, 0x39, -0x08, false),
    w(0x0059_88FD, 0x39, -0x08, false),
    w(0x0059_8A3C, 0x39, -0x08, false),
    w(0x0059_8B7B, 0x39, -0x08, false),
    w(0x005E_0066, 0x3B, -0x84, true),
    w(0x005E_0316, 0x3B, -0x84, true),
    w(0x005E_06D7, 0x3B, -0x80, false),
    w(0x005E_08F9, 0x3B, -0x80, false),
];

impl Wait {
    fn len(&self) -> usize {
        if self.long { 15 } else { 12 }
    }

    /// The loop's bytes as the exe has them.
    fn original(&self) -> Vec<u8> {
        let mut b = vec![0xE8];
        b.extend_from_slice(&rel32(self.at, CLOCK_THUNK).to_le_bytes());
        b.push(self.op);
        if self.long {
            b.push(0x85);
            b.extend_from_slice(&self.disp.to_le_bytes());
        } else {
            b.push(0x45);
            b.push(self.disp as i8 as u8);
        }
        b.extend_from_slice(&[if self.op == 0x39 { 0x76 } else { 0x73 }, 0x02, 0xEB]);
        b.push(-(self.len() as i8) as u8);
        b
    }

    /// `push dword [ebp+disp]; call target` (target at its live address `target`, this site live at `live`),
    /// padded with a multi-byte NOP to the loop's length.
    fn replacement(&self, live: u32, target: u32) -> Vec<u8> {
        let mut b = vec![0xFF];
        if self.long {
            b.push(0xB5);
            b.extend_from_slice(&self.disp.to_le_bytes());
        } else {
            b.push(0x75);
            b.push(self.disp as i8 as u8);
        }
        let call_at = live + b.len() as u32;
        b.push(0xE8);
        b.extend_from_slice(&rel32(call_at, target).to_le_bytes());
        b.extend_from_slice(&[0x0F, 0x1F, 0x40, 0x00]); // nop dword [eax+0]: never executed (the call's return)
        debug_assert_eq!(b.len(), self.len());
        b
    }
}

/// rel32 of a 5-byte call or jump at `from` to `to`.
fn rel32(from: u32, to: u32) -> i32 {
    to.wrapping_sub(from.wrapping_add(5)) as i32
}

/// Sky layer 0x616EB0 at 0x616F6D: `mov dword [ebp-0x14], 0`, the start of the row loop. Locals there: [ebp-4]
/// the sky object, [ebp-8] the source image, [ebp-0xC] the layer. After the loops: 0x61702B (`pop edi`, the
/// epilogue).
const SKY_LOOP: u32 = 0x0061_6F6D;
const SKY_LOOP_OLD: [u8; 7] = [0xC7, 0x45, 0xEC, 0x00, 0x00, 0x00, 0x00];
const SKY_DONE: u32 = 0x0061_702B;
/// Sky object: the scroll offset (i32, column of the layer where the image's first column goes).
const SKY_OFFSET: usize = 0xC9;
const SKY_W: usize = 540;
const SKY_H: usize = 450;

const ID: &str = "cpu-trim";

static CLOCK_VA: AtomicUsize = AtomicUsize::new(0);
static SKY_DONE_VA: AtomicUsize = AtomicUsize::new(0);
static SKY_CHECK_FRAMES: AtomicU32 = AtomicU32::new(0);
static SKY_CHECK_LEFT: AtomicU32 = AtomicU32::new(0);
static SKY_CHECK_BAD: AtomicU32 = AtomicU32::new(0);
/// `spin_waits_for_stats` (tests only): the patched waits spin as the game's do, so `stats_secs` can compare.
static SPIN_FOR_STATS: AtomicBool = AtomicBool::new(false);
static STATS_US: AtomicU64 = AtomicU64::new(0);
static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn now_us() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_micros() as u64
}

// ---- sky ----

/// The game's loop, as it is: per row, the column starts at `off` and steps `(c + 1) % 540` (signed) after each
/// pixel; non-zero source pixels are written at `row + c`.
///
/// # Safety
/// `src` readable for 540×450 bytes; every `dst + row*540 + c` the loop reaches writable.
unsafe fn sky_rows_reference(mut src: *const u8, mut dst: *mut u8, off: i32) {
    for _ in 0..SKY_H {
        let mut c = off;
        for _ in 0..SKY_W {
            // SAFETY: by the caller.
            unsafe {
                let p = *src;
                src = src.add(1);
                if p != 0 {
                    *dst.offset(c as isize) = p;
                }
            }
            c = (c + 1) % SKY_W as i32;
        }
        // SAFETY: by the caller.
        dst = unsafe { dst.add(SKY_W) };
    }
}

/// Copies `src`'s non-zero bytes over `dst`.
fn keyed_copy(dst: &mut [u8], src: &[u8]) {
    for (d, &s) in dst.iter_mut().zip(src) {
        *d = if s != 0 { s } else { *d };
    }
}

/// The same copy for an offset in 0..540: source columns 0..540-off land at off..540, the rest at 0..off.
fn sky_rows_fast(src: &[u8], dst: &mut [u8], off: usize) {
    let split = SKY_W - off;
    let (rows, _) = src.as_chunks::<SKY_W>();
    let (layer, _) = dst.as_chunks_mut::<SKY_W>();
    for (s, d) in rows.iter().zip(layer.iter_mut()).take(SKY_H) {
        keyed_copy(&mut d[off..], &s[..split]);
        keyed_copy(&mut d[..off], &s[split..]);
    }
}

/// Called from the stub at 0x616F6D in place of the two loops.
extern "system" fn sky_rows(src: *const u8, dst: *mut u8, obj: *const u8) {
    // SAFETY: the sky object's scroll offset (unaligned field).
    let off = unsafe { obj.add(SKY_OFFSET).cast::<i32>().read_unaligned() };
    let n = SKY_W * SKY_H;
    let (s0, d0) = (src as usize, dst as usize);
    let apart = s0 + n <= d0 || d0 + n <= s0;
    if (0..SKY_W as i32).contains(&off) && apart {
        // SAFETY: the game reads 540×450 source bytes and writes inside 540×450 layer bytes from these pointers
        // for an offset in 0..540; the two don't overlap (checked).
        let (s, d) = unsafe {
            (
                std::slice::from_raw_parts(src, n),
                std::slice::from_raw_parts_mut(dst, n),
            )
        };
        let done = guard::call(ID, || {
            let check = SKY_CHECK_LEFT.load(Ordering::Relaxed) > 0;
            let before = check.then(|| d.to_vec());
            sky_rows_fast(s, d, off as usize);
            if let Some(mut want) = before {
                // SAFETY: a copy of the layer, 540×450 bytes; the offset is in 0..540.
                unsafe { sky_rows_reference(src, want.as_mut_ptr(), off) };
                sky_check(want == d);
            }
        });
        if done.is_some() {
            return;
        }
    }
    // SAFETY: the game's own loop, with its own reach.
    unsafe { sky_rows_reference(src, dst, off) };
}

/// `sky_check_frames`: counts frames where the fast copy matched the game's loop (run on a copy of the layer),
/// and logs the tally when the last one is done.
fn sky_check(same: bool) {
    if !same {
        SKY_CHECK_BAD.fetch_add(1, Ordering::Relaxed);
    }
    if SKY_CHECK_LEFT.fetch_sub(1, Ordering::Relaxed) == 1 {
        grim_runtime::log(&format!(
            "{ID}: sky check: {} frames compared with the game's loop, {} differed",
            SKY_CHECK_FRAMES.load(Ordering::Relaxed),
            SKY_CHECK_BAD.load(Ordering::Relaxed)
        ));
    }
}

// ---- waits ----

#[cfg(windows)]
mod sys {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn Sleep(ms: u32);
        fn GetModuleHandleA(name: *const u8) -> *mut core::ffi::c_void;
        fn GetProcAddress(
            module: *mut core::ffi::c_void,
            name: *const u8,
        ) -> *mut core::ffi::c_void;
    }
    pub fn sleep(ms: u32) {
        // SAFETY: plain Win32 call.
        unsafe { Sleep(ms) }
    }
    /// True under Wine (ntdll exports `wine_get_version`).
    pub fn is_wine() -> bool {
        // SAFETY: plain Win32 calls with NUL-terminated names.
        unsafe {
            let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
            !ntdll.is_null()
                && !GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_null()
        }
    }
}
#[cfg(not(windows))]
mod sys {
    pub fn sleep(ms: u32) {
        std::thread::sleep(std::time::Duration::from_millis(ms.into()));
    }
    pub fn is_wine() -> bool {
        false
    }
}

fn clock() -> u32 {
    type ClockFn = unsafe extern "C" fn() -> u32;
    // SAFETY: the game's clock thunk (cdecl, no arguments), stored before any wait is patched in.
    unsafe {
        let f: ClockFn = std::mem::transmute(CLOCK_VA.load(Ordering::Relaxed));
        f()
    }
}

/// Replaces a spin wait: returns the first clock reading at or past `deadline` (unsigned, as the game compares).
/// If the mod has failed (a panic), the game's own spin.
extern "system" fn wait_until(deadline: u32) -> u32 {
    guard::call_or(
        ID,
        || wait(deadline, SPIN_FOR_STATS.load(Ordering::Relaxed)),
        || spin_until(deadline),
    )
}

fn spin_until(deadline: u32) -> u32 {
    loop {
        let now = clock();
        if now >= deadline {
            return now;
        }
    }
}

/// Waits for the clock to reach `deadline`, reading it every millisecond (`spin`: as the game does, without
/// sleeping; for the stats' comparison only). Under Proton the clock follows a ~16 ms tick, with an odd update
/// in between, so a reading each millisecond sees the same value the spin would, at most about a millisecond
/// later in real time.
fn wait(deadline: u32, spin: bool) -> u32 {
    let first = clock();
    if first >= deadline {
        return first;
    }
    let every = STATS_US.load(Ordering::Relaxed);
    let t0 = Instant::now();
    let mut prev_t = t0;
    let mut gap = 0;
    let mut sleeps = 0;
    let now = loop {
        let now = clock();
        if every > 0 {
            let t = Instant::now();
            gap = t.duration_since(prev_t).as_micros() as u64;
            prev_t = t;
        }
        if now >= deadline {
            break now;
        }
        if !spin {
            sys::sleep(1);
            sleeps += 1;
        }
    };
    if every > 0 {
        tally(
            WaitTally {
                waits: 1,
                past_ms: (now - deadline) as u64,
                span_us: t0.elapsed().as_micros() as u64,
                sleeps,
                end_gap_us: gap,
            },
            every,
        );
    }
    now
}

/// `stats_secs` counters.
#[derive(Default, Clone, Copy)]
struct WaitTally {
    waits: u64,
    /// How far past the deadline the returned readings were, in clock ms (the clock's own steps).
    past_ms: u64,
    span_us: u64,
    sleeps: u64,
    /// Real time between the last two clock readings of a wait (the most the wait ended after the clock reached
    /// the deadline; a spin's is about 0): the longest.
    end_gap_us: u64,
}

static TALLY: Mutex<(WaitTally, u64)> = Mutex::new((
    WaitTally {
        waits: 0,
        past_ms: 0,
        span_us: 0,
        sleeps: 0,
        end_gap_us: 0,
    },
    0,
));

fn tally(w: WaitTally, every: u64) {
    let Ok(mut g) = TALLY.lock() else { return };
    let (t, last) = &mut *g;
    t.waits += w.waits;
    t.past_ms += w.past_ms;
    t.span_us += w.span_us;
    t.sleeps += w.sleeps;
    t.end_gap_us = t.end_gap_us.max(w.end_gap_us);
    let now = now_us();
    if now.saturating_sub(*last) >= every {
        *last = now;
        let s = std::mem::take(t);
        grim_runtime::log(&format!(
            "{ID}: last {} s: {} waits ({} ms, {} sleeps), readings past the deadline by {:.1} ms on average, \
             ended at most {} us after the reading changed{}",
            every / 1_000_000,
            s.waits,
            s.span_us / 1000,
            s.sleeps,
            s.past_ms as f64 / s.waits.max(1) as f64,
            s.end_gap_us,
            if SPIN_FOR_STATS.load(Ordering::Relaxed) {
                " (spinning, for comparison)"
            } else {
                ""
            }
        ));
    }
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;

    /// At 0x616F6D: `sky_rows(src, layer, object)`, then on at the epilogue 0x61702B. EBX, ESI, EDI and EBP are
    /// kept by the call (stdcall), and ESP is as at 0x616F6D.
    #[unsafe(naked)]
    pub extern "C" fn sky_stub() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 4]",
            "push dword ptr [ebp - 0xC]",
            "push dword ptr [ebp - 8]",
            "call {f}",
            "jmp dword ptr [{d}]",
            f = sym sky_rows,
            d = sym SKY_DONE_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let secs = ctx.int("stats_secs").unwrap_or(0).clamp(0, 3600) as u64;
    STATS_US.store(secs * 1_000_000, Ordering::Relaxed);
    if ctx.bool("sleep_waits") && !sys::is_wine() {
        // On Windows `GetTickCount` moves in ~15.6 ms steps; the sleeping plan assumes Wine's 1 ms clock and
        // Windows can't be tested here.
        ctx.log("timed waits: not under Wine, left as the game has them");
    } else if ctx.bool("sleep_waits") {
        CLOCK_VA.store(ctx.va(CLOCK_THUNK), Ordering::Relaxed);
        SPIN_FOR_STATS.store(ctx.bool("spin_waits_for_stats"), Ordering::Relaxed);
        let target = wait_until as *const () as u32;
        let mut done = 0;
        for wt in &WAITS {
            let live = ctx.va(wt.at) as u32;
            // A site another mod changed (or unexpected bytes) is left alone; the others still sleep.
            match ctx.patch(wt.at, &wt.original(), &wt.replacement(live, target)) {
                Ok(()) => done += 1,
                Err(e) => ctx.log(&format!("timed wait left spinning: {e}")),
            }
        }
        ctx.log(&format!(
            "{done} of {} timed waits sleep (the clock read once a millisecond)",
            WAITS.len()
        ));
    }
    if ctx.bool("sky_copy") {
        let frames = ctx.int("sky_check_frames").unwrap_or(0).clamp(0, 100_000) as u32;
        SKY_CHECK_FRAMES.store(frames, Ordering::Relaxed);
        SKY_CHECK_LEFT.store(frames, Ordering::Relaxed);
        SKY_DONE_VA.store(ctx.va(SKY_DONE), Ordering::Relaxed);
        // SAFETY: the stub never returns to the trampoline; it leaves the stack as at the hooked instruction and
        // goes on at the function's epilogue, stored before the game runs.
        unsafe {
            ctx.hook(
                SKY_LOOP,
                &SKY_LOOP_OLD,
                stubs::sky_stub as *const () as usize,
            )?
        };
        ctx.log("sky layer: copied in two runs a row");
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
        assert_eq!(t["sleep_waits"].as_bool(), Some(true));
        assert_eq!(t["sky_copy"].as_bool(), Some(true));
        assert_eq!(t["stats_secs"].as_integer(), Some(0));
    }

    /// The table's bytes match the scan of the exe (two of them, as found: one short, one long form).
    #[test]
    fn wait_bytes() {
        let short = WAITS.iter().find(|x| x.at == 0x0059_8602).unwrap();
        assert_eq!(
            short.original(),
            [
                0xE8, 0x79, 0xF0, 0xE6, 0xFF, 0x39, 0x45, 0xF8, 0x76, 0x02, 0xEB, 0xF4
            ]
        );
        let long = WAITS.iter().find(|x| x.at == 0x0057_DD48).unwrap();
        assert_eq!(
            long.original(),
            [
                0xE8, 0x33, 0x99, 0xE8, 0xFF, 0x3B, 0x85, 0x50, 0xFF, 0xFF, 0xFF, 0x73, 0x02, 0xEB,
                0xF1
            ]
        );
        let r = short.replacement(0x0059_8602, 0x1000_0000);
        assert_eq!(&r[..3], &[0xFF, 0x75, 0xF8]);
        assert_eq!(r[3], 0xE8);
        assert_eq!(
            i32::from_le_bytes(r[4..8].try_into().unwrap()),
            0x1000_0000 - (0x0059_8605 + 5)
        );
        let r = long.replacement(0x0057_DD48, 0x1000_0000);
        assert_eq!(&r[..6], &[0xFF, 0xB5, 0x50, 0xFF, 0xFF, 0xFF]);
        assert_eq!(r.len(), 15);
    }

    /// A tiny deterministic generator (no extra dependency).
    fn bytes(seed: u32, n: usize, zero_share: u32) -> Vec<u8> {
        let mut x = seed.wrapping_mul(2_654_435_761).max(1);
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                if x % 100 < zero_share {
                    0
                } else {
                    (x >> 8) as u8 | 1
                }
            })
            .collect()
    }

    #[test]
    fn sky_fast_equals_reference() {
        let n = SKY_W * SKY_H;
        for (seed, off) in [0usize, 1, 2, 17, 269, 270, 271, 538, 539]
            .into_iter()
            .enumerate()
        {
            let src = bytes(seed as u32 + 1, n, 40);
            let layer = bytes(seed as u32 + 100, n, 10);
            let mut a = layer.clone();
            // SAFETY: both buffers hold 540×450 bytes; an offset in 0..540 keeps the reference inside each row.
            unsafe { sky_rows_reference(src.as_ptr(), a.as_mut_ptr(), off as i32) };
            let mut b = layer.clone();
            sky_rows_fast(&src, &mut b, off);
            assert_eq!(a, b, "offset {off}");
            assert_ne!(a, layer, "offset {off}: the copy did something");
        }
    }

    #[test]
    fn sky_entry_equals_reference() {
        let n = SKY_W * SKY_H;
        let src = bytes(7, n, 30);
        let layer = bytes(8, n, 5);
        let mut obj = vec![0u8; 0x110];
        for off in [0i32, 123, 539] {
            obj[SKY_OFFSET..SKY_OFFSET + 4].copy_from_slice(&off.to_le_bytes());
            let mut a = layer.clone();
            // SAFETY: as above.
            unsafe { sky_rows_reference(src.as_ptr(), a.as_mut_ptr(), off) };
            let mut b = layer.clone();
            sky_rows(src.as_ptr(), b.as_mut_ptr(), obj.as_ptr());
            assert_eq!(a, b, "offset {off}");
        }
    }
}
