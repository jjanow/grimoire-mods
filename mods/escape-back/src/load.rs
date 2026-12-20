//! menu_load_game: a LOAD GAME line in the game menu (docs/re/escape-back.md, "LOAD GAME in the game menu").
//!
//! The game menu (0x58E6C0, F5 or the dice icon) asks its pick box builder 0x58DEF0 for a choice: RESUME GAME,
//! SAVE & RESUME, SAVE & QUIT, QUIT W/O SAVE, SETTINGS. The hook builds the same box the same way with the main
//! menu's LOAD GAME line after SAVE & QUIT. That line runs the game's file picker for loading as a window of the
//! exploring screen, the way SAVE & RESUME runs it for saving: cancelled, the game menu shows again, the game
//! untouched. A save picked ends the adventure as QUIT W/O SAVE's "yes" does (screen +0x2E2 = 0); the main menu
//! hook (exit.rs) then answers the next main menu with LOAD GAME without showing it, and the load list hook
//! answers that list with the picked file, so the save loads by the game's own main-menu path (a fresh game
//! object built from the file, as after QUIT W/O SAVE and LOAD GAME).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::guard;
use std::ffi::CString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::ID;

/// The game menu's pick box (Ghidra: no arguments, ECX the exploring screen from 0x58E6C0, unused; returns the
/// picked button's id: the text id of its label, -1 for Escape).
pub const MENU_BOX: u32 = 0x0058_DEF0;
/// `push ebp; mov ebp, esp; push -1`
pub const MENU_BOX_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The load list (cdecl: GString* for the file name; returns AL = 1 when a save was picked): the main menu's
/// LOAD GAME (0x4CC060 case 6) runs it, then builds the game object from the file (0x569F50) and plays it.
pub const LOAD_LIST: u32 = 0x004C_9980;
/// `push ebp; mov ebp, esp; push -1`
pub const LOAD_LIST_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The main menu's LOAD GAME button id (entry 5, label `@GUI` 0x22 + 5 = 0x27).
pub const MENU_LOAD: i32 = 5;

/// The pick boxes' parent window (a global; 0x58DEF0 passes it).
const BOX_PARENT: u32 = 0x006C_337C;
/// `@GUI` texts of the game menu: title, then its lines in their order (RESUME GAME, SAVE & RESUME, SAVE & QUIT,
/// QUIT W/O SAVE, SETTINGS); their ids are the button ids.
const T_TITLE: u32 = 0x44;
const T_RESUME: u32 = 0x45;
const T_SAVE_RESUME: u32 = 0x47;
const T_SAVE_QUIT: u32 = 0x48;
const T_QUIT: u32 = 0x49;
const T_SETTINGS: u32 = 0x29;
/// LOAD GAME (the main menu's label); used as our button's id, which the game menu's switch ignores.
const T_LOAD: u32 = 0x27;
/// The exploring screen's "in the adventure loop" byte; 0 ends the loop (QUIT W/O SAVE's yes writes it).
const SCREEN_PLAYING: usize = 0x2E2;
/// The file picker (fpicker; operator new 0x79 bytes, build thiscall: picker, parent window, 0x6C34B8's value, title,
/// file kind, 1 for saving / 0 for loading), then show, run (thiscall: picker, GString* file name, GString*
/// comment; AL = 1 when a file was picked), close and delete (thiscall: picker, 1). SAVE & RESUME (0x58D060) runs
/// it as a window of the exploring screen (its +0x170); the main menu's load list 0x4C9980 runs the same picker
/// with "Load Game From File" and "LOAD" over a screen of its own, with fades and music. The hook runs it as
/// SAVE & RESUME does, with the load list's title and kind, so the game's screen comes back as after a save.
const PICKER_SIZE: usize = 0x79;
const PICKER_BUILD: u32 = 0x005F_9DA0;
const PICKER_SHOW: u32 = 0x005F_A530;
const PICKER_RUN: u32 = 0x005F_AB00;
const PICKER_CLOSE: u32 = 0x005F_AC80;
const PICKER_DELETE: u32 = 0x004C_D820;
const PICKER_ARG: u32 = 0x006C_34B8;
/// The exe's own strings "Load Game From File" and "LOAD" (pushed by 0x4C9980).
const S_LOAD_TITLE: u32 = 0x0068_3E08;
const S_LOAD_KIND: u32 = 0x0067_AA84;
const PICKER_LOAD: u32 = 0;
/// The exploring screen's window that parents its pick boxes and the file picker.
const SCREEN_PARENT: usize = 0x170;

static BOX_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LIST_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Set when a save was picked in the game menu: the next main menu answers LOAD GAME (and clears it, setting
/// `LIST_ANSWER`), then the next load list answers with `PICKED` (and clears that). Each stage fires once, so a
/// path that never reaches the list can't skip every later main menu.
static PENDING: AtomicBool = AtomicBool::new(false);
static LIST_ANSWER: AtomicBool = AtomicBool::new(false);
static PICKED: Mutex<Option<CString>> = Mutex::new(None);

/// The main menu hook asks this: Some(LOAD GAME) once after a save was picked in the game menu.
pub fn menu_answer() -> Option<i32> {
    let pending = PENDING.swap(false, Ordering::Relaxed);
    LIST_ANSWER.store(pending, Ordering::Relaxed);
    pending.then_some(MENU_LOAD)
}

#[cfg(target_arch = "x86")]
mod imp {
    use super::*;
    use crate::exit::imp::{AddFn, ArgFn, BuildFn, GStr, NewFn, SetFn, ThisFn, ThisRetFn, f, text};
    use crate::exit::{
        GS_SET, NEW, PICK_ADD, PICK_BUILD, PICK_CLOSE, PICK_DELETE, PICK_LAYOUT, PICK_RUN,
        PICK_SIZE, TEXT_GUI,
    };

    type BoxFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    type ListFn = unsafe extern "C" fn(*mut u8) -> u32;
    type PickerBuildFn =
        unsafe extern "thiscall" fn(*mut u8, *mut u8, u32, *const u8, *const u8, u32) -> *mut u8;
    type PickerRunFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, *mut u8) -> u32;

    /// The game menu as 0x58DEF0 builds it, with LOAD GAME after SAVE & QUIT. None when a text or the box can't
    /// be had (then the game's own box runs).
    fn ask() -> Option<i32> {
        let mut title = GStr::new();
        if !text(&mut title, TEXT_GUI, T_TITLE) {
            return None;
        }
        let ids = [
            T_RESUME,
            T_SAVE_RESUME,
            T_SAVE_QUIT,
            T_LOAD,
            T_QUIT,
            T_SETTINGS,
        ];
        let mut labels: Vec<GStr> = Vec::with_capacity(ids.len());
        for id in ids {
            let mut g = GStr::new();
            if !text(&mut g, TEXT_GUI, id) {
                return None;
            }
            labels.push(g);
        }
        // SAFETY: the game's own pick box sequence on a box from its own allocator, parented and flagged as
        // 0x58DEF0 does (the global parent window, flags 3); the box copies the labels.
        unsafe {
            let parent = *(grim_runtime::va(BOX_PARENT) as *const usize) as *mut u8;
            let pb = f::<NewFn>(NEW)(PICK_SIZE);
            if pb.is_null() {
                return None;
            }
            f::<BuildFn>(PICK_BUILD)(pb, parent, title.buffer(), 3, 0, 0, 0, 0);
            for (g, id) in labels.iter_mut().zip(ids) {
                f::<AddFn>(PICK_ADD)(pb, g.ptr(), id as i32, 1, -1);
            }
            f::<ThisFn>(PICK_LAYOUT)(pb);
            let r = f::<ThisRetFn>(PICK_RUN)(pb);
            f::<ThisFn>(PICK_CLOSE)(pb);
            f::<ArgFn>(PICK_DELETE)(pb, 1);
            Some(r)
        }
    }

    /// The game's file picker for loading, as a window of the exploring screen (as SAVE & RESUME runs it for
    /// saving). Some(file) when a save was picked.
    fn pick_save(screen: *mut u8) -> Option<CString> {
        let mut name = GStr::new();
        let mut comment = GStr::new();
        // SAFETY: the sequence of 0x58D060 (SAVE & RESUME) on a picker from the game's allocator, with the
        // exe's own load title and kind as 0x4C9980 passes them; the screen is the one 0x58E6C0 passes.
        let picked = unsafe {
            let parent = *(screen.add(SCREEN_PARENT) as *const usize) as *mut u8;
            let arg = *(grim_runtime::va(PICKER_ARG) as *const u32);
            let p = f::<NewFn>(NEW)(PICKER_SIZE);
            if p.is_null() {
                return None;
            }
            let p = f::<PickerBuildFn>(PICKER_BUILD)(
                p,
                parent,
                arg,
                grim_runtime::va(S_LOAD_TITLE) as *const u8,
                grim_runtime::va(S_LOAD_KIND) as *const u8,
                PICKER_LOAD,
            );
            if p.is_null() {
                return None;
            }
            f::<ThisFn>(PICKER_SHOW)(p);
            let r = f::<PickerRunFn>(PICKER_RUN)(p, name.ptr(), comment.ptr()) & 0xFF != 0;
            f::<ThisFn>(PICKER_CLOSE)(p);
            f::<ArgFn>(PICKER_DELETE)(p, 1);
            r
        };
        if !picked || name.buffer().is_null() {
            return None;
        }
        // SAFETY: the GString's buffer is a NUL-terminated C string.
        let s = unsafe { std::ffi::CStr::from_ptr(name.buffer() as *const _) };
        (!s.is_empty()).then(|| s.to_owned())
    }

    pub unsafe extern "thiscall" fn box_detour(screen: *mut u8) -> u64 {
        loop {
            let Some(r) = guard::call_or(ID, ask, || None) else {
                // SAFETY: the trampoline runs the game's own box with the same ECX.
                return unsafe {
                    let orig: BoxFn = std::mem::transmute(BOX_TRAMP.load(Ordering::Relaxed));
                    orig(screen)
                };
            };
            if r != T_LOAD as i32 {
                return r as u32 as u64;
            }
            if screen.is_null() {
                return T_RESUME as u64;
            }
            match guard::call_or(ID, || pick_save(screen), || None) {
                Some(file) => {
                    grim_runtime::log(&format!(
                        "{ID}: LOAD GAME from the game menu: {}; ending this game, then the main menu's LOAD GAME",
                        file.to_string_lossy()
                    ));
                    *PICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
                    PENDING.store(true, Ordering::Relaxed);
                    // SAFETY: the exploring screen 0x58E6C0 passes; QUIT W/O SAVE's yes writes the same byte.
                    unsafe { *screen.add(SCREEN_PLAYING) = 0 };
                    return T_RESUME as u64;
                }
                None => grim_runtime::log(&format!(
                    "{ID}: LOAD GAME from the game menu cancelled; back to the game menu"
                )),
            }
        }
    }

    pub unsafe extern "C" fn list_detour(name: *mut u8) -> u32 {
        if LIST_ANSWER.swap(false, Ordering::Relaxed) {
            let file = PICKED.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let (Some(file), false) = (file, name.is_null()) {
                grim_runtime::log(&format!(
                    "{ID}: load list skipped: {}",
                    file.to_string_lossy()
                ));
                // SAFETY: GString assign on the caller's GString (a C string; the string copies it).
                unsafe { f::<SetFn>(GS_SET)(name, file.as_ptr() as *const u8) };
                return 1;
            }
        }
        // SAFETY: the trampoline runs the load list with the caller's GString.
        unsafe {
            let orig: ListFn = std::mem::transmute(LIST_TRAMP.load(Ordering::Relaxed));
            orig(name)
        }
    }
}

#[cfg(target_arch = "x86")]
pub fn hook(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    // SAFETY: the load list is cdecl with one argument, the result in AL.
    let t = unsafe {
        ctx.hook(
            LOAD_LIST,
            &LOAD_LIST_PROLOGUE,
            imp::list_detour as *const () as usize,
        )?
    };
    LIST_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: no stack arguments, ECX passed on (thiscall), the pick in EAX.
    let t = unsafe {
        ctx.hook(
            MENU_BOX,
            &MENU_BOX_PROLOGUE,
            imp::box_detour as *const () as usize,
        )?
    };
    BOX_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("the game menu offers LOAD GAME");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn hook(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_menu_answer_fires_once() {
        assert_eq!(menu_answer(), None);
        assert!(!LIST_ANSWER.load(Ordering::Relaxed));
        PENDING.store(true, Ordering::Relaxed);
        assert_eq!(menu_answer(), Some(MENU_LOAD));
        assert!(LIST_ANSWER.load(Ordering::Relaxed));
        // The next main menu is shown as usual, and the load list is no longer answered.
        assert_eq!(menu_answer(), None);
        assert!(!LIST_ANSWER.load(Ordering::Relaxed));
    }
}
