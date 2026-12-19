//! The game-thread side (docs/re/side-panels-data.md section 1): which exploring screen is alive, and requests from the
//! panels that must run on the game thread.
//!
//! - **The exploring screen `S`** is made per adventure and deleted when the adventure loop 0x5A4140 returns; no
//!   global holds it. A detour on that loop publishes `S` on entry and withdraws it before returning, so the
//!   window thread may follow `S` (and what hangs off it: the map, the message pane) only while [`screen`] gives
//!   it. A read can still race the game thread's own writes (values mid-update); readers must tolerate that.
//! - **Requests** ([`request`]) run right after the exploring pass 0x5A3900 (the place key-map runs its action
//!   keys), i.e. on the game thread between passes, only while exploring (not in a modal window, not in a fight).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

#[cfg_attr(not(target_arch = "x86"), allow(unused_imports))]
use grim_runtime::{ModCtx, guard};

#[cfg_attr(not(target_arch = "x86"), allow(unused_imports))]
use crate::ID;

/// The adventure loop (fastcall `S`): sets `S+0x2E2 = 1` and runs passes until it is 0.
pub const ADVENTURE_LOOP: u32 = 0x005A_4140;
/// push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC (4 + 7 bytes).
pub const ADVENTURE_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];

/// The live exploring screen, 0 outside the adventure loop.
static SCREEN: AtomicUsize = AtomicUsize::new(0);
/// Adventure loop entries and exits so far (a new game or a load starts a new one; the screen's address may
/// repeat). Bumped on exit too, so data kept for the old adventure is dropped before the next loop starts.
static ADVENTURES: AtomicU32 = AtomicU32::new(0);

/// Counts adventure loop entries and exits: a change means the adventure ended or a new one began.
pub fn adventure() -> u32 {
    ADVENTURES.load(Ordering::Acquire)
}

/// Something a panel asks the game to do (run on the game thread after an exploring pass).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Open the review screen for the character in record `k` (0..8): the panel dispatcher 0x597840(S, panel, 0)
    /// as a click on that character's portrait would (party panel; side-panels-data.md section 2).
    Review(usize),
    /// Open the game's own F3 map for the party's area (map panel; side-panels-data.md section 4).
    Map,
    /// Look up area `a`'s name (`@CHKPOINTS`) for the map panel's title.
    AreaName(u8),
    /// The quick-use bar: character `who` USEs an item of kind (id, identified) (quick/live.rs).
    Use { id: u16, ident: bool, who: Who },
    /// The quick-use bar: an item was chosen; the message box asks for the character.
    Prompt(u16, bool),
}

/// Who a quick-bar use is for: a party record (the party panel's rows) or a screen panel (a portrait click).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Record(usize),
    Panel(usize),
}

static REQUESTS: Mutex<Vec<Request>> = Mutex::new(Vec::new());

/// When the last exploring pass ended (ms since [`EPOCH`], 0 = none yet). A click request made while no pass runs (a
/// fight, a modal window such as the map or the review screen) is dropped instead of firing when exploring
/// resumes.
static PASS_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
/// A request counts only if a pass ended this recently. Passes run back to back while exploring, but one with a
/// step or turn in it lasts its animation (a held turn key: ~0.3 s a pass, s62 rig), so 250 ms dropped clicks
/// made while moving; a modal window or a fight lasts seconds.
const PASS_FRESH_MS: u64 = 1000;

fn now_ms() -> u64 {
    EPOCH
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
        + 1
}

/// Queues a request; requests that are already waiting are not doubled, and none is queued while the
/// exploring passes are not running (see [`PASS_MS`]).
pub fn request(r: Request) -> bool {
    // Clicks only: a lookup (area name) waits for the next pass whenever it comes (s62: the map's first request,
    // made before any pass had run, was dropped and the title never got its name).
    let click = matches!(
        r,
        Request::Review(_) | Request::Map | Request::Use { .. } | Request::Prompt(..)
    );
    let last = PASS_MS.load(Ordering::Relaxed);
    if click && (last == 0 || now_ms().saturating_sub(last) > PASS_FRESH_MS) {
        return false;
    }
    let mut q = REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
    if !q.contains(&r) && q.len() < 8 {
        q.push(r);
    }
    true
}

/// An exploring pass ended within the last second (exploring, not a fight or a window of its own).
pub fn pass_fresh() -> bool {
    let last = PASS_MS.load(Ordering::Relaxed);
    last != 0 && now_ms().saturating_sub(last) <= PASS_FRESH_MS
}

/// The exploring screen while its adventure loop runs and it is in play (`S+0x2E2 == 1`), else None.
pub fn screen() -> Option<usize> {
    let s = SCREEN.load(Ordering::Acquire);
    if s == 0 {
        return None;
    }
    // SAFETY: published by the game thread for the loop's whole run; withdrawn before the screen is deleted.
    let ready = unsafe { ((s + grim_runtime::addr::EXPLORE_READY) as *const u8).read_volatile() };
    (ready == 1).then_some(s)
}

/// The party block `G` (allocated once at start-up, never moved), or None before that.
pub fn party_block() -> Option<usize> {
    #[cfg(target_arch = "x86")]
    {
        // SAFETY: a global of the exe.
        let g = unsafe {
            (grim_runtime::va(grim_runtime::addr::PARTY_PTR) as *const usize).read_volatile()
        };
        (g != 0).then_some(g)
    }
    #[cfg(not(target_arch = "x86"))]
    None
}

/// Reads a `T` at `addr` (game memory; volatile, unaligned allowed).
///
/// # Safety
/// `addr` must be readable for `size_of::<T>()` bytes.
pub unsafe fn rd<T: Copy>(addr: usize) -> T {
    // SAFETY: the caller's.
    unsafe { (addr as *const T).read_unaligned() }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    pub static LOOP_TRAMP: AtomicUsize = AtomicUsize::new(0);
    pub static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);

    type LoopFn = unsafe extern "fastcall" fn(usize) -> u64;
    type ExploreFn = unsafe extern "thiscall" fn(usize) -> u64;
    /// The panel dispatcher (thiscall `S`; panel index, event; `ret 8`).
    type DispatchFn = unsafe extern "thiscall" fn(usize, u32, u32) -> u32;
    const PANEL_DISPATCH: u32 = 0x0059_7840;

    pub unsafe extern "fastcall" fn adventure_loop(s: usize) -> u64 {
        ADVENTURES.fetch_add(1, Ordering::AcqRel);
        SCREEN.store(s, Ordering::Release);
        grim_runtime::log(&format!("{ID}: adventure loop entered (screen {s:#x})"));
        // SAFETY: the trampoline runs the original with the same argument.
        let r = unsafe {
            let f: LoopFn = std::mem::transmute(LOOP_TRAMP.load(Ordering::Relaxed));
            f(s)
        };
        SCREEN.store(0, Ordering::Release);
        ADVENTURES.fetch_add(1, Ordering::AcqRel);
        grim_runtime::log(&format!("{ID}: adventure loop left"));
        REQUESTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        crate::panels::map::clear_route();
        r
    }

    pub unsafe extern "thiscall" fn explore_pass(s: usize) -> u64 {
        // SAFETY: the trampoline runs the original with the same `this`.
        let r = unsafe {
            let f: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
            f(s)
        };
        guard::call_or(ID, || after_pass(s), || ());
        r
    }

    fn after_pass(s: usize) {
        let now = now_ms();
        let prev = PASS_MS.swap(now, Ordering::Relaxed);
        crate::panels::info::on_pass();
        crate::panels::map::on_pass(s);
        crate::quick::live::on_pass(s);
        let todo: Vec<Request> =
            std::mem::take(&mut *REQUESTS.lock().unwrap_or_else(|e| e.into_inner()));
        // A long pass ran a modal window (or a fight): clicks made before it are stale. Lookups still run: the map
        // asks for an area's name once, so a lookup dropped here left its title "MAP" for that area (s70 rig: a
        // console WARP, whose window ran inside the pass, then a step into Kublai Axis).
        let stale = now.saturating_sub(prev) > PASS_FRESH_MS;
        for r in todo {
            if stale && !matches!(r, Request::AreaName(_)) {
                continue;
            }
            match r {
                Request::Review(k) => review(s, k),
                Request::Map => crate::panels::map::open_map(s),
                Request::AreaName(a) => crate::panels::map::look_up_name(a),
                Request::Use { id, ident, who } => crate::quick::live::use_item(s, id, ident, who),
                Request::Prompt(id, ident) => crate::quick::live::prompt(id, ident),
            }
        }
    }

    /// Opens the review screen for record `k` through the panel dispatcher, as the portrait click does: only
    /// exploring (play mode 0), with the game's own checks.
    fn review(s: usize, k: usize) {
        use grim_runtime::addr::{
            PANEL_RECORD, PARTY_PTR, RECORD_FLAGS, RECORD_SIZE, SCREEN_PANELS,
        };
        // SAFETY: on the game thread inside a pass of the live screen `s`; reads of the party block and the
        // screen's eight panel pointers.
        unsafe {
            if rd::<u8>(s + grim_runtime::addr::EXPLORE_READY) != 1 {
                return;
            }
            let g: usize = rd(grim_runtime::va(PARTY_PTR));
            if g == 0 || rd::<u16>(g + 0x4C10) != 0 {
                return;
            }
            let rec = g + k * RECORD_SIZE;
            if rd::<u32>(rec + RECORD_FLAGS) & 2 == 0 {
                return;
            }
            // The panel showing record k (records are not in screen order).
            let Some(i) = (0..8u32).find(|&i| {
                let p: usize = rd(s + SCREEN_PANELS + 4 * i as usize);
                p != 0 && rd::<usize>(p + PANEL_RECORD) == rec
            }) else {
                return;
            };
            let f: DispatchFn = std::mem::transmute(grim_runtime::va(PANEL_DISPATCH));
            f(s, i, 0);
        }
    }
}

/// Hooks the adventure loop and the exploring pass.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact conventions of what they replace and call the originals.
    unsafe {
        let t = ctx.hook(
            ADVENTURE_LOOP,
            &ADVENTURE_PROLOGUE,
            detours::adventure_loop as *const () as usize,
        )?;
        detours::LOOP_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            grim_runtime::addr::EXPLORE_PASS,
            &grim_runtime::addr::EXPLORE_PASS_PROLOGUE,
            detours::explore_pass as *const () as usize,
        )?;
        detours::EXPLORE_TRAMP.store(t, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}
