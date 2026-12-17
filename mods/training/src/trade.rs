//! Skill training outside combat (item 2.77, trade lane): Barter in shops (`barter_shops` prices,
//! `train_barter` events), workshop successes (Mephistics, Metallurgy), identify helpers (Ancient History,
//! Nature Lore, Inspection, Metallurgy). Each event calls `crate::rules::learn` with its `R_*` reason.
//! Notes: docs/re/skills.md "Barter (19)", "Assaying (6) and identification", "Workshop crafts".
//!
//! **Prices** (`barter_shops`). Every shop price goes through the percent helper 0x41DD50 (thunk 0x406F41,
//! cdecl `(a, b) -> a × b / 100`):
//! - Buy menu 0x572710 (BUY ITEM / IDENTIFY / EXIT BUY): the unit price value (definition +0x1E) × mark-up (NPC
//!   record +0x92, 100 if 0) / 100 is computed twice, at 0x572A13 (BUY ITEM: compared with the purse, then taken)
//!   and at 0x572D9E (an item picked in the list: "N GOLD" shown); each is then × the stack's quantity. Both
//!   calls go to [`stubs::buy`], so what is shown is what is charged. The trader is the menu's third argument
//!   (`[ebp+0x10]`, the party index of the member whose action icon opened the shop; the same index the menu's
//!   IDENTIFY passes to 0x58F710).
//! - Sell 0x5E1300 (thiscall on the exploring screen, the selling character on the stack, `[ebp+8]`): value +
//!   value × (mark-up + the shop's bonus for the item's class) / 100, then × sell rate (+0x91, 100 if 0) / 100
//!   at 0x5E1732, then × quantity: the "X OFFERS N GOLD?" text and the gold paid both use that result. The call
//!   goes to [`stubs::sell`].
//!
//! Barter b = min(0x5F0020(19), 100) of the trader: buy unit − buy unit × b / 1000 (the discount rounded down,
//! so a price never reaches 0), sell unit + sell unit × b / 1000 (rounded down): 10 % each way at 100 (user s78:
//! no infinite money, Barter worth raising). Buying and selling back can't be repeated for profit because shop
//! stock is finite: a purchase leaves the NPC's 20 stock records (rig s78: the library's 10 items were 9 when
//! reopened), a sale never enters any stock (0x5E1300 only clears the party's record), and no restock was found
//! (re-meeting didn't refill, rig s70). The one exception is a shop's standing extra item (table at screen +0x22A, 10 entries of NPC, item),
//! which the shop entry adds again at every opening: such items keep the game's prices both ways, wherever they
//! are sold ([`restocked`]). Vending machines take tokens, not gold, and a bought item leaves their stock.
//!
//! **Trades** (`train_barter`): the success sound of each path is the hook (`push 1; push 5; call 0x402FEA`):
//! buy at 0x572A7B (after the purse check, before the gold is taken; total `[ebp-0x6C]`), sell at 0x5E19A1 (after
//! ACCEPT, before the gold is added; total `[ebp-0xA8]`). One event per completed trade with a total above 0.
//! The game has no quantity picker in shops (a stack is bought or sold whole).
//!
//! **Workshop** (`train_mephistics`, `train_metallurgy`): the craft level call 0x53FC20 (thunk 0x40387D,
//! thiscall on the item; kind, value; `ret 8`) runs only on a craft's success path: FORGE at 0x61C68A (kind 1,
//! Metallurgy), POISON at 0x61CC52 (kind 3, Mephistics). MERGE 0x61D240's success sound (`push 1; push 0x52`,
//! 0x61D5E9) follows the roll `random(1..skill) >= need`; the recipe skill is `[ebp-0xCC]` and the need
//! `[ebp-0xE4]`; it trains only when the skill is Mephistics or Metallurgy and the need is above 0 (the same
//! path also runs for recipes with no skill). No recipe in the shipped data uses Metallurgy (13 use
//! Mephistics), so that branch is there for completeness. A Wizard's Alchemistry (`train_alchemistry_wizard`)
//! learns from merges too: the Wizard casts with Sorcery, so no cast ever trains it. It gets Successful Merge
//! (19), which Alchemistry's own list holds (3 points) and the game never sends. Other classes' Alchemistry
//! trains by casting and is left alone. The character is game + `[screen+0x70]` × 0x43C.
//!
//! **Identify helpers** (`train_ancient_history`, `train_nature_lore`, `train_inspection`, `train_metallurgy`):
//! 0x58F710(item, character, bonus) adds the item's skill (definition byte +8) when definition word +0 bit 13 is
//! set; on success it trains Assaying with `call 0x4073BA` at 0x58FA6A (ECX = the character; skill 6, reason 6).
//! That call goes to [`stubs::identify`]: the game's Assaying event, then R_ID_HELP for the helper skill
//! (`[ebp-0x4C]`, item id `[ebp-0x48]`) when it is one of the four, bit 13 is set and the character's value in it
//! is above 0. Every roll-based identify goes through this one call: ASSAY (0x58FEA0), the automatic identify of
//! loot and shop lists (0x571280, every member with capability 8), the workshop's assay list (0x620840), and the
//! shop's IDENTIFY when the shop's flag bit 22 is clear (no shipped shop: they identify without a roll).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use crate::rules;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Percent helper 0x41DD50's thunk (cdecl `(a, b)`, `a × b / 100`).
const PERCENT: u32 = 0x0040_6F41;
/// Buy menu, BUY ITEM: `call 0x406F41` (value, mark-up).
const BUY_CHARGE_CALL: u32 = 0x0057_2A13;
const BUY_CHARGE_OLD: [u8; 5] = [0xE8, 0x29, 0x45, 0xE9, 0xFF];
/// Buy menu, an item picked: `call 0x406F41` (value, mark-up), shown as "N GOLD".
const BUY_SHOW_CALL: u32 = 0x0057_2D9E;
const BUY_SHOW_OLD: [u8; 5] = [0xE8, 0x9E, 0x41, 0xE9, 0xFF];
/// Sell 0x5E1300: `call 0x406F41` (value with mark-up, sell rate).
const SELL_CALL: u32 = 0x005E_1732;
const SELL_OLD: [u8; 5] = [0xE8, 0x0A, 0x58, 0xE2, 0xFF];
/// Sound thunk (cdecl `(sound, 1)`).
const SOUND: u32 = 0x0040_2FEA;
/// Buy success sound `call 0x402FEA` (`push 1; push 5`).
const BUY_DONE_CALL: u32 = 0x0057_2A7B;
const BUY_DONE_OLD: [u8; 5] = [0xE8, 0x6A, 0x05, 0xE9, 0xFF];
/// Sell success sound `call 0x402FEA` (`push 1; push 5`).
const SELL_DONE_CALL: u32 = 0x005E_19A1;
const SELL_DONE_OLD: [u8; 5] = [0xE8, 0x44, 0x16, 0xE2, 0xFF];
/// Craft level thunk 0x40387D (0x53FC20, thiscall item; kind, value; `ret 8`).
const LEVEL: u32 = 0x0040_387D;
const FORGE_CALL: u32 = 0x0061_C68A;
const FORGE_OLD: [u8; 5] = [0xE8, 0xEE, 0x71, 0xDE, 0xFF];
const POISON_CALL: u32 = 0x0061_CC52;
const POISON_OLD: [u8; 5] = [0xE8, 0x26, 0x6C, 0xDE, 0xFF];
/// MERGE success sound `call 0x402FEA` (`push 1; push 0x52`).
const MERGE_DONE_CALL: u32 = 0x0061_D5E9;
const MERGE_DONE_OLD: [u8; 5] = [0xE8, 0xFC, 0x59, 0xDE, 0xFF];
/// Learn routine thunk 0x4073BA (0x5F35E0) and its Assaying call in the identify routine 0x58F710.
const LEARN_THUNK: u32 = 0x0040_73BA;
const ID_LEARN_CALL: u32 = 0x0058_FA6A;
const ID_LEARN_OLD: [u8; 5] = [0xE8, 0x4B, 0x79, 0xE7, 0xFF];
/// Skill value 0x5F0020 (thiscall character; skill, 0; `ret 8`).
const SKILL_VALUE: u32 = 0x005F_0020;
/// Record lookup 0x566340 (cdecl type, entry, size, id), as 0x4280A0 calls it for item definitions.
const RECORD: u32 = 0x0056_6340;
const ITEM_DEFS: u32 = 0x13;
const ITEM_DEF_SIZE: u32 = 0x72;
/// The game object's pointer (party records at + i × 0x43C).
const GAME_PTR: u32 = 0x006C_34B0;
/// The object whose +0x344 is the script talker (BarterPrice 0x4D68F0); compared once with the trader.
const TALK_PTR: u32 = 0x006C_36B8;
const CHAR_SIZE: usize = 0x43C;
/// Character record: class; the Wizard's number.
const CLASS: usize = 0x2C;
const WIZARD: i32 = 2;

static PERCENT_VA: AtomicUsize = AtomicUsize::new(0);
static SOUND_VA: AtomicUsize = AtomicUsize::new(0);
static LEVEL_VA: AtomicUsize = AtomicUsize::new(0);
static LEARN_THUNK_VA: AtomicUsize = AtomicUsize::new(0);
static SKILL_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static TALK_VA: AtomicUsize = AtomicUsize::new(0);

static TRAIN_MEPHISTICS: AtomicBool = AtomicBool::new(false);
static TRAIN_METALLURGY: AtomicBool = AtomicBool::new(false);
static TRAIN_ANCIENT: AtomicBool = AtomicBool::new(false);
static TRAIN_NATURE: AtomicBool = AtomicBool::new(false);
static TRAIN_INSPECTION: AtomicBool = AtomicBool::new(false);
static TRAIN_WIZARD_ALCHEMISTRY: AtomicBool = AtomicBool::new(false);

/// Events sent (read on the rig through the log lines).
static TRADES: AtomicU32 = AtomicU32::new(0);
static CRAFTS: AtomicU32 = AtomicU32::new(0);
static ID_HELPS: AtomicU32 = AtomicU32::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
static EVENTS_LOGGED: AtomicU32 = AtomicU32::new(0);
static TALKER_LOGGED: AtomicBool = AtomicBool::new(false);

/// Price lines: at most 40 a run (each list click prices an item).
fn log_some(msg: impl FnOnce() -> String) {
    if LOGGED.fetch_add(1, Ordering::Relaxed) < 40 {
        grim_runtime::log(&format!("{}: {}", crate::ID, msg()));
    }
}

/// Event lines (trades, crafts, identify helps; numbered, for counting on the rig): at most 200 a run.
fn log_event(msg: impl FnOnce() -> String) {
    if EVENTS_LOGGED.fetch_add(1, Ordering::Relaxed) < 200 {
        grim_runtime::log(&format!("{}: {}", crate::ID, msg()));
    }
}

// ---- the price rules, free of game memory for the tests ----

/// Barter as it counts in shops: 0..100.
fn barter_share(b: i32) -> i32 {
    b.clamp(0, 100)
}

/// The unit buy price for a trader with Barter `b` (user s78: no infinite money, and Barter worth raising).
/// Shop stock is finite (a purchase leaves it, a sale never enters it, nothing restocks) except the shops'
/// standing extra items (the 0x22A table, added again at every opening): `unlimited` marks those, and they keep
/// the game's prices both ways, so Barter can't open a repeatable loop. Everything else: the plain discount.
pub(crate) fn buy_unit(ask: i32, b: i32, unlimited: bool) -> i32 {
    if ask <= 0 || unlimited {
        return ask;
    }
    ask - ask * barter_share(b) / 1000
}

/// The unit sell price for a trader with Barter `b`: the plain raise, except for items some shop restocks
/// without limit (`unlimited`), which sell at the game's price.
pub(crate) fn sell_unit(pay: i32, b: i32, unlimited: bool) -> i32 {
    if pay <= 0 || unlimited {
        return pay;
    }
    pay + pay * barter_share(b) / 1000
}

/// The game's sell price per unit: value + value × (mark-up + class bonus) / 100 when that sum isn't 0, then
/// × rate (100 if 0) / 100 (0x5E1300).
pub(crate) fn game_pay(value: i32, markup_raw: i32, class_bonus: i32, rate_raw: i32) -> i32 {
    let m = markup_raw + class_bonus;
    let v = if m != 0 {
        value + value * m / 100
    } else {
        value
    };
    let rate = if rate_raw == 0 { 100 } else { rate_raw };
    v * rate / 100
}

/// The game's buy price per unit: value × mark-up (100 if 0) / 100 (0x572710).
pub(crate) fn game_ask(value: i32, markup_raw: i32) -> i32 {
    let m = if markup_raw == 0 { 100 } else { markup_raw };
    value * m / 100
}

// ---- game reads ----

#[cfg(target_arch = "x86")]
fn rd_u8(at: usize) -> i32 {
    // SAFETY: callers pass fields of live game records (definitions, NPC records, characters).
    unsafe { std::ptr::read_unaligned(at as *const u8) as i32 }
}

#[cfg(target_arch = "x86")]
fn rd_u16(at: usize) -> i32 {
    // SAFETY: as rd_u8.
    unsafe { std::ptr::read_unaligned(at as *const u16) as i32 }
}

#[cfg(target_arch = "x86")]
fn rd_usize(at: usize) -> usize {
    // SAFETY: as rd_u8.
    unsafe { std::ptr::read_unaligned(at as *const u32) as usize }
}

/// Party record `i` (0..7), or 0.
#[cfg(target_arch = "x86")]
fn party_member(i: u32) -> usize {
    let g = rd_usize(GAME_VA.load(Ordering::Relaxed));
    if g == 0 || i > 7 {
        return 0;
    }
    g + i as usize * CHAR_SIZE
}

/// The definition record of item `id`, or 0.
#[cfg(target_arch = "x86")]
fn item_def(id: u32) -> usize {
    if id == 0 || id > 0xFFFF {
        return 0;
    }
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> usize;
    // SAFETY: the game's own lookup, as 0x4280A0 calls it (game-fixes calls it the same way).
    unsafe {
        let f: RecordFn = std::mem::transmute(RECORD_VA.load(Ordering::Relaxed));
        f(ITEM_DEFS, 0, ITEM_DEF_SIZE, id)
    }
}

/// The character's value in `skill` (0x5F0020: 0 without the skill).
#[cfg(target_arch = "x86")]
fn skill_value(ch: usize, skill: u8) -> i32 {
    if ch == 0 {
        return 0;
    }
    type ValueFn = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
    // SAFETY: 0x5F0020 is thiscall (ECX character; skill, 0; `ret 8`) and only reads the record.
    unsafe {
        let f: ValueFn = std::mem::transmute(SKILL_VA.load(Ordering::Relaxed));
        f(ch, i32::from(skill), 0)
    }
}

/// The character's name (+4, up to 15 characters) for log lines.
#[cfg(target_arch = "x86")]
fn name(ch: usize) -> String {
    if ch == 0 {
        return "?".into();
    }
    (0..15)
        .map(|k| rd_u8(ch + 4 + k) as u8)
        .take_while(|&c| c != 0)
        .map(char::from)
        .collect()
}

/// The met NPC's 0x94-byte record: screen +0x222 (the table) + screen +0x27E (the NPC) × 0x94.
#[cfg(target_arch = "x86")]
fn npc_record(screen: usize) -> usize {
    if screen == 0 {
        return 0;
    }
    let table = rd_usize(screen + 0x222);
    let npc = rd_usize(screen + 0x27E);
    if table == 0 || npc > 0x400 {
        return 0;
    }
    table + npc * 0x94
}

/// The shop's bonus for item class `class` (0x5EFDF0: the class list +0x89..+0x8C, bonuses +0x8D..+0x90).
#[cfg(target_arch = "x86")]
fn class_bonus(npc: usize, class: i32) -> i32 {
    (0..4)
        .find(|&k| rd_u8(npc + 0x89 + k) == class)
        .map_or(0, |k| rd_u8(npc + 0x8D + k))
}

/// The game's (ask, pay) per unit for item `id` in the met shop, or None.
#[cfg(target_arch = "x86")]
fn game_prices(screen: usize, id: u32) -> Option<(i32, i32)> {
    let npc = npc_record(screen);
    let def = item_def(id);
    if npc == 0 || def == 0 {
        return None;
    }
    let value = rd_u16(def + 0x1E);
    let markup = rd_u8(npc + 0x92);
    let ask = game_ask(value, markup);
    let pay = game_pay(
        value,
        markup,
        class_bonus(npc, rd_u8(def + 7)),
        rd_u8(npc + 0x91),
    );
    Some((ask, pay))
}

/// True when item `id` is one of the shops' standing extra items: the table at screen +0x22A, 10 entries of
/// 7 bytes (NPC, item word, ...; NPC 0 = unused). The shop entry 0x5E0FF0 adds a fresh copy of its NPC's entries
/// at every opening (0x5E26B0 with "consume" 0), so those can be bought without limit. Any NPC's entry counts,
/// so the item sells at the game's price everywhere.
#[cfg(target_arch = "x86")]
fn restocked(screen: usize, id: u32) -> bool {
    if screen == 0 {
        return false;
    }
    let t = rd_usize(screen + 0x22A);
    if t == 0 {
        return false;
    }
    (0..10).any(|k| rd_u8(t + k * 7) != 0 && rd_u16(t + k * 7 + 1) as u32 == id)
}

/// Logs once whether the script talker (BarterPrice's character) is the trader.
#[cfg(target_arch = "x86")]
fn note_talker(ch: usize) {
    if TALKER_LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    let obj = rd_usize(TALK_VA.load(Ordering::Relaxed));
    let talker = if obj == 0 {
        None
    } else {
        Some(rd_usize(obj + 0x344))
    };
    let mine = rd_usize(ch);
    log_some(|| match talker {
        Some(t) => format!(
            "trader {} (id {mine:#x}); script talker id {t:#x}",
            name(ch)
        ),
        None => format!("trader {} (id {mine:#x}); no talker object", name(ch)),
    });
}

// ---- the stubs' Rust halves (cdecl) ----

/// The buy menu's unit price (game: `value × markup / 100`) for party member `idx`.
#[cfg(target_arch = "x86")]
extern "C" fn buy_price(value: i32, markup: i32, screen: usize, idx: u32, id: u32) -> i32 {
    let game = value * markup / 100;
    grim_runtime::guard::call_or(
        crate::ID,
        || {
            let ch = party_member(idx);
            let Some((ask, pay)) = game_prices(screen, id) else {
                return game;
            };
            if ask != game {
                log_some(|| {
                    format!("buy price of item {id}: game {game}, worked out {ask}; left as is")
                });
                return game;
            }
            note_talker(ch);
            let b = skill_value(ch, rules::BARTER);
            let unl = restocked(screen, id);
            let p = buy_unit(ask, b, unl);
            log_some(|| {
                format!(
                    "buy item {id}: {} Barter {b}: {ask} -> {p} a unit (shop pays {pay}, unlimited {unl})",
                    name(ch)
                )
            });
            p
        },
        || game,
    )
}

/// The sell price per unit (game: `v1 × rate / 100`, v1 the value with the mark-up) for character `ch`.
#[cfg(target_arch = "x86")]
extern "C" fn sell_price(v1: i32, rate: i32, screen: usize, ch: usize, id: u32) -> i32 {
    let game = v1 * rate / 100;
    grim_runtime::guard::call_or(
        crate::ID,
        || {
            let Some((ask, pay)) = game_prices(screen, id) else {
                return game;
            };
            if pay != game {
                log_some(|| {
                    format!("sell price of item {id}: game {game}, worked out {pay}; left as is")
                });
                return game;
            }
            note_talker(ch);
            let b = skill_value(ch, rules::BARTER);
            let unl = restocked(screen, id);
            let p = sell_unit(pay, b, unl);
            log_some(|| {
                format!(
                    "sell item {id}: {} Barter {b}: {pay} -> {p} a unit (shop asks {ask}, unlimited {unl})",
                    name(ch)
                )
            });
            p
        },
        || game,
    )
}

/// One completed trade of `total` gold by `ch`.
#[cfg(target_arch = "x86")]
fn traded(ch: usize, total: i32, what: &str) {
    if ch == 0 || total <= 0 {
        return;
    }
    let n = TRADES.fetch_add(1, Ordering::Relaxed) + 1;
    log_event(|| {
        format!(
            "trade {n} ({what} {total} gold): {} learns Barter, R_TRADE",
            name(ch)
        )
    });
    // SAFETY: a live party record, on the game thread (inside the shop routine).
    unsafe { rules::learn(ch, rules::BARTER, rules::R_TRADE) };
}

#[cfg(target_arch = "x86")]
extern "C" fn bought(idx: u32, total: i32) {
    grim_runtime::guard::call(crate::ID, || traded(party_member(idx), total, "bought for"));
}

#[cfg(target_arch = "x86")]
extern "C" fn sold(ch: usize, total: i32) {
    grim_runtime::guard::call(crate::ID, || traded(ch, total, "sold for"));
}

/// The workshop's character: game + screen +0x70 × 0x43C.
#[cfg(target_arch = "x86")]
fn workshop_char(screen: usize) -> usize {
    if screen == 0 {
        return 0;
    }
    party_member(rd_usize(screen + 0x70) as u32)
}

#[cfg(target_arch = "x86")]
fn craft_event(ch: usize, skill: u8, what: &str) {
    let on = match skill {
        rules::MEPHISTICS => TRAIN_MEPHISTICS.load(Ordering::Relaxed),
        rules::METALLURGY => TRAIN_METALLURGY.load(Ordering::Relaxed),
        _ => false,
    };
    if !on || ch == 0 {
        return;
    }
    let n = CRAFTS.fetch_add(1, Ordering::Relaxed) + 1;
    log_event(|| {
        format!(
            "craft {n} ({what}): {} learns skill {skill}, R_CRAFT",
            name(ch)
        )
    });
    // SAFETY: a live party record, on the game thread (inside the workshop).
    unsafe { rules::learn(ch, skill, rules::R_CRAFT) };
}

/// A FORGE (kind 1) or POISON (kind 3) craft set its level.
#[cfg(target_arch = "x86")]
extern "C" fn crafted(screen: usize, kind: i32) {
    grim_runtime::guard::call(crate::ID, || {
        let (skill, what) = match kind {
            1 => (rules::METALLURGY, "FORGE"),
            3 => (rules::MEPHISTICS, "POISON"),
            _ => return,
        };
        craft_event(workshop_char(screen), skill, what);
    });
}

/// A MERGE succeeded with recipe skill `skill` and need `need`.
#[cfg(target_arch = "x86")]
extern "C" fn merged(screen: usize, skill: i32, need: i32) {
    grim_runtime::guard::call(crate::ID, || {
        if need > 0 && (skill == rules::MEPHISTICS as i32 || skill == rules::METALLURGY as i32) {
            craft_event(workshop_char(screen), skill as u8, "MERGE");
        } else if need > 0 && skill == rules::ALCHEMISTRY as i32 {
            wizard_merge(workshop_char(screen));
        }
    });
}

/// An Alchemistry merge by `ch`: a Wizard learns Successful Merge (the game's own list gives the points).
#[cfg(target_arch = "x86")]
fn wizard_merge(ch: usize) {
    if ch == 0 || !TRAIN_WIZARD_ALCHEMISTRY.load(Ordering::Relaxed) || rd_u8(ch + CLASS) != WIZARD {
        return;
    }
    let n = CRAFTS.fetch_add(1, Ordering::Relaxed) + 1;
    log_event(|| {
        format!(
            "craft {n} (MERGE): {} learns Alchemistry, R_MERGE",
            name(ch)
        )
    });
    // SAFETY: a live party record, on the game thread (inside the workshop).
    unsafe { rules::learn(ch, rules::ALCHEMISTRY, rules::R_MERGE) };
}

/// An identify by `ch` succeeded; `helper` is the item's skill byte (+8).
#[cfg(target_arch = "x86")]
extern "C" fn identified(ch: usize, helper: i32, id: u32) {
    grim_runtime::guard::call(crate::ID, || {
        let on = match u8::try_from(helper).unwrap_or(0) {
            rules::ANCIENT_HISTORY => TRAIN_ANCIENT.load(Ordering::Relaxed),
            rules::NATURE_LORE => TRAIN_NATURE.load(Ordering::Relaxed),
            rules::INSPECTION => TRAIN_INSPECTION.load(Ordering::Relaxed),
            rules::METALLURGY => TRAIN_METALLURGY.load(Ordering::Relaxed),
            _ => false,
        };
        if !on || ch == 0 {
            return;
        }
        let def = item_def(id);
        if def == 0 || rd_u16(def) & (1 << 13) == 0 {
            return;
        }
        let skill = helper as u8;
        let v = skill_value(ch, skill);
        if v <= 0 {
            return;
        }
        let n = ID_HELPS.fetch_add(1, Ordering::Relaxed) + 1;
        log_event(|| {
            format!(
                "identify help {n} (item {id}): {} learns skill {skill} ({v}), R_ID_HELP",
                name(ch)
            )
        });
        // SAFETY: the identifying party record, on the game thread (inside 0x58F710).
        unsafe { rules::learn(ch, skill, rules::R_ID_HELP) };
    });
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;

    /// Replaces the buy menu's `call 0x406F41` (cdecl value, mark-up; caller pops). Frame of 0x572710:
    /// `[ebp-0x10]` the screen, `[ebp+0x10]` the trader's party index, `[ebp-0x64]` the item id.
    #[unsafe(naked)]
    pub extern "C" fn buy() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x64]",
            "push dword ptr [ebp + 0x10]",
            "push dword ptr [ebp - 0x10]",
            "push dword ptr [esp + 20]", // mark-up (above three pushes, return, value)
            "push dword ptr [esp + 20]", // value
            "call {f}",
            "add esp, 20",
            "ret",
            f = sym buy_price,
        )
    }

    /// Replaces the sell routine's `call 0x406F41` (cdecl value with mark-up, rate). Frame of 0x5E1300:
    /// `[ebp-0x10]` the screen, `[ebp+8]` the seller, `[ebp-0x90]` the item id.
    #[unsafe(naked)]
    pub extern "C" fn sell() {
        core::arch::naked_asm!(
            "push dword ptr [ebp - 0x90]",
            "push dword ptr [ebp + 8]",
            "push dword ptr [ebp - 0x10]",
            "push dword ptr [esp + 20]",
            "push dword ptr [esp + 20]",
            "call {f}",
            "add esp, 20",
            "ret",
            f = sym sell_price,
        )
    }

    /// Replaces the buy success sound (cdecl sound, 1): plays it, then the trade event (total `[ebp-0x6C]`,
    /// party index `[ebp+0x10]`).
    #[unsafe(naked)]
    pub extern "C" fn buy_done() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]",
            "push dword ptr [esp + 8]",
            "call dword ptr [{s}]",
            "add esp, 8",
            "push dword ptr [ebp - 0x6c]",
            "push dword ptr [ebp + 0x10]",
            "call {f}",
            "add esp, 8",
            "ret",
            s = sym SOUND_VA,
            f = sym bought,
        )
    }

    /// Replaces the sell success sound: plays it, then the trade event (total `[ebp-0xA8]`, seller `[ebp+8]`).
    #[unsafe(naked)]
    pub extern "C" fn sell_done() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]",
            "push dword ptr [esp + 8]",
            "call dword ptr [{s}]",
            "add esp, 8",
            "push dword ptr [ebp - 0xa8]",
            "push dword ptr [ebp + 8]",
            "call {f}",
            "add esp, 8",
            "ret",
            s = sym SOUND_VA,
            f = sym sold,
        )
    }

    /// Replaces FORGE's and POISON's `call 0x40387D` (thiscall item; kind, value; `ret 8`): sets the level, then
    /// the craft event (screen `[ebp-0x10]`). EAX (the level) is returned as the game's call returns it.
    #[unsafe(naked)]
    pub extern "C" fn craft() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]", // value
            "push dword ptr [esp + 8]", // kind
            "call dword ptr [{l}]",
            "push eax",
            "push dword ptr [esp + 8]", // kind (above EAX and the return)
            "push dword ptr [ebp - 0x10]",
            "call {f}",
            "add esp, 8",
            "pop eax",
            "ret 8",
            l = sym LEVEL_VA,
            f = sym crafted,
        )
    }

    /// Replaces MERGE's success sound: plays it, then the merge event (screen `[ebp-0x10]`, recipe skill
    /// `[ebp-0xCC]`, need `[ebp-0xE4]`).
    #[unsafe(naked)]
    pub extern "C" fn merge_done() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]",
            "push dword ptr [esp + 8]",
            "call dword ptr [{s}]",
            "add esp, 8",
            "push dword ptr [ebp - 0xe4]",
            "push dword ptr [ebp - 0xcc]",
            "push dword ptr [ebp - 0x10]",
            "call {f}",
            "add esp, 12",
            "ret",
            s = sym SOUND_VA,
            f = sym merged,
        )
    }

    /// Replaces the identify routine's Assaying `call 0x4073BA` (thiscall ECX = character; 6, 6; `ret 8`): the
    /// game's event, then the helper's (helper skill `[ebp-0x4C]`, item id `[ebp-0x48]`). EAX kept.
    #[unsafe(naked)]
    pub extern "C" fn identify() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp + 12]", // reason
            "push dword ptr [esp + 12]", // skill
            "call dword ptr [{l}]",
            "pop ecx",
            "push eax",
            "push dword ptr [ebp - 0x48]",
            "push dword ptr [ebp - 0x4c]",
            "push ecx",
            "call {f}",
            "add esp, 12",
            "pop eax",
            "ret 8",
            l = sym LEARN_THUNK_VA,
            f = sym identified,
        )
    }
}

// ---- install ----

/// True when the live bytes at every site are the expected ones (checked before a group is patched, so a group
/// is applied whole or not at all).
#[cfg(target_arch = "x86")]
fn sites_match(ctx: &grim_runtime::ModCtx, sites: &[(u32, &[u8; 5])]) -> Result<(), String> {
    let img = ctx.image().bytes();
    for (at, old) in sites {
        let rva = (at - grim_runtime::pe::PREFERRED_BASE) as usize;
        let have = img
            .get(rva..rva + 5)
            .ok_or_else(|| format!("{at:#x}: outside the exe"))?;
        if have != &old[..] {
            return Err(format!("{at:#x}: found {have:02x?}, expected {old:02x?}"));
        }
    }
    Ok(())
}

#[cfg(target_arch = "x86")]
fn call_to(
    ctx: &mut grim_runtime::ModCtx,
    at: u32,
    old: &[u8; 5],
    stub: usize,
) -> Result<(), String> {
    let site = ctx.va(at) as u32;
    let mut new = [0xE8, 0, 0, 0, 0];
    new[1..].copy_from_slice(
        &(stub as u32)
            .wrapping_sub(site.wrapping_add(5))
            .to_le_bytes(),
    );
    ctx.patch(at, old, &new)
}

/// One feature: its sites checked, then patched; a failure is logged and leaves the feature (and only it) off.
#[cfg(target_arch = "x86")]
fn group(ctx: &mut grim_runtime::ModCtx, what: &str, sites: &[(u32, &[u8; 5], usize)]) -> bool {
    let check: Vec<(u32, &[u8; 5])> = sites.iter().map(|(a, o, _)| (*a, *o)).collect();
    let r = sites_match(ctx, &check).and_then(|()| {
        for (at, old, stub) in sites {
            call_to(ctx, *at, old, *stub)?;
        }
        Ok(())
    });
    match r {
        Ok(()) => {
            ctx.log(what);
            true
        }
        Err(e) => {
            ctx.log(&format!("{what}: not installed ({e})"));
            false
        }
    }
}

/// Installs the hooks whose settings are on. A site whose bytes differ turns off only its own feature.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    for (slot, addr) in [
        (&PERCENT_VA, PERCENT),
        (&SOUND_VA, SOUND),
        (&LEVEL_VA, LEVEL),
        (&LEARN_THUNK_VA, LEARN_THUNK),
        (&SKILL_VA, SKILL_VALUE),
        (&RECORD_VA, RECORD),
        (&GAME_VA, GAME_PTR),
        (&TALK_VA, TALK_PTR),
    ] {
        slot.store(ctx.va(addr), Ordering::Relaxed);
    }
    TRAIN_MEPHISTICS.store(ctx.bool("train_mephistics"), Ordering::Relaxed);
    TRAIN_METALLURGY.store(ctx.bool("train_metallurgy"), Ordering::Relaxed);
    TRAIN_ANCIENT.store(ctx.bool("train_ancient_history"), Ordering::Relaxed);
    TRAIN_NATURE.store(ctx.bool("train_nature_lore"), Ordering::Relaxed);
    TRAIN_INSPECTION.store(ctx.bool("train_inspection"), Ordering::Relaxed);
    TRAIN_WIZARD_ALCHEMISTRY.store(ctx.bool("train_alchemistry_wizard"), Ordering::Relaxed);

    if ctx.bool("barter_shops") {
        group(
            ctx,
            "shop prices follow the trader's Barter (up to 10 % at 100)",
            &[
                (
                    BUY_CHARGE_CALL,
                    &BUY_CHARGE_OLD,
                    stubs::buy as *const () as usize,
                ),
                (
                    BUY_SHOW_CALL,
                    &BUY_SHOW_OLD,
                    stubs::buy as *const () as usize,
                ),
                (SELL_CALL, &SELL_OLD, stubs::sell as *const () as usize),
            ],
        );
    }
    if ctx.bool("train_barter") {
        group(
            ctx,
            "each purchase or sale trains the trader's Barter",
            &[
                (
                    BUY_DONE_CALL,
                    &BUY_DONE_OLD,
                    stubs::buy_done as *const () as usize,
                ),
                (
                    SELL_DONE_CALL,
                    &SELL_DONE_OLD,
                    stubs::sell_done as *const () as usize,
                ),
            ],
        );
    }
    if [
        &TRAIN_MEPHISTICS,
        &TRAIN_METALLURGY,
        &TRAIN_WIZARD_ALCHEMISTRY,
    ]
    .iter()
    .any(|s| s.load(Ordering::Relaxed))
    {
        group(
            ctx,
            "workshop FORGE, POISON and skill merges train Metallurgy, Mephistics and a Wizard's Alchemistry",
            &[
                (FORGE_CALL, &FORGE_OLD, stubs::craft as *const () as usize),
                (POISON_CALL, &POISON_OLD, stubs::craft as *const () as usize),
                (
                    MERGE_DONE_CALL,
                    &MERGE_DONE_OLD,
                    stubs::merge_done as *const () as usize,
                ),
            ],
        );
    }
    if [
        &TRAIN_ANCIENT,
        &TRAIN_NATURE,
        &TRAIN_INSPECTION,
        &TRAIN_METALLURGY,
    ]
    .iter()
    .any(|s| s.load(Ordering::Relaxed))
    {
        group(
            ctx,
            "a helper skill that adds to an identify trains",
            &[(
                ID_LEARN_CALL,
                &ID_LEARN_OLD,
                stubs::identify as *const () as usize,
            )],
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_reach_their_thunks() {
        for (at, old, to) in [
            (BUY_CHARGE_CALL, BUY_CHARGE_OLD, PERCENT),
            (BUY_SHOW_CALL, BUY_SHOW_OLD, PERCENT),
            (SELL_CALL, SELL_OLD, PERCENT),
            (BUY_DONE_CALL, BUY_DONE_OLD, SOUND),
            (SELL_DONE_CALL, SELL_DONE_OLD, SOUND),
            (MERGE_DONE_CALL, MERGE_DONE_OLD, SOUND),
            (FORGE_CALL, FORGE_OLD, LEVEL),
            (POISON_CALL, POISON_OLD, LEVEL),
            (ID_LEARN_CALL, ID_LEARN_OLD, LEARN_THUNK),
        ] {
            let rel = i32::from_le_bytes([old[1], old[2], old[3], old[4]]);
            assert_eq!((at as i64 + 5 + rel as i64) as u32, to, "{at:#x}");
        }
    }

    #[test]
    fn barter_zero_is_the_game() {
        for (ask, pay) in [(100, 50), (168, 184), (1, 0), (0, 0), (500, 500)] {
            assert_eq!(buy_unit(ask, 0, false), ask);
            assert_eq!(sell_unit(pay, 0, false), pay);
        }
    }

    #[test]
    fn barter_100_is_ten_percent() {
        // Chiang's Soothing Stone (rig s78): 168 / 184.
        assert_eq!(buy_unit(168, 100, false), 152);
        assert_eq!(sell_unit(184, 100, false), 202);
        assert_eq!(buy_unit(60, 100, false), 54);
        assert_eq!(sell_unit(60, 100, false), 66);
        // Over 100 counts as 100; a cheap item never becomes free.
        assert_eq!(buy_unit(1000, 180, false), 900);
        assert_eq!(buy_unit(9, 100, false), 9);
        assert_eq!(buy_unit(1, 100, false), 1);
        assert_eq!(sell_unit(0, 100, false), 0);
    }

    #[test]
    fn unlimited_items_keep_the_game_prices() {
        // Whatever the Barter of buyer and seller, an item bought without limit costs and fetches what the game
        // says, so Barter adds nothing to any loop the game's own prices allow (and opens none).
        for (ask, pay) in [(100, 100), (168, 184), (84, 92), (60, 60), (1, 1)] {
            for b in (0..=100).step_by(5) {
                assert_eq!(buy_unit(ask, b, true), ask);
                assert_eq!(sell_unit(pay, b, true), pay);
                for b2 in (0..=100).step_by(5) {
                    // Where the game doesn't pay more than it asks, no pair of traders can make it pay.
                    if pay <= ask {
                        assert!(sell_unit(pay, b2, true) <= buy_unit(ask, b, true));
                    }
                }
            }
        }
    }

    #[test]
    fn game_formulas() {
        // Chiang's 120 % ask and 132 % offer: mark-up byte 120, rate 60 (value × 2.2 × 0.6).
        assert_eq!(game_ask(140, 120), 168);
        assert_eq!(game_ask(140, 0), 140);
        assert_eq!(game_pay(140, 0, 0, 0), 140);
        assert_eq!(game_pay(140, 120, 0, 60), 184);
        assert_eq!(game_pay(100, 0, 50, 0), 150);
        assert_eq!(game_pay(100, 20, 0, 50), 60);
    }
}
