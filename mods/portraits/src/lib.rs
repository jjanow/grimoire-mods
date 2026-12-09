//! portraits: the player's own portraits (PLAN 2.26, user s27; community R4). Pictures (PNG or BMP, any size)
//! in `mods\portraits\` can be picked for a character in CHANGE PORTRAIT (and wherever else the game's portrait
//! window opens), after the game's own: the window's Suggest button becomes "More" and switches between the
//! game's 40 portraits and the player's (up to 40).
//!
//! How (docs/re/portraits.md): every portrait bitmap the game draws is fetched through 0x565320 (type, number);
//! for the male and female portrait types and the numbers 42..81 the hook returns a picture made from the slot's
//! file (scaled to 70 × 70 and matched to the colours the stock portraits use), or stock portrait 1 when the file
//! is gone. The number is what the character record and the save keep (byte +0x3EC). The portrait window holds
//! exactly 40 portrait widgets, so "More" re-points them at the custom numbers (and back) instead of adding any;
//! the window's result is mapped to the custom number when it was picked on that page. Without the mod a custom
//! number shows a stock picture (42..81 fall on other stock portraits in the data pack), never garbage.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod image;
pub mod slots;

use grim_runtime::{ModCtx, ModDef, guard};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering,
};

const ID: &str = "portraits";

pub static MOD: ModDef = ModDef {
    id: "portraits",
    about: "Your own portraits: pictures in mods\\portraits\\ can be picked in CHANGE PORTRAIT (the More button).",
    enabled: true,
    defaults: "# Fill the portrait's square with the picture, cutting off the edges of the longer side (true), or show\n\
               # the whole picture with black bars (false).\n\
               crop = true\n\
               # Mix palette colours in a fine pattern to get closer to the picture's colours (false: nearest colour).\n\
               dither = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Bitmap fetch (cdecl: game type number, number within the type, lock value; returns the decoded data).
const LOAD: u32 = 0x0056_5320;
/// `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`.
const LOAD_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
/// Entry load (cdecl: global entry, lock value; returns the decoded data).
const ENTRY_LOAD: u32 = 0x0056_5470;
/// Data pack: header (word +0xA6 types, +0xA8 entries), type table (8 bytes a type: name, word +4 count, word +6
/// first entry), entry table (0x22 bytes an entry: name, dword +0xE size), game type → pack type map, open flag.
const PACK_HEADER: u32 = 0x006C_5000;
const PACK_TYPES: u32 = 0x006C_5004;
const PACK_ENTRIES: u32 = 0x006C_5008;
const PACK_TYPE_MAP: u32 = 0x006C_500C;
const PACK_OPEN: u32 = 0x006C_5010;
/// Portrait window: run (thiscall, no arguments; returns the picked number or -1).
const PICK_RUN: u32 = 0x0056_23F0;
const PICK_RUN_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x1C];
/// Its Suggest button's action (thiscall, no arguments, plain `ret`): `push ebp; mov ebp, esp; push -1;
/// push 0x66B821`.
const SUGGEST: u32 = 0x0056_17A0;
const SUGGEST_PROLOGUE: [u8; 10] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68, 0x21, 0xB8, 0x66, 0x00];
/// The Suggest button's label: `mov dword [ebp-0x40], 0x68BB68` ("Suggest").
const SUGGEST_LABEL: u32 = 0x0056_2004;
const SUGGEST_LABEL_OLD: [u8; 7] = [0xC7, 0x45, 0xC0, 0x68, 0xBB, 0x68, 0x00];
/// Portrait window: build (thiscall, no arguments, plain `ret`), called after the constructor and before the run
/// by all three callers (CHANGE PORTRAIT 0x596FF0, 0x4EDE00, 0x4F3120): `push ebp; mov ebp, esp; push -1;
/// push 0x66B8A5`. It makes the buttons, so the label must be right before it runs.
const BUILD: u32 = 0x0056_1B50;
const BUILD_PROLOGUE: [u8; 10] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68, 0xA5, 0xB8, 0x66, 0x00];
/// Portrait widget: set (type, number) (thiscall, `ret 8`).
const SET_IMAGE: u32 = 0x004A_8AC0;

/// Portrait window object fields.
const W_SELECTED: usize = 0xAC;
const W_PICK: usize = 0xCC;
const W_TYPE: usize = 0xDC;
const W_COUNT: usize = 0xE0;
/// Widget i (1..40) at +8 + 4·i.
const W_WIDGETS: usize = 8;
/// Portrait widget: highlight byte; vtable entry that redraws it.
const P_HIGHLIGHT: usize = 0xDD;
const VT_REDRAW: usize = 0x10;

/// The number shown in an empty cell of the custom page (outside the slots; never picked).
const BLANK: u32 = 255;

/// The Suggest button's label, pointed at by the patched instruction at 0x562004: "Suggest" (the game's own
/// text) while there are no custom portraits, "More" once there are; set at each window build.
static LABEL: [AtomicU8; 8] = [const { AtomicU8::new(0) }; 8];

fn set_label(more: bool) {
    let text: &[u8; 8] = if more { b"More\0\0\0\0" } else { b"Suggest\0" };
    for (c, &b) in LABEL.iter().zip(text) {
        c.store(b, Ordering::Relaxed);
    }
}

static TRAMP_LOAD: AtomicUsize = AtomicUsize::new(0);
static TRAMP_RUN: AtomicUsize = AtomicUsize::new(0);
static TRAMP_SUGGEST: AtomicUsize = AtomicUsize::new(0);
static TRAMP_BUILD: AtomicUsize = AtomicUsize::new(0);
static VA_ENTRY_LOAD: AtomicUsize = AtomicUsize::new(0);
static VA_SET_IMAGE: AtomicUsize = AtomicUsize::new(0);
static VA_HEADER: AtomicUsize = AtomicUsize::new(0);
static VA_TYPES: AtomicUsize = AtomicUsize::new(0);
static VA_ENTRIES: AtomicUsize = AtomicUsize::new(0);
static VA_MAP: AtomicUsize = AtomicUsize::new(0);
static VA_OPEN: AtomicUsize = AtomicUsize::new(0);
/// Pack type numbers of MPS and FPS: -1 not looked up yet, -2 not found.
static FT_MPS: AtomicI32 = AtomicI32::new(-1);
static FT_FPS: AtomicI32 = AtomicI32::new(-1);
/// The portrait window pages (there are custom portraits; decided at each window build).
static PAGING: AtomicBool = AtomicBool::new(false);
/// The open window's page: 0 the game's portraits, 1 the custom ones.
static PAGE: AtomicU32 = AtomicU32::new(0);
/// The "skipped" line was logged.
static ODD_NOTED: AtomicBool = AtomicBool::new(false);
/// The "no room" line was logged.
static FULL_NOTED: AtomicBool = AtomicBool::new(false);
/// Slots in use (files listed in slots.txt).
static N_SLOTS: AtomicUsize = AtomicUsize::new(0);
/// Slots whose file was there at the last scan (bit k).
static PRESENT: AtomicU64 = AtomicU64::new(0);

struct Slot {
    name: String,
    /// The game's portrait data, once made (leaked: the game may still hold an older one's address briefly).
    img: Option<&'static [u8]>,
    /// File size and modification time it was made from.
    stamp: Option<(u64, std::time::SystemTime)>,
    failed: bool,
}

struct Colours {
    /// TRUERGB.PAL, 8-bit.
    palette: [[u8; 3]; 256],
    /// The entries the stock male and female portraits use.
    allowed: [bool; 256],
}

struct State {
    dir: PathBuf,
    slots: Vec<Slot>,
    colours: Option<Box<Colours>>,
    crop: bool,
    dither: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lists the folder's pictures and brings slots.txt and the slot list up to date. Returns the log lines.
fn rescan(st: &mut State) -> Vec<String> {
    let mut lines = Vec::new();
    if !st.dir.is_dir() {
        // Folder removed while the game runs: nothing to list or write; the known slots stay, all inert.
        N_SLOTS.store(st.slots.len(), Ordering::Relaxed);
        PRESENT.store(0, Ordering::Relaxed);
        return lines;
    }
    let mut files: Vec<String> = std::fs::read_dir(&st.dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| slots::is_picture(n))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|n| n.to_ascii_lowercase());
    // A name slots.txt can't hold as a line of its own would be added again at every scan.
    let (files, odd): (Vec<String>, Vec<String>) =
        files.into_iter().partition(|n| slots::listable(n));
    if !odd.is_empty() && !ODD_NOTED.swap(true, Ordering::Relaxed) {
        lines.push(format!(
            "skipped (rename them: no leading '#' or spaces): {}",
            odd.join(", ")
        ));
    }
    let path = st.dir.join(slots::FILE);
    // Only a missing slots.txt is started afresh: one that can't be read is left alone (it is what keeps saved
    // games' pictures in place), and the slots known so far stay.
    let (mut names, write) = match std::fs::read(&path) {
        Ok(bytes) => (slots::parse(&slots::text(&bytes)), false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), true),
        Err(e) => {
            lines.push(format!(
                "could not read {}: {e}; new pictures wait until it can be read",
                slots::FILE
            ));
            N_SLOTS.store(st.slots.len(), Ordering::Relaxed);
            return lines;
        }
    };
    let (added, left) = slots::add(&mut names, &files);
    if (write || !added.is_empty())
        && let Err(e) = std::fs::write(&path, slots::render(&names))
    {
        lines.push(format!("could not write {}: {e}", slots::FILE));
    }
    for n in &added {
        let k = names.iter().position(|x| x == n).unwrap_or(0);
        lines.push(format!(
            "{n} is custom portrait {} (slot {})",
            slots::number(k),
            k + 1
        ));
    }
    // Said once a session: the window rescans each time it opens.
    if !left.is_empty() && !FULL_NOTED.swap(true, Ordering::Relaxed) {
        lines.push(format!(
            "no room for {} more picture(s) (40 slots); not shown: {}",
            left.len(),
            left.join(", ")
        ));
    }
    // Keep made pictures whose file is unchanged; slots.txt may also have been edited by hand.
    let old = std::mem::take(&mut st.slots);
    for (k, n) in names.iter().enumerate() {
        let stamp = std::fs::metadata(st.dir.join(n))
            .ok()
            .and_then(|m| Some((m.len(), m.modified().ok()?)));
        let keep = old
            .get(k)
            .filter(|s| s.name == *n && s.stamp == stamp && stamp.is_some());
        st.slots.push(match keep {
            Some(s) => Slot {
                name: s.name.clone(),
                img: s.img,
                stamp: s.stamp,
                failed: s.failed,
            },
            None => Slot {
                name: n.clone(),
                img: None,
                stamp,
                failed: false,
            },
        });
    }
    N_SLOTS.store(st.slots.len(), Ordering::Relaxed);
    let mask = st
        .slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.stamp.is_some())
        .fold(0u64, |m, (k, _)| m | 1 << k);
    PRESENT.store(mask, Ordering::Relaxed);
    lines
}

/// Whether slot k's file was there at the last scan (a missing one is an empty, inert cell in the window).
fn present(k: usize) -> bool {
    k < slots::MAX && PRESENT.load(Ordering::Relaxed) & 1 << k != 0
}

#[cfg(target_arch = "x86")]
mod game {
    use super::*;

    type LoadFn = unsafe extern "C" fn(u32, i32, u32) -> usize;
    type EntryFn = unsafe extern "C" fn(i32, u32) -> usize;
    type RunFn = unsafe extern "thiscall" fn(usize) -> i32;
    type SuggestFn = unsafe extern "thiscall" fn(usize);
    type SetImageFn = unsafe extern "thiscall" fn(usize, u32, u32);
    type RedrawFn = unsafe extern "thiscall" fn(usize);

    /// # Safety
    /// `a` must be readable for `T`.
    unsafe fn rd<T: Copy>(a: usize) -> T {
        // SAFETY: the caller's contract.
        unsafe { (a as *const T).read_unaligned() }
    }

    /// # Safety
    /// `a` must be writable for `T`.
    unsafe fn wr<T>(a: usize, v: T) {
        // SAFETY: the caller's contract.
        unsafe { (a as *mut T).write_unaligned(v) }
    }

    fn tramp_load() -> LoadFn {
        // SAFETY: stored by `install` before the game runs; the trampoline runs the original fetch.
        unsafe { std::mem::transmute::<usize, LoadFn>(TRAMP_LOAD.load(Ordering::Relaxed)) }
    }

    /// Looks up the pack type numbers of MPS and FPS once the pack is open.
    fn portrait_types() -> Option<(i32, i32)> {
        let m = FT_MPS.load(Ordering::Relaxed);
        if m >= 0 {
            return Some((m, FT_FPS.load(Ordering::Relaxed)));
        }
        if m == -2 {
            return None;
        }
        // SAFETY: the pack's globals (data-pack.md); read only once it says it is open.
        unsafe {
            if rd::<u8>(VA_OPEN.load(Ordering::Relaxed)) != 1 {
                return None;
            }
            let hdr: usize = rd(VA_HEADER.load(Ordering::Relaxed));
            let types: usize = rd(VA_TYPES.load(Ordering::Relaxed));
            if hdr == 0 || types == 0 {
                return None;
            }
            let n = rd::<i16>(hdr + 0xA6).max(0) as usize;
            let (mut mps, mut fps) = (-2, -2);
            for i in 0..n {
                let name: [u8; 4] = rd(types + i * 8);
                match &name {
                    b"MPS\0" => mps = i as i32,
                    b"FPS\0" => fps = i as i32,
                    _ => {}
                }
            }
            if mps < 0 || fps < 0 {
                FT_MPS.store(-2, Ordering::Relaxed);
                grim_runtime::log(&format!(
                    "{ID}: portrait types not found in the data pack; custom portraits off"
                ));
                return None;
            }
            FT_FPS.store(fps, Ordering::Relaxed);
            FT_MPS.store(mps, Ordering::Relaxed);
            Some((mps, fps))
        }
    }

    /// The pack type of a game type number.
    fn pack_type(code: u32) -> Option<i32> {
        // SAFETY: the type map the game itself reads in 0x565320 (checked non-null, as the game does).
        unsafe {
            let map: usize = rd(VA_MAP.load(Ordering::Relaxed));
            (map != 0 && code < 0x100).then(|| rd::<i32>(map + code as usize * 4))
        }
    }

    /// (first entry, count) of a pack type.
    unsafe fn type_range(ft: i32) -> (i32, i32) {
        // SAFETY: the caller passes a type found in the table.
        unsafe {
            let types: usize = rd(VA_TYPES.load(Ordering::Relaxed));
            let e = types + ft as usize * 8;
            (i32::from(rd::<i16>(e + 6)), i32::from(rd::<i16>(e + 4)))
        }
    }

    /// Loads a pack entry by its global number: (data, size).
    unsafe fn entry(global: i32) -> Option<(usize, usize)> {
        // SAFETY: the entry table and the game's own loader, called as 0x565320 calls it.
        unsafe {
            let entries: usize = rd(VA_ENTRIES.load(Ordering::Relaxed));
            let size = rd::<u32>(entries + global as usize * 0x22 + 0xE) as usize;
            let f = std::mem::transmute::<usize, EntryFn>(VA_ENTRY_LOAD.load(Ordering::Relaxed));
            let p = f(global, 0xFE);
            (p != 0).then_some((p, size))
        }
    }

    /// TRUERGB.PAL and the palette entries the stock portraits use, read through the game's loader.
    fn colours(mps: i32, fps: i32) -> Option<Box<Colours>> {
        // SAFETY: pack tables as above; the data is copied out at once (the pack's cache may free it later).
        unsafe {
            let hdr: usize = rd(VA_HEADER.load(Ordering::Relaxed));
            let entries: usize = rd(VA_ENTRIES.load(Ordering::Relaxed));
            let n = rd::<i16>(hdr + 0xA8).max(0) as usize;
            let pal = (0..n).find(|&i| {
                let name: [u8; 12] = rd(entries + i * 0x22);
                name.eq_ignore_ascii_case(b"TRUERGB.PAL\0")
            })?;
            let (p, size) = entry(pal as i32)?;
            if size != 768 {
                return None;
            }
            let raw = std::slice::from_raw_parts(p as *const u8, 768);
            let mut palette = [[0u8; 3]; 256];
            for (i, c) in palette.iter_mut().enumerate() {
                for k in 0..3 {
                    let v = raw[i * 3 + k] & 0x3F;
                    c[k] = (v << 2) | (v >> 4);
                }
            }
            let mut allowed = [false; 256];
            for ft in [mps, fps] {
                let (first, count) = type_range(ft);
                for j in 1..count {
                    let Some((d, size)) = entry(first + j) else {
                        continue;
                    };
                    if size != image::SIZE || rd::<u16>(d) != 70 || rd::<u16>(d + 2) != 70 {
                        continue;
                    }
                    for &b in std::slice::from_raw_parts((d + image::HEADER) as *const u8, 70 * 70)
                    {
                        allowed[b as usize] = true;
                    }
                }
            }
            allowed[0] = false;
            let used = allowed.iter().filter(|&&a| a).count();
            if used < 16 {
                // Not what the stock portraits look like: take every entry but 0.
                allowed = [true; 256];
                allowed[0] = false;
            }
            grim_runtime::log(&format!(
                "{ID}: palette read; stock portraits use {used} of its colours"
            ));
            Some(Box::new(Colours { palette, allowed }))
        }
    }

    fn blank() -> usize {
        static BLANK_IMG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        BLANK_IMG
            .get_or_init(|| image::bitmap(&[0; image::W * image::H]))
            .as_ptr() as usize
    }

    /// A custom number's picture, or None for the stock fallback.
    fn custom(number: u32) -> Option<usize> {
        let k = slots::slot(number)?;
        let (mps, fps) = portrait_types()?;
        let mut g = state();
        let st = g.as_mut()?;
        if st.colours.is_none() {
            st.colours = Some(colours(mps, fps)?);
        }
        let (crop, dither) = (st.crop, st.dither);
        let path = st.dir.clone();
        let col = st.colours.as_deref()?;
        let s = st.slots.get_mut(k)?;
        if s.img.is_none() && !s.failed {
            let made = std::fs::read(path.join(&s.name))
                .map_err(|e| e.to_string())
                .and_then(|b| image::convert(&b, &col.palette, &col.allowed, crop, dither));
            match made {
                Ok((data, w, h)) => {
                    grim_runtime::log(&format!("{ID}: portrait {number}: {} ({w} x {h})", s.name));
                    s.img = Some(Box::leak(data.into_boxed_slice()));
                }
                Err(e) => {
                    grim_runtime::log(&format!(
                        "{ID}: portrait {number}: {}: {e}; a stock portrait is shown",
                        s.name
                    ));
                    s.failed = true;
                }
            }
        }
        s.img.map(|i| i.as_ptr() as usize)
    }

    /// At 0x565320: custom numbers of the male and female portrait types come from the folder.
    pub extern "C" fn load(code: u32, number: i32, lock: u32) -> usize {
        let t = tramp_load();
        let n = number as u32;
        if n != BLANK && slots::slot(n).is_none() {
            // SAFETY: the original fetch with the game's own arguments.
            return unsafe { t(code, number, lock) };
        }
        let ours = portrait_types()
            .zip(pack_type(code))
            .is_some_and(|((mps, fps), ft)| ft == mps || ft == fps);
        if !ours {
            // SAFETY: as above.
            return unsafe { t(code, number, lock) };
        }
        if n == BLANK {
            return blank();
        }
        match guard::call_or(ID, || custom(n), || None) {
            Some(p) => p,
            // Missing or unreadable file (or the mod failed): stock portrait 1 of the same type.
            // SAFETY: as above, with number 1.
            None => unsafe { t(code, 1, lock) },
        }
    }

    /// At 0x561B50: the portrait window is being built. The folder is read again (new pictures get their slots),
    /// so the first picture added while the game runs shows without a restart; the button's label follows.
    pub extern "thiscall" fn build(window: usize) {
        // SAFETY: stored by `install`; the original with its own `this`.
        let t =
            unsafe { std::mem::transmute::<usize, SuggestFn>(TRAMP_BUILD.load(Ordering::Relaxed)) };
        guard::call(ID, || {
            if let Some(st) = state().as_mut() {
                for l in rescan(st) {
                    grim_runtime::log(&format!("{ID}: {l}"));
                }
            }
            let on = N_SLOTS.load(Ordering::Relaxed) > 0;
            if on != PAGING.swap(on, Ordering::Relaxed) && on {
                grim_runtime::log(&format!(
                    "{ID}: custom portraits found; the portrait window's Suggest button is now More"
                ));
            }
            set_label(on);
        });
        // SAFETY: as above.
        unsafe { t(window) };
    }

    /// At 0x5623F0: the portrait window. Starts on the game's page; a pick on the custom page becomes its number.
    pub extern "thiscall" fn run(window: usize) -> i32 {
        // SAFETY: stored by `install`; the original run with its own `this`.
        let t = unsafe { std::mem::transmute::<usize, RunFn>(TRAMP_RUN.load(Ordering::Relaxed)) };
        if !PAGING.load(Ordering::Relaxed) {
            // SAFETY: as above.
            return unsafe { t(window) };
        }
        PAGE.store(0, Ordering::Relaxed);
        // SAFETY: as above.
        let r = unsafe { t(window) };
        let page = PAGE.swap(0, Ordering::Relaxed);
        if page == 0 || r <= 0 {
            return r;
        }
        let k = (r - 1) as usize;
        if k < N_SLOTS.load(Ordering::Relaxed) && present(k) {
            let n = slots::number(k);
            grim_runtime::log(&format!("{ID}: custom portrait {n} picked"));
            n as i32
        } else {
            -1
        }
    }

    unsafe fn redraw(widget: usize) {
        // SAFETY: a live widget; its vtable +0x10 redraws it (as 0x5685B0 calls it).
        unsafe {
            let vt: usize = rd(widget);
            let f = std::mem::transmute::<usize, RedrawFn>(rd::<usize>(vt + VT_REDRAW));
            f(widget);
        }
    }

    /// Switches the open window's 40 widgets between the game's portraits and the custom ones.
    fn flip(window: usize) {
        let page = PAGE.load(Ordering::Relaxed) ^ 1;
        PAGE.store(page, Ordering::Relaxed);
        let n = N_SLOTS.load(Ordering::Relaxed);
        // SAFETY: the window object's fields (docs/re/portraits.md, "Picker"), read while its loop runs; the
        // widgets are re-pointed with the game's own setter and redrawn as the game does.
        unsafe {
            let set =
                std::mem::transmute::<usize, SetImageFn>(VA_SET_IMAGE.load(Ordering::Relaxed));
            let sel: usize = rd(window + W_SELECTED);
            if sel != 0 {
                wr::<u8>(sel + P_HIGHLIGHT, 0);
                redraw(sel);
                wr::<usize>(window + W_SELECTED, 0);
                wr::<i32>(window + W_PICK, -1);
            }
            let typ: u32 = rd(window + W_TYPE);
            let count = rd::<i32>(window + W_COUNT).clamp(0, 41) as usize;
            for i in 1..count {
                let w: usize = rd(window + W_WIDGETS + 4 * i);
                if w == 0 {
                    continue;
                }
                let number = if page == 0 {
                    i as u32
                } else if i - 1 < n && present(i - 1) {
                    slots::number(i - 1)
                } else {
                    BLANK
                };
                set(w, typ, number);
                redraw(w);
            }
        }
    }

    /// At 0x5617A0: the Suggest button, labelled More while there are custom portraits.
    pub extern "thiscall" fn suggest(window: usize) {
        // SAFETY: stored by `install`; the original with its own `this`.
        let t = unsafe {
            std::mem::transmute::<usize, SuggestFn>(TRAMP_SUGGEST.load(Ordering::Relaxed))
        };
        if !PAGING.load(Ordering::Relaxed) {
            // SAFETY: as above.
            unsafe { t(window) };
            return;
        }
        guard::call(ID, || flip(window));
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        VA_ENTRY_LOAD.store(ctx.va(ENTRY_LOAD), Ordering::Relaxed);
        VA_SET_IMAGE.store(ctx.va(SET_IMAGE), Ordering::Relaxed);
        VA_HEADER.store(ctx.va(PACK_HEADER), Ordering::Relaxed);
        VA_TYPES.store(ctx.va(PACK_TYPES), Ordering::Relaxed);
        VA_ENTRIES.store(ctx.va(PACK_ENTRIES), Ordering::Relaxed);
        VA_MAP.store(ctx.va(PACK_TYPE_MAP), Ordering::Relaxed);
        VA_OPEN.store(ctx.va(PACK_OPEN), Ordering::Relaxed);
        // SAFETY: each detour has the exact convention and arguments of what it replaces; the trampolines are
        // stored before the game runs.
        unsafe {
            let t = ctx.hook(LOAD, &LOAD_PROLOGUE, load as *const () as usize)?;
            TRAMP_LOAD.store(t, Ordering::Relaxed);
            let t = ctx.hook(PICK_RUN, &PICK_RUN_PROLOGUE, run as *const () as usize)?;
            TRAMP_RUN.store(t, Ordering::Relaxed);
            let t = ctx.hook(SUGGEST, &SUGGEST_PROLOGUE, suggest as *const () as usize)?;
            TRAMP_SUGGEST.store(t, Ordering::Relaxed);
            let t = ctx.hook(BUILD, &BUILD_PROLOGUE, build as *const () as usize)?;
            TRAMP_BUILD.store(t, Ordering::Relaxed);
        }
        // The label is read from our buffer from now on ("Suggest" or "More", set at each build).
        set_label(PAGING.load(Ordering::Relaxed));
        let mut new = SUGGEST_LABEL_OLD;
        new[3..7].copy_from_slice(&(LABEL.as_ptr() as u32).to_le_bytes());
        ctx.patch(SUGGEST_LABEL, &SUGGEST_LABEL_OLD, &new)?;
        Ok(())
    }
}

#[cfg(target_arch = "x86")]
fn install(ctx: &mut ModCtx) -> Result<(), String> {
    game::install(ctx)
}

#[cfg(not(target_arch = "x86"))]
fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let dir = grim_runtime::mods_dir()
        .ok_or("no mods folder")?
        .join("portraits");
    if !dir.is_dir() {
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("could not make {}: {e}", dir.display()))?;
        if let Err(e) = std::fs::write(dir.join("README.txt"), slots::README.replace('\n', "\r\n"))
        {
            ctx.log(&format!("could not write README.txt: {e}"));
        }
        ctx.log("made the mods\\portraits folder (with README.txt)");
    }
    let mut st = State {
        dir,
        slots: Vec::new(),
        colours: None,
        crop: ctx
            .settings()
            .get("crop")
            .and_then(|v| v.as_bool())
            .unwrap_or(true),
        dither: ctx
            .settings()
            .get("dither")
            .and_then(|v| v.as_bool())
            .unwrap_or(true),
    };
    for l in rescan(&mut st) {
        ctx.log(&l);
    }
    let n = st.slots.len();
    PAGING.store(n > 0, Ordering::Relaxed);
    *state() = Some(st);
    install(ctx)?;
    ctx.log(&if n > 0 {
        format!("{n} custom portrait(s); the portrait window's Suggest button is now More")
    } else {
        "no pictures in mods\\portraits yet (the portrait window is unchanged until one is added)"
            .to_string()
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["crop"].as_bool(), Some(true));
        assert_eq!(t["dither"].as_bool(), Some(true));
    }

    #[test]
    fn rescan_keeps_slots() {
        let dir = std::env::temp_dir().join(format!("grim-portraits-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // slots.txt saved with a BOM and CRLF, listing a file that is gone (it keeps its slot).
        std::fs::write(dir.join(slots::FILE), "\u{feff}# header\r\ngone.png\r\n").unwrap();
        std::fs::write(dir.join("b.png"), b"x").unwrap();
        std::fs::write(dir.join("A.bmp"), b"x").unwrap();
        std::fs::write(dir.join("#c.png"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let mut st = State {
            dir: dir.clone(),
            slots: Vec::new(),
            colours: None,
            crop: true,
            dither: true,
        };
        rescan(&mut st);
        let names: Vec<_> = st.slots.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, vec!["gone.png", "A.bmp", "b.png"]);
        // A new file goes to the end even if it sorts first.
        std::fs::write(dir.join("0.png"), b"x").unwrap();
        rescan(&mut st);
        let names: Vec<_> = st.slots.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, vec!["gone.png", "A.bmp", "b.png", "0.png"]);
        assert_eq!(N_SLOTS.load(Ordering::Relaxed), 4);
        let text = std::fs::read_to_string(dir.join(slots::FILE)).unwrap();
        assert_eq!(slots::parse(&text), names);
        for f in [
            slots::FILE,
            "b.png",
            "A.bmp",
            "#c.png",
            "notes.txt",
            "0.png",
        ] {
            std::fs::remove_file(dir.join(f)).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
        // The folder removed while the game runs: the slots stay (none present), nothing is written.
        PRESENT.store(u64::MAX, Ordering::Relaxed);
        assert!(rescan(&mut st).is_empty());
        assert_eq!(st.slots.len(), 4);
        assert_eq!(N_SLOTS.load(Ordering::Relaxed), 4);
        assert!(!present(0));
        assert!(!dir.exists());
    }
}
