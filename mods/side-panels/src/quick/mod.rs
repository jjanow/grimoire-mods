//! The quick-use bar (PLAN 2.101; docs/re/side-panels.md "Quick-use bar"): the party's potions, scrolls and food
//! (the character screen's tabs of those names, PLAN 2.93), one cell per item kind with the count carried, page-2
//! items (2.94) included, junk (2.97) left out. Click a cell, then a character (a portrait in the picture or a row
//! of the party panel): that character USEs it through the game's own USE (quick-equip `api::item_act`, PLAN 2.88's
//! path), with the game's tests, place events, target prompts, messages and refusals. A right click pins an item to
//! the front (or unpins it), kept in `mods\quick-bar.txt`. Hovering a cell shows the info mod's item text.
//!
//! Where: a panel in a side bar (setting `quick_bar`), or, with no side bars wide enough, a strip over the
//! exploring screen's Grimoire title (`strip.rs`). In a fight the panel is dimmed and the strip hidden: the game
//! takes USE there as an order on its orders screen.
//!
//! Threads: the list is built on the game thread after each exploring pass (definitions, names, pictures and
//! texts come from the game's own routines), published as a snapshot; the window thread draws and takes clicks;
//! a use is a request run by the game thread after the next pass, with no lock of ours held.

#[cfg(target_arch = "x86")]
pub mod live;
pub mod model;
pub mod strip;

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use model::Entry;

/// `quick_bar`: 0 off, 1 left bar, 2 right bar.
pub static PLACE: AtomicU8 = AtomicU8::new(2);
/// The panel is on screen in a bar (else the strip stands in at the picture's foot).
pub static IN_BAR: AtomicBool = AtomicBool::new(false);

/// A picture of the game's: palette indices, top row first, 0 clear.
pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

/// A cell as drawn: the entry, its picture, the info text (title, body).
pub struct Cell {
    pub e: Entry,
    pub pic: Option<Arc<Pic>>,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub struct Snap {
    pub cells: Vec<Cell>,
}

static SNAP: Mutex<Option<Arc<Snap>>> = Mutex::new(None);
/// Bumped with each new snapshot.
static GEN: AtomicU32 = AtomicU32::new(0);

pub fn snapshot() -> Arc<Snap> {
    SNAP.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

pub fn generation() -> u32 {
    GEN.load(Ordering::Acquire)
}

pub(crate) fn publish(s: Snap) {
    *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(s));
    GEN.fetch_add(1, Ordering::AcqRel);
}

// ---- pins ----

static PINS: Mutex<Vec<u16>> = Mutex::new(Vec::new());
/// The pins changed: the game thread rebuilds the list at its next pass.
pub(crate) static PINS_CHANGED: AtomicBool = AtomicBool::new(true);

pub fn pins() -> Vec<u16> {
    PINS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn pins_path() -> Option<std::path::PathBuf> {
    Some(grim_runtime::mods_dir()?.join("quick-bar.txt"))
}

/// Reads the pins file (at init).
pub fn load_pins() {
    let Some(p) = pins_path() else { return };
    if let Ok(t) = std::fs::read_to_string(&p) {
        *PINS.lock().unwrap_or_else(|e| e.into_inner()) = model::parse_pins(&t);
    }
}

/// A right click on `e`: pinned to the front or unpinned; the file is written at once.
pub fn toggle_pin(e: &Entry) {
    let list = {
        let mut p = PINS.lock().unwrap_or_else(|e| e.into_inner());
        model::toggle_pin(&mut p, e.id);
        p.clone()
    };
    PINS_CHANGED.store(true, Ordering::Release);
    let snap = snapshot();
    let named: Vec<(u16, String)> = list
        .iter()
        .map(|&id| {
            let name = snap
                .cells
                .iter()
                .find(|c| c.e.id == id)
                .map_or_else(String::new, |c| c.e.name.clone());
            (id, name)
        })
        .collect();
    if let Some(p) = pins_path()
        && let Err(err) = std::fs::write(&p, model::format_pins(&named))
    {
        grim_runtime::log(&format!(
            "{}: {} not written: {err}",
            crate::ID,
            p.display()
        ));
    }
}

// ---- the chosen item ("armed": waiting for a character) ----

#[derive(Clone, Debug)]
pub struct Armed {
    pub id: u16,
    pub ident: bool,
    pub since: Instant,
}

static ARMED: Mutex<Option<Armed>> = Mutex::new(None);
/// A choice left waiting this long is dropped.
const ARMED_MS: u128 = 20_000;

pub fn armed() -> Option<Armed> {
    let mut a = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if a.as_ref()
        .is_some_and(|x| x.since.elapsed().as_millis() > ARMED_MS)
        || in_fight()
    {
        *a = None;
    }
    a.clone()
}

pub fn is_armed(e: &Entry) -> bool {
    armed().is_some_and(|a| a.id == e.id && a.ident == e.ident)
}

/// A left click on `e`: chosen (a second click on it drops the choice).
pub fn arm(e: &Entry) {
    let mut a = ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if a.as_ref()
        .is_some_and(|x| x.id == e.id && x.ident == e.ident)
    {
        *a = None;
    } else if crate::game::request(crate::game::Request::Prompt(e.id, e.ident)) {
        // Not while the game is busy (a use's messages, a window): the click is dropped, as the panel's are.
        *a = Some(Armed {
            id: e.id,
            ident: e.ident,
            since: Instant::now(),
        });
    }
}

pub fn disarm() {
    *ARMED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The chosen item goes to the character in record `k` (party panel) or screen panel `i` (a portrait).
pub fn target(who: crate::game::Who) -> bool {
    let Some(a) = armed() else { return false };
    // Taken: the choice is used; refused (the game busy for a moment): it stays chosen for another click.
    if crate::game::request(crate::game::Request::Use {
        id: a.id,
        ident: a.ident,
        who,
    }) {
        disarm();
    }
    true
}

/// The exploring screen is what is shown: an exploring pass ended within the last second, no sub-screen (party
/// +0x4C10), no fight, the character screen closed.
pub fn exploring_shown() -> bool {
    if grim_mod_character::screen_open() || in_fight() || !crate::game::pass_fresh() {
        return false;
    }
    if crate::game::screen().is_none() {
        return false;
    }
    #[cfg(target_arch = "x86")]
    {
        let Some(g) = crate::game::party_block() else {
            return false;
        };
        // SAFETY: the party block's panel mode (0: no sub-screen up).
        if unsafe { crate::game::rd::<u16>(g + 0x4C10) } != 0 {
            return false;
        }
    }
    true
}

/// A fight is on (the global panel mode 2): the bar is dimmed and takes no clicks.
pub fn in_fight() -> bool {
    #[cfg(target_arch = "x86")]
    {
        // SAFETY: a global of the exe.
        unsafe {
            (grim_runtime::va(grim_runtime::addr::PANEL_MODE) as *const u32).read_volatile() == 2
        }
    }
    #[cfg(not(target_arch = "x86"))]
    false
}

// ---- the picture's share of the mouse (window thread) ----

/// Client pixel to game pixel (None outside the picture).
pub fn to_game(x: i32, y: i32) -> Option<(i32, i32)> {
    let l = grim_mod_fit_screen::current()?;
    if l.dw <= 0 || l.dh <= 0 || x < l.dx || y < l.dy || x >= l.dx + l.dw || y >= l.dy + l.dh {
        return None;
    }
    Some(((x - l.dx) * 1024 / l.dw, (y - l.dy) * 768 / l.dh))
}

/// The quick bar takes the mouse at client (x, y) in the picture: over the strip while it shows, and over the
/// character panels while an item is chosen (a click there uses it; the game gets the rest).
pub fn owns(x: i32, y: i32) -> bool {
    let Some((gx, gy)) = to_game(x, y) else {
        return false;
    };
    (strip::shown() && model::strip_hit(gx, gy).is_some())
        || (armed().is_some()
            && crate::game::screen().is_some()
            && model::panel_at(gx, gy).is_some())
}

/// A mouse message the quick bar owns in the picture (client pixels).
pub fn mouse(msg: u32, wp: usize, x: i32, y: i32) {
    let Some((gx, gy)) = to_game(x, y) else {
        strip::leave();
        return;
    };
    if msg == grim_mod_fit_screen::WM_MOUSELEAVE {
        strip::leave();
        return;
    }
    if model::strip_hit(gx, gy).is_some() && strip::shown() {
        strip::mouse(msg, wp, gx, gy);
        return;
    }
    strip::leave();
    if let Some(i) = model::panel_at(gx, gy) {
        match msg {
            0x201 => {
                target(crate::game::Who::Panel(i));
            }
            0x204 => disarm(),
            _ => {}
        }
    }
}

/// The info text for `c` beside game pixel `near`.
pub fn hover_text(c: &Cell, near: (i32, i32)) {
    grim_mod_info::overlay::show(
        grim_mod_info::overlay::Panel {
            title: c.title.clone(),
            body: c.body.clone(),
            near,
        },
        400,
    );
}

pub fn hover_off() {
    grim_mod_info::overlay::hide();
}
