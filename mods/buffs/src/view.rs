//! What is drawn: the two buttons, the countdown on the game's own icon of each running party effect, the portrait
//! badges and the set-up window, onto a copy of each frame on its way to the window (gdi32 `SetDIBitsToDevice`, as the quick bar's strip).
//!
//! They show wherever the exploring or fighting screen is uncovered: two ornaments of the view's frame ([`ANCHORS`])
//! must be in the frame, known by their hashes, and for a portrait the top edge of its frame, so anything the game
//! opens over them (a menu, the map, the review screen, an icon's list) hides what it covers. The game's pointer,
//! which the frame carries, is left out of the test and stays on top of the badges.
//!
//! The mouse comes from fit-screen's picture hook (window thread): it takes clicks on the buttons and everything in
//! the set-up window; badges take none, so a click on one still reaches the portrait.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use grim_art::draw::{self, Canvas, Text};
use grim_mod_info::overlay;
use grim_mod_side_panels::quick::strip::{band_hash, nearest, read_dib};

use crate::badges::Badge;
use crate::icons;
use crate::plan::{self, SPELLS};

type Rect = [i32; 4];

/// Two ornaments of the view's frame, above and below the view (game pixels), the same exploring and fighting, with
/// the hash of their palette indices (build 4388404).
const ANCHORS: [(Rect, u64); 2] = [
    ([488, 10, 48, 10], 0xabfd_c5a7_6b62_e8a1),
    ([470, 452, 84, 8], 0xd80f_ab58_13e0_e3ca),
];
/// The top edge of a portrait's frame, relative to its panel: left and right column.
const EDGES: [(Rect, u64); 2] = [
    ([12, 12, 78, 3], 0x59f6_d038_e78c_1201),
    ([114, 12, 78, 3], 0x59f6_d038_e78c_1201),
];

const BUTTONS: [Rect; 2] = [[249, 465, 58, 16], [713, 465, 58, 16]];
const BUTTON_TEXT: [&str; 2] = ["BATTLE", "TRAVEL"];
const ICON_WINDOW: (i32, i32) = (242, 10);
const ICON: i32 = 48;
const CHIP_H: i32 = 13;
const SMALL_W: i32 = 50;
const SMALL_H: i32 = 12;
/// Badges on a portrait at most (one more line says how many are left out).
const SMALL_MAX: usize = 4;
const SETUP: Rect = [336, 84, 352, 292];
const ROW_H: i32 = 18;
const ROWS_Y: i32 = 42;

const GOLD: u32 = 0xE8_C060;
const WHITE: u32 = 0xF0_F0F0;
const GREY: u32 = 0x90_8878;
const DARK: u32 = 0x18_1008;
const GOOD: u32 = 0x60_D060;
const BAD: u32 = 0xF0_6040;
const LOW: u32 = 0xF0_9030;
/// No pixel.
const CLEAR: u32 = 0xFF_00FF;
/// No pixel, in palette indices.
const NONE: u16 = 256;

static BUTTONS_ON: AtomicBool = AtomicBool::new(false);
static PARTY_ON: AtomicBool = AtomicBool::new(false);
static PORTRAITS_ON: AtomicBool = AtomicBool::new(false);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
/// The set-up window: list + 1, 0 closed.
static SETUP_OPEN: AtomicU8 = AtomicU8::new(0);
/// The pointer, game pixels (off the picture: -1, -1).
static POINTER: Mutex<(i32, i32)> = Mutex::new((-1, -1));
/// The last frame that carried the buttons, for the window thread's `owns`.
static SHOWN: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

#[derive(Clone, PartialEq, Default)]
struct Data {
    effects: Vec<(usize, i32)>,
    /// Where each effect's icon is drawn (relative to [`ICON_WINDOW`]).
    places: icons::Places,
    /// Per screen panel.
    portraits: [Vec<Badge>; 8],
    /// Exploring: the buttons work; each lit or not.
    buttons: Option<[bool; 2]>,
    /// For the set-up window: how many living members know each spell, and the running values.
    known: [usize; SPELLS.len()],
    now: [i32; SPELLS.len()],
}

struct Piece {
    at: Rect,
    px: Vec<u16>,
    /// Where the pointer brings up the text.
    hot: Rect,
    /// On this panel's portrait (hidden while the portrait is covered).
    panel: Option<usize>,
    /// Hover text.
    text: Option<(String, String)>,
}

/// What a scene is drawn from besides its data: palette hash, set-up list, the rules, the pointer's button.
type Key = (u64, u8, [plan::Rule; 2], Option<usize>);

#[derive(Default)]
struct State {
    data: Data,
    read: Option<Instant>,
    key: Option<Key>,
    scene: Arc<Vec<Piece>>,
    anchors: [Option<Vec<u8>>; 2],
    edges: [Option<Vec<u8>>; 8],
    logged: Vec<u64>,
    texted: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

// ---- drawing ----

/// The infinity sign (9 x 5).
const FOREVER: [&str; 5] = [
    ".XX...XX.",
    "X..X.X..X",
    "X...X...X",
    "X..X.X..X",
    ".XX...XX.",
];

fn forever(c: &mut Canvas, x: i32, y: i32, col: u32) {
    for (r, l) in FOREVER.iter().enumerate() {
        for (k, b) in l.bytes().enumerate() {
            if b == b'X' {
                c.fill(x + k as i32, y + r as i32, 1, 1, col);
            }
        }
    }
}

fn button(label: &str, w: i32, h: i32, lit: bool, hover: bool) -> Canvas {
    let mut c = Canvas::new(w, h, if lit { 0x50_1C10 } else { 0x20_1810 });
    c.rect(
        0,
        0,
        w,
        h,
        1,
        if hover {
            WHITE
        } else if lit {
            GOLD
        } else {
            0x58_4C40
        },
    );
    c.text(&[
        Text::new(0, (h - 16) / 2, 10, if lit { GOLD } else { GREY }, label)
            .center()
            .width(w),
    ]);
    c
}

/// The steps left, on the lower edge of the game's icon; orange in the last ten.
fn party_chip(v: i32) -> Canvas {
    let num = v.to_string();
    let w = draw::text_width(10, false, &num) + 7;
    let mut c = Canvas::new(w, CHIP_H, DARK);
    c.rect(0, 0, w, CHIP_H, 1, GOOD);
    let col = if v <= 10 { LOW } else { WHITE };
    c.text(&[Text::new(0, -2, 10, col, &num).center().width(w)]);
    c
}

/// An icon drawn at `at` in the icon window: its place on the screen, and where its number (width `w`) goes; `up`
/// when the effect it shares the place with runs too.
fn icon_places(at: (i32, i32), w: i32, up: bool) -> (Rect, (i32, i32)) {
    let (x, y) = (ICON_WINDOW.0 + at.0, ICON_WINDOW.1 + at.1);
    let ny = y + ICON - CHIP_H + 2 - if up { CHIP_H } else { 0 };
    ([x, y, ICON, ICON], (x + (ICON - w) / 2, ny))
}

fn small_chip(b: &Badge) -> Canvas {
    let col = if b.good { GOOD } else { BAD };
    let mut c = Canvas::new(SMALL_W, SMALL_H, DARK);
    c.fill(0, 0, 2, SMALL_H, col);
    c.text(&[Text::new(4, -2, 9, col, b.code)]);
    match b.left {
        Some(n) => {
            let n = n.min(999).to_string();
            c.text(&[Text::new(0, -2, 9, WHITE, &n).right().width(SMALL_W - 1)]);
        }
        None => forever(&mut c, SMALL_W - 12, 4, WHITE),
    }
    c
}

/// The set-up window's rows: a spell, then the target, the reserve and CLOSE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setup {
    Spell(usize),
    Target(i32),
    Reserve(i32),
    Close,
}

const NUMBERS_Y: i32 = ROWS_Y + ROW_H * SPELLS.len() as i32 + 6;
const LESS_X: i32 = 226;
const MORE_X: i32 = 314;

/// What lies at (x, y) in the set-up window.
fn setup_hit(x: i32, y: i32) -> Option<Setup> {
    let (x, y) = (x - SETUP[0], y - SETUP[1]);
    let row = (y - ROWS_Y).div_euclid(ROW_H);
    if (8..SETUP[2] - 8).contains(&x) && (0..SPELLS.len() as i32).contains(&row) {
        return Some(Setup::Spell(row as usize));
    }
    let step = if (LESS_X..LESS_X + 24).contains(&x) {
        -1
    } else if (MORE_X..MORE_X + 24).contains(&x) {
        1
    } else {
        0
    };
    match (y - NUMBERS_Y).div_euclid(ROW_H + 2) {
        0 if step != 0 => Some(Setup::Target(step * 10)),
        1 if step != 0 => Some(Setup::Reserve(step * 10)),
        _ if inside([SETUP[2] - 24, 6, 18, 18], x, y) => Some(Setup::Close),
        _ => None,
    }
}

fn setup_window(which: usize, d: &Data) -> Canvas {
    let [_, _, w, h] = SETUP;
    let rule = crate::rule(which);
    let mut c = Canvas::new(w, h, 0x18_1410);
    if let Some(a) = grim_art::art::get() {
        c.tile(&a.wall, 0, 0, w, h, 0, 0);
        c.tint(0, 0, w, h, 0, 150);
    }
    c.rect(0, 0, w, h, 2, GOLD);
    let title = format!("{} BUFFS", BUTTON_TEXT[which]);
    c.text(&[
        Text::new(10, 7, 14, GOLD, &title).bold(),
        Text::new(10, 26, 10, GREY, "Kept up by one click"),
        Text::new(180, 26, 10, GREY, "known by").right().width(80),
        Text::new(262, 26, 10, GREY, "now").right().width(76),
        Text::new(w - 24, 8, 12, WHITE, "X").center().width(18),
    ]);
    for (i, s) in SPELLS.iter().enumerate() {
        let y = ROWS_Y + ROW_H * i as i32;
        let on = rule.list >> i & 1 != 0;
        c.fill(10, y + 2, 12, 12, 0x08_0604);
        c.rect(10, y + 2, 12, 12, 1, if on { GOLD } else { GREY });
        if on {
            c.fill(13, y + 5, 6, 6, GOLD);
        }
        let col = if d.known[i] == 0 { GREY } else { WHITE };
        let known = if d.known[i] == 0 {
            "nobody".to_string()
        } else {
            d.known[i].to_string()
        };
        let now = if d.now[i] > 0 {
            d.now[i].to_string()
        } else {
            "-".into()
        };
        c.text(&[
            Text::new(30, y + 2, 11, col, s.name),
            Text::new(180, y + 2, 11, col, &known).right().width(80),
            Text::new(262, y + 2, 11, col, &now).right().width(76),
        ]);
    }
    for (k, (label, v)) in [
        ("Cast below (steps left)", rule.target.to_string()),
        ("Magic each caster keeps", format!("{}%", rule.reserve)),
    ]
    .iter()
    .enumerate()
    {
        let y = NUMBERS_Y + (ROW_H + 2) * k as i32;
        for (x, s) in [(LESS_X, "-"), (MORE_X, "+")] {
            c.fill(x, y, 24, 16, 0x50_1C10);
            c.rect(x, y, 24, 16, 1, GOLD);
            c.text(&[Text::new(x, y + 2, 11, WHITE, s).center().width(24)]);
        }
        c.text(&[
            Text::new(10, y + 2, 11, WHITE, label),
            Text::new(LESS_X + 24, y + 2, 11, GOLD, v)
                .center()
                .width(MORE_X - LESS_X - 24),
        ]);
    }
    c
}

/// A character panel's corner: two columns of four, 189 pixels apart (the frames' pixels repeat exactly so).
fn panel_origin(i: usize) -> (i32, i32) {
    (
        if i.is_multiple_of(2) { 10 } else { 814 },
        8 + (i / 2) as i32 * 189,
    )
}

/// The portrait's picture on the screen, panel `i`.
fn portrait(i: usize) -> Rect {
    let (x, y) = panel_origin(i);
    [x + EDGES[i % 2].0[0], y + 12, 78, 78]
}

fn button_text(which: usize) -> (String, String) {
    let r = crate::rule(which);
    let what = if r.list == 0 {
        "nothing yet".to_string()
    } else {
        plan::format_list(r.list)
    };
    (
        format!("{} BUFFS", BUTTON_TEXT[which]),
        format!(
            "Casts what is below {} on this list: {what}.\n\
             The caster with the most magic to spare casts; everyone keeps {}% of theirs. \
             Lit: something is low and can be cast.\n\
             - Right-click: choose the spells. A click while it casts: stop.\n\
             - Key: {} unless you changed it (key-map).",
            r.target,
            r.reserve,
            ["V", "T"][which]
        ),
    )
}

fn scene(d: &Data, setup: u8, hover: Option<usize>, pal: &[[u8; 3]]) -> Vec<Piece> {
    let mut map = nearest(pal);
    let mut piece = |c: Canvas, x: i32, y: i32, panel, text| Piece {
        at: [x, y, c.w, c.h],
        hot: [x, y, c.w, c.h],
        px: c
            .px
            .iter()
            .map(|&v| if v == CLEAR { NONE } else { u16::from(map(v)) })
            .collect(),
        panel,
        text,
    };
    let mut out = Vec::new();
    if PARTY_ON.load(Ordering::Relaxed) {
        let snap = grim_mod_info::snap::Snap {
            effects: {
                let mut e = [0; 22];
                d.effects.iter().for_each(|&(n, v)| e[n] = v);
                e
            },
            ..Default::default()
        };
        for &(n, v) in &d.effects {
            let c = party_chip(v);
            // The game puts 8 and 9, and 10 and 11, in one place; gathered, each has its own.
            let shares = |m: usize| snap.effects[m] > 0 && d.places[m] == d.places[n];
            let up = matches!(n, 8 | 10) && shares(n + 1);
            let (icon, (x, y)) = icon_places(d.places[n], c.w, up);
            let mut p = piece(c, x, y, None, grim_mod_info::temp::effect(n, &snap));
            // With both, the upper half of the icon is the raised one's.
            p.hot = match (n, up) {
                (_, true) => [icon[0], icon[1], ICON, ICON - CHIP_H + 2],
                (9 | 11, _) if shares(n - 1) => p.at,
                _ => icon,
            };
            out.push(p);
        }
    }
    for (i, list) in d.portraits.iter().enumerate() {
        let [px, py, pw, ph] = portrait(i);
        // On the picture's outer side, from the bottom up.
        let x = if i % 2 == 0 {
            px + 4
        } else {
            px + pw - 4 - SMALL_W
        };
        let shown = if list.len() > SMALL_MAX {
            SMALL_MAX - 1
        } else {
            list.len()
        };
        let lines = shown + usize::from(list.len() > shown);
        let top = py + ph - 4 - lines as i32 * SMALL_H;
        for (k, b) in list[..shown].iter().enumerate() {
            let y = top + k as i32 * SMALL_H;
            let text = Some((b.title.clone(), b.body.clone()));
            out.push(piece(small_chip(b), x, y, Some(i), text));
        }
        if list.len() > shown {
            let mut c = Canvas::new(SMALL_W, SMALL_H, DARK);
            let more = format!("+{} more", list.len() - shown);
            c.text(&[Text::new(0, -2, 9, WHITE, &more).center().width(SMALL_W)]);
            let body = list[shown..]
                .iter()
                .map(|b| match b.left {
                    Some(n) => format!("!{}: about {n} steps", b.title),
                    None => format!("!{}: until cured", b.title),
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = Some(("ALSO TEMPORARY".to_string(), body));
            let y = top + shown as i32 * SMALL_H;
            out.push(piece(c, x, y, Some(i), text));
        }
    }
    if let Some(lit) = d.buttons {
        if BUTTONS_ON.load(Ordering::Relaxed) {
            for w in 0..2 {
                let r = BUTTONS[w];
                let c = button(BUTTON_TEXT[w], r[2], r[3], lit[w], hover == Some(w));
                out.push(piece(c, r[0], r[1], None, Some(button_text(w))));
            }
        }
        if setup != 0 {
            let c = setup_window(usize::from(setup - 1), d);
            out.push(piece(c, SETUP[0], SETUP[1], None, None));
        }
    }
    out
}

// ---- the game's data (game thread) ----

#[cfg(target_arch = "x86")]
fn read_data() -> Data {
    use crate::game;
    use grim_mod_info::{explore::RESIST_NAMES, skills::SKILL_NAMES};
    use grim_runtime::addr::{PANEL_RECORD, RECORD_SIZE, SCREEN_PANELS};
    let mut d = Data::default();
    let (s, p) = (game::screen(), game::party());
    if s == 0 || p == 0 {
        return d;
    }
    let e = game::effects();
    d.places = icons::places();
    // Gathered, an icon the game doesn't show yet has no place in the row.
    d.effects = (0..22)
        .filter(|&n| e[n] > 0 && icons::placed(n))
        .map(|n| (n, e[n]))
        .collect();
    if PORTRAITS_ON.load(Ordering::Relaxed) {
        for (i, list) in d.portraits.iter_mut().enumerate() {
            // SAFETY: the screen's eight panel pointers and each panel's record pointer.
            let rec: usize = unsafe {
                let q: usize = grim_mod_side_panels::game::rd(s + SCREEN_PANELS + 4 * i);
                if q == 0 {
                    continue;
                }
                grim_mod_side_panels::game::rd(q + PANEL_RECORD)
            };
            let off = rec.wrapping_sub(p);
            if off % RECORD_SIZE != 0 || off / RECORD_SIZE >= 8 || !game::alive(rec) {
                continue;
            }
            *list =
                crate::badges::badges(&game::raw(rec), &|n| RESIST_NAMES[n].to_string(), &|n| {
                    SKILL_NAMES[n].to_string()
                });
        }
    }
    if grim_mod_fix::game::exploring(s) {
        d.buttons = Some(game::wanted());
        let m = game::members();
        for (i, sp) in SPELLS.iter().enumerate() {
            d.known[i] = m.iter().filter(|m| m.knows >> i & 1 != 0).count();
            d.now[i] = e[sp.effect];
        }
    }
    d
}

#[cfg(not(target_arch = "x86"))]
fn read_data() -> Data {
    Data::default()
}

/// The band `r` of the frame is what it was the first time (known by its hash); the pointer's pixels don't count.
fn same(
    name: &str,
    r: Rect,
    hash: u64,
    seen: &mut Option<Vec<u8>>,
    logged: &mut Vec<u64>,
    px: &dyn Fn(i32, i32) -> Option<u8>,
) -> bool {
    let band: Vec<Option<u8>> = (r[1]..r[1] + r[3])
        .flat_map(|y| (r[0]..r[0] + r[2]).map(move |x| (x, y)))
        .map(|(x, y)| px(x, y))
        .collect();
    if let Some(t) = seen {
        return band
            .iter()
            .zip(t.iter())
            .all(|(b, v)| b.is_none_or(|b| b == *v));
    }
    let Some(t) = band.into_iter().collect::<Option<Vec<u8>>>() else {
        return false;
    };
    let h = band_hash(&t);
    if h != hash {
        if logged.len() < 40 && !logged.contains(&h) {
            logged.push(h);
            grim_runtime::log(&format!("{}: {name} covered ({h:#018x})", crate::ID));
        }
        return false;
    }
    *seen = Some(t);
    true
}

#[allow(clippy::too_many_arguments)]
fn compose(
    x: i32,
    y: i32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> Option<usize> {
    // Only the game's own thread, while a party is out: the main menu and any other thread have nothing to show.
    if crate::game::screen() == 0 || grim_mod_character::screen_open() {
        return None;
    }
    let (width, height, pal) = read_dib(bmi, usage)?;
    if start != 0 || lines as usize != height || bits == 0 {
        return None;
    }
    let stride = (width + 3) & !3;
    // Bottom-up, as strip.rs.
    let at = |gx: i32, gy: i32| -> Option<usize> {
        let mr = sy + (h as i32 - 1) - (gy - y);
        let mc = sx + (gx - x);
        (mr >= 0 && (mr as usize) < height && mc >= 0 && (mc as usize) < width)
            .then(|| mr as usize * stride + mc as usize)
    };
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    let src = unsafe { std::slice::from_raw_parts(bits as *const u8, stride * height) };
    let ptr = grim_mod_quick_equip::pointer::mask();
    let covered = |gx: i32, gy: i32| ptr.as_ref().is_some_and(|p| p.covers(gx, gy));
    let px = |gx: i32, gy: i32| {
        // Its box and a little around, not only its pixels: the edge of the drawn pointer is not all in the mask.
        if ptr.as_ref().is_some_and(|p| p.near(gx, gy, 4)) {
            None
        } else {
            at(gx, gy).map(|i| src[i])
        }
    };
    let mut g = STATE.lock().ok()?;
    let st = g.get_or_insert_with(State::default);
    for (k, (r, hash)) in ANCHORS.iter().enumerate() {
        if !same(
            ["frame top", "frame bottom"][k],
            *r,
            *hash,
            &mut st.anchors[k],
            &mut st.logged,
            &px,
        ) {
            SETUP_OPEN.store(0, Ordering::Relaxed);
            return None;
        }
    }
    // At once when the icons moved: a number stays on its icon.
    let moved = icons::take_moved();
    if moved || st.read.is_none_or(|t| t.elapsed().as_millis() >= 150) {
        st.read = Some(Instant::now());
        let d = read_data();
        if d != st.data {
            st.data = d;
            st.key = None;
        }
    }
    if st.data.buttons.is_none() {
        SETUP_OPEN.store(0, Ordering::Relaxed);
    }
    let pointer = *POINTER.lock().ok()?;
    let hover = BUTTONS
        .iter()
        .position(|&r| inside(r, pointer.0, pointer.1));
    let pal_hash = band_hash(pal.as_flattened());
    let setup = SETUP_OPEN.load(Ordering::Relaxed);
    let key = (pal_hash, setup, [crate::rule(0), crate::rule(1)], hover);
    if st.key != Some(key) {
        st.scene = Arc::new(scene(&st.data, setup, hover, &pal));
        st.key = Some(key);
    }
    *SHOWN.lock().ok()? = Some((Instant::now(), st.data.buttons.is_some()));
    if st.scene.is_empty() {
        if std::mem::take(&mut st.texted) {
            overlay::hide_over();
        }
        return None;
    }
    let open: [bool; 8] = std::array::from_fn(|i| {
        if st.data.portraits[i].is_empty() {
            return false;
        }
        let (r, hash) = EDGES[i % 2];
        let (ox, oy) = panel_origin(i);
        same(
            &format!("portrait {i}"),
            [ox + r[0], oy + r[1], r[2], r[3]],
            hash,
            &mut st.edges[i],
            &mut st.logged,
            &px,
        )
    });
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != src.len() {
        frame.resize(src.len(), 0);
    }
    frame.copy_from_slice(src);
    let mut text = None;
    for p in st.scene.iter() {
        if p.panel.is_some_and(|i| !open[i]) {
            continue;
        }
        let [bx, by, bw, bh] = p.at;
        for r in 0..bh {
            for c in 0..bw {
                let v = p.px[(r * bw + c) as usize];
                if v != NONE
                    && !covered(bx + c, by + r)
                    && let Some(i) = at(bx + c, by + r)
                {
                    frame[i] = v as u8;
                }
            }
        }
        if inside(p.hot, pointer.0, pointer.1) {
            // The last one drawn is on top (the set-up window has no text and hides what is under it).
            text = p.text.clone();
        }
    }
    if let Some((title, body)) = text {
        st.texted = true;
        overlay::show_over(
            overlay::Panel {
                title,
                body,
                near: pointer,
            },
            400,
        );
    } else if std::mem::take(&mut st.texted) {
        overlay::hide_over();
    }
    Some(frame.as_ptr() as usize)
}

// ---- the mouse (window thread) ----

/// The buttons were on a frame in the last 400 ms.
fn live() -> bool {
    SHOWN
        .lock()
        .is_ok_and(|s| s.is_some_and(|(t, b)| b && t.elapsed().as_millis() < 400))
}

/// The button at a game pixel.
fn button_at(x: i32, y: i32) -> Option<usize> {
    BUTTONS_ON
        .load(Ordering::Relaxed)
        .then(|| BUTTONS.iter().position(|&r| inside(r, x, y)))
        .flatten()
}

fn owns(x: i32, y: i32) -> bool {
    let Some((gx, gy)) = grim_mod_side_panels::quick::to_game(x, y) else {
        return false;
    };
    !grim_runtime::guard::is_failed(crate::ID)
        && live()
        && (button_at(gx, gy).is_some()
            || SETUP_OPEN.load(Ordering::Relaxed) != 0 && inside(SETUP, gx, gy))
}

fn mouse(msg: u32, _wp: usize, x: i32, y: i32) {
    let at = grim_mod_side_panels::quick::to_game(x, y).unwrap_or((-1, -1));
    if let Ok(mut p) = POINTER.lock() {
        *p = at;
    }
    // Presses (and the second press of a double click).
    let left = matches!(msg, 0x201 | 0x203);
    let right = matches!(msg, 0x204 | 0x206);
    if !left && !right {
        return;
    }
    let open = SETUP_OPEN.load(Ordering::Relaxed);
    if open != 0 && inside(SETUP, at.0, at.1) {
        if !left {
            return;
        }
        let which = usize::from(open - 1);
        match setup_hit(at.0, at.1) {
            Some(Setup::Spell(i)) => crate::change(which, |r| r.list ^= 1 << i),
            Some(Setup::Target(d)) => crate::change(which, |r| r.target += d),
            Some(Setup::Reserve(d)) => crate::change(which, |r| r.reserve += d),
            Some(Setup::Close) => SETUP_OPEN.store(0, Ordering::Relaxed),
            None => {}
        }
        return;
    }
    if let Some(w) = button_at(at.0, at.1) {
        if left {
            SETUP_OPEN.store(0, Ordering::Relaxed);
            // The second press of a double click is no second order.
            if msg == 0x201 {
                crate::click(w);
            }
        } else {
            // The same button again closes it.
            let n = w as u8 + 1;
            SETUP_OPEN.store(if open == n { 0 } else { n }, Ordering::Relaxed);
        }
    }
}

static HOOK: grim_mod_fit_screen::PictureHook = grim_mod_fit_screen::PictureHook { owns, mouse };

#[allow(clippy::too_many_arguments)]
extern "system" fn set_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> i32 {
    // SAFETY: the previous `SetDIBitsToDevice` in the chain, stored when the import slot was swapped.
    let orig: overlay::SetDibFn =
        unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    let ours = grim_runtime::guard::call_or(
        crate::ID,
        || compose(x, y, h, sx, sy, start, lines, bits, bmi, usage),
        || None,
    );
    // The copy is only written in `compose`, on this same (game) thread.
    orig(
        dc,
        x,
        y,
        w,
        h,
        sx,
        sy,
        start,
        lines,
        ours.unwrap_or(bits),
        bmi,
        usage,
    )
}

/// Hooks the frame's way to the window.
#[cfg(target_arch = "x86")]
pub fn install(
    ctx: &mut grim_runtime::ModCtx,
    buttons: bool,
    party: bool,
    portraits: bool,
) -> Result<(), String> {
    if !(buttons || party || portraits) {
        return Ok(());
    }
    if buttons && !grim_mod_fit_screen::active() {
        ctx.log("fit-screen is off: no buttons (key-map's keys still work)");
    }
    BUTTONS_ON.store(buttons && grim_mod_fit_screen::active(), Ordering::Relaxed);
    PARTY_ON.store(party, Ordering::Relaxed);
    PORTRAITS_ON.store(portraits, Ordering::Relaxed);
    grim_mod_fit_screen::set_picture_hook(&HOOK);
    // SAFETY: the detour has the exact signature of what it replaces and calls the next in the chain.
    let o = unsafe {
        ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?
    };
    SET_DIB_ORIG.store(o, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_the_view() {
        let own = icons::OWN;
        for at in own.into_iter().chain(icons::pack(&[true; 22])) {
            let (icon, (x, y)) = icon_places(at, 35, false);
            assert!(
                x >= 258 && x + 35 <= 770 && y >= 26 && y + CHIP_H <= 445,
                "{at:?}"
            );
            assert!(inside(icon, x, y));
        }
        for (n, at) in own.iter().enumerate() {
            let shared: Vec<_> = (0..22).filter(|&m| own[m] == *at).collect();
            assert!(
                shared.len() == 1 || shared == [8, 9] || shared == [10, 11],
                "{n}"
            );
        }
        let (_, (_, y)) = icon_places(own[8], 20, true);
        assert_eq!(y + CHIP_H, icon_places(own[9], 20, false).1.1);
    }

    #[test]
    fn setup_places() {
        let [x, y, w, h] = SETUP;
        assert_eq!(setup_hit(x + 12, y + ROWS_Y + 3), Some(Setup::Spell(0)));
        assert_eq!(
            setup_hit(x + 100, y + ROWS_Y + ROW_H * 9 + 3),
            Some(Setup::Spell(9))
        );
        assert_eq!(
            setup_hit(x + LESS_X + 3, y + NUMBERS_Y + 3),
            Some(Setup::Target(-10))
        );
        assert_eq!(
            setup_hit(x + MORE_X + 3, y + NUMBERS_Y + ROW_H + 5),
            Some(Setup::Reserve(10))
        );
        assert_eq!(setup_hit(x + w - 15, y + 12), Some(Setup::Close));
        assert_eq!(setup_hit(x + 100, y + 10), None);
        assert!(NUMBERS_Y + 2 * (ROW_H + 2) < h);
    }

    #[test]
    fn a_covered_band_is_seen() {
        let clean = |x: i32, _: i32| Some(x as u8);
        let h = band_hash(&[0, 1, 2, 3]);
        let (mut seen, mut log) = (None, Vec::new());
        let r = [0, 0, 4, 1];
        assert!(!same("t", r, h, &mut seen, &mut log, &|_, _| Some(9)));
        assert!(same("t", r, h, &mut seen, &mut log, &clean));
        // The pointer over it doesn't count; anything else does.
        assert!(same("t", r, h, &mut seen, &mut log, &|x, _| (x != 2)
            .then_some(x as u8)));
        assert!(!same("t", r, h, &mut seen, &mut log, &|_, _| Some(9)));
    }
}
