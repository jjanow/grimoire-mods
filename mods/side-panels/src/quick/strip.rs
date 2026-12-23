//! The quick-use bar as a strip in the picture, for screens without side bars wide enough for panels (4:3, or
//! bars under 200 pixels): over the Grimoire title between the moon and the dice buttons (model::STRIP), drawn onto
//! a copy of each frame on its way to the window (gdi32 `SetDIBitsToDevice`, as the character screen draws), never
//! into the game's own picture, so it is gone the first frame it is not wanted.
//!
//! It shows only while the exploring screen is what is shown: a pass ended within the last second, no sub-screen,
//! no fight, the character screen closed, and the title's pixels in the frame are the title's (a window the game
//! opens over them, a message box, the map, hides the strip; the game's own pointer, which the frame carries, is
//! left out of that test). The title is known by its hash ([`TITLE_HASH`]), taken from the first frame that shows it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use super::model::{self, ARROW_W, CELL_H, CELL_W, STRIP, StripHit};

static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct State {
    /// First cell shown.
    scroll: usize,
    hover: Option<usize>,
    /// We put the info text up (the hover), and where the pointer was (game pixels).
    texted: bool,
    near: (i32, i32),
    /// The strip in the frame's palette indices, and what it was drawn from.
    img: Option<(u64, Vec<u8>)>,
    /// The title's pixels (palette indices of the strip's rectangle), once a frame showed them.
    title: Option<Vec<u8>>,
    /// Frames whose band was not the title (logged, a few).
    misses: u32,
    /// When the strip was last put on a frame.
    drawn: Option<Instant>,
}

/// FNV-1a of the title's palette indices in the strip's rectangle, rows top to bottom (build 4388404; rig s102:
/// the same in Quick Start's meadow and in the Tabernacle of Music, at 1680x1050).
const TITLE_HASH: u64 = 0x6545_e3ec_da9f_16a1;

pub fn band_hash(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |a, &v| {
        (a ^ u64::from(v)).wrapping_mul(0x100_0000_01b3)
    })
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}

/// The strip was on a frame in the last 400 ms (it takes the mouse while so).
pub fn shown() -> bool {
    ON.load(Ordering::Relaxed) && with(|s| s.drawn.is_some_and(|t| t.elapsed().as_millis() < 400))
}

/// The strip is wanted: on, no panel in a bar, exploring with nothing over it.
fn wanted() -> bool {
    ON.load(Ordering::Relaxed)
        && super::PLACE.load(Ordering::Relaxed) != 0
        && !super::IN_BAR.load(Ordering::Relaxed)
        && super::exploring_shown()
}

// ---- the mouse (window thread, game pixels) ----

pub fn leave() {
    with(|s| {
        s.hover = None;
        if std::mem::take(&mut s.texted) {
            super::hover_off();
        }
    });
}

pub fn mouse(msg: u32, wp: usize, gx: i32, gy: i32) {
    let snap = super::snapshot();
    let n = snap.cells.len();
    let shown = model::strip_cells();
    let hit = model::strip_hit(gx, gy);
    let fight = super::in_fight();
    let mut act: Option<(bool, usize)> = None;
    let mut text = None;
    with(|s| {
        s.scroll = s.scroll.min(n.saturating_sub(shown));
        let cell = |s: &State| match hit {
            Some(StripHit::Cell(k)) if s.scroll + k < n => Some(s.scroll + k),
            _ => None,
        };
        match msg {
            0x201 if !fight => match (hit, cell(s)) {
                (_, Some(i)) => act = Some((true, i)),
                (Some(StripHit::Back), _) => {
                    s.scroll = model::scroll(s.scroll, -(shown as i32), n, shown)
                }
                (Some(StripHit::Forward), _) => {
                    s.scroll = model::scroll(s.scroll, shown as i32, n, shown)
                }
                _ => {}
            },
            0x204 => match cell(s) {
                Some(i) if !fight && super::armed().is_none() => act = Some((false, i)),
                _ => super::disarm(),
            },
            0x20A => {
                let d = if (wp >> 16) as u16 as i16 > 0 { -1 } else { 1 };
                s.scroll = model::scroll(s.scroll, d, n, shown);
            }
            _ => {}
        }
        // After a scroll the pointer rests on another cell.
        s.hover = cell(s);
        if let Some(i) = s.hover {
            text = Some(i);
            s.texted = true;
            s.near = (gx, gy);
        } else if std::mem::take(&mut s.texted) {
            super::hover_off();
        }
    });
    // Outside the strip's lock: arming queues a request, pinning writes the pins file.
    match act {
        Some((true, i)) => super::arm(&snap.cells[i].e),
        Some((false, i)) => super::toggle_pin(&snap.cells[i].e),
        None => {}
    }
    if let Some(i) = text {
        super::hover_text(&snap.cells[i], (gx, gy));
    }
}

// ---- drawing ----

const GOLD: u32 = 0xE8_C060;
const LIT: u32 = 0xC8_C8C8;
const EDGE: u32 = 0x20_1810;
const WHITE: u32 = 0xF0_F0F0;
const DIM: u32 = 0x60_6060;

/// The strip in 32-bit colour (game pixels), the cells' pictures still to come.
fn draw(snap: &super::Snap, scroll: usize, hover: Option<usize>) -> grim_art::draw::Canvas {
    use grim_art::draw::{Canvas, Text};
    let [_, _, sw, sh] = STRIP;
    let mut c = Canvas::new(sw, sh, 0x18_1410);
    if let Some(a) = grim_art::art::get() {
        c.tile(&a.wall, 0, 0, sw, sh, 0, 0);
        c.tint(0, 0, sw, sh, 0, 96);
    }
    c.rect(0, 0, sw, sh, 1, EDGE);
    let n = snap.cells.len();
    let shown = model::strip_cells();
    let x0 = model::strip_cells_x() - STRIP[0];
    let y0 = model::cell_y() - STRIP[1];
    for k in 0..shown {
        let x = x0 + k as i32 * CELL_W;
        c.fill(x + 1, y0 + 1, CELL_W - 2, CELL_H - 2, 0x10_0C08);
        let Some(cell) = snap.cells.get(scroll + k) else {
            c.rect(x + 1, y0 + 1, CELL_W - 2, CELL_H - 2, 1, 0x30_2820);
            continue;
        };
        let edge = if super::is_armed(&cell.e) {
            GOLD
        } else if hover == Some(scroll + k) {
            LIT
        } else {
            0x58_4C40
        };
        c.rect(
            x + 1,
            y0 + 1,
            CELL_W - 2,
            CELL_H - 2,
            if super::is_armed(&cell.e) { 2 } else { 1 },
            edge,
        );
        if cell.e.pinned {
            c.fill(x + 4, y0 + 4, 4, 4, GOLD);
        }
    }
    let arrow = |c: &mut Canvas, x: i32, on: bool, s: &str| {
        c.text(&[
            Text::new(x, sh / 2 - 7, 12, if on { WHITE } else { DIM }, s)
                .bold()
                .center()
                .width(ARROW_W),
        ]);
    };
    arrow(&mut c, 0, scroll > 0, "<");
    arrow(&mut c, sw - ARROW_W, scroll + shown < n, ">");
    if n == 0 {
        c.text(&[
            Text::new(0, sh / 2 - 6, 11, LIT, "NO POTIONS, SCROLLS OR FOOD")
                .center()
                .width(sw)
                .shadow(),
        ]);
    }
    c
}

/// Counts drawn after the pictures (on top of them), in 32-bit colour into the index image.
fn counts(snap: &super::Snap, scroll: usize, img: &mut [u8], map: &mut impl FnMut(u32) -> u8) {
    use grim_art::draw::{Canvas, Text};
    let [_, _, sw, _] = STRIP;
    let x0 = model::strip_cells_x() - STRIP[0];
    let y0 = model::cell_y() - STRIP[1];
    for k in 0..model::strip_cells() {
        let Some(cell) = snap.cells.get(scroll + k) else {
            break;
        };
        if cell.e.count <= 1 {
            continue;
        }
        let t = cell.e.count.to_string();
        let mut c = Canvas::new(CELL_W - 4, 12, 0xFF_00FF);
        c.text(&[Text::new(0, 0, 10, WHITE, &t)
            .right()
            .width(CELL_W - 6)
            .shadow()]);
        let (ox, oy) = (x0 + k as i32 * CELL_W + 2, y0 + CELL_H - 14);
        for yy in 0..c.h {
            for xx in 0..c.w {
                let v = c.px[(yy * c.w + xx) as usize];
                if v != 0xFF_00FF {
                    img[((oy + yy) * sw + ox + xx) as usize] = map(v);
                }
            }
        }
    }
}

/// 32-bit colour to the frame's nearest palette index (each colour looked up once).
pub fn nearest(pal: &[[u8; 3]]) -> impl FnMut(u32) -> u8 + '_ {
    let mut cache = std::collections::HashMap::<u32, u8>::new();
    move |v: u32| -> u8 {
        *cache.entry(v).or_insert_with(|| {
            let (r, g, b) = (
                (v >> 16 & 255) as i32,
                (v >> 8 & 255) as i32,
                (v & 255) as i32,
            );
            pal.iter()
                .enumerate()
                .min_by_key(|(_, p)| {
                    let (dr, dg, db) = (
                        i32::from(p[0]) - r,
                        i32::from(p[1]) - g,
                        i32::from(p[2]) - b,
                    );
                    dr * dr * 3 + dg * dg * 4 + db * db * 2
                })
                .map_or(0, |(i, _)| i as u8)
        })
    }
}

fn render(pal: &[[u8; 3]], key: u64, scroll: usize, hover: Option<usize>) -> Vec<u8> {
    let snap = super::snapshot();
    let c = draw(&snap, scroll, hover);
    let mut map = nearest(pal);
    let mut img: Vec<u8> = c.px.iter().map(|&v| map(v)).collect();
    let [_, _, sw, _] = STRIP;
    let x0 = model::strip_cells_x() - STRIP[0];
    let y0 = model::cell_y() - STRIP[1];
    let dim = super::in_fight();
    for k in 0..model::strip_cells() {
        let Some(cell) = snap.cells.get(scroll + k) else {
            break;
        };
        let Some(p) = cell.pic.as_ref() else { continue };
        let (bw, bh) = (CELL_W - 4, CELL_H - 4);
        let (pw, ph) = (p.w.min(bw), p.h.min(bh));
        let (ox, oy) = (
            x0 + k as i32 * CELL_W + 2 + (bw - pw) / 2,
            y0 + 2 + (bh - ph) / 2,
        );
        for py in 0..ph {
            for px in 0..pw {
                let i = p.px[((py + (p.h - ph) / 2) * p.w + px + (p.w - pw) / 2) as usize];
                if i != 0 && !dim {
                    img[((oy + py) * sw + ox + px) as usize] = i;
                }
            }
        }
    }
    counts(&snap, scroll, &mut img, &mut map);
    let _ = key;
    img
}

/// Width, height and colours of the frame `SetDIBitsToDevice` is given, None when it is not the game's.
pub fn read_dib(bmi: usize, usage: u32) -> Option<(usize, usize, Vec<[u8; 3]>)> {
    if bmi == 0 || usage != 0 {
        return None;
    }
    // SAFETY: the game passes a valid BITMAPINFO for the call's duration; we read its header and colour table.
    unsafe {
        let p = bmi as *const u8;
        let size = (p as *const u32).read_unaligned() as usize;
        let width = (p.add(4) as *const i32).read_unaligned();
        let height = (p.add(8) as *const i32).read_unaligned();
        let bpp = (p.add(14) as *const u16).read_unaligned();
        let comp = (p.add(16) as *const u32).read_unaligned();
        let used = (p.add(32) as *const u32).read_unaligned() as usize;
        if !(40..=124).contains(&size) || bpp != 8 || comp != 0 || width < 1024 || height < 768 {
            return None;
        }
        let n = if used == 0 { 256 } else { used.min(256) };
        let t = p.add(size);
        let pal = (0..n)
            .map(|i| [*t.add(i * 4 + 2), *t.add(i * 4 + 1), *t.add(i * 4)])
            .collect();
        Some((width as usize, height as usize, pal))
    }
}

#[allow(clippy::too_many_arguments)]
fn compose(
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
) -> Option<usize> {
    let _ = w;
    if !wanted() {
        return None;
    }
    let (width, height, pal) = read_dib(bmi, usage)?;
    if start != 0 || lines as usize != height || bits == 0 {
        return None;
    }
    let stride = (width + 3) & !3;
    // Game pixel (gx, gy) is DIB memory row sy + (h - 1) - (gy - y), column sx + (gx - x) (bottom-up).
    let at = |gx: i32, gy: i32| -> Option<usize> {
        let mr = sy + (h as i32 - 1) - (gy - y);
        let mc = sx + (gx - x);
        (mr >= 0 && (mr as usize) < height && mc >= 0 && (mc as usize) < width)
            .then(|| mr as usize * stride + mc as usize)
    };
    let [bx, by, bw, bh] = STRIP;
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    let src = unsafe { std::slice::from_raw_parts(bits as *const u8, stride * height) };
    let ptr = grim_mod_quick_equip::pointer::mask();
    let pal_hash = pal.iter().fold(0xcbf2_9ce4_8422_2325u64, |a, c| {
        (a ^ (u64::from(c[0]) | u64::from(c[1]) << 8 | u64::from(c[2]) << 16))
            .wrapping_mul(0x100_0000_01b3)
    });
    let mut g = STATE.lock().ok()?;
    let st = g.get_or_insert_with(State::default);
    // Each frame must still show the title (the pointer aside).
    let band: Vec<Option<u8>> = (by..by + bh)
        .flat_map(|gy| (bx..bx + bw).map(move |gx| (gx, gy)))
        .map(|(gx, gy)| {
            if ptr.as_ref().is_some_and(|p| p.covers(gx, gy)) {
                None
            } else {
                at(gx, gy).map(|i| src[i])
            }
        })
        .collect();
    match &st.title {
        Some(t) => {
            if band.iter().zip(t).any(|(b, &v)| b.is_some_and(|b| b != v)) {
                return None;
            }
        }
        None => {
            // The title's pixels, known by their hash: a frame with anything over them (a box, a fade) is not
            // taken, so a bad first frame can't stick.
            if band.iter().any(Option::is_none) {
                return None;
            }
            let t: Vec<u8> = band.iter().map(|b| b.unwrap_or(0)).collect();
            let h = band_hash(&t);
            if h != TITLE_HASH {
                if st.misses < 5 {
                    st.misses += 1;
                    grim_runtime::log(&format!(
                        "{}: quick bar strip: title band {h:#018x} not the title",
                        crate::ID
                    ));
                }
                return None;
            }
            st.title = Some(t);
            grim_runtime::log(&format!("{}: quick bar strip: title found", crate::ID));
        }
    }
    let snap_gen = super::generation();
    let n = super::snapshot().cells.len();
    st.scroll = st.scroll.min(n.saturating_sub(model::strip_cells()));
    let armed = super::armed().map_or(0, |a| u64::from(a.id) << 1 | u64::from(a.ident) | 1 << 20);
    let key = pal_hash
        ^ (u64::from(snap_gen) << 32)
        ^ (st.scroll as u64) << 24
        ^ st.hover.map_or(0xFFFF, |h| h as u64) << 8
        ^ armed.rotate_left(40)
        ^ u64::from(super::in_fight());
    if st.img.as_ref().is_none_or(|(k, _)| *k != key) {
        let img = render(&pal, key, st.scroll, st.hover);
        st.img = Some((key, img));
    }
    let img = &st.img.as_ref()?.1;
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != src.len() {
        frame.resize(src.len(), 0);
    }
    frame.copy_from_slice(src);
    for r in 0..bh {
        for c in 0..bw {
            if let Some(i) = at(bx + c, by + r) {
                frame[i] = img[(r * bw + c) as usize];
            }
        }
    }
    st.drawn = Some(Instant::now());
    // The info text is renewed each frame while the pointer rests on a cell (it lapses 400 ms after).
    if st.texted
        && let Some(c) = st.hover.and_then(|h| {
            super::snapshot()
                .cells
                .get(h)
                .map(|c| (c.title.clone(), c.body.clone()))
        })
    {
        grim_mod_info::overlay::show(
            grim_mod_info::overlay::Panel {
                title: c.0,
                body: c.1,
                near: st.near,
            },
            400,
        );
    }
    Some(frame.as_ptr() as usize)
}

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;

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
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    let ours = grim_runtime::guard::call_or(
        crate::ID,
        || compose(x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
        || None,
    );
    // The frame copy stays locked-free while the next in the chain reads it: it is only written in `compose`,
    // on this same (game) thread.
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

/// Hooks the frame's way to the window (side-panels is listed after info and the character screen, so the strip
/// goes onto the frame first and their pictures, the info text and the character screen, come over it).
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    // SAFETY: the detour has the exact signature of what it replaces and calls the next in the chain.
    let o = unsafe {
        ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?
    };
    SET_DIB_ORIG.store(o, Ordering::Relaxed);
    ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Ok(())
}
