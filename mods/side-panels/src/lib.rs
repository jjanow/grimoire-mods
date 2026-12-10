//! side-panels: panels in the black bars beside the picture on a wide screen (PLAN 2.46, user s58;
//! docs/re/side-panels.md).
//!
//! fit-screen scales the game's 1024×768 picture to the screen's height and leaves bars at the sides (760 px each
//! at 3440×1440). This mod fills them with panels drawn at the screen's own resolution, the player choosing which
//! panels go in which bar, stacked top to bottom.
//!
//! The frame (this version): fit-screen's bar API ([`grim_mod_fit_screen::set_hooks`]) gives a timer on the
//! window thread (redraws independent of the game's own frames), the mouse messages that start in a bar (not
//! passed to the game) and a way to put pixels in the bars. Panels show only while a party is loaded. Each slot
//! shows a placeholder panel: its title, a live line (proves the timer redraw), a click count and a hover frame
//! (prove the mouse routing). The real panels (party, map, messages, info) come later.
//!
//! While the pointer is in a bar fit-screen shows the system arrow there and tells the game the pointer is
//! outside its picture, so the game's own cursor (drawn into the picture) is not drawn.

mod draw;
mod slots;

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::Instant;

use grim_mod_fit_screen as fit;
use grim_runtime::{ModCtx, ModDef, guard};

use draw::{Canvas, Text};
use fit::Layout;
use slots::{Panel, Side, Slot};

pub static MOD: ModDef = ModDef {
    id: "side-panels",
    about: "Panels in the black bars beside the picture on a wide screen (needs fit-screen).",
    enabled: true,
    defaults: "# The panels in the bar left and right of the picture, top to bottom: party, map, log, info, separated\n\
               # by commas; \"\" leaves that bar black. Bars narrower than 200 pixels show none.\n\
               left = \"party, map\"\n\
               right = \"log, info\"",
    init,
};

const ID: &str = "side-panels";

// ---- colours ----

const BG: u32 = 0x10_1318;
const EDGE: u32 = 0x3A_4250;
const EDGE_HOVER: u32 = 0xC8_A050;
const TITLE: u32 = 0xE8_D8A8;
const BODY: u32 = 0xB0_B8C4;

// ---- state ----

static LEFT: Mutex<Vec<Panel>> = Mutex::new(Vec::new());
static RIGHT: Mutex<Vec<Panel>> = Mutex::new(Vec::new());

/// The bars the mouse belongs to while panels show: x below `OWN_LEFT` or from `OWN_RIGHT` on.
static OWN_LEFT: AtomicI32 = AtomicI32::new(0);
static OWN_RIGHT: AtomicI32 = AtomicI32::new(i32::MAX);
/// The game's cursor is hidden by us (game thread).
static CLICK_LOGS: AtomicU32 = AtomicU32::new(0);
static LAYOUT_LOGS: AtomicU32 = AtomicU32::new(0);

struct State {
    lay: Option<Layout>,
    generation: u32,
    slots: Vec<Slot>,
    dirty: Vec<bool>,
    clicks: Vec<u32>,
    hover: Option<usize>,
    /// Panels are on screen (else the bars are black).
    shown: bool,
    start: Instant,
    ticks: u64,
    second: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// `stats = true` (not in the defaults; for measuring): every 10 s the loader log gets the drawing work done
/// since the last line (paint = drawing a panel, put = copying it into the window copy and sending it).
static STATS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Default)]
struct Stats {
    since: Option<Instant>,
    flushes: u32,
    panels: u32,
    paint: std::time::Duration,
    put: std::time::Duration,
    max: std::time::Duration,
}

static STATS: Mutex<Option<Stats>> = Mutex::new(None);

fn stats(panels: u32, paint: std::time::Duration, put: std::time::Duration) {
    let mut g = STATS.lock().unwrap_or_else(|e| e.into_inner());
    let s = g.get_or_insert_with(Stats::default);
    let since = *s.since.get_or_insert_with(Instant::now);
    if panels > 0 {
        s.flushes += 1;
        s.panels += panels;
        s.paint += paint;
        s.put += put;
        s.max = s.max.max(paint + put);
    }
    let el = since.elapsed();
    if el.as_secs() >= 10 {
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        grim_runtime::log(&format!(
            "{ID} stats {:.1} s: {} flushes, {} panels, paint {:.0} ms, put {:.0} ms, slowest flush {:.1} ms",
            el.as_secs_f64(),
            s.flushes,
            s.panels,
            ms(s.paint),
            ms(s.put),
            ms(s.max)
        ));
        *s = Stats::default();
    }
}

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A party is loaded (the panels' data exists): a record of the party block holds a character (record +0x18
/// bit 1). The block is allocated once and its records are zeroed when the adventure loop ends (0x5F54C0), so
/// this is false on the intro and the main menu (docs/re/side-panels-data.md; other screens `[?]`).
fn in_play() -> bool {
    #[cfg(target_arch = "x86")]
    {
        use grim_runtime::addr::{PARTY_PTR, RECORD_FLAGS, RECORD_SIZE};
        // SAFETY: a global of the exe; the block it points to (when set) is the party's, 8 records long.
        unsafe {
            let party = (grim_runtime::va(PARTY_PTR) as *const usize).read_volatile();
            party != 0
                && (0..8).any(|k| {
                    ((party + k * RECORD_SIZE + RECORD_FLAGS) as *const u32).read_volatile() & 2
                        != 0
                })
        }
    }
    #[cfg(not(target_arch = "x86"))]
    false
}

// ---- drawing (window thread) ----

fn paint(st: &State, i: usize) -> Canvas {
    let s = &st.slots[i];
    let lay = st.lay.expect("slots come with a layout");
    let (m, title, body) = slots::metrics(&lay);
    let mut c = Canvas::new(s.w, s.h, BG);
    let edge = if st.hover == Some(i) {
        EDGE_HOVER
    } else {
        EDGE
    };
    c.frame((m / 5).max(1), edge);
    let up = st.start.elapsed().as_secs();
    let live = format!(
        "live {:02}:{:02}:{:02} · tick {}",
        up / 3600,
        up / 60 % 60,
        up % 60,
        st.ticks
    );
    let clicks = format!("clicks: {}", st.clicks[i]);
    let side = if s.side == Side::Left {
        "left"
    } else {
        "right"
    };
    let what = format!("placeholder ({side} bar, \"{}\")", s.panel.name());
    let (x, y0) = (m, m);
    let gap = body * 3 / 2;
    c.text(&[
        Text {
            x,
            y: y0,
            size: title,
            bold: true,
            color: TITLE,
            s: s.panel.title(),
        },
        Text {
            x,
            y: y0 + title * 2,
            size: body,
            bold: false,
            color: BODY,
            s: &what,
        },
        Text {
            x,
            y: y0 + title * 2 + gap,
            size: body,
            bold: false,
            color: BODY,
            s: &live,
        },
        Text {
            x,
            y: y0 + title * 2 + gap * 2,
            size: body,
            bold: false,
            color: BODY,
            s: &clicks,
        },
    ]);
    c
}

/// Draws and sends the slots marked dirty; those that can't be sent yet stay dirty.
fn flush(st: &mut State) {
    let Some(lay) = st.lay else {
        return;
    };
    let on = STATS_ON.load(Ordering::Relaxed);
    let (mut n, mut tp, mut tu) = (0, std::time::Duration::ZERO, std::time::Duration::ZERO);
    for i in 0..st.slots.len() {
        if st.dirty[i] {
            let t0 = Instant::now();
            let c = paint(st, i);
            let t1 = Instant::now();
            let s = st.slots[i];
            st.dirty[i] = !fit::put(&lay, s.x, s.y, s.w, s.h, &c.px);
            n += 1;
            tp += t1 - t0;
            tu += t1.elapsed();
        }
    }
    if on {
        stats(n, tp, tu);
    }
}

/// Blacks out the side bars; true when done.
fn clear(lay: &Layout) -> bool {
    slots::bars(lay).iter().all(|&(_, x, w)| {
        let px = vec![0u32; (w * lay.ch) as usize];
        fit::put(lay, x, 0, w, lay.ch, &px)
    })
}

fn tick() {
    guard::call(ID, || {
        let Some(lay) = fit::current() else {
            return;
        };
        if lay.cw <= 1 || lay.ch <= 1 {
            // Minimised: nothing to draw; keep everything as it is for the restore.
            return;
        }
        let generation = fit::generation();
        let play = in_play();
        let mut g = state();
        let st = g.get_or_insert_with(|| State {
            lay: None,
            generation,
            slots: Vec::new(),
            dirty: Vec::new(),
            clicks: Vec::new(),
            hover: None,
            shown: false,
            start: Instant::now(),
            ticks: 0,
            second: 0,
        });
        st.ticks += 1;
        if st.lay != Some(lay) || st.generation != generation {
            // A new layout (or a new black copy of the window): place the slots again and draw them all.
            let left = LEFT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let right = RIGHT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            st.slots = slots::slots(&lay, &left, &right);
            st.dirty = vec![true; st.slots.len()];
            st.clicks.resize(st.slots.len(), 0);
            st.hover = None;
            if st.lay.is_some_and(|l| l != lay) && LAYOUT_LOGS.fetch_add(1, Ordering::Relaxed) < 10
            {
                grim_runtime::log(&format!(
                    "{ID}: client {}x{}, picture {}x{} at {}: {} panels",
                    lay.cw,
                    lay.ch,
                    lay.dw,
                    lay.dh,
                    lay.dx,
                    st.slots.len()
                ));
            }
            st.lay = Some(lay);
            st.generation = generation;
            if !st.shown {
                // The new copy is black already.
                st.dirty.fill(false);
            }
        }
        let show = play && !st.slots.is_empty();
        if !show {
            OWN_LEFT.store(0, Ordering::Relaxed);
            OWN_RIGHT.store(i32::MAX, Ordering::Relaxed);
            if st.shown && clear(&lay) {
                st.shown = false;
                st.hover = None;
                grim_runtime::log(&format!(
                    "{ID}: panels hidden ({})",
                    if play { "no room" } else { "no party loaded" }
                ));
            }
            return;
        }
        if !st.shown {
            st.shown = true;
            st.dirty.fill(true);
            grim_runtime::log(&format!(
                "{ID}: panels shown: {} in {}x{}",
                st.slots.len(),
                lay.cw,
                lay.ch
            ));
        }
        let has = |side| st.slots.iter().any(|s| s.side == side);
        OWN_LEFT.store(if has(Side::Left) { lay.dx } else { 0 }, Ordering::Relaxed);
        OWN_RIGHT.store(
            if has(Side::Right) {
                lay.dx + lay.dw
            } else {
                i32::MAX
            },
            Ordering::Relaxed,
        );
        // The live line changes once a second.
        let sec = st.start.elapsed().as_secs();
        if sec != st.second {
            st.second = sec;
            st.dirty.fill(true);
        }
        flush(st);
    });
}

// ---- mouse (window thread) ----

fn owns(x: i32, _y: i32) -> bool {
    // Switched off after a fault: the bars go back to the game.
    !guard::is_failed(ID)
        && (x < OWN_LEFT.load(Ordering::Relaxed) || x >= OWN_RIGHT.load(Ordering::Relaxed))
}

fn mouse(msg: u32, _wp: usize, x: i32, y: i32) {
    guard::call(ID, || {
        let mut g = state();
        let Some(st) = g.as_mut() else {
            return;
        };
        if !st.shown {
            return;
        }
        let at = if msg == fit::WM_MOUSELEAVE {
            None
        } else {
            st.slots.iter().position(|s| s.contains(x, y))
        };
        if at != st.hover {
            for i in [st.hover, at].into_iter().flatten() {
                st.dirty[i] = true;
            }
            st.hover = at;
        }
        match (msg, at) {
            // Left or right button down.
            (0x201 | 0x204, Some(i)) => {
                st.clicks[i] += 1;
                st.dirty[i] = true;
                if CLICK_LOGS.fetch_add(1, Ordering::Relaxed) < 20 {
                    grim_runtime::log(&format!(
                        "{ID}: {} click in \"{}\" at {x},{y}",
                        if msg == 0x201 { "left" } else { "right" },
                        st.slots[i].panel.name()
                    ));
                }
            }
            (0x20A, Some(i)) if CLICK_LOGS.fetch_add(1, Ordering::Relaxed) < 20 => {
                grim_runtime::log(&format!(
                    "{ID}: wheel over \"{}\"",
                    st.slots[i].panel.name()
                ));
            }
            _ => {}
        }
        flush(st);
    });
}

static HOOKS: fit::BarHooks = fit::BarHooks { tick, owns, mouse };

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let left = slots::parse("left", ctx.settings().get("left"))?;
    let right = slots::parse("right", ctx.settings().get("right"))?;
    STATS_ON.store(
        ctx.settings()
            .get("stats")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        Ordering::Relaxed,
    );
    if !fit::active() {
        ctx.log("fit-screen is off: no bars, nothing to do");
        return Ok(());
    }
    let names = |l: &[Panel]| l.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ");
    ctx.log(&format!(
        "left: [{}], right: [{}]",
        names(&left),
        names(&right)
    ));
    *LEFT.lock().unwrap_or_else(|e| e.into_inner()) = left;
    *RIGHT.lock().unwrap_or_else(|e| e.into_inner()) = right;
    fit::set_hooks(&HOOKS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(
            slots::parse("left", t.get("left")),
            Ok(vec![Panel::Party, Panel::Map])
        );
        assert_eq!(
            slots::parse("right", t.get("right")),
            Ok(vec![Panel::Log, Panel::Info])
        );
    }
}
