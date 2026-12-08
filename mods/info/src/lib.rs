//! info: on-screen descriptions (PLAN 2.20, community R3/R11). Rest the pointer on anything on the character
//! review screen (an attribute, a skill, a review field, a resistance, a condition, an armour value, an equipment
//! slot) and a panel explains what it does in the game's code, with this character's numbers.
//!
//! The panel is drawn onto a copy of each frame as it goes to the window (`overlay`), so the game's own screen is
//! never touched. The review screen is recognised by its loop pass 0x4F7770 (one call per frame while it is
//! open); what is under the pointer comes from the screen's fixed layout (`review`).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod combat;
pub mod explore;
pub mod items;
pub mod overlay;
pub mod review;
pub mod skills;
pub mod snap;
pub mod texts;

use grim_runtime::{ModCtx, ModDef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

pub(crate) const ID: &str = "info";

pub static MOD: ModDef = ModDef {
    id: "info",
    about: "On-screen info: rest the pointer on a stat, skill, resistance, condition or armour value on the review screen to see what it does, with numbers.",
    enabled: true,
    defaults: "# How long the pointer rests on something before its description shows, in milliseconds.\n\
               delay_ms = 300\n\
               # Width of the description panel in game pixels (the picture is 1024 wide).\n\
               width = 330",
    init,
};

/// One pass of the review screen's loop (thiscall: screen, int* result; `ret 4`; al = keep going).
const REVIEW_PASS: u32 = 0x004F_7770;
const REVIEW_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Review screen object: the character record shown.
const REVIEW_RECORD: usize = 0x1C1;
/// Review screen object: the skill list (FListBox, "SKILL,BASE"). In a list: rows begin and end (0x14 bytes each,
/// the row's data at +0xC: here the `@SKILLS` id) and the first row shown (rig s34: one scroll step 0 -> 1).
const REVIEW_SKILLS: usize = 0x9D;
const LIST_BEGIN: usize = 0x95;
const LIST_END: usize = 0x99;
const LIST_TOP: usize = 0xE5;
const LIST_ROW: usize = 0x14;
const LIST_ROW_DATA: usize = 0xC;
/// Exploring screen: character panels (pcplate.cpp), their record and element widgets.
const PANELS: usize = 0x178;
const PANEL_RECORD: usize = 0xC1;
const PANEL_ELEMENTS: usize = 0xD1;
/// The pointer's latest position in game pixels.
const POINTER_X: u32 = 0x006C_311C;
const POINTER_Y: u32 = 0x006C_3120;

static NOTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// A line in the loader log the first time event `bit` happens (what works in a run, without a flood).
pub(crate) fn note_once(bit: u32, what: &str) {
    if NOTED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: {what}"));
    }
}

static REVIEW_TRAMP: AtomicUsize = AtomicUsize::new(0);
static DELAY_MS: AtomicU64 = AtomicU64::new(300);

struct Hover {
    /// The last text and when it was built.
    text: Option<(Instant, Option<(String, String)>)>,
    key: Option<(usize, Where)>,
    since: Instant,
}
static HOVER: Mutex<Option<Hover>> = Mutex::new(None);

fn read<T: Copy>(addr: usize) -> T {
    // SAFETY: callers pass addresses inside the game's image or a live game object.
    unsafe { (addr as *const T).read_unaligned() }
}

/// The skill shown in visible row `row` of the review screen's skill list.
fn skill_at(screen: usize, row: usize) -> Option<u8> {
    let list: usize = read(screen + REVIEW_SKILLS);
    if list == 0 {
        return None;
    }
    let (b, e): (usize, usize) = (read(list + LIST_BEGIN), read(list + LIST_END));
    let top: i32 = read(list + LIST_TOP);
    if b == 0 || e < b || top < 0 {
        return None;
    }
    let i = top as usize + row;
    if i >= (e - b) / LIST_ROW {
        return None;
    }
    let id: i32 = read(b + i * LIST_ROW + LIST_ROW_DATA);
    (1..=49).contains(&id).then_some(id as u8)
}

/// The item in the party list at `idx`, as a panel.
#[cfg(target_arch = "x86")]
fn bar_item(party: usize, idx: usize) -> Option<(String, String)> {
    let it = snap::read::item(party + explore::PARTY_ITEMS + 8 * idx)?;
    let d = items::describe(&it);
    let body = d
        .split_once('\n')
        .map_or(d.as_str(), |(_, b)| b)
        .to_string();
    Some((it.name.to_uppercase(), body))
}
#[cfg(not(target_arch = "x86"))]
fn bar_item(_: usize, _: usize) -> Option<(String, String)> {
    None
}

#[cfg(target_arch = "x86")]
fn snap_of(rec: usize) -> snap::Snap {
    snap::read::snap(rec)
}
#[cfg(not(target_arch = "x86"))]
fn snap_of(_: usize) -> snap::Snap {
    snap::Snap::default()
}

/// Where the pointer rests: a review screen topic or an exploring screen panel part, with the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Review(review::Topic),
    Explore(explore::Part),
}

/// The shared hover logic: a new key hides the panel and restarts the delay; a key held for `delay_ms` shows
/// `describe`'s text beside the pointer, renewed every pass (gone ~0.2 s after nobody asks any more).
fn hover(
    key: Option<(usize, Where)>,
    px: i32,
    py: i32,
    describe: impl FnOnce((usize, Where)) -> Option<(String, String)>,
) {
    let now = Instant::now();
    let Ok(mut h) = HOVER.lock() else { return };
    if h.as_ref().map(|x| x.key) != Some(key) {
        *h = Some(Hover {
            key,
            since: now,
            text: None,
        });
        overlay::hide();
        return;
    }
    let Some(hv) = h.as_ref() else { return };
    let Some(k) = hv.key else { return };
    if now.duration_since(hv.since).as_millis() < u128::from(DELAY_MS.load(Ordering::Relaxed)) {
        return;
    }
    // The text is rebuilt four times a second (values can change while it shows: a point spent, a tick of
    // regeneration); in between the last text is renewed.
    let fresh = hv
        .text
        .as_ref()
        .filter(|(at, _)| now.duration_since(*at).as_millis() < 250)
        .map(|(_, t)| t.clone());
    let text = match fresh {
        Some(t) => t,
        None => {
            drop(h);
            let t = describe(k);
            let Ok(mut h) = HOVER.lock() else { return };
            if let Some(hv) = h.as_mut() {
                hv.text = Some((now, t.clone()));
            }
            t
        }
    };
    if let Some((title, body)) = text {
        overlay::show(
            overlay::Panel {
                title,
                body,
                near: (px, py),
            },
            200,
        );
    }
}

/// Called after every pass of the review loop.
fn after_review_pass(screen: usize) {
    note_once(0, "review screen seen");
    let px: i32 = read(grim_runtime::va(POINTER_X));
    let py: i32 = read(grim_runtime::va(POINTER_Y));
    let rec: usize = read(screen + REVIEW_RECORD);
    let topic = review::hit(px, py).and_then(|t| match t {
        review::Topic::SkillRow(r) => skill_at(screen, usize::from(r)).map(review::Topic::Skill),
        t => Some(t),
    });
    let key = topic.filter(|_| rec != 0).map(|t| (rec, Where::Review(t)));
    hover(key, px, py, |(rec, w)| match w {
        Where::Review(t) => texts::describe(t, &snap_of(rec)),
        Where::Explore(_) => None,
    });
}

static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WORKSHOP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PUMP_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Set while the Inventory Workshop's loop (0x620840) runs.
static IN_WORKSHOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The Inventory Workshop's loop (thiscall on the workshop object, no arguments; plain `ret`).
const WORKSHOP_RUN: u32 = 0x0062_0840;
const WORKSHOP_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The pump pass every screen's loop calls (cdecl, no arguments; music-fix hooks it too).
const PUMP_PASS: u32 = 0x004B_A180;
const PUMP_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];

/// After a pump pass while the workshop is open: an item in the grid under the pointer.
fn after_pump() {
    if !IN_WORKSHOP.load(Ordering::Relaxed) {
        return;
    }
    let px: i32 = read(grim_runtime::va(POINTER_X));
    let py: i32 = read(grim_runtime::va(POINTER_Y));
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    let mut key = None;
    if party != 0
        && let Some(i) = explore::workshop_cell(px, py)
    {
        let id: u16 = read(party + explore::PARTY_ITEMS + 8 * usize::from(i));
        if id != 0 && usize::from(i) < explore::PARTY_ITEM_COUNT {
            key = Some((party, Where::Explore(explore::Part::Bar(i))));
        }
    }
    hover(key, px, py, |(party, w)| match w {
        Where::Explore(explore::Part::Bar(idx)) => bar_item(party, usize::from(idx)),
        _ => None,
    });
    overlay::flush();
}

/// Called after every pass of the exploring screen: a character panel element under the pointer.
fn after_explore_pass(game: usize) {
    let ready: u8 = read(game + grim_runtime::addr::EXPLORE_READY);
    let px: i32 = read(grim_runtime::va(POINTER_X));
    let py: i32 = read(grim_runtime::va(POINTER_Y));
    let mut found = None;
    if ready == 1 {
        'outer: for c in 0..8 {
            let panel: usize = read(game + PANELS + 4 * c);
            if panel == 0 {
                continue;
            }
            for (n, part) in explore::ELEMENTS {
                let w: usize = read(panel + PANEL_ELEMENTS + 4 * n);
                if w == 0 {
                    continue;
                }
                let (x, y, ww, hh): (i32, i32, i32, i32) = (
                    read(w + 0x1C),
                    read(w + 0x20),
                    read(w + 0x24),
                    read(w + 0x28),
                );
                if px >= x && px < x + ww && py >= y && py < y + hh {
                    let rec: usize = read(panel + PANEL_RECORD);
                    if rec != 0 {
                        found = Some((rec, part));
                    }
                    break 'outer;
                }
            }
        }
    }
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    if ready == 1
        && found.is_none()
        && party != 0
        && let Some(k) = explore::bar_slot(px, py)
    {
        let first: u8 = read(party + explore::BAR_FIRST);
        let idx = usize::from(first) + usize::from(k);
        let id: u16 = read(party + explore::PARTY_ITEMS + 8 * idx);
        if idx < explore::PARTY_ITEM_COUNT && id != 0 {
            found = Some((party, explore::Part::Bar(idx as u8)));
        }
    }
    let key = found.map(|(r, p)| (r, Where::Explore(p)));
    hover(key, px, py, |(rec, w)| match w {
        Where::Explore(explore::Part::Bar(idx)) => bar_item(rec, usize::from(idx)),
        Where::Explore(p) => explore::describe(p, &snap_of(rec)),
        Where::Review(_) => None,
    });
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    pub type PassFn = unsafe extern "thiscall" fn(usize, usize) -> u32;
    pub type ExploreFn = unsafe extern "thiscall" fn(usize) -> u64;
    pub type WorkshopFn = unsafe extern "thiscall" fn(usize) -> u32;
    pub type PumpFn = unsafe extern "C" fn();

    pub unsafe extern "thiscall" fn workshop_run(ws: usize) -> u32 {
        IN_WORKSHOP.store(true, Ordering::Relaxed);
        // SAFETY: the trampoline runs the original with the same `this`.
        let r = unsafe {
            let f: WorkshopFn = std::mem::transmute(WORKSHOP_TRAMP.load(Ordering::Relaxed));
            f(ws)
        };
        IN_WORKSHOP.store(false, Ordering::Relaxed);
        overlay::hide();
        r
    }

    pub unsafe extern "C" fn pump_pass() {
        // SAFETY: the trampoline runs the original pump pass (no arguments).
        unsafe {
            let f: PumpFn = std::mem::transmute(PUMP_TRAMP.load(Ordering::Relaxed));
            f()
        };
        grim_runtime::guard::call_or(ID, after_pump, || ());
    }

    pub unsafe extern "thiscall" fn explore_pass(game: usize) -> u64 {
        // SAFETY: the trampoline runs the original with the same `this`.
        let r = unsafe {
            let f: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
            f(game)
        };
        grim_runtime::guard::call_or(ID, || after_explore_pass(game), || ());
        grim_runtime::guard::call_or(ID, overlay::flush, || ());
        r
    }

    pub unsafe extern "thiscall" fn review_pass(screen: usize, out: usize) -> u32 {
        // SAFETY: the trampoline runs the original with the same arguments.
        let r = unsafe {
            let f: PassFn = std::mem::transmute(REVIEW_TRAMP.load(Ordering::Relaxed));
            f(screen, out)
        };
        grim_runtime::guard::call_or(ID, || after_review_pass(screen), || ());
        if r & 0xFF == 0 {
            overlay::hide();
        }
        grim_runtime::guard::call_or(ID, overlay::flush, || ());
        r
    }
}

#[cfg(target_arch = "x86")]
fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact signatures of what they replace and call the originals.
    unsafe {
        let t = ctx.hook(
            REVIEW_PASS,
            &REVIEW_PROLOGUE,
            detours::review_pass as *const () as usize,
        )?;
        REVIEW_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            grim_runtime::addr::EXPLORE_PASS,
            &grim_runtime::addr::EXPLORE_PASS_PROLOGUE,
            detours::explore_pass as *const () as usize,
        )?;
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            WORKSHOP_RUN,
            &WORKSHOP_PROLOGUE,
            detours::workshop_run as *const () as usize,
        )?;
        WORKSHOP_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            PUMP_PASS,
            &PUMP_PROLOGUE,
            detours::pump_pass as *const () as usize,
        )?;
        PUMP_TRAMP.store(t, Ordering::Relaxed);
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            overlay::set_dib_detour as *const () as usize,
        )?;
        overlay::SET_DIB_ORIG.store(o, Ordering::Relaxed);
    }
    ctx.log("review screen descriptions on");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let d = ctx.int("delay_ms").unwrap_or(300).clamp(0, 5000) as u64;
    DELAY_MS.store(d, Ordering::Relaxed);
    let w = ctx.int("width").unwrap_or(330).clamp(200, 700) as usize;
    overlay::WIDTH.store(w, Ordering::Relaxed);
    install(ctx)
}
