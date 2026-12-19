//! The quick-use bar's game-thread side: the list rebuilt after an exploring pass when the party's items changed,
//! and the uses (docs/re/side-panels.md "Quick-use bar").

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use grim_mod_character::pages::{self, Rec};
use grim_mod_quick_equip::api::{self, ItemAct};
use grim_runtime::addr::{
    EXPLORE_READY, PANEL_RECORD, PARTY_PTR, RECORD_FLAGS, RECORD_SIZE, SCREEN_PANELS,
};

use super::model::{self, IDENTIFIED, JUNK, Seen, Src};
use super::{Cell, Pic, Snap};
use crate::ID;
use crate::game::{Who, rd};

/// The item the game holds on its pointer (the exploring screen's +0x28, 8 bytes).
const SCREEN_HELD: usize = 0x28;
/// The party block's panel mode (0: no sub-screen up).
const PARTY_PANEL_MODE: usize = 0x4C10;
/// The item pictures' set for the game's picture loader (definition +0x6D is the entry).
const ITEM_SET: u32 = 6;
const PIC_LOADER: u32 = 0x0041_95C0;

#[derive(Default)]
struct Cache {
    defs: HashMap<u16, Option<Vec<u8>>>,
    texts: HashMap<(u16, bool), (String, String)>,
    pics: HashMap<u16, Option<Arc<Pic>>>,
    /// The items' fingerprint at the last build, and the adventure it belonged to.
    key: u64,
    adventure: u32,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn def(c: &mut Cache, id: u16) -> Option<Vec<u8>> {
    c.defs
        .entry(id)
        .or_insert_with(|| api::definition_bytes(id))
        .clone()
}

/// The game's picture loader (cdecl: set, entry; width and height words, three more words and a byte, then the
/// indices, rows bottom-up), copied out at once (the character screen's `load_pic`).
fn load_pic(entry: u16) -> Option<Arc<Pic>> {
    type LoadFn = unsafe extern "C" fn(u32, u32) -> *const u8;
    // SAFETY: the game's own picture lookup, as 0x4B9100 calls it for the item on the pointer.
    let p = unsafe {
        std::mem::transmute::<usize, LoadFn>(grim_runtime::va(PIC_LOADER))(
            ITEM_SET,
            u32::from(entry),
        )
    };
    if p.is_null() {
        return None;
    }
    // SAFETY: the picture's header and its w*h indices.
    unsafe {
        let w = i32::from(*(p as *const i16));
        let h = i32::from(*(p.add(2) as *const i16));
        if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
            return None;
        }
        let d = std::slice::from_raw_parts(p.add(9), (w * h) as usize);
        let mut px = vec![0u8; (w * h) as usize];
        for y in 0..h as usize {
            px[y * w as usize..][..w as usize]
                .copy_from_slice(&d[(h as usize - 1 - y) * w as usize..][..w as usize]);
        }
        Some(Arc::new(Pic { w, h, px }))
    }
}

/// The info mod's title and text for the copy `r` (read from a copy of ours, the page marks cleared).
fn text_of(r: Rec) -> (String, String) {
    let copy = r.unpaged();
    let at = &copy as *const Rec as usize;
    match grim_mod_info::snap::read::item(at) {
        Some(it) => (it.name.clone(), grim_mod_info::items::describe(&it)),
        None => (format!("Item {}", r.id), String::new()),
    }
}

/// Every copy the bar lists, with its record.
fn collect(c: &mut Cache) -> Vec<(Seen, Rec)> {
    let mut out = Vec::new();
    let Some(slots) = pages::slots() else {
        return out;
    };
    let page1: Vec<(Src, Rec)> = slots
        .iter()
        .enumerate()
        .map(|(i, r)| (Src::Slot(i), *r))
        .collect();
    let paged = pages::items()
        .into_iter()
        .enumerate()
        .map(|(p, r)| (Src::Page(p), r));
    for (src, r) in page1.into_iter().chain(paged) {
        if r.id == 0 || r.id >= 1024 || r.flags & JUNK != 0 {
            continue;
        }
        let Some(d) = def(c, r.id) else { continue };
        let Some(kind) = model::kind_of(&d) else {
            continue;
        };
        let ident = r.flags & IDENTIFIED != 0;
        let (name, _) = c
            .texts
            .entry((r.id, ident))
            .or_insert_with(|| text_of(r))
            .clone();
        out.push((
            Seen {
                src,
                id: r.id,
                ident,
                qty: u32::from(r.quantity),
                kind,
                name,
            },
            r,
        ));
    }
    out
}

fn fingerprint() -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |r: &Rec| {
        for v in [
            u64::from(r.id),
            u64::from(r.quantity),
            u64::from(r.charges),
            u64::from(r.flags),
        ] {
            h = (h ^ v).wrapping_mul(0x100_0000_01b3);
        }
    };
    if let Some(s) = pages::slots() {
        s.iter().for_each(&mut eat);
    }
    pages::items().iter().for_each(&mut eat);
    h
}

/// After each exploring pass: rebuild the list if the items, the pins or the adventure changed.
pub fn on_pass(_s: usize) {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let c = g.get_or_insert_with(Cache::default);
    let adv = crate::game::adventure();
    if adv != c.adventure {
        *c = Cache {
            adventure: adv,
            ..Cache::default()
        };
        super::disarm();
    }
    let key = fingerprint();
    let pins_changed = super::PINS_CHANGED.swap(false, Ordering::AcqRel);
    if key == c.key && !pins_changed && super::generation() != 0 {
        return;
    }
    c.key = key;
    let seen: Vec<Seen> = collect(c).into_iter().map(|(s, _)| s).collect();
    let entries = model::build(&seen, &super::pins());
    let mut cells = Vec::with_capacity(entries.len());
    for e in entries {
        let pic = match def(c, e.id) {
            Some(d) => {
                let entry = u16::from(d[0x6D]);
                c.pics
                    .entry(entry)
                    .or_insert_with(|| load_pic(entry))
                    .clone()
            }
            None => None,
        };
        let (title, body) = c.texts.get(&e.key()).cloned().unwrap_or_default();
        cells.push(Cell {
            e,
            pic,
            title,
            body,
        });
    }
    drop(g);
    static LOGS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if LOGS.fetch_add(1, Ordering::Relaxed) < 10 {
        let names: Vec<String> = cells
            .iter()
            .map(|c| format!("{} {}x{}", c.e.id, c.e.name, c.e.count))
            .collect();
        // The manager shows a mod's last log line ("last run"): no dangling colon when the bar is empty.
        grim_runtime::log(&if names.is_empty() {
            format!("{ID}: quick bar: empty (no potions, scrolls or food)")
        } else {
            format!(
                "{ID}: quick bar: {} cells: {}",
                cells.len(),
                names.join(", ")
            )
        });
    }
    super::publish(Snap { cells });
}

/// The exploring screen is up with nothing over it: in play, no sub-screen, not a fight.
fn exploring(s: usize) -> Option<usize> {
    // SAFETY: the live screen (the game thread, inside its pass) and the party block.
    unsafe {
        if rd::<u8>(s + EXPLORE_READY) != 1 || super::in_fight() {
            return None;
        }
        let g: usize = rd(grim_runtime::va(PARTY_PTR));
        (g != 0 && rd::<u16>(g + PARTY_PANEL_MODE) == 0).then_some(g)
    }
}

/// The message box's line (the character screen's `say`).
fn say(msg: &str) {
    pages::say(msg);
}

/// An item was chosen: the message box asks for the character.
pub fn prompt(id: u16, ident: bool) {
    let name = super::snapshot()
        .cells
        .iter()
        .find(|c| c.e.id == id && c.e.ident == ident)
        .map(|c| c.e.name.clone())
        .unwrap_or_default();
    // The message box holds about 38 characters a line.
    let line = format!("{}: WHO USES IT?", name.to_uppercase());
    say(if line.len() <= 38 {
        &line
    } else {
        "WHO USES IT? (CLICK A CHARACTER)"
    });
}

/// Character `who` USEs one item of kind (id, identified): a page item is brought to page 1 first (and what made
/// room for it goes back afterwards), then the game's USE with the item on its pointer.
pub fn use_item(s: usize, id: u16, ident: bool, who: Who) {
    let Some(g) = exploring(s) else { return };
    // SAFETY: the screen's panel list and the party block's records (game thread, in the pass).
    let k = unsafe {
        let rec = match who {
            Who::Record(k) if k < 8 => g + k * RECORD_SIZE,
            Who::Panel(i) if i < 8 => {
                let p: usize = rd(s + SCREEN_PANELS + 4 * i);
                if p == 0 {
                    return;
                }
                rd::<usize>(p + PANEL_RECORD)
            }
            _ => return,
        };
        if rec < g || (rec - g) % RECORD_SIZE != 0 || (rec - g) / RECORD_SIZE >= 8 {
            return;
        }
        if rd::<u32>(rec + RECORD_FLAGS) & 2 == 0 {
            return;
        }
        (rec - g) / RECORD_SIZE
    };
    // SAFETY: the item on the game's pointer.
    if unsafe { rd::<u16>(s + SCREEN_HELD) } != 0 {
        say("PUT DOWN THE ITEM ON THE POINTER FIRST.");
        return;
    }
    let seen: Vec<(Seen, Rec)> = {
        let mut gc = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        collect(gc.get_or_insert_with(Cache::default))
    };
    let list: Vec<Seen> = seen.iter().map(|(s, _)| s.clone()).collect();
    let Some(src) = model::pick(&list, id, ident) else {
        return;
    };
    let (slot, back) = match src {
        Src::Slot(i) => (i, None),
        Src::Page(p) => {
            let full = pages::slots().is_some_and(|sl| sl.iter().all(|r| !r.empty()));
            match pages::bring(p, None) {
                Ok(c) => {
                    // With page 1 full, the item that made room took the page item's place.
                    let room = full.then(|| pages::items().get(p).copied()).flatten();
                    (c, room.map(|r| (p, r)))
                }
                Err(e) => {
                    if !e.is_empty() {
                        say(&e.to_uppercase());
                    }
                    return;
                }
            }
        }
    };
    let r = api::item_act(s, k, ItemAct::Use, slot, (512, 300));
    // A page item goes back to its page place when something of it is left: exchanged with the item that made
    // room for it (page 1 was full), else sent back; used up, the room item returns to its cell.
    let left = pages::slots().is_some_and(|sl| sl[slot].id == id);
    let put_back = match (src, back) {
        (_, Some((p, room))) if pages::items().get(p) == Some(&room) => pages::exchange(slot, p),
        (Src::Page(p), None) if left => pages::send(slot, Some(p)),
        _ => Ok(()),
    };
    if let Err(e) = put_back {
        grim_runtime::log(&format!("{ID}: quick bar: page item not put back: {e}"));
    }
    grim_runtime::log(&format!(
        "{ID}: quick bar: USE item {id} by record {k} from {src:?}: {}",
        match &r {
            Ok(l) => format!("ok \"{l}\""),
            Err(e) => format!("refused \"{e}\""),
        }
    ));
}
