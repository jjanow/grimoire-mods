//! side-panels: panels in the black bars beside the picture on a wide screen (PLAN 2.46, user s58;
//! docs/re/side-panels.md).
//!
//! fit-screen scales the game's 1024×768 picture to the screen's height and leaves bars at the sides (760 px each
//! at 3440×1440). This mod fills them with panels drawn at the screen's own resolution, the player choosing which
//! panels go in which bar, stacked top to bottom.
//!
//! The frame: fit-screen's bar API ([`grim_mod_fit_screen::set_hooks`]) gives a timer on the window thread
//! (redraws independent of the game's own frames), the mouse messages that start in a bar (not passed to the game)
//! and a way to put pixels in the bars. Panels show only while a party is loaded. The panels (party, map, log,
//! info) are views in `panels/`; this file draws their frame and title and sends only those that changed.
//!
//! While the pointer is in a bar fit-screen shows the system arrow there and tells the game the pointer is
//! outside its picture, so the game's own cursor (drawn into the picture) is not drawn.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))] // host builds leave out the game side

pub(crate) use grim_art::{art, draw, skin};
pub mod game;
mod panels;
pub mod quick;
mod slots;

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::Instant;

use grim_mod_fit_screen as fit;
use grim_runtime::{ModCtx, ModDef, guard};

use draw::{Canvas, Text};
use fit::Layout;
use panels::{Area, Metrics, View};
use slots::{Panel, Side, Slot};

pub static MOD: ModDef = ModDef {
    id: "side-panels",
    about: "Panels in the black bars beside the picture on a wide screen (needs fit-screen).",
    enabled: true,
    defaults: "# The panels in the bar left and right of the picture, top to bottom: party, map, log, info, guide (the\n\
               # guide's page for the party's area; in the file, names separated by commas; \"\" leaves that bar\n\
               # black). Bars narrower than 200 pixels show none.\n\
               left = \"party, map\"\n\
               right = \"log, info\"\n\
               # The party window's text colour (names, bar names, numbers; conditions, LEVEL UP and the dead keep\n\
               # their own): \"game\" (names pale, numbers white), \"white\", \"black\" (with a light shadow), \"gold\",\n\
               # \"blue\" (the name plates' blue-grey), \"parchment\", \"green\", \"red\".\n\
               party_text = \"game\"\n\
               # The quick-use bar (potions, scrolls, food: click one, then a character): \"left\" or \"right\" puts it\n\
               # at the foot of that bar (unless \"quick\" is named in left or right above), \"off\" has none. With no side\n\
               # bars wide enough for panels (4:3) it is a strip over the Grimoire title instead. Pins: mods\\quick-bar.txt.\n\
               quick_bar = \"right\"",
    init,
};

pub(crate) const ID: &str = "side-panels";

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
    hover: Option<usize>,
    /// Panels are on screen (else the bars are black).
    shown: bool,
    /// The stone wall is in the bars (sent once per layout while shown).
    walled: bool,
    /// Each slot's frame, plain and lit (hover), made on first use per layout.
    chrome: Vec<[Option<draw::Img>; 2]>,
    /// One view per configured panel: (bar, place in its list, view); kept across layouts.
    views: Vec<(Side, usize, Box<dyn View>)>,
}

impl State {
    fn new(generation: u32) -> State {
        let mut views = Vec::new();
        for (side, list) in [(Side::Left, &LEFT), (Side::Right, &RIGHT)] {
            for (i, &p) in list
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .enumerate()
            {
                views.push((side, i, panels::make(p)));
            }
        }
        State {
            lay: None,
            generation,
            slots: Vec::new(),
            dirty: Vec::new(),
            hover: None,
            shown: false,
            walled: false,
            chrome: Vec::new(),
            views,
        }
    }

    fn view(&mut self, side: Side, idx: usize) -> &mut dyn View {
        let v = self
            .views
            .iter_mut()
            .find(|(s, i, _)| *s == side && *i == idx)
            .expect("every slot has a view");
        &mut *v.2
    }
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

fn metrics(lay: &Layout) -> Metrics {
    let (m, title, body) = slots::metrics(lay);
    if !draw::game_text() {
        return Metrics { m, title, body };
    }
    // The game's fonts: sizes from the picture's scale and the body's width (skin.rs).
    let sc = skin::scale(lay.dh);
    let bar = slots::bars(lay).iter().map(|b| b.2).max().unwrap_or(0);
    let (_, _, bw, _) = skin::body(bar - 2 * m, lay.ch, sc);
    let (title, body) = skin::text_sizes(sc, bw);
    Metrics { m, title, body }
}

/// The body's rectangle in a panel `w`×`h`: inside the frame, below the title plaque.
fn body_area(w: i32, h: i32, lay: &Layout) -> Area {
    let (x, y, w, h) = skin::body(w, h, skin::scale(lay.dh));
    Area { x, y, w, h }
}

fn paint(st: &mut State, i: usize) -> Canvas {
    let s = st.slots[i];
    let lay = st.lay.expect("slots come with a layout");
    let mt = metrics(&lay);
    let sc = skin::scale(lay.dh);
    let hover = st.hover == Some(i);
    let surface = st.view(s.side, s.idx).surface();
    let frame = st.chrome[i][usize::from(hover)]
        .get_or_insert_with(|| skin::chrome(s.w, s.h, sc, hover, surface));
    let mut c = Canvas {
        w: frame.w,
        h: frame.h,
        px: frame.px.clone(),
    };
    let v = st.view(s.side, s.idx);
    let title = v.title();
    let (tx, ty, tw, th) = skin::plaque(s.w, sc);
    // The title's cell (its size high) in the middle of the plaque; a long title (area names in narrow bars)
    // shrinks to two thirds before it is cut.
    let mut size = mt.title.min(th * 9 / 10);
    while size > mt.title * 2 / 3 && draw::text_width(size, true, &title) > tw {
        size -= 1;
    }
    c.text(&[Text::new(
        tx,
        ty + (th - size) / 2 - size / 8,
        size,
        skin::TITLE,
        &title,
    )
    .bold()
    .shadow()
    .center()
    .width(tw)]);
    v.paint(&mut c, body_area(s.w, s.h, &lay), mt);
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

/// Puts the stone wall in the side bars that show panels (one with none stays black); true when done.
fn wall(lay: &Layout, slots: &[Slot]) -> bool {
    let sc = skin::scale(lay.dh);
    slots::bars(lay).iter().all(|&(side, x, w)| {
        if !slots.iter().any(|s| s.side == side) {
            return true;
        }
        let px = skin::wall(w, lay.ch, sc, side == Side::Left);
        fit::put(lay, x, 0, w, lay.ch, &px)
    })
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
        let st = g.get_or_insert_with(|| State::new(generation));
        if st.lay != Some(lay) || st.generation != generation {
            // A new layout (or a new black copy of the window): place the slots again and draw them all.
            let left = LEFT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let right = RIGHT.lock().unwrap_or_else(|e| e.into_inner()).clone();
            st.slots = slots::slots(&lay, &left, &right);
            st.dirty = vec![true; st.slots.len()];
            st.chrome = vec![[None, None]; st.slots.len()];
            st.walled = false;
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
        let quick_slot = st.slots.iter().find(|s| s.panel == Panel::Quick).copied();
        quick::IN_BAR.store(play && quick_slot.is_some(), Ordering::Relaxed);
        if let Some(q) = quick_slot {
            panels::quick::TOP.store(q.y, Ordering::Relaxed);
            panels::quick::RIGHT.store(q.side == Side::Right, Ordering::Relaxed);
        }
        let show = play && !st.slots.is_empty();
        if !show {
            OWN_LEFT.store(0, Ordering::Relaxed);
            OWN_RIGHT.store(i32::MAX, Ordering::Relaxed);
            if st.shown && clear(&lay) {
                st.shown = false;
                st.walled = false;
                st.hover = None;
                for (_, _, v) in &mut st.views {
                    v.reset();
                }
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
        if !st.walled {
            // Behind the panels (the gaps between them show it); the panels go on top of it.
            st.walled = wall(&lay, &st.slots);
            st.dirty.fill(true);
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
        for i in 0..st.slots.len() {
            let s = st.slots[i];
            if st.view(s.side, s.idx).poll() {
                st.dirty[i] = true;
            }
        }
        flush(st);
    });
}

// ---- mouse (window thread) ----

fn owns(x: i32, y: i32) -> bool {
    // Switched off after a fault: the bars go back to the game.
    !guard::is_failed(ID)
        && (x < OWN_LEFT.load(Ordering::Relaxed)
            || x >= OWN_RIGHT.load(Ordering::Relaxed)
            || quick::owns(x, y))
}

fn mouse(msg: u32, wp: usize, x: i32, y: i32) {
    guard::call(ID, || {
        // The quick bar's share of the picture (its strip, the portraits while an item is chosen).
        let in_bars =
            x < OWN_LEFT.load(Ordering::Relaxed) || x >= OWN_RIGHT.load(Ordering::Relaxed);
        if !in_bars && msg != fit::WM_MOUSELEAVE {
            if let Some(st) = state().as_mut()
                && let Some(i) = st.hover.take()
            {
                let s = st.slots[i];
                let none = Area {
                    x: 0,
                    y: 0,
                    w: 0,
                    h: 0,
                };
                st.view(s.side, s.idx).mouse(panels::LEAVE, 0, -1, -1, none);
                st.dirty[i] = true;
            }
            quick::mouse(msg, wp, x, y);
            return;
        }
        if msg == fit::WM_MOUSELEAVE {
            quick::strip::leave();
        }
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
            if let Some(i) = st.hover {
                let s = st.slots[i];
                st.view(s.side, s.idx).mouse(
                    panels::LEAVE,
                    0,
                    -1,
                    -1,
                    Area {
                        x: 0,
                        y: 0,
                        w: 0,
                        h: 0,
                    },
                );
            }
            st.hover = at;
        }
        if let (Some(i), Some(lay)) = (at, st.lay) {
            let s = st.slots[i];
            let area = body_area(s.w, s.h, &lay);
            if st
                .view(s.side, s.idx)
                .mouse(msg, wp, x - s.x, y - s.y, area)
            {
                st.dirty[i] = true;
            }
            if matches!(msg, 0x201 | 0x204) && CLICK_LOGS.fetch_add(1, Ordering::Relaxed) < 20 {
                grim_runtime::log(&format!(
                    "{ID}: {} click in \"{}\" at {x},{y}",
                    if msg == 0x201 { "left" } else { "right" },
                    s.panel.name()
                ));
            }
        }
        // Clicks and the wheel answer at once; hover changes wait for the next tick (at most 125 ms), so moving the
        // pointer between the picture and a bar costs no repaint inside the mouse message (s62: the user felt a
        // short lag there).
        if matches!(msg, 0x201..=0x20A) {
            flush(st);
        }
    });
}

/// `quick_bar`: "left" 1, "right" 2, "off" 0 (absent: right).
fn quick_place(v: Option<&grim_runtime::toml::Value>) -> Result<u8, String> {
    match v.map(|v| v.as_str().map(|s| s.trim().to_ascii_lowercase())) {
        None => Ok(2),
        Some(Some(s)) if s == "left" => Ok(1),
        Some(Some(s)) if s == "right" => Ok(2),
        Some(Some(s)) if s == "off" || s.is_empty() => Ok(0),
        _ => Err("quick_bar: use \"left\", \"right\" or \"off\"".into()),
    }
}

static HOOKS: fit::BarHooks = fit::BarHooks { tick, owns, mouse };

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let mut left = slots::parse("left", ctx.settings().get("left"))?;
    let mut right = slots::parse("right", ctx.settings().get("right"))?;
    let place = quick_place(ctx.settings().get("quick_bar"))?;
    quick::PLACE.store(place, Ordering::Relaxed);
    if place != 0 && !left.contains(&Panel::Quick) && !right.contains(&Panel::Quick) {
        if place == 2 { &mut right } else { &mut left }.push(Panel::Quick);
    }
    panels::party::set_text(ctx.settings().get("party_text"))?;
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
    let used: Vec<Panel> = left.iter().chain(&right).copied().collect();
    *LEFT.lock().unwrap_or_else(|e| e.into_inner()) = left;
    *RIGHT.lock().unwrap_or_else(|e| e.into_inner()) = right;
    game::install(ctx)?;
    panels::install(ctx, &used)?;
    if place != 0 {
        quick::load_pins();
        quick::strip::install(ctx)?;
    }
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
        assert_eq!(t.get("party_text").and_then(|v| v.as_str()), Some("game"));
        assert_eq!(quick_place(t.get("quick_bar")), Ok(2));
        assert_eq!(quick_place(None), Ok(2));
        assert_eq!(
            quick_place(Some(&toml::Value::String("left".into()))),
            Ok(1)
        );
        assert_eq!(
            quick_place(Some(&toml::Value::String("Right".into()))),
            Ok(2)
        );
        assert_eq!(quick_place(Some(&toml::Value::String("off".into()))), Ok(0));
        assert!(quick_place(Some(&toml::Value::String("up".into()))).is_err());
    }
}
