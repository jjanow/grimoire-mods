//! action-icon: additions to the round action icon on each character panel (PLAN 2.3, docs/re/action-icon.md).
//!
//! - `wheel`: the mouse wheel over a character's icon steps through that mode's actions (up = previous, down =
//!   next), as a click on an arrow does; it doesn't perform the action. The game drops `WM_MOUSEWHEEL` (its
//!   message state 0x4B88D0 has no case for it), so a hook there notes each notch; the panel's update 0x557540
//!   then takes it as a click on arrow element 3 or 4 when the pointer is over that panel's icon.
//! - `arrows_open_list`: a click on one of the two arrows opens the game's own pop-up list of the mode's actions
//!   (the right-click list) instead of stepping. Both are done at one spot in 0x557540, after it has found which
//!   element was clicked (+0xCD) and before it acts on it: the stub rewrites that element (3/4 → 0xC, the
//!   right-click event the screen's dispatcher 0x597840 turns into the pop-up 0x594CF0).
//! - `shift_sets_only`: Shift + right-click opens the same list, but picking only sets the action: the pop-up's
//!   call of the perform routine 0x594370 (at 0x594F6C) goes through a stub that skips it while the dispatcher
//!   runs a Shift right-click.
//! - `keep_last_action`: when the game puts a character's exploring action back on Autoheal (index 0) behind the
//!   player's back, the last action the player chose or used is put back. Choices are noted when the player makes
//!   them (arrows, wheel, pop-up, a key-map hotkey, any performed action); the check runs in every panel update.
//!   Every game start (new game, Quick Start, a loaded save: 0x5A3E70) forgets them, so a party's own stored
//!   Autoheal is never undone. When the game resets it is not known `[?]`: each such change is logged.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::addr::{
    PANEL_ICON, PANEL_MODE, PANEL_RECORD, PANEL_REFRESH, PARTY_PTR, PERFORM, PERFORM_PROLOGUE,
    RECORD_CHOICE, RECORD_DIRTY, RECORD_FLAGS, RECORD_SIZE,
};
use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "action-icon";

pub static MOD: ModDef = ModDef {
    id: "action-icon",
    about: "Action icon: mouse wheel steps the action, the arrows open the list, Shift + right-click only sets, the last action is kept.",
    enabled: true,
    defaults: "# Mouse wheel over a character's action icon steps through the actions (up = previous, down = next).\n\
               # It only changes the icon; click the icon to act.\n\
               wheel = true\n\
               # A click on the small arrows under the icon opens the list of actions (as a right-click does)\n\
               # instead of stepping one at a time.\n\
               arrows_open_list = true\n\
               # Shift + right-click on the icon opens the list, but picking an action only sets it (a plain\n\
               # right-click sets it and acts at once, as in the game).\n\
               shift_sets_only = true\n\
               # When the game puts an icon back on Autoheal by itself, put back the action last chosen or used.\n\
               keep_last_action = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Message state (cdecl: message, wParam, lParam; plain `ret`): positions, buttons and keys from each message.
const MSG_STATE: u32 = 0x004B_88D0;
/// `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`
const MSG_STATE_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
/// Panel update 0x557540, after the element loop: `mov edx, [ebp-4]; mov eax, [edx+0xCD]` (the panel, then the
/// element clicked this pass, which it acts on next: 1 portrait view, 3 previous, 4 next).
const PANEL_ELEMENT_AT: u32 = 0x0055_766C;
const PANEL_ELEMENT_OLD: [u8; 9] = [0x8B, 0x55, 0xFC, 0x8B, 0x82, 0xCD, 0x00, 0x00, 0x00];
/// Panel object: the element clicked this pass (dword, -1 = none), read by the screen's pass through 0x557910.
const PANEL_CLICKED: usize = 0xCD;
const EL_PREV: i32 = 3;
const EL_NEXT: i32 = 4;
/// Right-click on the icon: the dispatcher opens the pop-up list.
const EL_LIST: i32 = 0xC;
/// Panel event dispatcher (thiscall: screen, character, element; `ret 8`). `push ebp; mov ebp, esp; sub esp, 8`
const DISPATCH: u32 = 0x0059_7840;
const DISPATCH_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
/// In the pop-up 0x594CF0, after the pick is stored: `call` the perform routine's thunk.
const POPUP_PERFORM_CALL: u32 = 0x0059_4F6C;
const PERFORM_THUNK: u32 = 0x0040_7AB8;
/// Game start (new game, Quick Start, loading a save; quick-text patches its title card wait at 0x5A4011).
/// `push ebp; mov ebp, esp; sub esp, 0x28`
const GAME_START: u32 = 0x005A_3E70;
const GAME_START_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];
/// The pointer's latest position in game pixels (dwords).
const POINTER_X: u32 = 0x006C_311C;
const POINTER_Y: u32 = 0x006C_3120;
const WM_MOUSEWHEEL: u32 = 0x20A;
/// A wheel notch not taken by a panel within this many ms is dropped.
const WHEEL_TTL_MS: u32 = 250;
const VK_SHIFT: i32 = 0x10;
/// Record: the character's name (first bytes used to tell a new party from the old one).
const RECORD_NAME: usize = 4;
const NAME_LEN: usize = 16;
/// Dirty bit of the action icon (as the pop-up sets it).
const DIRTY_ICON: u32 = 4;

static WHEEL_ON: AtomicBool = AtomicBool::new(false);
static ARROWS_ON: AtomicBool = AtomicBool::new(false);
static KEEP_ON: AtomicBool = AtomicBool::new(false);

static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static MODE_VA: AtomicUsize = AtomicUsize::new(0);
static POINTER_X_VA: AtomicUsize = AtomicUsize::new(0);
static POINTER_Y_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_DIRTY_VA: AtomicUsize = AtomicUsize::new(0);
static PANEL_REFRESH_VA: AtomicUsize = AtomicUsize::new(0);
static MSG_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PANEL_TRAMP: AtomicUsize = AtomicUsize::new(0);
static DISPATCH_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PERFORM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PERFORM_THUNK_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_START_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// Wheel notches waiting for a panel (negative = up), and when the last came (`GetTickCount`).
static WHEEL: AtomicI32 = AtomicI32::new(0);
static WHEEL_AT: AtomicU32 = AtomicU32::new(0);
/// While the dispatcher runs a Shift + right-click: the pop-up's perform call is skipped.
static SET_ONLY: AtomicBool = AtomicBool::new(false);

/// Per character: the exploring choice last made or used by the player (`UNKNOWN` = not seen yet), a hash of
/// the name it belongs to, and whether the player changed it since the last check (arrows, wheel).
const UNKNOWN: u8 = 0xFF;
static LAST: [AtomicU8; 8] = [const { AtomicU8::new(UNKNOWN) }; 8];
static LAST_NAME: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static PLAYER_STEP: [AtomicBool; 8] = [const { AtomicBool::new(false) }; 8];

/// First use of each feature this run goes to the log (bit per feature), for desktop checks.
static LOGGED: AtomicU32 = AtomicU32::new(0);
fn note_first(bit: u32, what: &str) {
    if LOGGED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: first {what} this run"));
    }
}

/// What the panel should act on instead of `clicked`, given a waiting wheel notch (`wheel`: -1 up, 1 down, 0
/// none) over its icon, and `arrows_open_list`.
fn element(clicked: i32, wheel: i32, over_icon: bool, arrows_list: bool) -> i32 {
    if clicked == -1 && wheel != 0 && over_icon {
        return if wheel < 0 { EL_PREV } else { EL_NEXT };
    }
    if arrows_list && (clicked == EL_PREV || clicked == EL_NEXT) {
        return EL_LIST;
    }
    clicked
}

/// What `keep_last_action` does with a character's choice: `Some(index)` to put back.
fn restore(cur: u8, last: u8, player: bool) -> Option<u8> {
    (cur == 0 && last != 0 && last != UNKNOWN && !player).then_some(last)
}

fn name_hash(name: &[u8]) -> u32 {
    // FNV-1a over the name up to its NUL.
    name.iter()
        .take_while(|&&b| b != 0)
        .fold(0x811C_9DC5u32, |h, &b| {
            (h ^ b as u32).wrapping_mul(0x0100_0193)
        })
}

fn rd<T: Copy>(va: &AtomicUsize) -> T {
    // SAFETY: a game global whose live address was set at init.
    unsafe { (va.load(Ordering::Relaxed) as *const T).read_unaligned() }
}

/// The party block and a character's record.
fn record(i: usize) -> Option<*mut u8> {
    let party: usize = rd(&PARTY_VA);
    (party != 0 && i < 8).then(|| (party + i * RECORD_SIZE) as *mut u8)
}

/// Character index of a record pointer.
fn index_of(rec: usize) -> Option<usize> {
    let party: usize = rd(&PARTY_VA);
    let off = rec.checked_sub(party)?;
    (off % RECORD_SIZE == 0 && off / RECORD_SIZE < 8).then_some(off / RECORD_SIZE)
}

/// The exploring choice of character `i`, and its name hash (only for a character in the party, mode 0).
fn exploring_choice(i: usize) -> Option<(u8, u32)> {
    if rd::<u32>(&MODE_VA) != 0 {
        return None;
    }
    let rec = record(i)?;
    // SAFETY: a character record of the game's party block.
    unsafe {
        if (rec.add(RECORD_FLAGS) as *const u32).read_unaligned() & 2 == 0 {
            return None;
        }
        let name = std::slice::from_raw_parts(rec.add(RECORD_NAME), NAME_LEN);
        Some((*rec.add(RECORD_CHOICE), name_hash(name)))
    }
}

/// A game starts or a save loads: the choices it brings are the party's own, not resets to undo.
extern "C" fn forget_choices() {
    for (last, step) in LAST.iter().zip(&PLAYER_STEP) {
        last.store(UNKNOWN, Ordering::Relaxed);
        step.store(false, Ordering::Relaxed);
    }
}

/// Notes character `i`'s current exploring choice as the player's.
fn note_player_choice(i: usize) {
    if let Some((cur, name)) = exploring_choice(i) {
        LAST[i].store(cur, Ordering::Relaxed);
        LAST_NAME[i].store(name, Ordering::Relaxed);
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
    }

    type MsgFn = unsafe extern "C" fn(u32, u32, u32) -> u32;
    type DispatchFn = unsafe extern "thiscall" fn(*mut u8, u32, u32);
    type PerformFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type DirtyFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type RefreshFn = unsafe extern "thiscall" fn(*mut u8);

    pub extern "C" fn msg_detour(msg: u32, wparam: u32, lparam: u32) -> u32 {
        if msg == WM_MOUSEWHEEL && WHEEL_ON.load(Ordering::Relaxed) {
            guard::call_or(
                ID,
                || {
                    let delta = (wparam >> 16) as u16 as i16;
                    if delta != 0 {
                        WHEEL.store(if delta > 0 { -1 } else { 1 }, Ordering::Relaxed);
                        // SAFETY: a plain Win32 call.
                        WHEEL_AT.store(unsafe { GetTickCount() }, Ordering::Relaxed);
                    }
                },
                || (),
            );
        }
        // SAFETY: the trampoline runs the next hook or the original with the same arguments.
        unsafe {
            let f: MsgFn = std::mem::transmute(MSG_TRAMP.load(Ordering::Relaxed));
            f(msg, wparam, lparam)
        }
    }

    /// The waiting wheel notch (-1 up, 1 down, 0 none), dropped once stale.
    fn wheel_pending() -> i32 {
        let w = WHEEL.load(Ordering::Relaxed);
        if w == 0 {
            return 0;
        }
        // SAFETY: a plain Win32 call.
        if unsafe { GetTickCount() }.wrapping_sub(WHEEL_AT.load(Ordering::Relaxed)) > WHEEL_TTL_MS {
            WHEEL.store(0, Ordering::Relaxed);
            return 0;
        }
        w
    }

    fn pointer_over_icon(panel: *mut u8) -> bool {
        // SAFETY: the panel's icon widget pointer and its rectangle, as 0x4AA6B0 reads them.
        unsafe {
            let w = (panel.add(PANEL_ICON) as *const *const u8).read_unaligned();
            if w.is_null() {
                return false;
            }
            let f = |o: usize| (w.add(o) as *const i32).read_unaligned();
            let (x, y, wd, ht) = (f(0x1C), f(0x20), f(0x24), f(0x28));
            let (px, py) = (rd::<i32>(&POINTER_X_VA), rd::<i32>(&POINTER_Y_VA));
            x < px && px < x + wd && y < py && py < y + ht
        }
    }

    /// Puts character `i`'s exploring choice back to `index` and redraws the icon, as the pop-up does.
    fn put_back(panel: *mut u8, rec: *mut u8, i: usize, index: u8) {
        // SAFETY: the record and panel the game's panel update works on; the dirty-bit setter and the panel
        // refresh are called as the pop-up 0x594CF0 calls them after storing a pick.
        unsafe {
            *rec.add(RECORD_CHOICE) = index;
            let f: DirtyFn = std::mem::transmute(RECORD_DIRTY_VA.load(Ordering::Relaxed));
            f(rec, DIRTY_ICON);
            let f: RefreshFn = std::mem::transmute(PANEL_REFRESH_VA.load(Ordering::Relaxed));
            f(panel);
        }
        grim_runtime::log(&format!(
            "{ID}: character {i}'s action was put back on Autoheal by the game; restored entry {index}"
        ));
    }

    /// keep_last_action's check for one panel.
    fn keep_last(panel: *mut u8, rec: *mut u8, i: usize) {
        let Some((cur, name)) = exploring_choice(i) else {
            return;
        };
        let last = LAST[i].load(Ordering::Relaxed);
        if last == UNKNOWN || LAST_NAME[i].load(Ordering::Relaxed) != name {
            LAST[i].store(cur, Ordering::Relaxed);
            LAST_NAME[i].store(name, Ordering::Relaxed);
            return;
        }
        if cur == last {
            PLAYER_STEP[i].store(false, Ordering::Relaxed);
            return;
        }
        let player = PLAYER_STEP[i].swap(false, Ordering::Relaxed);
        if let Some(index) = restore(cur, last, player) {
            if KEEP_ON.load(Ordering::Relaxed) {
                put_back(panel, rec, i, index);
                return;
            }
        } else if !player {
            grim_runtime::log(&format!(
                "{ID}: character {i}'s action changed from entry {last} to {cur}, not by the player"
            ));
        }
        LAST[i].store(cur, Ordering::Relaxed);
    }

    /// At 0x55766C: the panel update has found the element clicked; rewrite it for the wheel and the arrows.
    extern "C" fn panel_element(panel: *mut u8) {
        guard::call_or(
            ID,
            || {
                if panel.is_null() {
                    return;
                }
                // SAFETY: fields of the panel object the update works on.
                let at = unsafe { panel.add(PANEL_CLICKED) } as *mut i32;
                let rec = unsafe { (panel.add(PANEL_RECORD) as *const *mut u8).read_unaligned() };
                let i = index_of(rec as usize);
                if let Some(i) = i {
                    keep_last(panel, rec, i);
                }
                // SAFETY: as above.
                let clicked = unsafe { at.read_unaligned() };
                let wheel = if clicked == -1 { wheel_pending() } else { 0 };
                let over = wheel != 0 && pointer_over_icon(panel);
                let el = element(clicked, wheel, over, ARROWS_ON.load(Ordering::Relaxed));
                if over {
                    WHEEL.store(0, Ordering::Relaxed);
                    note_first(0, "wheel step on an action icon");
                }
                if el == EL_LIST && clicked != EL_LIST {
                    note_first(1, "arrow click opening the action list");
                }
                if let Some(i) = i
                    && (el == EL_PREV || el == EL_NEXT)
                {
                    PLAYER_STEP[i].store(true, Ordering::Relaxed);
                }
                if el != clicked {
                    // SAFETY: as above.
                    unsafe { at.write_unaligned(el) };
                }
            },
            || (),
        );
    }

    /// At the game start's entry: forgets the noted choices, then the game start with every register kept.
    #[unsafe(naked)]
    pub extern "C" fn game_start_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym forget_choices,
            t = sym GAME_START_TRAMP,
        )
    }

    #[unsafe(naked)]
    pub extern "C" fn panel_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp - 4]",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym panel_element,
            t = sym PANEL_TRAMP,
        )
    }

    pub unsafe extern "thiscall" fn dispatch_detour(screen: *mut u8, ch: u32, el: u32) {
        let set_only = el == EL_LIST as u32
            && guard::call_or(
                ID,
                // SAFETY: a plain Win32 call.
                || unsafe { GetAsyncKeyState(VK_SHIFT) } < 0,
                || false,
            );
        SET_ONLY.store(set_only, Ordering::Relaxed);
        // SAFETY: the trampoline runs the next hook or the original with the same arguments.
        unsafe {
            let f: DispatchFn = std::mem::transmute(DISPATCH_TRAMP.load(Ordering::Relaxed));
            f(screen, ch, el);
        }
        SET_ONLY.store(false, Ordering::Relaxed);
        if el == EL_LIST as u32 {
            guard::call_or(ID, || note_player_choice(ch as usize), || ());
        }
    }

    pub unsafe extern "thiscall" fn perform_detour(screen: *mut u8, ch: u32) {
        guard::call_or(ID, || note_player_choice(ch as usize), || ());
        // SAFETY: the trampoline runs the next hook or the original with the same arguments.
        unsafe {
            let f: PerformFn = std::mem::transmute(PERFORM_TRAMP.load(Ordering::Relaxed));
            f(screen, ch);
        }
    }

    extern "C" fn note_set_only() {
        note_first(2, "Shift + right-click pick (set only)");
    }

    /// Called from the pop-up in place of the perform routine (thiscall: screen, character; `ret 4`): skips it
    /// while the dispatcher runs a Shift + right-click.
    #[unsafe(naked)]
    pub extern "C" fn popup_perform_stub() {
        core::arch::naked_asm!(
            "cmp byte ptr [{s}], 0",
            "jne 2f",
            "jmp dword ptr [{p}]",
            "2:",
            "pushad",
            "call {n}",
            "popad",
            "ret 4",
            s = sym SET_ONLY,
            p = sym PERFORM_THUNK_VA,
            n = sym note_set_only,
        )
    }
}

/// The `call rel32` at `at` to `target`.
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

#[cfg(target_arch = "x86")]
fn hook(ctx: &mut ModCtx, shift: bool) -> Result<(), String> {
    use detours::*;
    // The panel update stub: wheel, arrows and keep_last_action all live there.
    // SAFETY: the stub keeps every register, flag and the stack, and goes on through the trampoline.
    let t = unsafe {
        ctx.hook(
            PANEL_ELEMENT_AT,
            &PANEL_ELEMENT_OLD,
            panel_stub as *const () as usize,
        )?
    };
    PANEL_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack, and goes on through the trampoline.
    let t = unsafe {
        ctx.hook(
            GAME_START,
            &GAME_START_PROLOGUE,
            game_start_stub as *const () as usize,
        )?
    };
    GAME_START_TRAMP.store(t, Ordering::Relaxed);
    if WHEEL_ON.load(Ordering::Relaxed) {
        // SAFETY: cdecl detour with the function's signature; it calls the trampoline.
        let t = unsafe {
            ctx.hook(
                MSG_STATE,
                &MSG_STATE_PROLOGUE,
                msg_detour as *const () as usize,
            )?
        };
        MSG_TRAMP.store(t, Ordering::Relaxed);
    }
    // SAFETY: thiscall detours with the functions' signatures; they call the trampolines.
    let t = unsafe {
        ctx.hook(
            DISPATCH,
            &DISPATCH_PROLOGUE,
            dispatch_detour as *const () as usize,
        )?
    };
    DISPATCH_TRAMP.store(t, Ordering::Relaxed);
    let t = unsafe {
        ctx.hook(
            PERFORM,
            &PERFORM_PROLOGUE,
            perform_detour as *const () as usize,
        )?
    };
    PERFORM_TRAMP.store(t, Ordering::Relaxed);
    if shift {
        PERFORM_THUNK_VA.store(ctx.va(PERFORM_THUNK), Ordering::Relaxed);
        // Both at the preferred base: the call is relative, so the bytes are the same at any load address.
        let expect = call_bytes(POPUP_PERFORM_CALL as usize, PERFORM_THUNK as usize);
        let at = ctx.va(POPUP_PERFORM_CALL);
        ctx.patch(
            POPUP_PERFORM_CALL,
            &expect,
            &call_bytes(at, popup_perform_stub as *const () as usize),
        )?;
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook(_: &mut ModCtx, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    WHEEL_ON.store(ctx.bool("wheel"), Ordering::Relaxed);
    ARROWS_ON.store(ctx.bool("arrows_open_list"), Ordering::Relaxed);
    KEEP_ON.store(ctx.bool("keep_last_action"), Ordering::Relaxed);
    let shift = ctx.bool("shift_sets_only");
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    MODE_VA.store(ctx.va(PANEL_MODE), Ordering::Relaxed);
    POINTER_X_VA.store(ctx.va(POINTER_X), Ordering::Relaxed);
    POINTER_Y_VA.store(ctx.va(POINTER_Y), Ordering::Relaxed);
    RECORD_DIRTY_VA.store(ctx.va(RECORD_DIRTY), Ordering::Relaxed);
    PANEL_REFRESH_VA.store(ctx.va(PANEL_REFRESH), Ordering::Relaxed);
    hook(ctx, shift)?;
    let on: Vec<&str> = [
        (WHEEL_ON.load(Ordering::Relaxed), "wheel"),
        (ARROWS_ON.load(Ordering::Relaxed), "arrows_open_list"),
        (shift, "shift_sets_only"),
        (KEEP_ON.load(Ordering::Relaxed), "keep_last_action"),
    ]
    .iter()
    .filter(|(b, _)| *b)
    .map(|(_, n)| *n)
    .collect();
    ctx.log(&format!("on: {}", on.join(", ")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: grim_runtime::toml::Table = MOD.defaults.parse().unwrap();
        for k in [
            "wheel",
            "arrows_open_list",
            "shift_sets_only",
            "keep_last_action",
        ] {
            assert_eq!(t[k].as_bool(), Some(true), "{k}");
        }
        assert_eq!(t.len(), 4);
    }

    #[test]
    fn elements() {
        // Wheel over the icon with nothing clicked: an arrow step.
        assert_eq!(element(-1, -1, true, true), EL_PREV);
        assert_eq!(element(-1, 1, true, false), EL_NEXT);
        // Not over the icon, or no notch: unchanged.
        assert_eq!(element(-1, 1, false, true), -1);
        assert_eq!(element(-1, 0, true, true), -1);
        // Arrow clicks open the list with the option, step without.
        assert_eq!(element(EL_PREV, 0, false, true), EL_LIST);
        assert_eq!(element(EL_NEXT, 0, false, true), EL_LIST);
        assert_eq!(element(EL_NEXT, 0, false, false), EL_NEXT);
        // Other elements pass.
        assert_eq!(element(1, 0, false, true), 1);
        assert_eq!(element(EL_LIST, 0, false, true), EL_LIST);
    }

    #[test]
    fn restores() {
        assert_eq!(restore(0, 3, false), Some(3));
        // The player picked Autoheal, or nothing to restore.
        assert_eq!(restore(0, 3, true), None);
        assert_eq!(restore(0, 0, false), None);
        assert_eq!(restore(0, UNKNOWN, false), None);
        assert_eq!(restore(2, 3, false), None);
    }

    #[test]
    fn names_and_calls() {
        assert_eq!(name_hash(b"Agatha\0junk"), name_hash(b"Agatha\0other"));
        assert_ne!(name_hash(b"Agatha\0"), name_hash(b"Galen\0\0"));
        assert_eq!(
            call_bytes(POPUP_PERFORM_CALL as usize, PERFORM_THUNK as usize),
            [0xE8, 0x47, 0x2B, 0xE7, 0xFF]
        );
    }
}
