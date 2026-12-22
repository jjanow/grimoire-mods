//! The message log ("log", title MESSAGES): every line the game writes to its message pane, kept longer than the
//! pane's own six blocks (docs/re/side-panels-data.md section 3, docs/re/side-panels.md).
//!
//! - **Game thread:** a detour on 0x6114C0 (the pane's "add a line": thiscall M; text, a, b, subst, c) copies each
//!   line of the main pane (`M == [S+0x4FD]`) into [`RING`]. A line with `[..]` fields (`subst` set) is taken
//!   after the game's own substitution: a detour on 0x611280 (the substitution, thiscall M, `GString*`) copies the
//!   result while the 0x6114C0 detour has asked for it. Texts the game lays out itself arrive as pane-wide
//!   pieces, one call each (the opening text; 0x611640's long texts re-send at most 5 lines the same way): the
//!   ring joins them again ([`Ring::push`]). 0x610C90 (the pane emptied: a new message) marks a small gap before
//!   the next line. A new adventure (new game, load) empties the log.
//! - **Window thread:** the view polls a counter; on a change it copies the entries (shared text, no copy of the
//!   characters) under the lock and wraps and paints without it.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::{Area, Metrics, View, WM_MOUSEWHEEL, WM_RBUTTONDOWN};
use crate::draw::{Canvas, Text, wrap_lines};
use crate::game;

/// Entries kept.
pub const CAP: usize = 300;
/// Longest line copied from the game (bytes).
const MAX_TEXT: usize = 4096;

/// The black inset, like the game's message pane.
const BG: u32 = 0;
/// The newest message: the message pane's light blue.
const NEW: u32 = 0x82_B4FF;
/// Older lines (faded further with age).
const BODY: u32 = 0xA8_B0C8;
/// Lines logged during a fight (play mode 2).
const COMBAT: u32 = 0xF0_C090;
const HINT: u32 = 0xE8_D8A8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Increases by one per new entry (never reused within a log).
    pub id: u64,
    pub text: Arc<str>,
    /// The same line repeated back to back (shown "×N").
    pub count: u32,
    /// Logged in a fight.
    pub combat: bool,
    /// The pane was emptied before this line (a new message): drawn after a small gap.
    pub gap: bool,
    /// Changes to the text or count since it was added (the view re-wraps on a change).
    pub edits: u32,
}

impl Entry {
    /// The text as shown.
    pub fn shown(&self) -> String {
        if self.count > 1 {
            format!("{} \u{d7}{}", self.text, self.count)
        } else {
            self.text.to_string()
        }
    }
}

/// Lines sent this close together (ms) belong to one laid-out text when the first does not end a sentence and the
/// second starts in lower case: the
/// game breaks long texts into pane-wide lines and sends them one by one in the same pass (the opening text, the
/// meetings' texts); separate events come at least a frame apart (a fight's lines ~250 ms).
pub const JOIN_MS: u64 = 30;

/// The log: the last [`CAP`] lines, pieces of one text joined, repeats collapsed.
pub struct Ring {
    entries: VecDeque<Entry>,
    next_id: u64,
    gap_next: bool,
    /// When the last line came (ms, caller's clock).
    last_at: Option<u64>,
    /// The adventure ([`game::adventure`]) the entries belong to.
    adventure: u32,
}

/// A line ends a sentence (or a heading): the next one starts a new entry.
fn ends_sentence(t: &str) -> bool {
    t.ends_with(['.', '!', '?', ':', ']', ')', '*'])
}

/// A piece that continues prose: starts with a lower-case letter (the game's own status lines are capitals).
fn continues(t: &str) -> bool {
    t.chars().next().is_some_and(|c| c.is_lowercase())
}

impl Ring {
    pub const fn new() -> Ring {
        Ring {
            entries: VecDeque::new(),
            next_id: 1,
            gap_next: false,
            last_at: None,
            adventure: 0,
        }
    }

    /// Adds a line sent at `at` ms (true: the log changed). Empty lines are dropped. A line sent right after the
    /// last one ([`JOIN_MS`]), with no new message between, the last not ending a sentence and this one starting
    /// in lower case, continues that entry. The same text (and kind) as the entry before counts up that entry instead (×N).
    pub fn push(&mut self, text: &str, combat: bool, at: u64) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        let soon = self
            .last_at
            .is_some_and(|t| at.saturating_sub(t) <= JOIN_MS);
        self.last_at = Some(at);
        if let Some(last) = self.entries.back_mut()
            && soon
            && !self.gap_next
            && last.count == 1
            && last.combat == combat
            && !ends_sentence(&last.text)
            && continues(text)
        {
            last.text = Arc::from(format!("{} {text}", last.text));
            last.edits += 1;
            self.collapse_last();
            return true;
        }
        if let Some(last) = self.entries.back_mut()
            && &*last.text == text
            && last.combat == combat
        {
            last.count = last.count.saturating_add(1);
            last.edits += 1;
            self.gap_next = false;
            return true;
        }
        self.entries.push_back(Entry {
            id: self.next_id,
            text: Arc::from(text),
            count: 1,
            combat,
            gap: self.gap_next && !self.entries.is_empty(),
            edits: 0,
        });
        self.next_id += 1;
        self.gap_next = false;
        while self.entries.len() > CAP {
            self.entries.pop_front();
        }
        true
    }

    /// A joined text that now equals the entry before it is a repeat of that one.
    fn collapse_last(&mut self) {
        let n = self.entries.len();
        if n < 2 {
            return;
        }
        let (a, b) = (&self.entries[n - 2], &self.entries[n - 1]);
        if a.text == b.text && a.combat == b.combat {
            self.entries.pop_back();
            let a = self.entries.back_mut().expect("two entries");
            a.count = a.count.saturating_add(1);
            a.edits += 1;
        }
    }

    /// The pane was emptied: the next line starts a new message.
    pub fn gap(&mut self) {
        self.gap_next = true;
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.gap_next = false;
        self.last_at = None;
    }

    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.entries
    }

    /// Empties the log if `adventure` is not the one it belongs to (true: emptied).
    fn follow(&mut self, adventure: u32) -> bool {
        if self.adventure == adventure {
            return false;
        }
        self.adventure = adventure;
        let had = !self.entries.is_empty();
        self.clear();
        had
    }
}

impl Default for Ring {
    fn default() -> Ring {
        Ring::new()
    }
}

/// The game's text as a string (`grim_runtime::text::decode`: a translation's code page or UTF-8, else each
/// byte its own character); CR dropped, tabs and other control characters as spaces, LF kept.
pub fn game_str(b: &[u8]) -> String {
    grim_runtime::text::decode(b)
        .chars()
        .filter(|&c| c != '\r')
        .map(|c| match c {
            '\n' => '\n',
            '\0'..' ' => ' ',
            c => c,
        })
        .collect()
}

/// Rows below the bottom of the view, for a view whose bottom row is `up` rows above the end of entry `idx`.
pub fn back_of(rows: &[usize], idx: usize, up: usize) -> usize {
    rows.get(idx + 1..).map_or(0, |r| r.iter().sum()) + up
}

/// The entry and row a view `back` rows from the bottom ends on (None: at the bottom, following new lines).
pub fn anchor_of(rows: &[usize], back: usize) -> Option<(usize, usize)> {
    if back == 0 {
        return None;
    }
    let mut rem = back;
    for (i, &r) in rows.iter().enumerate().rev() {
        if rem < r {
            return Some((i, rem));
        }
        rem -= r;
    }
    Some((0, rows.first().map_or(0, |r| r.saturating_sub(1))))
}

/// Scroll bounds: from the bottom (0) to where the oldest row reaches the view's top.
pub fn clamp_back(back: isize, total: usize, view: usize) -> usize {
    back.clamp(0, total.saturating_sub(view) as isize) as usize
}

/// How many rows, from the oldest, fit in a view `h` px high with rows `lh` and gaps `gap` px (an entry's gap
/// sits above it; none above the first row shown).
pub fn fit_from_top(rows: &[usize], gaps: &[bool], lh: i32, gap: i32, h: i32) -> usize {
    let (mut y, mut n) = (0, 0);
    for (i, &r) in rows.iter().enumerate() {
        if i > 0 && gaps.get(i).copied().unwrap_or(false) {
            y += gap;
        }
        for _ in 0..r {
            y += lh;
            if y > h {
                return n;
            }
            n += 1;
        }
    }
    n
}

static RING: Mutex<Ring> = Mutex::new(Ring::new());
/// Bumped on every change of the log.
static VERSION: AtomicU32 = AtomicU32::new(0);

fn ring() -> std::sync::MutexGuard<'static, Ring> {
    RING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Milliseconds since the first call (the ring's clock).
fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// Adds a line from the game (game thread).
fn record(text: &[u8]) {
    let s = game_str(text);
    // SAFETY: the party block is allocated once and never moved; a two-byte field.
    let combat = game::party_block().is_some_and(|g| unsafe { game::rd::<u16>(g + 0x4C10) } == 2);
    let adv = game::adventure();
    let mut r = ring();
    let cleared = r.follow(adv);
    if r.push(&s, combat, now_ms()) || cleared {
        VERSION.fetch_add(1, Ordering::Release);
    }
}

fn mark_gap() {
    let adv = game::adventure();
    let mut r = ring();
    if r.follow(adv) {
        VERSION.fetch_add(1, Ordering::Release);
    }
    r.gap();
}

pub struct LogView {
    entries: Vec<Entry>,
    seen: (u32, u32),
    /// Wrapped lines per entry id: (its `edits` when wrapped, lines), for `key`.
    cache: HashMap<u64, (u32, Vec<String>)>,
    /// (body width, font size) the cache was made for.
    key: (i32, i32),
    /// Scrolled back: (entry id, rows of it below the view); None follows the newest line.
    scroll: Option<(u64, usize)>,
    /// Wheel rows not applied yet (positive: back in time).
    pending: isize,
    rows: Vec<usize>,
}

impl LogView {
    pub fn new() -> LogView {
        LogView {
            entries: Vec::new(),
            seen: (u32::MAX, u32::MAX),
            cache: HashMap::new(),
            key: (0, 0),
            scroll: None,
            pending: 0,
            rows: Vec::new(),
        }
    }

    fn sync(&mut self) {
        let adv = game::adventure();
        {
            let mut r = ring();
            if r.follow(adv) {
                VERSION.fetch_add(1, Ordering::Release);
            }
            self.seen = (VERSION.load(Ordering::Acquire), adv);
            self.entries.clear();
            self.entries.extend(r.entries().iter().cloned());
        }
        let oldest = self.entries.first().map_or(u64::MAX, |e| e.id);
        self.cache.retain(|&id, _| id >= oldest);
        if self.entries.is_empty() {
            self.scroll = None;
        }
    }
}

impl Default for LogView {
    fn default() -> LogView {
        LogView::new()
    }
}

/// `c` faded towards the background by `f` (1 = full colour).
fn fade(c: u32, f: u32) -> u32 {
    let mix = |sh: u32| {
        let (a, b) = ((BG >> sh) & 0xFF, (c >> sh) & 0xFF);
        (a + (b.max(a) - a) * f / 100) << sh
    };
    mix(16) | mix(8) | mix(0)
}

impl View for LogView {
    fn title(&self) -> String {
        "MESSAGES".to_string()
    }

    fn surface(&self) -> crate::skin::Surface {
        crate::skin::Surface::Black
    }

    fn poll(&mut self) -> bool {
        (VERSION.load(Ordering::Acquire), game::adventure()) != self.seen
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        if (VERSION.load(Ordering::Acquire), game::adventure()) != self.seen {
            self.sync();
        }
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        if self.key != (a.w, m.body) {
            self.key = (a.w, m.body);
            self.cache.clear();
        }
        for e in &self.entries {
            if self.cache.get(&e.id).is_none_or(|(n, _)| *n != e.edits) {
                let lines = wrap_lines(m.body, false, a.w, &e.shown());
                self.cache.insert(e.id, (e.edits, lines));
            }
        }
        self.rows.clear();
        self.rows
            .extend(self.entries.iter().map(|e| self.cache[&e.id].1.len()));
        let total: usize = self.rows.iter().sum();
        let lh = (m.body * 5 / 4).max(1);
        let gap = lh / 3;
        // Where the view's bottom is, in rows from the newest line.
        let mut back = match self.scroll {
            None => 0,
            Some((id, up)) => match self.entries.binary_search_by_key(&id, |e| e.id) {
                Ok(i) => back_of(&self.rows, i, up),
                Err(_) => total,
            },
        };
        if self.pending != 0 {
            back = (back as isize + self.pending).max(0) as usize;
            self.pending = 0;
        }
        // One row less while scrolled back: the "newer" hint sits there.
        // The deepest scroll puts the oldest row at the top: as many rows as fit from there (gaps included,
        // one row less for the hint).
        let fit = {
            let gaps: Vec<bool> = self.entries.iter().map(|e| e.gap).collect();
            fit_from_top(&self.rows, &gaps, lh, gap, a.h - lh).max(1)
        };
        let back = if back > 0 && fit < total {
            clamp_back(back as isize, total, fit)
        } else {
            0
        };
        let anchor = anchor_of(&self.rows, back);
        self.scroll = anchor.map(|(i, up)| (self.entries[i].id, up));

        let mut bottom = a.y + a.h;
        let hint;
        let mut texts: Vec<Text> = Vec::new();
        let (last, mut skip) = match anchor {
            None => (self.entries.len(), 0),
            Some((i, up)) => {
                bottom -= lh;
                let newer = self.entries.len() - 1 - i + usize::from(up > 0);
                hint = format!("\u{25BC} {newer} newer");
                texts.push(
                    Text::new(a.x, bottom, m.body * 9 / 10, HINT, &hint)
                        .width(a.w)
                        .right(),
                );
                (i + 1, up)
            }
        };
        // The newest message (since the last gap) in full colour; older entries fade with age.
        let newest_msg = self.entries.iter().rposition(|e| e.gap).unwrap_or(0);
        let n = self.entries.len();
        let mut y = bottom;
        'entries: for i in (0..last).rev() {
            let e = &self.entries[i];
            let lines = &self.cache[&e.id].1;
            let color = if i >= newest_msg {
                if e.combat { COMBAT } else { NEW }
            } else {
                let age = (n - 1 - i) as u32;
                let f = 85u32.saturating_sub(age * 2).max(45);
                fade(if e.combat { COMBAT } else { BODY }, f)
            };
            for line in lines.iter().rev() {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                y -= lh;
                if y < a.y {
                    break 'entries;
                }
                texts.push(Text::new(a.x, y, m.body, color, line).width(a.w));
            }
            if e.gap {
                y -= gap;
            }
        }
        c.text(&texts);
    }

    fn mouse(&mut self, msg: u32, wp: usize, _x: i32, _y: i32, _a: Area) -> bool {
        match msg {
            WM_MOUSEWHEEL => {
                let delta = (wp >> 16) as u16 as i16 as isize;
                // A notch (120) is three rows; up goes back in time.
                let rows = delta * 3 / 120;
                let rows = if rows == 0 { delta.signum() } else { rows };
                self.pending += rows;
                true
            }
            WM_RBUTTONDOWN if self.scroll.is_some() => {
                // Back to the newest line.
                self.scroll = None;
                self.pending = 0;
                true
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        // The ring itself empties on the next adventure (see `Ring::follow`); here only the view's state.
        self.entries.clear();
        self.cache.clear();
        self.scroll = None;
        self.pending = 0;
        self.seen = (u32::MAX, u32::MAX);
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    use crate::ID;
    use grim_runtime::guard;
    use std::sync::atomic::AtomicUsize;

    pub static SHOW_TRAMP: AtomicUsize = AtomicUsize::new(0);
    pub static SUBST_TRAMP: AtomicUsize = AtomicUsize::new(0);
    pub static CLEAR_TRAMP: AtomicUsize = AtomicUsize::new(0);

    type ShowFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32) -> u64;
    type OneFn = unsafe extern "thiscall" fn(usize, usize) -> u64;
    type ClearFn = unsafe extern "fastcall" fn(usize) -> u64;

    /// The pane whose 0x611280 result the 0x6114C0 detour waits for (game thread only).
    static CAPTURE: AtomicUsize = AtomicUsize::new(0);
    static CAPTURED: Mutex<Option<Vec<u8>>> = Mutex::new(None);
    static OTHER_LOGS: AtomicU32 = AtomicU32::new(0);
    static LINE_LOGS: AtomicU32 = AtomicU32::new(0);

    /// The main message pane of the live exploring screen.
    fn main_pane(this: usize) -> bool {
        let Some(s) = game::screen() else {
            return false;
        };
        // SAFETY: the screen is published (alive) and we are on the game thread.
        let pane: usize = unsafe { game::rd(s + 0x4FD) };
        if pane != this && this != 0 && OTHER_LOGS.fetch_add(1, Ordering::Relaxed) < 8 {
            grim_runtime::log(&format!(
                "{ID}: log: a line for pane {this:#x}, not the main pane {pane:#x}"
            ));
        }
        pane == this && this != 0
    }

    /// The NUL-terminated text at `p` (at most MAX_TEXT bytes).
    fn cstr(p: usize) -> Vec<u8> {
        let mut v = Vec::new();
        if p == 0 {
            return v;
        }
        for i in 0..MAX_TEXT {
            // SAFETY: the game's string, read up to its NUL.
            let b = unsafe { ((p + i) as *const u8).read() };
            if b == 0 {
                break;
            }
            v.push(b);
        }
        v
    }

    fn trace(how: &str, args: (u32, u32, u32), t: &[u8]) {
        if LINE_LOGS.fetch_add(1, Ordering::Relaxed) < 8 {
            let (a, b, c) = args;
            grim_runtime::log(&format!(
                "{ID}: log {how} ({a:#x} {b:#x} {c:#x}): {}",
                game_str(t)
            ));
        }
    }

    pub unsafe extern "thiscall" fn show(
        this: usize,
        text: usize,
        a: u32,
        b: u32,
        subst: u32,
        c: u32,
    ) -> u64 {
        // The raw line (copied before the game runs), and whether the substituted one is wanted.
        let raw = guard::call_or(
            ID,
            || {
                if !main_pane(this) {
                    return None;
                }
                if subst & 0xFF != 0 {
                    *CAPTURED.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    CAPTURE.store(this, Ordering::Relaxed);
                }
                Some(cstr(text))
            },
            || None,
        );
        // SAFETY: the trampoline runs the original with the same arguments.
        let r = unsafe {
            let f: ShowFn = std::mem::transmute(SHOW_TRAMP.load(Ordering::Relaxed));
            f(this, text, a, b, subst, c)
        };
        CAPTURE.store(0, Ordering::Relaxed);
        if let Some(raw) = raw {
            guard::call_or(
                ID,
                || {
                    let sub = CAPTURED.lock().unwrap_or_else(|e| e.into_inner()).take();
                    let t = sub.as_deref().unwrap_or(&raw);
                    trace(if sub.is_some() { "subst" } else { "line" }, (a, b, c), t);
                    record(t);
                },
                || (),
            );
        }
        r
    }

    pub unsafe extern "thiscall" fn subst(this: usize, gs: usize) -> u64 {
        // SAFETY: the trampoline runs the original with the same arguments.
        let r = unsafe {
            let f: OneFn = std::mem::transmute(SUBST_TRAMP.load(Ordering::Relaxed));
            f(this, gs)
        };
        if this != 0 && CAPTURE.load(Ordering::Relaxed) == this && gs != 0 {
            guard::call_or(
                ID,
                || {
                    // SAFETY: the game's GString (vtable, +4 characters, +8 capacity, +0xC length), just
                    // written by the original.
                    let (p, n) = unsafe { (game::rd::<usize>(gs + 4), game::rd::<u32>(gs + 0xC)) };
                    if p != 0 && (n as usize) < MAX_TEXT {
                        // SAFETY: the string's own buffer, `n` bytes long.
                        let t = unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) };
                        *CAPTURED.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.to_vec());
                    }
                },
                || (),
            );
        }
        r
    }

    pub unsafe extern "fastcall" fn clear(this: usize) -> u64 {
        guard::call_or(
            ID,
            || {
                if main_pane(this) {
                    mark_gap();
                }
            },
            || (),
        );
        // SAFETY: the trampoline runs the original with the same argument.
        unsafe {
            let f: ClearFn = std::mem::transmute(CLEAR_TRAMP.load(Ordering::Relaxed));
            f(this)
        }
    }
}

/// 0x6114C0, the pane's "add a line" (thiscall; text, a, b, subst, c; `ret 0x14`): push ebp; mov ebp, esp;
/// push -1.
const SHOW: u32 = 0x0061_14C0;
const SHOW_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// 0x611280, the `[..]` substitution (thiscall; `GString*`; `ret 4`).
const SUBST: u32 = 0x0061_1280;
/// 0x610C90, the pane emptied (fastcall; `ret`): push ebp; mov ebp, esp; push ecx; mov [ebp-4], 0xCCCCCCCC.
const CLEAR: u32 = 0x0061_0C90;
const CLEAR_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact conventions of what they replace and call the originals.
    unsafe {
        let t = ctx.hook(SHOW, &SHOW_PROLOGUE, detours::show as *const () as usize)?;
        detours::SHOW_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(SUBST, &SHOW_PROLOGUE, detours::subst as *const () as usize)?;
        detours::SUBST_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(CLEAR, &CLEAR_PROLOGUE, detours::clear as *const () as usize)?;
        detours::CLEAR_TRAMP.store(t, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    let _ = (SHOW, SHOW_PROLOGUE, SUBST, CLEAR, CLEAR_PROLOGUE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line a second after the last one (never joined).
    fn add(r: &mut Ring, t: &str, combat: bool) -> bool {
        let at = r.last_at.map_or(0, |a| a + 1000);
        r.push(t, combat, at)
    }

    #[test]
    fn status_lines_of_one_pass_stay_apart() {
        let mut r = Ring::new();
        for t in [
            "* V I C T O R Y *",
            "ALL SURVIVORS GET 90 EXP. POINTS",
            "PARTY RECOVERS 27 GOLD",
            "?HUMMINGBIRDS?",
            "?HUMMINGBIRDS?",
        ] {
            r.push(t, false, 500);
        }
        let shown: Vec<String> = r.entries().iter().map(Entry::shown).collect();
        assert_eq!(
            shown,
            [
                "* V I C T O R Y *",
                "ALL SURVIVORS GET 90 EXP. POINTS",
                "PARTY RECOVERS 27 GOLD",
                "?HUMMINGBIRDS? \u{d7}2"
            ]
        );
    }

    #[test]
    fn the_oldest_row_stays_reachable_with_gaps() {
        // Rows 1, 2, 1 with gaps above the second and third; rows 10 px, gaps 3 px.
        let rows = [1, 2, 1];
        let gaps = [false, true, true];
        assert_eq!(fit_from_top(&rows, &gaps, 10, 3, 40), 3); // 10 + 3 + 20 = 33; + 3 + 10 > 40
        assert_eq!(fit_from_top(&rows, &gaps, 10, 3, 46), 4);
        assert_eq!(fit_from_top(&rows, &gaps, 10, 3, 5), 0);
        // 4 rows, 3 fit from the top: the deepest scroll is 1 row back.
        assert_eq!(clamp_back(9, 4, 3), 1);
    }

    #[test]
    fn pieces_of_one_text_are_joined() {
        let mut r = Ring::new();
        // The opening text: one pass, pane-wide pieces.
        r.push("You awaken in a verdant meadow near", false, 100);
        r.push("dusk, feeling sleepy.", false, 100);
        r.push("NEW ENTRY", false, 110);
        assert_eq!(r.entries().len(), 2);
        assert_eq!(
            &*r.entries()[0].text,
            "You awaken in a verdant meadow near dusk, feeling sleepy."
        );
        assert_eq!(r.entries()[0].edits, 1);
        // Too late, or after a new message: not joined.
        r.push("and more", false, 200);
        r.gap();
        r.push("and more", false, 201);
        assert_eq!(r.entries().len(), 3);
        assert_eq!(r.entries()[2].count, 2);
        // A two-piece text sent twice: the second copy collapses into the first.
        r.gap();
        r.push("You cannot rest", false, 1000);
        r.push("here.", false, 1000);
        r.gap();
        r.push("You cannot rest", false, 2000);
        r.push("here.", false, 2000);
        let last = r.entries().back().unwrap();
        assert_eq!(last.shown(), "You cannot rest here. \u{d7}2");
        assert_eq!(r.entries().len(), 4);
    }

    #[test]
    fn ring_collapses_repeats_and_keeps_the_last_cap() {
        let mut r = Ring::new();
        assert!(!add(&mut r, "   ", false));
        assert!(add(&mut r, "You can't do that.", false));
        assert!(add(&mut r, "You can't do that.", false));
        assert_eq!(r.entries().len(), 1);
        assert_eq!(r.entries()[0].shown(), "You can't do that. \u{d7}2");
        // The same text in a fight is another entry.
        add(&mut r, "You can't do that.", true);
        assert_eq!(r.entries().len(), 2);
        for i in 0..CAP + 10 {
            add(&mut r, &format!("line {i}"), false);
        }
        assert_eq!(r.entries().len(), CAP);
        assert_eq!(
            &*r.entries().back().unwrap().text,
            format!("line {}", CAP + 9)
        );
        let ids: Vec<u64> = r.entries().iter().map(|e| e.id).collect();
        assert!(ids.windows(2).all(|w| w[1] == w[0] + 1));
    }

    #[test]
    fn gaps_mark_the_next_line_only() {
        let mut r = Ring::new();
        r.gap();
        add(&mut r, "first", false);
        assert!(!r.entries()[0].gap, "no gap above the very first line");
        r.gap();
        add(&mut r, "second", false);
        add(&mut r, "third", false);
        let g: Vec<bool> = r.entries().iter().map(|e| e.gap).collect();
        assert_eq!(g, [false, true, false]);
        // A repeat after a new message counts up and eats the gap.
        r.gap();
        add(&mut r, "third", false);
        add(&mut r, "fourth", false);
        assert_eq!(r.entries().len(), 4);
        assert!(!r.entries()[3].gap);
    }

    #[test]
    fn a_new_adventure_empties_the_log() {
        let mut r = Ring::new();
        r.follow(1);
        add(&mut r, "old", false);
        assert!(!r.follow(1));
        assert!(r.follow(2));
        assert!(r.entries().is_empty());
    }

    #[test]
    fn game_str_maps_each_byte() {
        assert_eq!(game_str("Привет".as_bytes()), "Привет");
        assert_eq!(game_str(b"Caf\xe9 \xd7 2"), "Caf\u{e9} \u{d7} 2");
        assert_eq!(game_str(b"a\r\nb\tc"), "a\nb c");
        assert_eq!(game_str(&[0xFF]), "\u{ff}");
    }

    #[test]
    fn scroll_positions_round_trip_and_clamp() {
        let rows = [2, 1, 3, 1];
        assert_eq!(anchor_of(&rows, 0), None);
        assert_eq!(anchor_of(&rows, 1), Some((2, 0)));
        assert_eq!(anchor_of(&rows, 3), Some((2, 2)));
        assert_eq!(anchor_of(&rows, 4), Some((1, 0)));
        for back in 1..7 {
            let (i, up) = anchor_of(&rows, back).unwrap();
            assert_eq!(back_of(&rows, i, up), back);
        }
        // 7 rows, a view of 3: back at most 4; never below 0.
        assert_eq!(clamp_back(10, 7, 3), 4);
        assert_eq!(clamp_back(-5, 7, 3), 0);
        assert_eq!(clamp_back(3, 2, 3), 0);
    }

    #[test]
    fn fading_goes_towards_the_background() {
        assert_eq!(fade(BODY, 100), BODY);
        assert_eq!(fade(BODY, 0), BG);
    }
}
