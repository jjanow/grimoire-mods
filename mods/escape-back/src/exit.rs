//! exit_to_desktop: a third line in the game's "ARE YOU SURE YOU WANT TO EXIT GAME?" box (docs/re/escape-back.md,
//! "Exit to the desktop").
//!
//! The box (0x595990, thiscall on the screen, returns AL = 1 for yes) is shown by the game menu's QUIT W/O SAVE and
//! by the fight orders screen's ENDGAME. The hook builds the same box the same way (the game's own pick box
//! routines and texts) with "YES, ABANDON GAME & EXIT TO DESKTOP" between its two lines. That line answers yes, so
//! the game ends the session and returns to its main menu loop exactly as for "return to menu"; the second hook
//! then answers the next main menu (0x4CABD0) with its EXIT button's id (-1) without showing it, so the game
//! leaves its loop, tears down and closes the window as on a normal EXIT. ENDGAME's way back passes the
//! end-of-adventure screen (0x5A1A40, which waits for a click); a third hook skips it while the exit is pending.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::guard;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::ID;

/// The confirm box (thiscall: screen; returns AL = 1 when the player picked "return to menu").
pub const CONFIRM: u32 = 0x0059_5990;
/// `push ebp; mov ebp, esp; push -1`
pub const CONFIRM_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The main menu (cdecl, no arguments): runs the menu screen and returns the picked button's id; EXIT is -1, on
/// which the main loop 0x4CC900 ends (0x4CC060 returns 0 for it).
pub const MAIN_MENU: u32 = 0x004C_ABD0;
/// `push ebp; mov ebp, esp; push -1`
pub const MAIN_MENU_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
const MENU_EXIT: i32 = -1;
/// Stops the music track that plays (cdecl, no arguments; globals only: 0x6C5068 music on, the player at 0x6C5084).
/// The main menu calls it right after a pick, so a stock EXIT reaches the teardown with the music stopped; the
/// skipped menu does the same.
pub(crate) const MUSIC_STOP: u32 = 0x0060_99B0;
/// The end-of-adventure screen (rpggame.cpp; thiscall: screen, three arguments, `ret 0xC`): "YOUR ADVENTURE ENDS
/// IN DEATH" with its picture and music, waiting for a click. ENDGAME's "yes" in a fight passes through it on the
/// way to the main menu; skipped while an exit to the desktop is pending.
pub const END_SCREEN: u32 = 0x005A_1A40;
/// `push ebp; mov ebp, esp; push -1`
pub const END_SCREEN_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

/// Pick box (Pickbox.cpp, as party-orders uses it): operator new; build (thiscall: box, parent, title, flags, x,
/// y, w, h); add a button (thiscall: box, label GString*, id, enabled, font); lay out; run (the clicked id, -1
/// for CANCEL or Escape); close; delete (thiscall: box, 1).
pub(crate) const NEW: u32 = 0x0062_B491;
pub(crate) const PICK_SIZE: usize = 0x65;
pub(crate) const PICK_BUILD: u32 = 0x0055_8FE0;
pub(crate) const PICK_ADD: u32 = 0x0055_91F0;
pub(crate) const PICK_LAYOUT: u32 = 0x0055_9360;
pub(crate) const PICK_RUN: u32 = 0x0055_9EE0;
pub(crate) const PICK_CLOSE: u32 = 0x0055_9E10;
pub(crate) const PICK_DELETE: u32 = 0x004F_0510;
/// The screen's window that parents its pick boxes.
const SCREEN_PARENT: usize = 0x170;
/// GString { vtable, buffer, capacity, length }: construct, destroy (thiscall).
const GS_NEW: u32 = 0x004F_A340;
pub(crate) const GS_SET: u32 = 0x004F_A4E0;
const GS_DROP: u32 = 0x0041_2A40;
/// Text manager (global pointer) and its raw lookup (thiscall: manager, group, id, GString*).
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_GET: u32 = 0x0060_E980;
/// `@GUI` texts: the question and its two answers.
pub(crate) const TEXT_GUI: u32 = 0x20;
const T_QUESTION: u32 = 0x77;
const T_TO_MENU: u32 = 0x78;
const T_NO: u32 = 0x79;
/// Our line: its button id (any id other than the game's 0x78, 0x79 and -1) and label.
const ID_TO_DESKTOP: i32 = 0x7A;
const TO_DESKTOP: &std::ffi::CStr = c"YES, ABANDON GAME & EXIT TO DESKTOP";

static CONFIRM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static MENU_TRAMP: AtomicUsize = AtomicUsize::new(0);
static END_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Set by our line; the next main menu answers EXIT.
static EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);

#[cfg(target_arch = "x86")]
pub(crate) mod imp {
    use super::*;

    pub(crate) type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    pub(crate) type ThisRetFn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    pub(crate) type ArgFn = unsafe extern "thiscall" fn(*mut u8, u32);
    pub(crate) type NewFn = unsafe extern "C" fn(usize) -> *mut u8;
    pub(crate) type BuildFn = unsafe extern "thiscall" fn(
        *mut u8,
        *mut u8,
        *const u8,
        u32,
        u32,
        u32,
        u32,
        u32,
    ) -> *mut u8;
    pub(crate) type AddFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, i32, u32, i32);
    pub(crate) type SetFn = unsafe extern "thiscall" fn(*mut u8, *const u8);
    pub(crate) type TextFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, *mut u8);
    type ConfirmFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    type MenuFn = unsafe extern "C" fn() -> i32;
    type EndFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, u32);
    pub(crate) type MenuStopFn = unsafe extern "C" fn();

    pub(crate) fn f<T: Copy>(addr: u32) -> T {
        let va = grim_runtime::va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&va) }
    }

    /// A game GString on our stack.
    pub(crate) struct GStr([u32; 8]);

    impl GStr {
        pub(crate) fn new() -> GStr {
            let mut g = GStr([0; 8]);
            // SAFETY: GString's constructor on our buffer (it uses 0x10 bytes).
            unsafe { f::<ThisFn>(GS_NEW)(g.ptr()) };
            g
        }
        pub(crate) fn ptr(&mut self) -> *mut u8 {
            self.0.as_mut_ptr() as *mut u8
        }
        pub(crate) fn buffer(&self) -> *const u8 {
            self.0[1] as *const u8
        }
    }

    impl Drop for GStr {
        fn drop(&mut self) {
            // SAFETY: GString's destructor (frees its buffer).
            unsafe { f::<ThisFn>(GS_DROP)(self.ptr()) };
        }
    }

    /// The game's text (group, id) into `g`; false without a text manager.
    pub(crate) fn text(g: &mut GStr, group: u32, id: u32) -> bool {
        // SAFETY: the text manager pointer (a global) and its lookup into our GString.
        unsafe {
            let tm = *(grim_runtime::va(TEXT_MGR) as *const usize) as *mut u8;
            if tm.is_null() {
                return false;
            }
            f::<TextFn>(TEXT_GET)(tm, group, id, g.ptr());
        }
        !g.buffer().is_null()
    }

    /// The box as 0x595990 builds it, plus our line. None when it can't be built (then the game's own runs).
    fn ask(screen: *mut u8) -> Option<i32> {
        let mut title = GStr::new();
        let mut yes = GStr::new();
        let mut desk = GStr::new();
        let mut no = GStr::new();
        if !(text(&mut title, TEXT_GUI, T_QUESTION)
            && text(&mut yes, TEXT_GUI, T_TO_MENU)
            && text(&mut no, TEXT_GUI, T_NO))
        {
            return None;
        }
        // SAFETY: the game's own pick box sequence on a box from its own allocator, parented as 0x595990 does
        // (screen +0x170); the box copies the labels.
        unsafe {
            f::<SetFn>(GS_SET)(desk.ptr(), TO_DESKTOP.as_ptr() as *const u8);
            let parent = *(screen.add(SCREEN_PARENT) as *const usize) as *mut u8;
            let pb = f::<NewFn>(NEW)(PICK_SIZE);
            if pb.is_null() {
                return None;
            }
            f::<BuildFn>(PICK_BUILD)(pb, parent, title.buffer(), 3, 0, 0, 0, 0);
            f::<AddFn>(PICK_ADD)(pb, yes.ptr(), T_TO_MENU as i32, 1, -1);
            f::<AddFn>(PICK_ADD)(pb, desk.ptr(), ID_TO_DESKTOP, 1, -1);
            f::<AddFn>(PICK_ADD)(pb, no.ptr(), T_NO as i32, 1, -1);
            f::<ThisFn>(PICK_LAYOUT)(pb);
            let r = f::<ThisRetFn>(PICK_RUN)(pb);
            f::<ThisFn>(PICK_CLOSE)(pb);
            f::<ArgFn>(PICK_DELETE)(pb, 1);
            Some(r)
        }
    }

    pub unsafe extern "thiscall" fn confirm_detour(screen: *mut u8) -> u64 {
        let pick = if screen.is_null() {
            None
        } else {
            guard::call_or(ID, || ask(screen), || None)
        };
        match pick {
            Some(r) => {
                if r == ID_TO_DESKTOP {
                    EXIT_REQUESTED.store(true, Ordering::Relaxed);
                    grim_runtime::log(&format!(
                        "{ID}: exit to desktop picked: ending the game, then the main menu's EXIT"
                    ));
                }
                u64::from(r == T_TO_MENU as i32 || r == ID_TO_DESKTOP)
            }
            // SAFETY: the trampoline runs the game's own box with the same `this`.
            None => unsafe {
                let orig: ConfirmFn = std::mem::transmute(CONFIRM_TRAMP.load(Ordering::Relaxed));
                orig(screen)
            },
        }
    }

    pub unsafe extern "thiscall" fn end_detour(screen: *mut u8, a: u32, b: u32, c: u32) {
        if EXIT_REQUESTED.load(Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "{ID}: end-of-adventure screen skipped (exit to desktop)"
            ));
            return;
        }
        // SAFETY: the trampoline runs the screen with the same arguments.
        unsafe {
            let orig: EndFn = std::mem::transmute(END_TRAMP.load(Ordering::Relaxed));
            orig(screen, a, b, c)
        }
    }

    pub unsafe extern "C" fn menu_detour() -> i32 {
        if EXIT_REQUESTED.swap(false, Ordering::Relaxed) {
            grim_runtime::log(&format!("{ID}: main menu skipped: EXIT"));
            // SAFETY: the game's music stop, as the menu calls it after a pick (no arguments).
            unsafe { f::<MenuStopFn>(MUSIC_STOP)() };
            return MENU_EXIT;
        }
        if let Some(pick) = crate::load::menu_answer() {
            grim_runtime::log(&format!("{ID}: main menu skipped: LOAD GAME"));
            // SAFETY: as above.
            unsafe { f::<MenuStopFn>(MUSIC_STOP)() };
            return pick;
        }
        // SAFETY: the trampoline runs the main menu.
        unsafe {
            let orig: MenuFn = std::mem::transmute(MENU_TRAMP.load(Ordering::Relaxed));
            orig()
        }
    }
}

/// The main menu hook, shared by `exit_to_desktop` (answers EXIT) and `menu_load_game` (answers LOAD GAME).
#[cfg(target_arch = "x86")]
pub fn hook_main_menu(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    // SAFETY: cdecl, no arguments, the pick in EAX.
    let t = unsafe {
        ctx.hook(
            MAIN_MENU,
            &MAIN_MENU_PROLOGUE,
            imp::menu_detour as *const () as usize,
        )?
    };
    MENU_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(target_arch = "x86")]
pub fn hook(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    // SAFETY: thiscall detour with the box's signature (screen in ECX, result in AL).
    let t = unsafe {
        ctx.hook(
            CONFIRM,
            &CONFIRM_PROLOGUE,
            imp::confirm_detour as *const () as usize,
        )?
    };
    CONFIRM_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: thiscall with three stack arguments, no result (`ret 0xC`).
    let t = unsafe {
        ctx.hook(
            END_SCREEN,
            &END_SCREEN_PROLOGUE,
            imp::end_detour as *const () as usize,
        )?
    };
    END_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("the exit question offers \"exit to desktop\"");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn hook_main_menu(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
pub fn hook(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}
