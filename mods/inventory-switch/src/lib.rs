//! inventory-switch: the equipment screen and the Inventory Workshop as one place (PLAN 2.8, option C, s49;
//! docs/re/inventory-switch.md).
//!
//! The game has two item screens over the 3D view: the **equipment screen** (a click on a character's hand slot:
//! the body figure, the character's own ten slots, the load gauge, the item bar under it) and the **Inventory
//! Workshop** (the backpack icon or `I`: all the party's items in a 10×10 grid, sort order, FORGE ... MERGE). Each
//! had to be closed before the other could be opened. With this mod:
//! - on the equipment screen, **Tab** or a click on the **backpack icon** (lower right, greyed while the screen is
//!   up) switches to the workshop, with that character selected;
//! - in the workshop, **Tab** switches to the selected character's equipment screen, and a click on a character's
//!   **hand slot** in the side panels switches to that character's equipment screen;
//! - the item on the pointer stays on it (neither screen touches it when it closes), so an item picked up in the
//!   grid goes straight onto a character's body or slots, and back.
//!
//! How: the two screens' own open routines (0x5915A0 equipment, 0x597210 workshop) are wrapped. A switch asks the
//! running screen to close the way its own EXIT does (the equipment update's result −1; the workshop's key byte =
//! Escape, which its loop reads at the end of the same pass), and the wrapper then opens the other screen with the
//! character. Only the outermost screen chains: a screen opened from inside another (a hand slot clicked on the
//! equipment screen opens a second one over it; the panel's small icon opens the workshop from it) closes on a
//! switch and leaves the request pending, the screens beneath close for it in turn, and the outermost wrapper
//! opens the screen asked for. A workshop opened at a bench (another routine) is left alone. No switch to the
//! equipment screen in combat (the game opens it only while exploring).

// The hooks are built for the 32-bit game only; host builds (tests) leave their constants unused.
#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "inventory-switch";

pub static MOD: ModDef = ModDef {
    id: "inventory-switch",
    about: "Tab, the backpack icon or a hand slot switches between the equipment screen and the Inventory Workshop.",
    enabled: true,
    defaults: "# Tab switches between the equipment screen and the Inventory Workshop.\n\
               tab = true\n\
               # On the equipment screen, a click on the backpack icon switches to the Inventory Workshop; in the\n\
               # workshop, a click on a character's hand slot switches to that character's equipment screen.\n\
               clicks = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

use grim_runtime::addr::{KEY_BYTE, PANEL_RECORD, PARTY_PTR, RECORD_SIZE};

/// The workshop from the backpack icon, `I` and the panel's small icon (thiscall: exploring screen, character
/// index to select; `ret 4`): builds the screen, runs its loop 0x620840, frees it.
const WS_OPEN: u32 = 0x0059_7210;
/// The equipment screen (thiscall: exploring screen, character index; `ret 4`, EDX:EAX): builds it over the 3D
/// view and runs its loop until the update says EXIT.
const EQ_OPEN: u32 = 0x0059_15A0;
/// `push ebp; mov ebp, esp; push -1` (both open routines; the next instruction pushes an address)
const OPEN_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The equipment screen's update proper (thiscall: screen): sets +0x24 to 0 nothing, 1..10 a slot, −2, −1 EXIT;
/// its caller 0x4A85E0 (which escape-back hooks) returns that field.
const EQ_UPDATE: u32 = 0x004A_8460;
/// `push ebp; mov ebp, esp; sub esp, 8`
const EQ_UPDATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
const EQ_RESULT: usize = 0x24;
const EQ_EXIT: i32 = -1;
/// Equipment screen: the character's record (pointer).
const EQ_RECORD: usize = 0x04;
/// The workshop's per-pass sort-order button check (thiscall: workshop), called early in every pass of its loop,
/// before the loop reads the key byte (0x4B88B0) at the end of the pass and closes on Escape.
const WS_PASS: u32 = 0x0062_0780;
const WS_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
/// Workshop: index of the selected character.
const WS_CHAR: usize = 0x70;
/// A character panel's clicked element this pass (thiscall: panel; −1 none, 7 / 8 the hand slots).
const PANEL_ELEMENT: u32 = 0x0055_7910;
/// `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`
const PANEL_ELEMENT_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
const ELEMENT_HANDS: [i32; 2] = [7, 8];
/// Party block: short, nonzero in combat.
const PARTY_COMBAT: usize = 0x4C10;
/// Mouse event of this pass (0 none, 2 left down, 3 held, 4 left up, ...) and its position in game pixels.
const MOUSE_EVENT: u32 = 0x006C_3428;
const MOUSE_X: u32 = 0x006C_342C;
const MOUSE_Y: u32 = 0x006C_3430;
/// The backpack icon's circle on the exploring screen (game pixels; docs/re/escape-back.md: 745,655).
const BACKPACK: (i32, i32, i32) = (745, 655, 34);
const KEY_ESCAPE: u8 = 1;
const KEY_TAB: u8 = 0x0F;
const EVENT_LEFT_UP: u8 = 4;

static WS_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Set once the hooks are in: the switches run.
static HOOKED: AtomicU8 = AtomicU8::new(0);
/// A screen that stands in for the game's equipment screen (the character mod's): `fn(screen, character) -> u32`,
/// which returns a character + 1 when the workshop should open next for that character, else 0. 0: none.
static EQUIP_SCREEN: AtomicUsize = AtomicUsize::new(0);

/// The switches run (the hooks are in).
pub fn active() -> bool {
    HOOKED.load(Ordering::Relaxed) != 0
}

/// Puts `f` in place of the game's equipment screen wherever a switch opens it (the character mod, PLAN 2.84).
pub fn set_equip_screen(f: extern "C" fn(usize, u32) -> u32) {
    EQUIP_SCREEN.store(f as usize, Ordering::Relaxed);
}
static EQ_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQ_UPDATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WS_PASS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PANEL_TRAMP: AtomicUsize = AtomicUsize::new(0);
static KEY_BYTE_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static MOUSE_EVENT_VA: AtomicUsize = AtomicUsize::new(0);
static MOUSE_X_VA: AtomicUsize = AtomicUsize::new(0);
static MOUSE_Y_VA: AtomicUsize = AtomicUsize::new(0);
static TAB: AtomicU8 = AtomicU8::new(0);
static CLICKS: AtomicU8 = AtomicU8::new(0);
/// 1 while a Tab press may switch (cleared by a switch, set again once Tab is up).
static ARMED: AtomicU8 = AtomicU8::new(1);

/// What a wrapper is running.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Equip,
    Work,
}

const NONE: u8 = 0;
const EQUIP: u8 = 1;
const WORK: u8 = 2;

/// The screens the wrappers are running, innermost last (only the game thread touches these).
static STACK: [AtomicU8; 8] = [const { AtomicU8::new(NONE) }; 8];
static DEPTH: AtomicUsize = AtomicUsize::new(0);
/// A switch asked for by the running screen: kind << 8 | character, or 0.
static REQUEST: AtomicU32 = AtomicU32::new(0);

fn code(s: Screen) -> u8 {
    match s {
        Screen::Equip => EQUIP,
        Screen::Work => WORK,
    }
}

fn top() -> u8 {
    let d = DEPTH.load(Ordering::Relaxed);
    if d == 0 || d > STACK.len() {
        NONE
    } else {
        STACK[d - 1].load(Ordering::Relaxed)
    }
}

fn push(s: Screen) {
    let d = DEPTH.fetch_add(1, Ordering::Relaxed);
    if d < STACK.len() {
        STACK[d].store(code(s), Ordering::Relaxed);
    }
}

fn pop() {
    let d = DEPTH.load(Ordering::Relaxed);
    if d > 0 {
        DEPTH.store(d - 1, Ordering::Relaxed);
    }
}

fn request(s: Screen, ch: u32) {
    REQUEST.store(
        (code(s) as u32) << 8 | (ch & 0xFF) | 0x1_0000,
        Ordering::Relaxed,
    );
}

fn pending() -> bool {
    REQUEST.load(Ordering::Relaxed) != 0
}

fn take_request() -> Option<(Screen, u32)> {
    let r = REQUEST.swap(0, Ordering::Relaxed);
    if r == 0 {
        return None;
    }
    let s = match (r >> 8) as u8 {
        EQUIP => Screen::Equip,
        WORK => Screen::Work,
        _ => return None,
    };
    Some((s, r & 0xFF))
}

fn read_u8(va: &AtomicUsize) -> u8 {
    // SAFETY: a byte in the exe's data section (address set at init).
    unsafe { *(va.load(Ordering::Relaxed) as *const u8) }
}

fn write_u8(va: &AtomicUsize, v: u8) {
    // SAFETY: as in `read_u8`; the game thread is the only writer while we run on it.
    unsafe { *(va.load(Ordering::Relaxed) as *mut u8) = v }
}

fn read_i32(va: &AtomicUsize) -> i32 {
    // SAFETY: a dword in the exe's data section (address set at init).
    unsafe { *(va.load(Ordering::Relaxed) as *const i32) }
}

fn party() -> usize {
    // SAFETY: the global pointer to the party block, set once the game has loaded.
    unsafe { *(PARTY_VA.load(Ordering::Relaxed) as *const usize) }
}

fn in_combat() -> bool {
    let p = party();
    // SAFETY: a short inside the party block.
    p == 0 || unsafe { *((p + PARTY_COMBAT) as *const u16) } != 0
}

/// The character index of a record pointer, if it is one of the eight.
fn char_of(record: usize) -> Option<u32> {
    let p = party();
    if p == 0 || record < p {
        return None;
    }
    let off = record - p;
    (off.is_multiple_of(RECORD_SIZE) && off / RECORD_SIZE < 8).then_some((off / RECORD_SIZE) as u32)
}

/// Tab is one of the game's event keys: the translation sets the key byte (0x0F) but not the fresh-press flag, so
/// a held Tab's repeats look like presses. A Tab switches once, then not again until the key has been let go
/// (`rearm`, every pass of either screen).
fn fresh_tab() -> bool {
    if TAB.load(Ordering::Relaxed) == 0 || read_u8(&KEY_BYTE_VA) != KEY_TAB {
        return false;
    }
    ARMED.swap(0, Ordering::Relaxed) != 0
}

fn rearm() {
    if ARMED.load(Ordering::Relaxed) == 0 && !tab_down() {
        ARMED.store(1, Ordering::Relaxed);
    }
}

#[cfg(target_arch = "x86")]
fn tab_down() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    const VK_TAB: i32 = 0x09;
    // SAFETY: a plain Win32 call.
    unsafe { GetAsyncKeyState(VK_TAB) < 0 }
}

#[cfg(not(target_arch = "x86"))]
fn tab_down() -> bool {
    false
}

fn in_circle(x: i32, y: i32, (cx, cy, r): (i32, i32, i32)) -> bool {
    (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r
}

fn backpack_clicked() -> bool {
    CLICKS.load(Ordering::Relaxed) != 0
        && read_u8(&MOUSE_EVENT_VA) == EVENT_LEFT_UP
        && in_circle(read_i32(&MOUSE_X_VA), read_i32(&MOUSE_Y_VA), BACKPACK)
}

/// After a screen closed for a switch: the key and the click that asked for it are used up, so the next screen
/// doesn't act on them (escape-back would close the equipment screen on the Escape the workshop was given).
fn consume_input() {
    write_u8(&KEY_BYTE_VA, 0);
    write_u8(&MOUSE_EVENT_VA, 0);
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    type WsOpenFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type EqOpenFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u64;
    type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    type ElementFn = unsafe extern "thiscall" fn(*mut u8) -> i32;

    unsafe fn run(screen: *mut u8, s: Screen, ch: u32) -> u64 {
        push(s);
        // SAFETY: the trampolines run the original routines with the caller's `this` and argument.
        let r = unsafe {
            match s {
                Screen::Work => {
                    let f: WsOpenFn = std::mem::transmute(WS_TRAMP.load(Ordering::Relaxed));
                    f(screen, ch);
                    0
                }
                Screen::Equip => match EQUIP_SCREEN.load(Ordering::Relaxed) {
                    0 => {
                        let f: EqOpenFn = std::mem::transmute(EQ_TRAMP.load(Ordering::Relaxed));
                        f(screen, ch)
                    }
                    p => {
                        let f: extern "C" fn(usize, u32) -> u32 = std::mem::transmute(p);
                        let next = f(screen as usize, ch);
                        if next > 0 {
                            request(Screen::Work, next - 1);
                        }
                        0
                    }
                },
            }
        };
        pop();
        r
    }

    /// Runs `first`, then whatever the closing screen asked to switch to, until a screen closes on its own.
    unsafe fn chain(screen: *mut u8, first: Screen, ch: u32) -> u64 {
        let outer = DEPTH.load(Ordering::Relaxed) == 0;
        if outer {
            REQUEST.store(0, Ordering::Relaxed); // nothing left over from an earlier screen
        }
        let (mut s, mut c) = (first, ch);
        loop {
            // SAFETY: as in `run`.
            let r = unsafe { run(screen, s, c) };
            if !outer {
                // Inside another screen: the request stays pending, and the screen beneath closes for it on its
                // next pass (`pending`), up to the outermost, which switches.
                return r;
            }
            let Some((ns, nc)) = take_request() else {
                return r;
            };
            guard::call_or(ID, consume_input, || ());
            if ns == Screen::Equip && guard::call_or(ID, in_combat, || true) {
                return r;
            }
            (s, c) = (ns, nc);
        }
    }

    pub unsafe extern "thiscall" fn ws_open_detour(screen: *mut u8, ch: u32) {
        // SAFETY: same routine, same arguments.
        unsafe { chain(screen, Screen::Work, ch) };
    }

    pub unsafe extern "thiscall" fn eq_open_detour(screen: *mut u8, ch: u32) -> u64 {
        // SAFETY: as above.
        unsafe { chain(screen, Screen::Equip, ch) }
    }

    pub unsafe extern "thiscall" fn eq_update_detour(eq: *mut u8) {
        // SAFETY: the trampoline runs the original update with the same `this`.
        unsafe {
            let f: ThisFn = std::mem::transmute(EQ_UPDATE_TRAMP.load(Ordering::Relaxed));
            f(eq);
        }
        guard::call_or(
            ID,
            || {
                if top() != EQUIP {
                    return; // the other loop over this screen (0x4EE4C0), or not ours
                }
                rearm();
                if pending() {
                    // A screen opened from this one closed for a switch: close too.
                    // SAFETY: the screen object's result field.
                    unsafe { *(eq.add(EQ_RESULT) as *mut i32) = EQ_EXIT };
                    return;
                }
                // SAFETY: fields of the screen object the update just used.
                let result = unsafe { *(eq.add(EQ_RESULT) as *const i32) };
                if result != 0 || !(fresh_tab() || backpack_clicked()) {
                    return;
                }
                let rec = unsafe { *(eq.add(EQ_RECORD) as *const usize) };
                let ch = char_of(rec).unwrap_or(0);
                request(Screen::Work, ch);
                // SAFETY: as above; EXIT, as the screen's own button gives it.
                unsafe { *(eq.add(EQ_RESULT) as *mut i32) = EQ_EXIT };
            },
            || (),
        );
    }

    pub unsafe extern "thiscall" fn ws_pass_detour(ws: *mut u8) {
        // SAFETY: as above.
        unsafe {
            let f: ThisFn = std::mem::transmute(WS_PASS_TRAMP.load(Ordering::Relaxed));
            f(ws);
        }
        guard::call_or(
            ID,
            || {
                if top() != WORK {
                    return;
                }
                rearm();
                if pending() {
                    write_u8(&KEY_BYTE_VA, KEY_ESCAPE);
                    return;
                }
                if !fresh_tab() || in_combat() {
                    return;
                }
                // SAFETY: a field of the workshop object.
                let ch = unsafe { *(ws.add(WS_CHAR) as *const u32) };
                request(Screen::Equip, ch.min(7));
                // The loop closes on Escape at the end of this pass.
                write_u8(&KEY_BYTE_VA, KEY_ESCAPE);
            },
            || (),
        );
    }

    pub unsafe extern "thiscall" fn panel_detour(panel: *mut u8) -> i32 {
        // SAFETY: as above.
        let r = unsafe {
            let f: ElementFn = std::mem::transmute(PANEL_TRAMP.load(Ordering::Relaxed));
            f(panel)
        };
        if !ELEMENT_HANDS.contains(&r) {
            return r;
        }
        guard::call_or(
            ID,
            || {
                if CLICKS.load(Ordering::Relaxed) == 0 || top() != WORK || in_combat() {
                    return;
                }
                // SAFETY: the panel object's record pointer.
                let rec = unsafe { *(panel.add(PANEL_RECORD) as *const usize) };
                let Some(ch) = char_of(rec) else { return };
                request(Screen::Equip, ch);
                write_u8(&KEY_BYTE_VA, KEY_ESCAPE);
            },
            || (),
        );
        r
    }
}

#[cfg(target_arch = "x86")]
fn hook_game(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY (all): detours with the hooked functions' exact conventions; trampolines stored before the game runs.
    unsafe {
        let t = ctx.hook(
            WS_OPEN,
            &OPEN_PROLOGUE,
            detours::ws_open_detour as *const () as usize,
        )?;
        WS_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            EQ_OPEN,
            &OPEN_PROLOGUE,
            detours::eq_open_detour as *const () as usize,
        )?;
        EQ_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            EQ_UPDATE,
            &EQ_UPDATE_PROLOGUE,
            detours::eq_update_detour as *const () as usize,
        )?;
        EQ_UPDATE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            WS_PASS,
            &WS_PASS_PROLOGUE,
            detours::ws_pass_detour as *const () as usize,
        )?;
        WS_PASS_TRAMP.store(t, Ordering::Relaxed);
        if CLICKS.load(Ordering::Relaxed) != 0 {
            let t = ctx.hook(
                PANEL_ELEMENT,
                &PANEL_ELEMENT_PROLOGUE,
                detours::panel_detour as *const () as usize,
            )?;
            PANEL_TRAMP.store(t, Ordering::Relaxed);
        }
    }
    HOOKED.store(1, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_game(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let tab = ctx.bool("tab");
    let clicks = ctx.bool("clicks");
    if !tab && !clicks {
        ctx.log("all options off");
        return Ok(());
    }
    TAB.store(tab as u8, Ordering::Relaxed);
    CLICKS.store(clicks as u8, Ordering::Relaxed);
    KEY_BYTE_VA.store(ctx.va(KEY_BYTE), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    MOUSE_EVENT_VA.store(ctx.va(MOUSE_EVENT), Ordering::Relaxed);
    MOUSE_X_VA.store(ctx.va(MOUSE_X), Ordering::Relaxed);
    MOUSE_Y_VA.store(ctx.va(MOUSE_Y), Ordering::Relaxed);
    hook_game(ctx)?;
    ctx.log(&format!(
        "equipment screen <-> Inventory Workshop: Tab {}, clicks {}",
        if tab { "on" } else { "off" },
        if clicks { "on" } else { "off" }
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["tab"].as_bool(), Some(true));
        assert_eq!(t["clicks"].as_bool(), Some(true));
    }

    #[test]
    fn requests_round_trip() {
        request(Screen::Equip, 5);
        assert_eq!(take_request(), Some((Screen::Equip, 5)));
        assert_eq!(take_request(), None);
        request(Screen::Work, 0);
        assert_eq!(take_request(), Some((Screen::Work, 0)));
    }

    #[test]
    fn stack_top() {
        assert_eq!(top(), NONE);
        push(Screen::Equip);
        push(Screen::Work);
        assert_eq!(top(), WORK);
        pop();
        assert_eq!(top(), EQUIP);
        pop();
        assert_eq!(top(), NONE);
    }

    #[test]
    fn backpack_circle() {
        assert!(in_circle(745, 655, BACKPACK));
        assert!(in_circle(770, 670, BACKPACK));
        assert!(!in_circle(700, 600, BACKPACK));
    }
}
