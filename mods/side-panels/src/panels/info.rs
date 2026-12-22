//! The info panel: the info mod's description of what is under the pointer while it shows one; otherwise the
//! Quest Notes entries for the area the party stands in (docs/re/side-panels-data.md section 5), titled with the
//! area's name. Word-wrapped; the mouse wheel scrolls a text longer than the panel.
//!
//! Data paths:
//! - The description: `grim_mod_info::overlay::shown_id` (a number that changes with the shown panel, 0 when
//!   none; no allocation) and `shown` (a copy, taken only when the number changed).
//! - The notes: the window thread scans the journal (`G + 0x21E0`, 2000 records of 5 bytes) for kind-0 entries
//!   owned by the current area (`G + 0xA387`) into a fixed list. When the list or the area changed it asks the
//!   game thread ([`on_pass`], run after each exploring pass) to look up the texts it does not have yet (the
//!   game's text resource lookups are not thread-safe and the area name builds a `GString`); texts are cached
//!   by id for the session.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::{Area, Metrics, View, WM_MOUSEWHEEL};
use crate::draw::{Canvas, Face, Text, wrap_lines_in};
use crate::game;

// Ink on the parchment (the Quest Notes page's look).
const BODY: u32 = 0x3C_2414;
const HEAD: u32 = 0x1E_0E04;
const ACCENT: u32 = 0x8A_2410;
const NOTE: u32 = 0x5A_4430;
const DIM: u32 = 0x7A_6048;

// Party block fields (side-panels-data.md section 5).
const JOURNAL: usize = 0x21E0;
const JOURNAL_LEN: usize = 2000;
const AREA: usize = 0xA387;
/// Entries listed per area (more are cut; an area has a handful).
const MAX_IDS: usize = 32;
/// Texts looked up per exploring pass (each is a linear search through the text directory).
const FETCH_PER_PASS: usize = 2;
/// A note's text is cut after this many bytes a line and lines an entry.
const MAX_LINE: usize = 600;
const MAX_LINES: i32 = 40;

/// The current area's entries, as the window thread last saw them.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Want {
    area: u8,
    ids: [u16; MAX_IDS],
    n: usize,
}

impl Want {
    const NONE: Want = Want {
        area: 0,
        ids: [0; MAX_IDS],
        n: 0,
    };
}

struct Texts {
    /// Journal text by id (None: not found in the game's text).
    notes: HashMap<u16, Option<String>>,
    /// Area names by area number.
    areas: HashMap<u8, String>,
}

static WANT: Mutex<Want> = Mutex::new(Want::NONE);
/// The window thread changed [`WANT`]; the game thread clears it once every text is cached.
static PENDING: AtomicBool = AtomicBool::new(false);
/// Bumped by the game thread when it cached something.
static FETCHED: AtomicU32 = AtomicU32::new(0);
/// Lookup timings logged (the first few only).
static LOOKUP_LOGS: AtomicU32 = AtomicU32::new(0);
static TEXTS: Mutex<Option<Texts>> = Mutex::new(None);

/// Scans the journal for the area's kind-0 entries (window thread; plain reads of the party block; a record
/// being written can be half new: those with text id 0 are skipped).
fn scan() -> Want {
    let mut w = Want::NONE;
    let Some(g) = game::party_block() else {
        return w;
    };
    // SAFETY: fields of the party block (allocated once, 0xEFB5 bytes; the journal ends at 0x21E0 + 10000).
    unsafe {
        w.area = game::rd(g + AREA);
        if w.area == 0 {
            return w;
        }
        for i in 0..JOURNAL_LEN {
            let r = g + JOURNAL + 5 * i;
            let id: u16 = game::rd(r);
            let owner: u16 = game::rd(r + 2);
            let kind: u8 = game::rd(r + 4);
            if id != 0 && kind & 3 == 0 && owner == u16::from(w.area) && w.n < MAX_IDS {
                w.ids[w.n] = id;
                w.n += 1;
            }
        }
    }
    w
}

/// Game thread, after each exploring pass: looks up the texts the window thread is waiting for, a few a pass.
pub fn on_pass() {
    if !PENDING.load(Ordering::Relaxed) {
        return;
    }
    let want = *WANT.lock().unwrap_or_else(|e| e.into_inner());
    // What is missing (the lock is not held across the game's calls).
    let (need_area, missing) = {
        let t = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
        let t = t.as_ref();
        let need_area = want.area != 0 && t.is_none_or(|t| !t.areas.contains_key(&want.area));
        let missing: Vec<u16> = want.ids[..want.n]
            .iter()
            .copied()
            .filter(|id| t.is_none_or(|t| !t.notes.contains_key(id)))
            .take(FETCH_PER_PASS)
            .collect();
        (need_area, missing)
    };
    let area = need_area.then(|| area_name(want.area));
    let got: Vec<(u16, Option<String>)> = missing
        .iter()
        .map(|&id| {
            let t0 = std::time::Instant::now();
            let s = journal_text(id);
            if LOOKUP_LOGS.fetch_add(1, Ordering::Relaxed) < 8 {
                grim_runtime::log(&format!(
                    "{}: note {id}: {} in {:.1} ms",
                    crate::ID,
                    if s.is_some() { "text" } else { "no text" },
                    t0.elapsed().as_secs_f64() * 1000.0
                ));
            }
            (id, s)
        })
        .collect();
    let mut t = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
    let t = t.get_or_insert_with(|| Texts {
        notes: HashMap::new(),
        areas: HashMap::new(),
    });
    if let Some(a) = area {
        t.areas.insert(want.area, a);
    }
    let fetched = !got.is_empty() || need_area;
    let fewer = got.len() < FETCH_PER_PASS;
    for (id, s) in got {
        t.notes.insert(id, s);
    }
    if fewer {
        // Everything for this list is cached, unless the window thread changed it meanwhile (it writes WANT
        // and sets PENDING under the same lock, so the clear can't lose its wake-up).
        let now = WANT.lock().unwrap_or_else(|e| e.into_inner());
        if *now == want {
            PENDING.store(false, Ordering::Relaxed);
        }
    }
    if fetched {
        FETCHED.fetch_add(1, Ordering::Relaxed);
    }
}

/// Text resource 10 ("GAMETEXT"), sub-list 1: the Quest Notes' text for a location or encounter entry
/// (0x50A2D0: the id as a 5-digit name, 0x565FC0 finds the entry, 0x565DD0 its line count, 0x4DA7D0 a line;
/// all cdecl). `[new]` / `[pag]` in the lines are the game's line and page breaks.
#[cfg(target_arch = "x86")]
fn journal_text(id: u16) -> Option<String> {
    type FindFn = unsafe extern "C" fn(*const u8, u32, u32) -> i32;
    type CountFn = unsafe extern "C" fn(u32, u32, i32) -> i32;
    type LineFn = unsafe extern "C" fn(u32, u32, i32, i32) -> *const u8;
    let name = format!("{id:05}\0");
    // SAFETY: the game's own text lookups as Journal.cpp calls them, on the game thread.
    unsafe {
        let find: FindFn = std::mem::transmute(grim_runtime::va(0x0056_5FC0));
        let count: CountFn = std::mem::transmute(grim_runtime::va(0x0056_5DD0));
        let line: LineFn = std::mem::transmute(grim_runtime::va(0x004D_A7D0));
        let idx = find(name.as_ptr(), 10, 1);
        if idx < 0 {
            return None;
        }
        let n = count(10, 1, idx).min(MAX_LINES);
        let mut out = String::new();
        for l in 1..n {
            let p = line(10, 1, l, idx);
            if p.is_null() {
                continue;
            }
            let mut b = Vec::new();
            for k in 0..MAX_LINE {
                let c = *p.add(k);
                if c == 0 {
                    break;
                }
                b.push(c);
            }
            let s = grim_runtime::text::decode(&b);
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(s.trim());
        }
        Some(clean(&out))
    }
}

#[cfg(not(target_arch = "x86"))]
fn journal_text(_: u16) -> Option<String> {
    None
}

/// The game's markers to line breaks; control characters dropped.
pub fn clean(s: &str) -> String {
    let s = s.replace("[pag]", "\n").replace("[new]", "\n");
    let lines: Vec<&str> = s
        .split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .join("\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

/// The area's name (`@CHKPOINTS`, group 0xC of the master text lists), as notebook reads it.
#[cfg(target_arch = "x86")]
fn area_name(area: u8) -> String {
    const TEXT_MGR: u32 = 0x006C_34A8;
    const TEXT_GET: u32 = 0x0060_E980;
    const GS_NEW: u32 = 0x004F_A340;
    const GS_DROP: u32 = 0x0041_2A40;
    // SAFETY: a global of the exe.
    let mgr: usize = unsafe { game::rd(grim_runtime::va(TEXT_MGR)) };
    if mgr == 0 {
        return String::new();
    }
    type GsFn = unsafe extern "thiscall" fn(usize);
    type TextFn = unsafe extern "thiscall" fn(usize, u32, u32, usize);
    // SAFETY: the game's GString constructor, text lookup and destructor (as notebook and info call them), on
    // 32 bytes of our stack, on the game's thread.
    unsafe {
        let new: GsFn = std::mem::transmute(grim_runtime::va(GS_NEW));
        let get: TextFn = std::mem::transmute(grim_runtime::va(TEXT_GET));
        let drop: GsFn = std::mem::transmute(grim_runtime::va(GS_DROP));
        let mut g = [0u32; 8];
        let p = g.as_mut_ptr() as usize;
        new(p);
        get(mgr, 0xC, u32::from(area), p);
        let buf = g[1] as usize;
        let len = (g[3] as usize).min(80);
        let out = if buf == 0 {
            String::new()
        } else {
            grim_runtime::text::decode(std::slice::from_raw_parts(buf as *const u8, len))
                .chars()
                .filter(|c| !c.is_control())
                .collect()
        };
        drop(p);
        out.trim().to_string()
    }
}

#[cfg(not(target_arch = "x86"))]
fn area_name(_: u8) -> String {
    String::new()
}

/// What the panel shows.
#[derive(Clone, PartialEq, Eq, Default)]
struct Content {
    title: String,
    /// (colour, paragraph).
    paras: Vec<(u32, String)>,
}

pub struct Info {
    /// The info mod's panel number last seen (0: none).
    desc_id: u32,
    want: Want,
    fetched: u32,
    content: Content,
    /// Wrapped lines for (`content`, width, size): rebuilt only when one of them changes.
    lines: Vec<(u32, String)>,
    wrapped_for: Option<(i32, i32)>,
    scroll: usize,
    /// Lines that fit, from the last paint.
    visible: usize,
}

impl Info {
    pub fn new() -> Info {
        Info {
            desc_id: 0,
            want: Want::NONE,
            fetched: u32::MAX,
            content: Content {
                title: "INFO".to_string(),
                paras: Vec::new(),
            },
            lines: Vec::new(),
            wrapped_for: None,
            scroll: 0,
            visible: 1,
        }
    }

    fn set(&mut self, c: Content) -> bool {
        if c == self.content {
            return false;
        }
        self.content = c;
        self.wrapped_for = None;
        self.scroll = 0;
        true
    }

    fn description() -> Option<Content> {
        let p = grim_mod_info::overlay::shown()?;
        let mut paras = Vec::new();
        for (k, s) in grim_mod_info::overlay::paragraphs(&p).into_iter().skip(1) {
            use grim_mod_info::overlay::Kind;
            let col = match k {
                Kind::Title => HEAD,
                Kind::Accent => ACCENT,
                Kind::Note => NOTE,
                Kind::Text => BODY,
            };
            paras.push((col, s));
        }
        Some(Content {
            title: p.title.to_uppercase(),
            paras,
        })
    }

    fn notes(&self) -> Content {
        let t = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
        let t = t.as_ref();
        let w = &self.want;
        let name = t
            .and_then(|t| t.areas.get(&w.area))
            .cloned()
            .unwrap_or_default();
        let mut paras = Vec::new();
        if w.area == 0 {
            paras.push((DIM, "No area.".to_string()));
        } else if w.n == 0 {
            paras.push((DIM, "No Quest Notes for this area.".to_string()));
        }
        for id in &w.ids[..w.n] {
            match t.and_then(|t| t.notes.get(id)) {
                Some(Some(s)) => {
                    if !paras.is_empty() {
                        paras.push((BODY, String::new()));
                    }
                    for l in s.split('\n') {
                        paras.push((BODY, l.to_string()));
                    }
                }
                Some(None) => paras.push((DIM, format!("(note {id}: no text)"))),
                None => paras.push((DIM, "...".to_string())),
            }
        }
        Content {
            title: if name.is_empty() {
                "NOTES".to_string()
            } else {
                format!("NOTES: {}", name.to_uppercase())
            },
            paras,
        }
    }
}

/// Clamps a scroll position for `total` lines of which `visible` fit.
pub fn clamp_scroll(pos: i64, total: usize, visible: usize) -> usize {
    pos.clamp(0, total.saturating_sub(visible) as i64) as usize
}

impl View for Info {
    fn title(&self) -> String {
        self.content.title.clone()
    }

    fn surface(&self) -> crate::skin::Surface {
        crate::skin::Surface::Parchment
    }

    fn poll(&mut self) -> bool {
        let id = grim_mod_info::overlay::shown_id();
        if id != 0 {
            if id != self.desc_id {
                self.desc_id = id;
                if let Some(c) = Self::description() {
                    return self.set(c);
                }
            }
            return false;
        }
        let back = self.desc_id != 0;
        self.desc_id = 0;
        let w = scan();
        let f = FETCHED.load(Ordering::Relaxed);
        if w != self.want {
            let mut g = WANT.lock().unwrap_or_else(|e| e.into_inner());
            *g = w;
            PENDING.store(true, Ordering::Relaxed);
            drop(g);
            self.want = w;
        } else if f == self.fetched && !back {
            return false;
        }
        self.fetched = f;
        let c = self.notes();
        self.set(c)
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        let size = m.body;
        if self.wrapped_for != Some((a.w, size)) {
            self.lines.clear();
            for (col, p) in &self.content.paras {
                if p.is_empty() {
                    self.lines.push((*col, String::new()));
                    continue;
                }
                for l in wrap_lines_in(Some(Face::Parch), size, false, a.w, p) {
                    self.lines.push((*col, l));
                }
            }
            self.wrapped_for = Some((a.w, size));
        }
        let lh = size * 6 / 5;
        let fit = (a.h / lh.max(1)).max(1) as usize;
        // A longer text keeps the bottom line for the "more" hint.
        self.visible = if self.lines.len() > fit {
            (fit - 1).max(1)
        } else {
            fit
        };
        self.scroll = clamp_scroll(self.scroll as i64, self.lines.len(), self.visible);
        let end = (self.scroll + self.visible).min(self.lines.len());
        let mut texts = Vec::with_capacity(end - self.scroll + 1);
        for (j, (col, l)) in self.lines[self.scroll..end].iter().enumerate() {
            if l.is_empty() {
                // A blank line between notes (an empty string also crashed Wine's DrawTextW, see draw.rs).
                continue;
            }
            texts.push(
                Text::new(a.x, a.y + j as i32 * lh, size, *col, l)
                    .parch()
                    .width(a.w),
            );
        }
        let more = if end < self.lines.len() || self.scroll > 0 && self.lines.len() > self.visible {
            if end < self.lines.len() {
                "more below (wheel)"
            } else {
                "top above (wheel)"
            }
        } else {
            ""
        };
        if !more.is_empty() {
            texts.push(
                Text::new(a.x, a.y + a.h - lh, size * 4 / 5, DIM, more)
                    .width(a.w)
                    .right(),
            );
        }
        c.text(&texts);
    }

    fn mouse(&mut self, msg: u32, wp: usize, _x: i32, _y: i32, _a: Area) -> bool {
        if msg != WM_MOUSEWHEEL {
            return false;
        }
        // The signed high word of wParam: positive = away from the user = scroll up; 3 lines a notch.
        let delta = i32::from((wp >> 16) as u16 as i16);
        let notches = if delta.abs() < 120 {
            delta.signum()
        } else {
            delta / 120
        };
        let step = -notches * 3;
        let pos = clamp_scroll(
            self.scroll as i64 + i64::from(step),
            self.lines.len(),
            self.visible,
        );
        let changed = pos != self.scroll;
        self.scroll = pos;
        changed
    }

    fn reset(&mut self) {
        self.want = Want::NONE;
        self.desc_id = 0;
        self.fetched = u32::MAX;
        self.content = Content {
            title: "INFO".to_string(),
            paras: Vec::new(),
        };
        self.wrapped_for = None;
        self.scroll = 0;
        *WANT.lock().unwrap_or_else(|e| e.into_inner()) = Want::NONE;
        PENDING.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_become_breaks() {
        assert_eq!(clean("A b.[new]C d.[pag] E"), "A b.\nC d.\nE");
        assert_eq!(clean("x\u{1}y"), "xy");
    }

    #[test]
    fn scroll_clamps() {
        assert_eq!(clamp_scroll(-3, 10, 4), 0);
        assert_eq!(clamp_scroll(5, 10, 4), 5);
        assert_eq!(clamp_scroll(9, 10, 4), 6);
        assert_eq!(clamp_scroll(2, 3, 4), 0);
    }

    #[test]
    fn wheel_scrolls_three_lines() {
        let mut v = Info::new();
        v.lines = (0..20).map(|i| (BODY, i.to_string())).collect();
        v.visible = 5;
        // One notch towards the user (negative delta) scrolls down.
        assert!(v.mouse(
            WM_MOUSEWHEEL,
            (-120i16 as u16 as usize) << 16,
            0,
            0,
            Area {
                x: 0,
                y: 0,
                w: 1,
                h: 1
            }
        ));
        assert_eq!(v.scroll, 3);
        assert!(v.mouse(
            WM_MOUSEWHEEL,
            (120usize) << 16,
            0,
            0,
            Area {
                x: 0,
                y: 0,
                w: 1,
                h: 1
            }
        ));
        assert_eq!(v.scroll, 0);
        assert!(!v.mouse(
            WM_MOUSEWHEEL,
            (120usize) << 16,
            0,
            0,
            Area {
                x: 0,
                y: 0,
                w: 1,
                h: 1
            }
        ));
    }
}
