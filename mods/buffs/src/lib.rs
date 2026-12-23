//! buffs: the party's long-lasting spells in one click, and a badge with a countdown for everything temporary (user
//! s122: "one click party buff ... like the Batchspell in Bard's Tale 2 and 3", "badges when the buffs are up with a
//! countdown timer", "badges on the player portrait for individual buffs and debuffs ... or an infinity symbol").
//!
//! **BATTLE and TRAVEL** (two buttons at the ends of the bar with the area's name, or key-map's `buff_battle` V and
//! `buff_travel` T; exploring only) top up the party effects on their list ([`plan`]): only what is below the
//! target is cast, the lowest first, by whoever has the most magic to spare, never below the reserve. A second
//! click casts nothing more. The casts are the game's own (0x5B97D0, as the fix mod's and AUTOHEAL's), so they cost
//! what they always cost and play at fast-combat's speed (`casts`). A button is lit while something on its list is
//! low and the party can cast it. A right click on it opens its set-up in the view.
//!
//! **Party badges**: the game's icon of each running party effect with its value, which is also its time left
//! (0x5BDBB0 takes 1 off each step, attack and round), all side by side at the top left of the view ([`icons`]).
//! **Portrait badges** ([`badges`]): each character's conditions and fading spell bonuses with the steps left,
//! played forward from the game's rules; an infinity sign for what never wears off.
//!
//! Everything is drawn onto a copy of the frame on its way to the window ([`view`]), never into the game's picture.
//! Notes: docs/re/party-buffs.md.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod badges;
mod icons;
pub mod plan;
mod view;

use grim_runtime::{ModCtx, ModDef, guard, toml};
use plan::Rule;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

pub const ID: &str = "buffs";

pub static MOD: ModDef = ModDef {
    id: "buffs",
    about: "One-click party buffs: BATTLE (key V) and TRAVEL (key T) cast whatever is running low on their lists, by whoever has magic to spare. Badges show every running party spell with its countdown, and each character's own buffs and debuffs on the portrait with the steps left.",
    enabled: true,
    defaults: "# The BATTLE button (key-map's buff_battle, V) keeps these party spells up, the TRAVEL button\n\
               # (buff_travel, T) those of the second list. Known: Armorplate, Magic Screen, Enchanted Blade,\n\
               # Deflection Screen, Mirror Mirage, Sonic Shield, Create Light, Feather Fall, Magic Bells,\n\
               # Spiderscale. Also in the game: right-click a button.\n\
               battle = \"Armorplate, Magic Screen, Enchanted Blade, Deflection Screen, Mirror Mirage\"\n\
               travel = \"Create Light, Feather Fall, Magic Bells\"\n\
               # A spell is cast when its counter is below this (10 to 500). The counter is both its strength and\n\
               # its time: 60 = +60 armour for Armorplate, and 60 steps or attacks until it is gone.\n\
               battle_target = 60\n\
               travel_target = 60\n\
               # The share of each caster's full magic that is never spent on this, in percent (0 to 90).\n\
               reserve = 30\n\
               # The two buttons, beside the area's name under the view (the keys work without them).\n\
               buttons = true\n\
               # The game's icons of the running party spells side by side at the top left of the view, exploring and\n\
               # fighting. false: where the game puts them, along the top and the bottom of the view.\n\
               gather_icons = true\n\
               # A number on each of those icons: what is left of the spell.\n\
               party_badges = true\n\
               # Badges on the portraits: each character's conditions and temporary bonuses with the steps left.\n\
               portrait_badges = true",
    init,
};

pub const LISTS: [&str; 2] = ["battle", "travel"];
const TARGET: (i32, i32) = (10, 500);
const RESERVE: (i32, i32) = (0, 90);
/// Casts in one click at most (each spell needs one or two).
const MAX_CASTS: usize = 40;

static RULES: Mutex<[Rule; 2]> = Mutex::new(
    [Rule {
        list: 0,
        target: 60,
        reserve: 30,
    }; 2],
);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// A button was clicked (window thread): when, and which list; run after the next exploring pass.
static CLICKED: Mutex<Option<(Instant, usize)>> = Mutex::new(None);
/// A click older than this is dropped (a window or a fight came between).
const CLICK_MS: u128 = 1000;
/// A button was clicked while a batch runs: it ends after the spell being cast.
static STOP: AtomicBool = AtomicBool::new(false);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// A click on button `which` (window thread).
pub(crate) fn click(which: usize) {
    if RUNNING.load(Ordering::Relaxed) {
        STOP.store(true, Ordering::Relaxed);
    } else {
        *CLICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), which));
    }
}

pub(crate) fn rule(which: usize) -> Rule {
    RULES.lock().unwrap_or_else(|e| e.into_inner())[which & 1]
}

/// The set-up window's change: in force at once, and saved (another thread: file work).
pub(crate) fn change(which: usize, f: impl FnOnce(&mut Rule)) {
    let which = which & 1;
    let (old, new) = {
        let mut g = RULES.lock().unwrap_or_else(|e| e.into_inner());
        let old = g[which];
        f(&mut g[which]);
        g[which].target = g[which].target.clamp(TARGET.0, TARGET.1);
        g[which].reserve = g[which].reserve.clamp(RESERVE.0, RESERVE.1);
        // One reserve for both lists.
        g[1 - which].reserve = g[which].reserve;
        (old, g[which])
    };
    let name = LISTS[which];
    if new == old {
        return;
    }
    std::thread::spawn(move || {
        // One writer at a time: each write reads the file, changes a line and renames.
        static WRITING: Mutex<()> = Mutex::new(());
        let _g = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        // What is in force now, not at the click: the writers may take their turns in any order.
        let r = rule(which);
        let mut keys = Vec::new();
        if new.list != old.list {
            let v = format!("\"{}\"", plan::format_list(r.list));
            keys.push((name.to_string(), v));
        }
        if new.target != old.target {
            keys.push((format!("{name}_target"), r.target.to_string()));
        }
        if new.reserve != old.reserve {
            keys.push(("reserve".to_string(), r.reserve.to_string()));
        }
        for (k, v) in keys {
            if let Err(e) = grim_runtime::config::write_setting(ID, &k, &v, &[]) {
                grim_runtime::log(&format!("{ID}: {k} not saved: {e}"));
            }
        }
    });
}

#[cfg(target_arch = "x86")]
mod game {
    use super::*;
    use grim_mod_fix::game as cast;
    use grim_runtime::addr::{RECORD_FLAGS, RECORD_SIZE};

    /// The exploring (and combat) screen, 0 outside the adventure loop or on another thread than the game's; + 0x20A points at the party's 22 effects, 8 bytes each, the value first
    /// (the game's reader is 0x5BD9E0).
    /// The game deletes it when the party leaves for the main menu, so it is taken from the adventure loop (its
    /// `this`, the same object as *(0x6C36B8)) and only while that loop runs.
    static SCREEN: AtomicUsize = AtomicUsize::new(0);
    pub static LOOP_TRAMP: AtomicUsize = AtomicUsize::new(0);
    thread_local! {
        /// This thread is the game's and in the adventure loop.
        static IN_LOOP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    const EFFECTS: usize = 0x20A;
    const REC_KNOWN: usize = 0x35D;
    const REC_CONDS: usize = 0x40;
    const COND_SIZE: usize = 0xB;
    const MAGIC: usize = 4;

    fn rd<T: Copy>(a: usize) -> T {
        // SAFETY: callers pass addresses inside live game objects (a party record, the screen object).
        unsafe { (a as *const T).read_unaligned() }
    }

    pub fn screen() -> usize {
        if IN_LOOP.with(std::cell::Cell::get) {
            SCREEN.load(Ordering::Acquire)
        } else {
            0
        }
    }

    pub unsafe extern "fastcall" fn adventure_loop(s: usize) -> u64 {
        SCREEN.store(s, Ordering::Release);
        IN_LOOP.with(|c| c.set(true));
        // SAFETY: the trampoline runs the next hook or the loop with the same argument.
        let r = unsafe {
            std::mem::transmute::<usize, unsafe extern "fastcall" fn(usize) -> u64>(
                LOOP_TRAMP.load(Ordering::Relaxed),
            )(s)
        };
        IN_LOOP.with(|c| c.set(false));
        SCREEN.store(0, Ordering::Release);
        r
    }

    pub fn party() -> usize {
        rd(grim_runtime::va(grim_runtime::addr::PARTY_PTR))
    }

    pub fn effects() -> [i32; 22] {
        let s = screen();
        if s == 0 {
            return [0; 22];
        }
        let t: usize = rd(s + EFFECTS);
        if t == 0 {
            return [0; 22];
        }
        std::array::from_fn(|n| rd(t + 8 * n))
    }

    /// The record's flags say a living party member (bits 0 and 1).
    pub fn alive(rec: usize) -> bool {
        rd::<u32>(rec + RECORD_FLAGS) & 3 == 3
    }

    pub fn members() -> Vec<plan::Member> {
        let p = party();
        if p == 0 {
            return Vec::new();
        }
        (0..8)
            .map(|k| {
                let rec = p + k * RECORD_SIZE;
                if !alive(rec) {
                    return plan::Member::default();
                }
                let m = rec + REC_CONDS + COND_SIZE * MAGIC;
                let mut knows = 0;
                for (i, s) in plan::SPELLS.iter().enumerate() {
                    let b: u8 = rd(rec + REC_KNOWN + usize::from(s.id >> 3));
                    knows |= u16::from(b >> (s.id & 7) & 1) << i;
                }
                plan::Member {
                    can_cast: cast::can_cast(rec),
                    magic: i32::from(rd::<i16>(m)),
                    magic_max: i32::from(rd::<i16>(m + 4)),
                    knows,
                }
            })
            .collect()
    }

    /// The temporary bytes of record `rec`.
    pub fn raw(rec: usize) -> badges::Raw {
        badges::Raw {
            cond: std::array::from_fn(|n| {
                let c = rec + REC_CONDS + COND_SIZE * n;
                (i32::from(rd::<i16>(c)), rd(c + 6), rd(c + 7))
            }),
            mac: i32::from(rd::<i8>(rec + 0x3B)),
            hit: i32::from(rd::<i8>(rec + 0x3D)),
            resist: std::array::from_fn(|n| {
                if n == 0 {
                    0
                } else {
                    i32::from(rd::<u8>(rec + 0x1C7 + 4 * n))
                }
            }),
            skills: std::array::from_fn(|n| i32::from(rd::<i8>(rec + 0x20B + 4 * n))),
            attrs: std::array::from_fn(|n| i32::from(rd::<u8>(rec + 0x196 + 4 * (n + 1)))),
        }
    }

    pub fn buff(screen: usize, which: usize) {
        let rule = rule(which);
        let before = effects();
        let (mut casts, mut failed, mut stopped) = (0, false, false);
        while casts < MAX_CASTS {
            let party = members();
            let now = effects();
            let Some(c) = plan::next_cast(&party, &now, rule, &cast::cost) else {
                break;
            };
            let s = plan::SPELLS[c.spell];
            cast::cast(
                screen,
                grim_mod_fix::plan::Cast {
                    caster: c.caster,
                    spell: s.id,
                    power: c.power,
                    target: c.caster,
                },
            );
            casts += 1;
            let got = effects()[s.effect];
            grim_runtime::log(&format!(
                "{ID}: member {} cast {} power {}: {} -> {got}",
                c.caster, s.name, c.power, now[s.effect]
            ));
            if got <= now[s.effect] {
                // None of these spells can fizzle: there is no magic here.
                failed = true;
                break;
            }
            if STOP.load(Ordering::Relaxed) {
                break;
            }
            if !cast::exploring(screen) {
                stopped = true;
                break;
            }
        }
        let after = effects();
        grim_runtime::log(&format!("{ID}: {}: {casts} cast(s)", LISTS[which]));
        if stopped {
            return;
        }
        cast::panels(screen);
        let line = if STOP.load(Ordering::Relaxed) && !failed {
            format!("STOPPED: {casts} CAST.")
        } else {
            plan::summary(&members(), &before, &after, rule, failed)
        };
        cast::say(screen, &line);
    }

    pub unsafe extern "thiscall" fn explore_pass(screen: usize) -> u64 {
        // SAFETY: the trampoline runs the next hook or the pass.
        let r = unsafe {
            std::mem::transmute::<usize, unsafe extern "thiscall" fn(usize) -> u64>(
                EXPLORE_TRAMP.load(Ordering::Relaxed),
            )(screen)
        };
        let click = CLICKED.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((t, which)) = click
            && t.elapsed().as_millis() < CLICK_MS
        {
            run(screen, which);
        }
        r
    }

    /// Lit buttons: something on the list is low and somebody can cast it now.
    pub fn wanted() -> [bool; 2] {
        let (m, e) = (members(), effects());
        [0, 1].map(|w| plan::next_cast(&m, &e, rule(w), &cast::cost).is_some())
    }
}

#[cfg(not(target_arch = "x86"))]
mod game {
    pub fn screen() -> usize {
        0
    }
}

/// Tops up list `which` (0 battle, 1 travel) from the exploring pass (a button, key-map's keys). Does nothing with
/// the mod off or outside exploring.
#[cfg(target_arch = "x86")]
pub fn run(screen: usize, which: usize) {
    if !ACTIVE.load(Ordering::Relaxed)
        || screen == 0
        || !grim_mod_fix::game::exploring(screen)
        || RUNNING.swap(true, Ordering::Relaxed)
    {
        return;
    }
    STOP.store(false, Ordering::Relaxed);
    guard::call_or(ID, || game::buff(screen, which & 1), || ());
    RUNNING.store(false, Ordering::Relaxed);
}

#[cfg(not(target_arch = "x86"))]
pub fn run(_: usize, _: usize) {}

/// The lists, targets and reserve in the settings, with log lines for what is wrong.
fn read_rules(t: &toml::Table) -> ([Rule; 2], Vec<String>) {
    let mut notes = Vec::new();
    let num = |k: &str, d: i32, (lo, hi): (i32, i32)| {
        t.get(k)
            .and_then(toml::Value::as_integer)
            .map_or(d, |v| v.clamp(i64::from(lo), i64::from(hi)) as i32)
    };
    let reserve = num("reserve", 30, RESERVE);
    let rules = LISTS.map(|n| {
        let (list, bad) = plan::parse_list(t.get(n).and_then(toml::Value::as_str).unwrap_or(""));
        notes.extend(
            bad.iter()
                .map(|b| format!("{n}: unknown spell {b:?}, skipped")),
        );
        Rule {
            list,
            target: num(&format!("{n}_target"), 60, TARGET),
            reserve,
        }
    });
    (rules, notes)
}

#[cfg(target_arch = "x86")]
fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let (rules, notes) = read_rules(ctx.settings());
    for n in notes {
        ctx.log(&n);
    }
    *RULES.lock().unwrap_or_else(|e| e.into_inner()) = rules;
    let (buttons, party, portraits) = (
        ctx.bool("buttons"),
        ctx.bool("party_badges"),
        ctx.bool("portrait_badges"),
    );
    // SAFETY: a thiscall detour with the pass's own argument; the trampoline is stored before the game runs.
    unsafe {
        let t = ctx.hook(
            grim_runtime::addr::EXPLORE_PASS,
            &grim_runtime::addr::EXPLORE_PASS_PROLOGUE,
            game::explore_pass as *const () as usize,
        )?;
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            grim_mod_side_panels::game::ADVENTURE_LOOP,
            &grim_mod_side_panels::game::ADVENTURE_PROLOGUE,
            game::adventure_loop as *const () as usize,
        )?;
        game::LOOP_TRAMP.store(t, Ordering::Relaxed);
    }
    if ctx.bool("gather_icons") {
        icons::install(ctx)?;
    }
    view::install(ctx, buttons, party, portraits)?;
    ACTIVE.store(true, Ordering::Relaxed);
    ctx.log(&format!(
        "on: battle [{}] to {}, travel [{}] to {}, {} % magic kept",
        plan::format_list(rules[0].list),
        rules[0].target,
        plan::format_list(rules[1].list),
        rules[1].target,
        rules[0].reserve
    ));
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn init(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        let (r, notes) = read_rules(&t);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(r[0].list, 0b1_1111);
        assert_eq!(r[1].list, 0b1_1100_0000);
        assert_eq!((r[0].target, r[1].target, r[0].reserve), (60, 60, 30));
        for k in ["buttons", "gather_icons", "party_badges", "portrait_badges"] {
            assert_eq!(t[k].as_bool(), Some(true));
        }
    }

    #[test]
    fn settings_out_of_range() {
        let t: toml::Table = "battle = \"Armorplate, Wish\"\nbattle_target = 9999\nreserve = -5"
            .parse()
            .unwrap();
        let (r, notes) = read_rules(&t);
        assert_eq!(notes.len(), 1);
        assert_eq!((r[0].list, r[0].target, r[0].reserve), (1, 500, 0));
        assert_eq!(r[1].list, 0);
    }
}
