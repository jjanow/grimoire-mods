//! lost-monsters: seven monsters with full records in MONSTERS.DBS that no encounter table, map event, companion entry
//! or script brings into play (docs/re/data-slips.md section (d)) turn up as wandering monsters. New content, so the mod
//! is off by default. Where they live is this mod's choice, by theme and by the levels of what is already there.
//!
//! 0x587D30 (thiscall on the exploring screen; the party's cell; `ret 4`) rolls a cell's wandering-monster table
//! and returns the monster group, 0 for none. Its two callers sit in the encounter check 0x587F30, so meetings, placed
//! fights and map events don't pass here. The hook asks the game first; a group it rolled in one of [`HOMES`]' areas
//! is swapped for that area's monster `chance` times in 100. So there are no more fights than before, and neither the
//! tables nor the save change. In water the roll is left alone.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};

pub const ID: &str = "lost-monsters";

pub static MOD: ModDef = ModDef {
    id: "lost-monsters",
    about: "Seven finished monsters that the game never uses turn up as wandering monsters in places that suit them.",
    enabled: false,
    defaults: "# How often, in percent, a wandering encounter in one of the areas below is with the unused monster\n\
               # instead of the usual ones (1 to 100). There are no more fights than before.\n\
               chance = 10\n\
               # Behemoth, a boulder-throwing giant (levels 8 to 12): Blackspike Mountains, Summit and Crag.\n\
               behemoth = true\n\
               # Crusher Brothers, a pair of giants (levels 8 to 12): Dominion Crevasse and Dominion Caverns.\n\
               crusher_brothers = true\n\
               # Evilspeak, a talking skull with a Death Gaze (levels 7 to 9; only magic weapons hurt it):\n\
               # Necropolix and Vault of Terror.\n\
               evilspeak = true\n\
               # Magic Statue (levels 6 to 8; only magic weapons hurt it): Temple of Hathor-Sogg and Megalith Spire.\n\
               magic_statue = true\n\
               # Megalon, a giant robot (levels 12 to 16): N-Space Grid, Singularity and River of Time.\n\
               megalon = true\n\
               # Moonbeast, a lycanthrope whose bite drains life (levels 10 to 12): Moon Abyss and Haunted Wastes.\n\
               moonbeast = true\n\
               # Mythcreant, a sorcerer whose staff can kill outright (levels 12 to 16): Pillars of the Owl and\n\
               # Pendulum Hall.\n\
               mythcreant = true",
    init,
};

/// A monster (`@MONSTERS` number) and the areas (`@CHKPOINTS` numbers) it wanders in.
struct Home {
    setting: &'static str,
    group: i32,
    areas: &'static [u8],
}

const fn home(setting: &'static str, group: i32, areas: &'static [u8]) -> Home {
    Home {
        setting,
        group,
        areas,
    }
}

const HOMES: [Home; 7] = [
    home("behemoth", 50, &[99, 100, 101]),
    home("crusher_brothers", 74, &[96, 97]),
    home("evilspeak", 93, &[33, 158]),
    home("magic_statue", 138, &[126, 60]),
    home("megalon", 142, &[117, 118, 119]),
    home("moonbeast", 148, &[109, 110]),
    home("mythcreant", 155, &[115, 114]),
];

/// The monster that lives in `area`, of those switched on (`on`: a bit per entry of [`HOMES`]).
fn lives_in(area: u8, on: u32) -> Option<&'static Home> {
    HOMES
        .iter()
        .enumerate()
        .find(|(i, h)| on >> i & 1 != 0 && h.areas.contains(&area))
        .map(|(_, h)| h)
}

/// What the encounter is with: `rolled` is the game's own (0 = none), `d100` a roll of 1..100.
fn swap(rolled: i32, area: u8, on: u32, water: bool, d100: i32, chance: i32) -> i32 {
    match lives_in(area, on) {
        Some(h) if rolled != 0 && !water && d100 <= chance => h.group,
        _ => rolled,
    }
}

// ---- addresses (build 4388404, preferred base 0x400000) ----

const ROLL: u32 = 0x0058_7D30;
/// `push ebp; mov ebp, esp; push -1`
const ROLL_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Random 1..n (thiscall, ECX ignored).
const RANDOM: u32 = 0x0049_6450;
/// Exploring screen: the map. Map: the area byte of cell 0 (12 bytes a cell, 180 x 180).
const SCREEN_MAP: usize = 0x4E9;
const CELL_AREA: usize = 0x3FA4;
const CELLS: i32 = 180 * 180;
/// Party block byte: 2 while the party is in water.
const PARTY_GROUND: usize = 0xA39F;

static TRAMP: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicU32 = AtomicU32::new(0);
static CHANCE: AtomicI32 = AtomicI32::new(0);

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let chance = ctx.int("chance").unwrap_or(10).clamp(1, 100) as i32;
    let on = HOMES
        .iter()
        .enumerate()
        .filter(|(_, h)| ctx.bool(h.setting))
        .fold(0, |on, (i, _)| on | 1 << i);
    CHANCE.store(chance, Ordering::Relaxed);
    ON.store(on, Ordering::Relaxed);
    #[cfg(target_arch = "x86")]
    // SAFETY: the detour has the routine's convention and arguments and catches panics.
    unsafe {
        let t = ctx.hook(ROLL, &ROLL_PROLOGUE, roll as *const () as usize)?;
        TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log(&format!(
        "{} of {} monsters, {chance} in 100 encounters in their areas",
        on.count_ones(),
        HOMES.len()
    ));
    Ok(())
}

#[cfg(target_arch = "x86")]
extern "thiscall" fn roll(screen: usize, cell: i32) -> i32 {
    // SAFETY: the game's own roll through the trampoline, with the call's arguments.
    let rolled = unsafe {
        let f: extern "thiscall" fn(usize, i32) -> i32 =
            core::mem::transmute(TRAMP.load(Ordering::Relaxed));
        f(screen, cell)
    };
    guard::call_or(
        ID,
        || {
            if rolled == 0 || !(0..CELLS).contains(&cell) {
                return rolled;
            }
            // SAFETY: the loaded map's cell, the party block, and the game's random routine.
            let (area, water, d100) = unsafe {
                let map = ((screen + SCREEN_MAP) as *const u32).read_unaligned() as usize;
                let party =
                    *(grim_runtime::va(grim_runtime::addr::PARTY_PTR) as *const u32) as usize;
                let random: extern "thiscall" fn(usize, i32) -> i32 =
                    core::mem::transmute(grim_runtime::va(RANDOM));
                (
                    *((map + CELL_AREA + cell as usize * 12) as *const u8),
                    *((party + PARTY_GROUND) as *const u8) == 2,
                    random(0, 100),
                )
            };
            let g = swap(
                rolled,
                area,
                ON.load(Ordering::Relaxed),
                water,
                d100,
                CHANCE.load(Ordering::Relaxed),
            );
            if g != rolled {
                grim_runtime::log(&format!(
                    "{ID}: monster {g} instead of {rolled} in area {area}"
                ));
            }
            g
        },
        || rolled,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: u32 = 0x7F;

    #[test]
    fn off_by_default_with_every_monster_on() {
        assert!(!MOD.enabled);
        let t: grim_runtime::toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["chance"].as_integer(), Some(10));
        assert!(HOMES.iter().all(|h| t[h.setting].as_bool() == Some(true)));
        assert_eq!(t.len(), HOMES.len() + 1);
    }

    #[test]
    fn each_area_has_one_monster() {
        let mut areas: Vec<u8> = HOMES.iter().flat_map(|h| h.areas).copied().collect();
        areas.sort_unstable();
        let n = areas.len();
        areas.dedup();
        assert_eq!(areas.len(), n);
    }

    #[test]
    fn only_a_rolled_encounter_at_home_on_dry_land_is_swapped() {
        assert_eq!(swap(7, 118, ALL, false, 10, 10), 142);
        assert_eq!(swap(7, 118, ALL, false, 11, 10), 7);
        assert_eq!(swap(0, 118, ALL, false, 1, 10), 0);
        assert_eq!(swap(7, 118, ALL, true, 1, 10), 7);
        assert_eq!(swap(7, 1, ALL, false, 1, 100), 7);
        // Megalon switched off.
        assert_eq!(swap(7, 118, ALL & !(1 << 4), false, 1, 100), 7);
    }
}
