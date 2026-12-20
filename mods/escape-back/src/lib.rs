//! escape-back: Escape backs out one level (docs/re/escape-back.md).
//!
//! The game already closes its own windows on Escape (map, quest notes, game menu, configuration, inventory
//! workshop, character review, combat orders). Two places don't react to it:
//! - the pop-up list (`FPopUpMenu`, e.g. right-click on a character's action icon): it only closes on a click
//!   outside. `close_popups` makes Escape close it the same way, with nothing picked.
//! - the exploring screen itself: Escape does nothing there. `open_game_menu` makes a fresh Escape press open the
//!   game menu, as the dice icon at the lower right does.
//! - the equipment screen (a click on a hand slot of a character panel): only its EXIT button closes it.
//!   `close_equipment` makes a fresh Escape press close it the same way.
//! - the game's "ARE YOU SURE YOU WANT TO EXIT GAME?" box (QUIT W/O SAVE, ENDGAME) only goes back to the main
//!   menu. `exit_to_desktop` adds a line that quits the game through the main menu's EXIT (`exit.rs`).
//! - the game menu has no way to load a save: `menu_load_game` adds LOAD GAME, which runs the game's load list
//!   over the game and loads the pick through the main menu's LOAD GAME path (`load.rs`).
//!
//! Key input: every pump pass (0x4BA180) translates at most one key message once (0x4B8730); the translated key
//! is the byte at 0x6C3438 (Escape = 1) and 0x6C3434 says 1 for a fresh press, 2 for auto-repeat. A window opened
//! inside a pass runs its own pump loop, so the key byte seen after a pass may belong to a window that just closed
//! on that very Escape. The exploring hook therefore counts translations: it acts only when exactly one ran during
//! the pass (the pass's own pump, no window in between).

// The hooks are built for the 32-bit game only; host builds (tests) leave their constants unused.
#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

mod exit;
mod load;

const ID: &str = "escape-back";

pub static MOD: ModDef = ModDef {
    id: "escape-back",
    about: "Escape closes pop-up lists and the equipment screen and, while exploring, opens the game menu; the \
            exit question can also quit to the desktop; the game menu can load a save.",
    enabled: true,
    defaults: "# Escape closes a pop-up list (such as the action list on right-click) without picking anything.\n\
               close_popups = true\n\
               # Escape closes the equipment screen (opened by a click on a character's hand slot), as EXIT does.\n\
               close_equipment = true\n\
               # Escape on the exploring screen opens the game menu (as the dice icon does).\n\
               open_game_menu = true\n\
               # The \"exit game?\" question (QUIT W/O SAVE, ENDGAME in a fight) also offers to quit to the desktop.\n\
               exit_to_desktop = true\n\
               # The game menu (F5, the dice icon) has a LOAD GAME line: pick a save and it loads at once, without\n\
               # quitting to the main menu first (progress since the last save is dropped, with no further question);\n\
               # cancel the list to go back to the game menu, the game untouched.\n\
               menu_load_game = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, ICON_ACTION, ICON_GAME_MENU, KEY_BYTE,
    KEY_KIND, KEY_TRANSLATE, KEY_TRANSLATE_PROLOGUE,
};

/// The equipment screen's per-pass update (thiscall, the screen object): returns 1..10 for a slot clicked, -2 for
/// its second button `[?]`, -1 for EXIT, 0 for nothing. Both loops that run the screen (0x5915A0 from a hand slot,
/// 0x4EE4C0) end on -1 and do nothing else with it.
const EQUIP_UPDATE: u32 = 0x004A_85E0;
/// `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`
const EQUIP_UPDATE_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
const EQUIP_NOTHING: i32 = 0;
const EQUIP_EXIT: i32 = -1;

/// `FPopUpMenu`'s per-pass update (vtable +0x0C, thiscall): closes the list on a click outside.
const POPUP_UPDATE: u32 = 0x004B_F6B0;
/// `push ebp; mov ebp, esp; sub esp, 0x48`
const POPUP_UPDATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x48];
/// Pop-up fields: +0x58 disabled (the update returns at once), +0x60 open.
const POPUP_DISABLED: usize = 0x58;
const POPUP_OPEN: usize = 0x60;
/// Vtable slot of the pop-up's close (0x4BF540: clears open, hides it).
const POPUP_CLOSE_SLOT: usize = 0x08;
/// Count of open pull-down/pop-up levels; the game zeroes it whenever it closes a pop-up.
const MENU_DEPTH: u32 = 0x006C_33A0;

static KEY_TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static POPUP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQUIP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ICON_ACTION_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_BYTE_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_KIND_VA: AtomicUsize = AtomicUsize::new(0);
static MENU_DEPTH_VA: AtomicUsize = AtomicUsize::new(0);

/// Key translations so far (one per pump pass).
static SEQ: AtomicU32 = AtomicU32::new(0);
/// The value of `SEQ` after the last translation that gave a fresh Escape press.
static ESC_SEQ: AtomicU32 = AtomicU32::new(u32::MAX);

fn read_u8(va: &AtomicUsize) -> u8 {
    // SAFETY: a byte in the exe's data section (address set at init).
    unsafe { *(va.load(Ordering::Relaxed) as *const u8) }
}

fn write_u8(va: &AtomicUsize, v: u8) {
    // SAFETY: as in `read_u8`; the game thread is the only writer while we run on it.
    unsafe { *(va.load(Ordering::Relaxed) as *mut u8) = v }
}

/// Escape seen in the translation that just ran, as a fresh press.
fn fresh_escape() -> bool {
    read_u8(&KEY_BYTE_VA) == 1 && read_u8(&KEY_KIND_VA) == 1
}

extern "C" fn key_translate_detour() {
    // SAFETY: the trampoline runs the original (void, no arguments).
    let orig: extern "C" fn() =
        unsafe { std::mem::transmute(KEY_TRANSLATE_TRAMP.load(Ordering::Relaxed)) };
    orig();
    guard::call_or(
        ID,
        || {
            let n = SEQ.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
            if fresh_escape() {
                ESC_SEQ.store(n, Ordering::Relaxed);
            }
        },
        || (),
    );
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    type ExploreFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    type IconFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type PopupFn = unsafe extern "thiscall" fn(*mut u8);
    type EquipFn = unsafe extern "thiscall" fn(*mut u8) -> i32;

    pub unsafe extern "thiscall" fn equip_detour(screen: *mut u8) -> i32 {
        // SAFETY: the trampoline runs the original update with the same `this`.
        let r = unsafe {
            let orig: EquipFn = std::mem::transmute(EQUIP_TRAMP.load(Ordering::Relaxed));
            orig(screen)
        };
        // Only when nothing was clicked; the key byte is this pass's (the loop pumps right before the update).
        if r == EQUIP_NOTHING && guard::call_or(ID, fresh_escape, || false) {
            // Consumed, so the screen behind doesn't act on the same press.
            write_u8(&KEY_BYTE_VA, 0);
            return EQUIP_EXIT;
        }
        r
    }

    pub unsafe extern "thiscall" fn explore_detour(game: *mut u8) -> u64 {
        let before = SEQ.load(Ordering::Relaxed);
        // SAFETY: the trampoline runs the original pass with the same `this`.
        let r = unsafe {
            let orig: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
            orig(game)
        };
        let open = guard::call_or(
            ID,
            || {
                let now = SEQ.load(Ordering::Relaxed);
                // Exactly one translation in this pass (its own pump, no window run in between), and it was a
                // fresh Escape.
                now == before.wrapping_add(1)
                    && ESC_SEQ.load(Ordering::Relaxed) == now
                    // SAFETY: a byte of the game object the pass just used.
                    && unsafe { *game.add(EXPLORE_READY) } == 1
            },
            || false,
        );
        if open {
            // Consumed: nothing else reads it before the next pump pass sets it again.
            write_u8(&KEY_BYTE_VA, 0);
            // SAFETY: the dice icon's own call, on the same object, from the same loop level.
            unsafe {
                let icon: IconFn = std::mem::transmute(ICON_ACTION_VA.load(Ordering::Relaxed));
                icon(game, ICON_GAME_MENU);
            }
        }
        r
    }

    pub unsafe extern "thiscall" fn popup_detour(popup: *mut u8) {
        // SAFETY: the trampoline runs the original update with the same `this`.
        unsafe {
            let orig: PopupFn = std::mem::transmute(POPUP_TRAMP.load(Ordering::Relaxed));
            orig(popup);
        }
        let close = guard::call_or(
            ID,
            || {
                // SAFETY: fields of the pop-up object the update just used.
                read_u8(&KEY_BYTE_VA) == 1
                    && unsafe { *(popup.add(POPUP_DISABLED) as *const u32) } == 0
                    && unsafe { *(popup.add(POPUP_OPEN) as *const u32) } != 0
            },
            || false,
        );
        if close {
            // SAFETY: the pop-up's own close, as its update calls it after a click outside.
            unsafe {
                let vt = *(popup as *const *const usize);
                let f: PopupFn = std::mem::transmute(*vt.add(POPUP_CLOSE_SLOT / 4));
                f(popup);
                *(MENU_DEPTH_VA.load(Ordering::Relaxed) as *mut u32) = 0;
            }
            // Consumed, so the screen that opened the list doesn't act on the same Escape.
            write_u8(&KEY_BYTE_VA, 0);
        }
    }
}

#[cfg(target_arch = "x86")]
fn hook_game(ctx: &mut ModCtx, popups: bool, equip: bool, menu: bool) -> Result<(), String> {
    if popups {
        // SAFETY: thiscall detour with the update's signature; trampoline stored before the game runs.
        let t = unsafe {
            ctx.hook(
                POPUP_UPDATE,
                &POPUP_UPDATE_PROLOGUE,
                detours::popup_detour as *const () as usize,
            )?
        };
        POPUP_TRAMP.store(t, Ordering::Relaxed);
        ctx.log("Escape closes pop-up lists");
    }
    if equip {
        // SAFETY: thiscall detour with the update's signature (returns EAX).
        let t = unsafe {
            ctx.hook(
                EQUIP_UPDATE,
                &EQUIP_UPDATE_PROLOGUE,
                detours::equip_detour as *const () as usize,
            )?
        };
        EQUIP_TRAMP.store(t, Ordering::Relaxed);
        ctx.log("Escape closes the equipment screen");
    }
    if menu {
        // SAFETY: as above, for the exploring pass (thiscall, returns EDX:EAX).
        let t = unsafe {
            ctx.hook(
                EXPLORE_PASS,
                &EXPLORE_PASS_PROLOGUE,
                detours::explore_detour as *const () as usize,
            )?
        };
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
        ctx.log("Escape on the exploring screen opens the game menu");
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_game(_: &mut ModCtx, _: bool, _: bool, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let popups = ctx.bool("close_popups");
    let equip = ctx.bool("close_equipment");
    let menu = ctx.bool("open_game_menu");
    let desktop = ctx.bool("exit_to_desktop");
    let load = ctx.bool("menu_load_game");
    if !popups && !equip && !menu && !desktop && !load {
        ctx.log("all options off");
        return Ok(());
    }
    if desktop || load {
        exit::hook_main_menu(ctx)?;
    }
    if desktop {
        exit::hook(ctx)?;
    }
    if load {
        load::hook(ctx)?;
    }
    if !popups && !equip && !menu {
        return Ok(());
    }
    KEY_BYTE_VA.store(ctx.va(KEY_BYTE), Ordering::Relaxed);
    KEY_KIND_VA.store(ctx.va(KEY_KIND), Ordering::Relaxed);
    MENU_DEPTH_VA.store(ctx.va(MENU_DEPTH), Ordering::Relaxed);
    ICON_ACTION_VA.store(ctx.va(ICON_ACTION), Ordering::Relaxed);
    if menu {
        // SAFETY: void function without arguments; the detour calls the trampoline first.
        let t = unsafe {
            ctx.hook(
                KEY_TRANSLATE,
                &KEY_TRANSLATE_PROLOGUE,
                key_translate_detour as *const () as usize,
            )?
        };
        KEY_TRANSLATE_TRAMP.store(t, Ordering::Relaxed);
    }
    hook_game(ctx, popups, equip, menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["close_popups"].as_bool(), Some(true));
        assert_eq!(t["close_equipment"].as_bool(), Some(true));
        assert_eq!(t["open_game_menu"].as_bool(), Some(true));
        assert_eq!(t["exit_to_desktop"].as_bool(), Some(true));
        assert_eq!(t["menu_load_game"].as_bool(), Some(true));
    }
}
