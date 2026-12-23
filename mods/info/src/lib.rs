//! info: on-screen descriptions (PLAN 2.20, community R3/R11). Rest the pointer on anything on the character
//! review screen (an attribute, a skill, a review field, a resistance, a condition, an armour value, an equipment
//! slot) and a panel explains what it does in the game's code, with this character's numbers.
//!
//! The panel is drawn onto a copy of each frame as it goes to the window (`overlay`), so the game's own screen is
//! never touched. The review screen is recognised by its loop pass 0x4F7770 (one call per frame while it is
//! open); what is under the pointer comes from the screen's fixed layout (`review`).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod combat;
pub mod compare;
pub mod explore;
pub mod items;
pub mod lock_hint;
pub mod overlay;
pub mod review;
pub mod script;
pub mod skills;
pub mod snap;
pub mod spells;
pub mod temp;
pub mod texts;

use grim_runtime::{ModCtx, ModDef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

pub(crate) const ID: &str = "info";

pub static MOD: ModDef = ModDef {
    id: "info",
    about: "On-screen info: rest the pointer on a stat, skill, resistance, condition, item, spell or control to see what it does, with numbers; items are compared with what is worn.",
    enabled: true,
    defaults: "# How long the pointer rests on something before its description shows, in milliseconds.\n\
               delay_ms = 300\n\
               # Width of the description panel in game pixels (the picture is 1024 wide).\n\
               width = 330\n\
               # A quest (critical) item refused at the floor or the shop: the message names SETTINGS > CRITICAL ITEM LOCK.\n\
               critical_hint = true",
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
    list_row(list, row)
        .filter(|id| (1..=49).contains(id))
        .map(|id| id as u8)
}

/// The data of visible row `row` of an FListBox (the review screen's skills, the spell window's spells).
fn list_row(list: usize, row: usize) -> Option<i32> {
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
    Some(read(b + i * LIST_ROW + LIST_ROW_DATA))
}

/// A widget's rectangle (x +0x1C, y +0x20, width +0x24, height +0x28, game pixels) holds the point.
fn inside(w: usize, px: i32, py: i32) -> bool {
    if w == 0 {
        return false;
    }
    let (x, y, ww, hh): (i32, i32, i32, i32) = (
        read(w + 0x1C),
        read(w + 0x20),
        read(w + 0x24),
        read(w + 0x28),
    );
    px >= x && px < x + ww && py >= y && py < y + hh
}

/// Who an item panel compares the item with (PLAN 2.86).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Against {
    /// Exploring: every member who can wear it, one line each (but the one wearing it, for a worn item).
    Party { except: usize },
    /// Workshop and equipment screen: the selected character (a record).
    Record(usize),
}

/// The comparison text for `it` (empty when there is nothing to compare).
#[cfg(target_arch = "x86")]
fn comparison(it: &items::Item, against: Against) -> String {
    use grim_runtime::addr::RECORD_SIZE;
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    if party == 0 || it.def.get(0xA).copied().unwrap_or(0) == 0 || !it.identified() {
        return String::new();
    }
    let id = it.id();
    match against {
        Against::Record(rec) => {
            if rec < party
                || !(rec - party).is_multiple_of(RECORD_SIZE)
                || (rec - party) / RECORD_SIZE >= 8
            {
                return String::new();
            }
            let ch = (rec - party) / RECORD_SIZE;
            let s = snap_of(rec);
            if !grim_mod_quick_equip::can_wear(ch, id) {
                return format!("{} can't wear it.\n", s.name);
            }
            compare::block(&compare::compare(it, &s), &s.name)
        }
        Against::Party { except } => {
            let lines: Vec<String> = (0..8)
                .map(|c| party + c * RECORD_SIZE)
                .filter(|&r| r != except)
                .filter(|&r| {
                    let c = (r - party) / RECORD_SIZE;
                    grim_mod_quick_equip::member(c) && grim_mod_quick_equip::can_wear(c, id)
                })
                .filter_map(|r| {
                    let s = snap_of(r);
                    compare::line(&compare::compare(it, &s), &s.name)
                })
                .collect();
            if lines.is_empty() {
                String::new()
            } else {
                format!("!Against what each wears:\n{}\n", lines.join("\n"))
            }
        }
    }
}

/// The item in the party list at `idx`, as a panel.
#[cfg(target_arch = "x86")]
fn bar_item(party: usize, idx: usize, against: Against) -> Option<(String, String)> {
    let it = snap::read::item(party + explore::PARTY_ITEMS + 8 * idx)?;
    let d = items::describe(&it);
    let mut body = d
        .split_once('\n')
        .map_or(d.as_str(), |(_, b)| b)
        .to_string();
    let cmp = comparison(&it, against);
    // The exploring lines name who can wear it; elsewhere the "Can wear" line tells about the others.
    let lines = matches!(against, Against::Party { .. }) && !cmp.is_empty();
    if !lines && let Some(w) = grim_mod_quick_equip::wearers(it.id()) {
        body = format!("{}\n{w}", body.trim_end());
    }
    if !cmp.is_empty() {
        body = format!("{}\n\n{}", body.trim_end(), cmp.trim_end());
    }
    Some((it.name.to_uppercase(), body))
}
#[cfg(not(target_arch = "x86"))]
fn bar_item(_: usize, _: usize, _: Against) -> Option<(String, String)> {
    None
}

/// A worn item's panel with the other members' lines (exploring hand slots, the equipment screen's places).
#[cfg(target_arch = "x86")]
fn with_others(
    rec: usize,
    loc: usize,
    panel: Option<(String, String)>,
) -> Option<(String, String)> {
    let (title, body) = panel?;
    let s = snap_of(rec);
    let Some(it) = s.worn.get(loc).and_then(|w| w.as_ref()) else {
        return Some((title, body));
    };
    let cmp = comparison(it, Against::Party { except: rec });
    if cmp.is_empty() {
        return Some((title, body));
    }
    Some((title, format!("{}\n\n{}", body.trim_end(), cmp.trim_end())))
}
#[cfg(not(target_arch = "x86"))]
fn with_others(_: usize, _: usize, p: Option<(String, String)>) -> Option<(String, String)> {
    p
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
    Spell(spells::Spot),
    /// The equipment screen: a worn place 1..10.
    Worn(u8),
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
    LAST_REVIEW.store(rec, Ordering::Relaxed);
    let topic = review::hit(px, py).and_then(|t| match t {
        review::Topic::SkillRow(r) => skill_at(screen, usize::from(r)).map(review::Topic::Skill),
        t => Some(t),
    });
    let key = topic.filter(|_| rec != 0).map(|t| (rec, Where::Review(t)));
    hover(key, px, py, |(rec, w)| match w {
        Where::Review(t) => texts::describe(t, &snap_of(rec)),
        _ => None,
    });
}

static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SPELL_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// The review screen's character, for the SCRIBE window opened from it.
static LAST_REVIEW: AtomicUsize = AtomicUsize::new(0);

/// The game mode the character panels show (0 exploring, 2 combat; global 0x6C4EF8).
fn panel_mode() -> u32 {
    read(grim_runtime::va(grim_runtime::addr::PANEL_MODE))
}

/// What the controls' texts need from the party and the current cell (game = the exploring screen object).
fn party_now(game: usize) -> explore::PartyNow {
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    if party == 0 {
        return explore::PartyNow::default();
    }
    let cell: usize = read(game + explore::CELL_FLAGS);
    let flags: u32 = if cell != 0 { read(cell) } else { 0 };
    explore::PartyNow {
        gold: read(party + explore::PARTY_GOLD),
        haven: read::<u8>(party + explore::PARTY_HAVEN) != 0,
        terrain: read(party + explore::PARTY_TERRAIN),
        no_sleep: flags >> 9 & 1 == 1,
    }
}

/// The character a spell window is for: cast mode from its known-spell set (+0x44 = record + 0x35D); SCRIBE
/// from the review screen that opened it, else the one member with spells to scribe (level-up).
fn spell_caster(win: usize) -> Option<usize> {
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    if party == 0 {
        return None;
    }
    let member = |r: usize| {
        r >= party
            && r < party + 8 * grim_runtime::addr::RECORD_SIZE
            && (r - party).is_multiple_of(grim_runtime::addr::RECORD_SIZE)
    };
    if read::<u8>(win + spells::W_SCRIBE) == 0 {
        let set: usize = read(win + spells::W_SET);
        let r = set.wrapping_sub(spells::KNOWN_SET);
        return member(r).then_some(r);
    }
    let r = LAST_REVIEW.load(Ordering::Relaxed);
    if member(r) && read::<i16>(r + 0x3F8) > 0 {
        return Some(r);
    }
    let owed: Vec<usize> = (0..8)
        .map(|i| party + i * grim_runtime::addr::RECORD_SIZE)
        .filter(|&r| read::<i16>(r + 0x3F8) > 0)
        .collect();
    (owed.len() == 1).then(|| owed[0])
}

#[cfg(target_arch = "x86")]
pub fn spell_dat(id: u8) -> Option<spells::Dat> {
    snap::read::spelldat(id).map(|r| spells::Dat::from(&r))
}
#[cfg(not(target_arch = "x86"))]
pub fn spell_dat(_: u8) -> Option<spells::Dat> {
    None
}
#[cfg(target_arch = "x86")]
pub fn spell_name(id: u8) -> String {
    snap::read::spell_name(id)
}
#[cfg(not(target_arch = "x86"))]
pub fn spell_name(_: u8) -> String {
    String::new()
}
#[cfg(target_arch = "x86")]
/// The script's lines, and whether they are game-fixes' corrected copy (as the game then runs it).
pub fn spell_lines(id: u8) -> (Vec<String>, bool) {
    let Some(t) = snap::read::script(id) else {
        return (Vec::new(), false);
    };
    if grim_mod_game_fixes::spells::ON.load(Ordering::Relaxed)
        && let Some((fixed, _)) = grim_mod_game_fixes::spells::fix_script(&t)
    {
        return (script::lines(&fixed), true);
    }
    (script::lines(&t), false)
}
#[cfg(not(target_arch = "x86"))]
pub fn spell_lines(_: u8) -> (Vec<String>, bool) {
    (Vec::new(), false)
}

/// Called after every pass of the spell window (cast or SCRIBE).
fn after_spell_pass(win: usize) {
    note_once(8, "spell window seen");
    let px: i32 = read(grim_runtime::va(POINTER_X));
    let py: i32 = read(grim_runtime::va(POINTER_Y));
    let mut spot = None;
    let list: usize = read(win + spells::W_LIST);
    if inside(list, px, py) {
        let y: i32 = read(list + 0x20);
        let k = (py - y - 24).div_euclid(20);
        if py >= y + 24
            && k < 9
            && let Some(id) = list_row(list, k as usize)
            && (1..=255).contains(&id)
        {
            spot = Some(spells::Spot::Row(id as u8));
        }
    }
    for k in 0..12 {
        if spot.is_none() && inside(read(win + spells::W_SCHOOLS + 4 * k), px, py) {
            spot = Some(spells::Spot::School(k as u8 + 1));
        }
    }
    for k in 0..7 {
        if spot.is_none() && inside(read(win + spells::W_DICE + 4 * k), px, py) {
            spot = Some(spells::Spot::Die(k as u8 + 1));
        }
    }
    let icons: usize = read(win + spells::W_ICONS);
    if spot.is_none() && inside(icons, px, py) {
        let (x, w): (i32, i32) = (read(icons + 0x1C), read(icons + 0x24));
        if let Some(k) = spells::icon_at(px - x, w) {
            spot = Some(spells::Spot::Icon(k));
        }
    }
    if spot.is_none() && inside(read(win + spells::W_BALL), px, py) {
        spot = Some(spells::Spot::Ball);
    }
    let key = spot.map(|s| (win, Where::Spell(s)));
    hover(key, px, py, |(win, w)| {
        let Where::Spell(spot) = w else { return None };
        let i32_at = |o: usize| -> i32 { read(win + o) };
        let opt = |v: i32| (v > 0 && v < 256).then_some(v as u8);
        let win_now = spells::Win {
            spell: opt(i32_at(spells::W_SPELL)),
            power: opt(i32_at(spells::W_POWER)),
            points: i32_at(spells::W_POINTS),
            mode: i32_at(spells::W_MODE),
            scribe: read::<u8>(win + spells::W_SCRIBE) != 0,
            water: read::<u8>(win + spells::W_WATER) != 0,
            ground: read::<u8>(win + spells::W_GROUND) != 0,
        };
        let snap = spell_caster(win).map(snap_of);
        let caster = |d: Option<&spells::Dat>| snap.as_ref().map(|s| spells::Caster::new(s, d));
        let chosen = win_now
            .spell
            .and_then(|id| spell_dat(id).map(|d| (spell_name(id), d)));
        let chosen_ref = chosen.as_ref().map(|(n, d)| (n.as_str(), d));
        Some(match spot {
            spells::Spot::Row(id) => {
                let d = spell_dat(id)?;
                let name = spell_name(id);
                let (lines, fixed) = spell_lines(id);
                spells::spell(
                    id,
                    &name,
                    &d,
                    &win_now,
                    caster(Some(&d)).as_ref(),
                    &lines,
                    fixed,
                )
            }
            spells::Spot::Die(p) => spells::die(
                p,
                chosen_ref,
                &win_now,
                caster(chosen_ref.map(|c| c.1)).as_ref(),
            ),
            spells::Spot::School(k) => spells::school(k, caster(None).as_ref()),
            spells::Spot::Icon(k) => spells::icon(k, chosen.as_ref().map(|(_, d)| d), &win_now),
            spells::Spot::Ball => spells::ball(chosen_ref),
        })
    });
}
static WORKSHOP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PUMP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQ_UPDATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Set while the Inventory Workshop's loop (0x620840) runs.
static IN_WORKSHOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The workshop whose loop runs.
static WS: AtomicUsize = AtomicUsize::new(0);
/// The equipment screen object its update (0x4A8460, every pass) last saw; 0 once a pass returned EXIT.
/// Its loop's entry 0x5915A0 isn't hooked: inventory-switch runs the screen through its own trampoline, past
/// hooks chained after it. So the object counts only while its update keeps running (see `EQ_AT`).
static EQ: AtomicUsize = AtomicUsize::new(0);
/// When the update last ran (ms since START).
static EQ_AT: AtomicU64 = AtomicU64::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The workshop's selected character (+0x70, an index 0..7; docs/re/quick-equip.md).
const WS_CHAR: usize = 0x70;
/// The equipment screen (docs/re/quick-equip.md): its update (thiscall: equipment screen), and in the screen
/// object the result (+0x24: a place 1..10, or -1 / -2 EXIT), the record (+4) and the place widgets
/// (+0x38 + 4 x place).
const EQ_RESULT: usize = 0x24;
const EQ_UPDATE: u32 = 0x004A_8460;
const EQ_UPDATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
const EQ_RECORD: usize = 0x04;
const EQ_WIDGETS: usize = 0x38;

/// The Inventory Workshop's loop (thiscall on the workshop object, no arguments; plain `ret`).
const WORKSHOP_RUN: u32 = 0x0062_0840;
const WORKSHOP_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The pump pass every screen's loop calls (cdecl, no arguments; music-fix hooks it too).
const PUMP_PASS: u32 = 0x004B_A180;
const PUMP_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];

/// After a pump pass while the workshop or the equipment screen is open: an item under the pointer (the
/// workshop's grid; the equipment screen's bar and worn places), compared with that screen's character.
fn after_pump() {
    let workshop = IN_WORKSHOP.load(Ordering::Relaxed);
    let fresh = now_ms().saturating_sub(EQ_AT.load(Ordering::Relaxed)) < 150;
    let eq = if fresh { EQ.load(Ordering::Relaxed) } else { 0 };
    if !workshop && eq == 0 {
        return;
    }
    let px: i32 = read(grim_runtime::va(POINTER_X));
    let py: i32 = read(grim_runtime::va(POINTER_Y));
    let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
    let mut key = None;
    let rec = if workshop {
        let ws = WS.load(Ordering::Relaxed);
        let sel: u32 = if ws != 0 { read(ws + WS_CHAR) } else { 8 };
        if sel < 8 {
            party + sel as usize * grim_runtime::addr::RECORD_SIZE
        } else {
            0
        }
    } else {
        // Only a live party record counts (the object is the screen's, gone once it closes).
        let r: usize = read(eq + EQ_RECORD);
        let size = grim_runtime::addr::RECORD_SIZE;
        if party == 0 || r < party || !(r - party).is_multiple_of(size) || (r - party) / size >= 8 {
            return;
        }
        r
    };
    if party != 0 && !grim_mod_quick_equip::menu_open() {
        if workshop {
            if let Some(i) = explore::workshop_cell(px, py) {
                let id: u16 = read(party + explore::PARTY_ITEMS + 8 * usize::from(i));
                if id != 0 && usize::from(i) < explore::PARTY_ITEM_COUNT {
                    key = Some((rec, Where::Explore(explore::Part::Bar(i))));
                }
            }
        } else if let Some(k) = explore::bar_slot(px, py) {
            let first: u8 = read(party + explore::BAR_FIRST);
            let idx = (usize::from(first) + usize::from(k)) % explore::PARTY_ITEM_COUNT;
            let id: u16 = read(party + explore::PARTY_ITEMS + 8 * idx);
            if id != 0 {
                key = Some((rec, Where::Explore(explore::Part::Bar(idx as u8))));
            }
        } else if rec != 0 {
            for place in 1..=10u8 {
                let w: usize = read(eq + EQ_WIDGETS + 4 * usize::from(place));
                if inside(w, px, py) {
                    let id: u16 = read(rec + 0x2DD + 12 * usize::from(place));
                    if id != 0 {
                        key = Some((rec, Where::Worn(place)));
                    }
                    break;
                }
            }
        }
    }
    hover(key, px, py, |(rec, w)| match w {
        Where::Explore(explore::Part::Bar(idx)) => {
            let party: usize = read(grim_runtime::va(grim_runtime::addr::PARTY_PTR));
            bar_item(party, usize::from(idx), Against::Record(rec))
        }
        Where::Worn(place) => {
            let s = snap_of(rec);
            let loc = usize::from(place);
            let it = s.worn.get(loc).and_then(|w| w.as_ref())?;
            let panel = Some((
                format!("{}: {}", s.name, items::LOCATIONS[loc].to_uppercase()),
                items::describe(it),
            ));
            with_others(rec, loc, panel)
        }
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
    if ready == 1 && found.is_none() {
        for (off, c) in explore::CONTROLS {
            if inside(read(game + off), px, py) {
                found = Some((game, explore::Part::Ctl(c)));
                break;
            }
        }
        let bar: usize = read(game + explore::BAR_WIDGET);
        if found.is_none() && bar != 0 {
            for (off, n) in explore::BAR_BUTTONS {
                if inside(read(bar + off), px, py) {
                    found = Some((game, explore::Part::Ctl(explore::Ctl::BarArrow(n))));
                    break;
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
        // The bar shows the cells from `first` on, wrapping past the last (the game draws position mod 100).
        let idx = (usize::from(first) + usize::from(k)) % explore::PARTY_ITEM_COUNT;
        let id: u16 = read(party + explore::PARTY_ITEMS + 8 * idx);
        if id != 0 {
            found = Some((party, explore::Part::Bar(idx as u8)));
        }
    }
    let key = found.map(|(r, p)| (r, Where::Explore(p)));
    hover(key, px, py, |(rec, w)| match w {
        Where::Explore(explore::Part::Bar(idx)) => {
            bar_item(rec, usize::from(idx), Against::Party { except: 0 })
        }
        Where::Explore(p @ explore::Part::Hand(e)) => with_others(
            rec,
            if e == 7 { 6 } else { 7 },
            explore::describe(p, &snap_of(rec), panel_mode()),
        ),
        Where::Explore(explore::Part::Ctl(c)) => Some(explore::control(c, &party_now(rec))),
        Where::Explore(p) => explore::describe(p, &snap_of(rec), panel_mode()),
        _ => None,
    });
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    pub type PassFn = unsafe extern "thiscall" fn(usize, usize) -> u32;
    pub type ExploreFn = unsafe extern "thiscall" fn(usize) -> u64;
    pub type WorkshopFn = unsafe extern "thiscall" fn(usize) -> u32;
    pub type PumpFn = unsafe extern "C" fn();

    pub unsafe extern "thiscall" fn eq_update(eq: usize) {
        // SAFETY: the trampoline runs the update (and the hooks chained onto it).
        unsafe {
            let f: unsafe extern "thiscall" fn(usize) =
                std::mem::transmute(EQ_UPDATE_TRAMP.load(Ordering::Relaxed));
            f(eq)
        };
        // SAFETY: the screen's result, just set by the update.
        if unsafe { *((eq + EQ_RESULT) as *const i32) } < 0 {
            EQ.store(0, Ordering::Relaxed);
            overlay::hide();
        } else {
            EQ.store(eq, Ordering::Relaxed);
            EQ_AT.store(now_ms(), Ordering::Relaxed);
            note_once(9, "equipment screen seen");
        }
    }

    pub unsafe extern "thiscall" fn workshop_run(ws: usize) -> u32 {
        IN_WORKSHOP.store(true, Ordering::Relaxed);
        WS.store(ws, Ordering::Relaxed);
        // SAFETY: the trampoline runs the original with the same `this`.
        let r = unsafe {
            let f: WorkshopFn = std::mem::transmute(WORKSHOP_TRAMP.load(Ordering::Relaxed));
            f(ws)
        };
        IN_WORKSHOP.store(false, Ordering::Relaxed);
        WS.store(0, Ordering::Relaxed);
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
        // The equipment screen runs inside an exploring pass: once the pass is back, it is closed.
        EQ.store(0, Ordering::Relaxed);
        grim_runtime::guard::call_or(ID, || after_explore_pass(game), || ());
        grim_runtime::guard::call_or(ID, overlay::flush, || ());
        r
    }

    pub type SpellFn = unsafe extern "thiscall" fn(usize) -> u32;

    pub unsafe extern "thiscall" fn spell_pass(win: usize) -> u32 {
        // SAFETY: the trampoline runs the original with the same `this`.
        let r = unsafe {
            let f: SpellFn = std::mem::transmute(SPELL_TRAMP.load(Ordering::Relaxed));
            f(win)
        };
        grim_runtime::guard::call_or(ID, || after_spell_pass(win), || ());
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
            spells::WINDOW_PASS,
            &spells::WINDOW_PROLOGUE,
            detours::spell_pass as *const () as usize,
        )?;
        SPELL_TRAMP.store(t, Ordering::Relaxed);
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
        let t = ctx.hook(
            EQ_UPDATE,
            &EQ_UPDATE_PROLOGUE,
            detours::eq_update as *const () as usize,
        )?;
        EQ_UPDATE_TRAMP.store(t, Ordering::Relaxed);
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
    if ctx.bool("critical_hint") {
        lock_hint::install(ctx)?;
    }
    install(ctx)
}
