//! **Mouse lag with fast mice** (community B4: "floaty" cursor on Windows, better at 125 Hz polling). The window
//! procedure 0x518240 forwards every mouse message to the game thread with `PostThreadMessageA`, and Windows
//! never merges posted messages (it merges `WM_MOUSEMOVE` only in a window's own input queue). The game thread
//! takes **one** message per pump pass (0x60D600: `PeekMessageA` no-remove, then `GetMessageA`; called by the pass
//! 0x4BA180 and two waits at 0x4E46C4 / 0x4E4733), and a pass draws a frame. A 1000 Hz mouse posts up to 1000
//! moves a second while the game handles one per frame, so the queue grows and the cursor trails further and
//! further behind; at 125 Hz it nearly keeps up.
//!
//! A move carries an absolute position (0x4B88D0 stores LOWORD/HIWORD of lParam at 0x6C3108/0x6C310C) and no
//! button change (buttons come in their own messages; the button state machine 0x4B9AD0 reads the level flags
//! those set), so a run of moves with the same button state means only its last one. `mouse_moves` replaces
//! 0x60D600: it takes the message as before and, if it is a move, also takes the moves queued right behind it with
//! the same wParam, returning the newest. Clicks, keys and their order are untouched.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Take one message (cdecl: out message, out wParam, out lParam) → al = 1 if one was taken. Prologue
/// `push ebp; mov ebp, esp; sub esp, 0x28`.
const GET_MSG: u32 = 0x0060_D600;
const GET_MSG_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];

static GET_MSG_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Moves dropped because a newer one was queued behind them (logged at 1, 10, 100, …).
static MERGED: AtomicU32 = AtomicU32::new(0);

const WM_MOUSEMOVE: u32 = 0x0200;
const PM_NOREMOVE: u32 = 0;
const PM_REMOVE: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    _private: u32,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn PeekMessageA(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn GetMessageA(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
}

/// What 0x60D600 does, plus the merge. `None`: no message waiting.
#[cfg(windows)]
fn take() -> Option<Msg> {
    let mut m = Msg::default();
    // SAFETY: plain Win32 calls on this (the game) thread's queue with our own buffer, as the game makes them.
    unsafe {
        if PeekMessageA(&mut m, 0, 0, 0, PM_NOREMOVE) == 0 || GetMessageA(&mut m, 0, 0, 0) == 0 {
            return None;
        }
        if m.message != WM_MOUSEMOVE {
            return Some(m);
        }
        let mut n = Msg::default();
        let mut dropped = 0;
        while PeekMessageA(&mut n, 0, 0, 0, PM_NOREMOVE) != 0
            && n.message == WM_MOUSEMOVE
            && n.wparam == m.wparam
            && PeekMessageA(&mut n, 0, WM_MOUSEMOVE, WM_MOUSEMOVE, PM_REMOVE) != 0
        {
            m = n;
            dropped += 1;
        }
        if dropped > 0 {
            let before = MERGED.fetch_add(dropped, Ordering::Relaxed);
            let after = before + dropped;
            if (0..10)
                .map(|e| 10u32.pow(e))
                .any(|p| before < p && after >= p)
            {
                grim_runtime::log(&format!("{ID}: {after} queued mouse move(s) merged so far"));
            }
        }
        Some(m)
    }
}

#[cfg(not(windows))]
fn take() -> Option<Msg> {
    None
}

extern "C" fn get_msg(message: *mut u32, wparam: *mut u32, lparam: *mut u32) -> u8 {
    guard::call_or(
        ID,
        || {
            // SAFETY: the game's three out pointers (locals of the caller), as the original writes them.
            unsafe {
                *message = 0;
                *wparam = 0;
                *lparam = 0;
                match take() {
                    Some(m) => {
                        *message = m.message;
                        *wparam = m.wparam as u32;
                        *lparam = m.lparam as u32;
                        1
                    }
                    None => 0,
                }
            }
        },
        || {
            type GetMsgFn = extern "C" fn(*mut u32, *mut u32, *mut u32) -> u8;
            // SAFETY: the trampoline runs the game's own function with the same arguments.
            let f: GetMsgFn = unsafe { std::mem::transmute(GET_MSG_TRAMP.load(Ordering::Relaxed)) };
            f(message, wparam, lparam)
        },
    )
}

pub fn hook(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: `get_msg` has the hooked function's cdecl signature; the trampoline is stored before the game runs.
    let t = unsafe { ctx.hook(GET_MSG, &GET_MSG_PROLOGUE, get_msg as *const () as usize)? };
    GET_MSG_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("queued mouse moves are merged (no cursor lag with fast mice)");
    Ok(())
}
