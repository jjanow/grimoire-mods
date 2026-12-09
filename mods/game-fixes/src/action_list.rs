//! **The action icon's right-click list offered actions the icon greys** (notes: docs/re/action-icon.md). The icon
//! (0x555BA0) asks the capability gate 0x5F3EC0(character, 0x6B54E0[action id]) and greys itself when the answer
//! isn't 1; the right-click list 0x594CF0 hands the list pop-up 0x595040 a disabled-entry mask of 0 (at
//! 0x594DF8), so every entry stayed pickable: a Blind character's list offered LOOK and EQUIP, a sleeping one's
//! every action, while the icon showed them grey.
//!
//! `action_list_grey`: the pop-up's call at 0x594E0D goes through a stub that ORs into the mask every entry of
//! the mode's list (0x6B5524 by the panels' mode 0x6C4EF8, as 0x5573B0 builds the pop-up) for which the gate,
//! asked as the icon asks it, refuses. A greyed entry is drawn dim and can't be picked (the list stays open), so
//! the list and the icon always agree. Silence (game-fixes `silence_blocks_spells`) is one of the gate's
//! refusals: its gate hook greys SPELL and AUTOHEAL here too.
//!
//! **A grey icon still acted** (rig s42; user s43: grey always means no). A left click on a grey icon performs
//! the action through 0x594370, and only some handlers ask the gate themselves; EQUIP (Blind or Berserk), SPELL
//! (Lycanthrope) and Autoheal (Berserk), FIGHT and ids 2, 8, 15 don't. With `action_list_grey` on, a hook on
//! 0x594370 asks the gate for the action the panel's icon shows (0x557930), as the icon asks it, and on a refusal
//! calls the game's "can't" routine 0x58ECB0 ("<NAME> IN NO SHAPE TO "EQUIP"" exploring; nothing shown in
//! combat) instead of the handler. Every route to an action goes through 0x594370: the icon click, the
//! right-click list's pick, key-map's action keys and party-orders' presets, so a grey action is refused on
//! all of them.
//!
//! With `action_list_grey` off and `silence_blocks_spells` on, the stub greys only SPELL and AUTOHEAL for a
//! silenced party member (as built in s40); icon clicks are left to the game (and Silence's own SPELL hook).

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize};

/// 0x594CF0: `call 0x403B9D` (thunk of the list pop-up 0x595040; thiscall: screen; stack: x, y, width, the
/// strings, the disabled mask; `ret 0x14`). The character's party index is 0x594CF0's argument, [ebp+8].
const LIST_CALL: u32 = 0x0059_4E0D;
const LIST_CALL_OLD: [u8; 5] = [0xE8, 0x8B, 0xED, 0xE6, 0xFF];
const LIST_FN: u32 = 0x0040_3B9D;
const LIST_BACK: u32 = 0x0059_4E12;
/// The panels' play mode (dword; 0 exploring, 2 combat) and the per-mode action lists the pop-up is built from
/// (0x5573B0): 8 bytes per mode, a pointer to the action ids (dwords) and their count.
const PANEL_MODE: u32 = 0x006C_4EF8;
const MODE_LISTS: u32 = 0x006B_5524;
const MODES: u32 = 8;
/// The gate (thiscall: character; stack: capability; `ret 4`; 1 = can do it), called at its own address so
/// game-fixes' own gate hook (Silence) answers too.
const GATE: u32 = 0x005F_3EC0;
/// The capability the icon asks for each action id (dwords, ids 0..16), read by 0x555BA0.
const CAPS: u32 = 0x006B_54E0;
const CAPS_EXPECT: [u32; 17] = [
    0, 5, 0xE, 0x10, 0xA, 1, 1, 4, 0xF, 0x12, 0x13, 7, 0x14, 0x11, 0x16, 5, 0xC,
];

/// The perform routine 0x594370 (thiscall: screen; stack: party index; `ret 4`) and the panel's current action
/// id 0x557930 (thiscall: panel; returns the id), panel = screen + 0x178 + 4 · index.
const PERFORM: u32 = grim_runtime::addr::PERFORM;
const PERFORM_PROLOGUE: [u8; 6] = grim_runtime::addr::PERFORM_PROLOGUE;
const PANEL_ACTION: u32 = 0x0055_7930;
const SCREEN_PANELS: usize = grim_runtime::addr::SCREEN_PANELS;
/// "<name> can't …" 0x58ECB0 through its thunk (thiscall: screen; stack: action id, party index; `ret 8`).
const CANT: u32 = 0x0040_5033;

const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static GATE_VA: AtomicUsize = AtomicUsize::new(0);
static CAPS_VA: AtomicUsize = AtomicUsize::new(0);
static LIST_FN_VA: AtomicUsize = AtomicUsize::new(0);
static LIST_BACK_VA: AtomicUsize = AtomicUsize::new(0);
static PANEL_MODE_VA: AtomicUsize = AtomicUsize::new(0);
static MODE_LISTS_VA: AtomicUsize = AtomicUsize::new(0);
static PERFORM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static PANEL_ACTION_VA: AtomicUsize = AtomicUsize::new(0);
static CANT_VA: AtomicUsize = AtomicUsize::new(0);
/// Refusals logged so far (at most 32 a run).
static REFUSED_LOGGED: AtomicU32 = AtomicU32::new(0);
/// Every gate refusal (`action_list_grey`); otherwise only Silence's.
static ALL: AtomicBool = AtomicBool::new(false);
/// The last mask logged per party slot + 1 (0 = none yet), so each change is logged once.
static LAST: [AtomicUsize; PARTY_SLOTS] = [const { AtomicUsize::new(0) }; PARTY_SLOTS];
/// Lines logged so far (at most 32 a run).
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// The pop-up mask for a list of action ids: bit i for each entry (at most 32) that `refused` names.
pub fn entry_mask(ids: &[u32], refused: impl Fn(u32) -> bool) -> u32 {
    ids.iter()
        .take(32)
        .enumerate()
        .filter(|&(_, &id)| refused(id))
        .fold(0, |m, (i, _)| m | 1 << i)
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    use grim_runtime::guard;

    type GateFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;

    /// Party record `index`, or null.
    fn record(index: u32) -> *mut u8 {
        let at = GAME_VA.load(Ordering::Relaxed);
        if at == 0 || index as usize >= PARTY_SLOTS {
            return std::ptr::null_mut();
        }
        // SAFETY: the exe's game-object global; the party records start it.
        let g = unsafe { *(at as *const usize) as *mut u8 };
        if g.is_null() {
            return g;
        }
        g.wrapping_add(index as usize * CHAR_SIZE)
    }

    /// Whether the gate refuses action `id` for `ch`, asked as 0x555BA0 asks it (the low byte isn't 1).
    fn gate_refuses(ch: *mut u8, id: u32) -> bool {
        if id as usize >= CAPS_EXPECT.len() {
            return false;
        }
        // SAFETY: the exe's capability table (checked at install) and its gate, with the icon's arguments.
        unsafe {
            let cap = *(CAPS_VA.load(Ordering::Relaxed) as *const u32).add(id as usize);
            let gate: GateFn = std::mem::transmute(GATE_VA.load(Ordering::Relaxed));
            gate(ch, cap) & 0xFF != 1
        }
    }

    /// Disabled-entry mask for the right-click list of party member `index`.
    pub extern "C" fn list_mask(index: u32) -> u32 {
        guard::call_or(
            ID,
            || {
                let ch = record(index);
                if ch.is_null() {
                    return 0;
                }
                // SAFETY: the exe's mode global and its static mode table, read as 0x5573B0 reads them.
                let ids = unsafe {
                    let mode = *(PANEL_MODE_VA.load(Ordering::Relaxed) as *const u32);
                    if mode >= MODES {
                        return 0;
                    }
                    let e =
                        (MODE_LISTS_VA.load(Ordering::Relaxed) + 8 * mode as usize) as *const usize;
                    let (list, n) = (*e as *const u32, *e.add(1));
                    if list.is_null() || n > 32 {
                        return 0;
                    }
                    std::slice::from_raw_parts(list, n)
                };
                let m = if ALL.load(Ordering::Relaxed) {
                    entry_mask(ids, |id| gate_refuses(ch, id))
                } else if super::super::silence::silenced(ch).is_some() {
                    entry_mask(ids, super::super::silence::refuses_action)
                } else {
                    0
                };
                let i = index as usize;
                if LAST[i].swap(m as usize + 1, Ordering::Relaxed) != m as usize + 1
                    && m != 0
                    && LOGGED.fetch_add(1, Ordering::Relaxed) < 32
                {
                    grim_runtime::log(&format!(
                        "{ID}: party slot {i}: right-click list greys entries {m:#x} (ids {ids:?})"
                    ));
                }
                m
            },
            || 0,
        )
    }

    type PerformFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type PanelFn = unsafe extern "thiscall" fn(*mut u8) -> u32;
    type CantFn = unsafe extern "thiscall" fn(*mut u8, u32, u32);

    /// The action id party member `index`'s icon shows and whether the gate refuses it, or `None` (no panel,
    /// no record).
    fn refused_action(screen: *mut u8, index: u32) -> Option<u32> {
        let ch = record(index);
        if screen.is_null() || ch.is_null() {
            return None;
        }
        // SAFETY: the screen's panel table, as 0x594370 reads it, and the panel's own action getter.
        let id = unsafe {
            let panel = *(screen.add(SCREEN_PANELS + 4 * index as usize) as *const *mut u8);
            if panel.is_null() {
                return None;
            }
            let f: PanelFn = std::mem::transmute(PANEL_ACTION_VA.load(Ordering::Relaxed));
            f(panel)
        };
        gate_refuses(ch, id).then_some(id)
    }

    /// 0x594370: a grey action is refused with the game's "can't" line instead of performed.
    pub unsafe extern "thiscall" fn perform_detour(screen: *mut u8, index: u32) {
        let refused = guard::call_or(ID, || refused_action(screen, index), || None);
        if let Some(id) = refused {
            if REFUSED_LOGGED.fetch_add(1, Ordering::Relaxed) < 32 {
                grim_runtime::log(&format!(
                    "{ID}: party slot {index}: action {id} is grey, refused"
                ));
            }
            // SAFETY: the game's own "can't" routine with the arguments the handlers give it.
            unsafe {
                let f: CantFn = std::mem::transmute(CANT_VA.load(Ordering::Relaxed));
                f(screen, id, index);
            }
            return;
        }
        // SAFETY: the trampoline runs the next hook or the original with the same arguments.
        unsafe {
            let f: PerformFn = std::mem::transmute(PERFORM_TRAMP.load(Ordering::Relaxed));
            f(screen, index);
        }
    }

    /// Replaces `call 0x403B9D` in 0x594CF0 (ECX = screen, the five arguments pushed, [ebp+8] = party index):
    /// ORs `list_mask` into the fifth argument, then calls the pop-up with the return address the call had.
    #[unsafe(naked)]
    pub extern "C" fn list_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [ebp+8]",
            "call {m}",
            "add esp, 4",
            "pop ecx",
            "or dword ptr [esp+16], eax",
            "push dword ptr [{b}]",
            "jmp dword ptr [{f}]",
            m = sym list_mask,
            b = sym LIST_BACK_VA,
            f = sym LIST_FN_VA,
        )
    }
}

/// `all`: every gate refusal (`action_list_grey`); otherwise only Silence's (`silence_blocks_spells`).
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx, all: bool) -> Result<(), String> {
    let caps = ctx.va(CAPS);
    // SAFETY: the exe's static capability table, 17 dwords in .data.
    let found: Vec<u32> = (0..CAPS_EXPECT.len())
        .map(|i| unsafe { *(caps as *const u32).add(i) })
        .collect();
    if found != CAPS_EXPECT {
        return Err(format!(
            "action capability table at {CAPS:#x} differs: {found:x?}"
        ));
    }
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    GATE_VA.store(ctx.va(GATE), Ordering::Relaxed);
    CAPS_VA.store(caps, Ordering::Relaxed);
    LIST_FN_VA.store(ctx.va(LIST_FN), Ordering::Relaxed);
    LIST_BACK_VA.store(ctx.va(LIST_BACK), Ordering::Relaxed);
    PANEL_MODE_VA.store(ctx.va(PANEL_MODE), Ordering::Relaxed);
    MODE_LISTS_VA.store(ctx.va(MODE_LISTS), Ordering::Relaxed);
    ALL.store(all, Ordering::Relaxed);
    // SAFETY: the stub calls the pop-up as the replaced `call` did; the trampoline is not used.
    unsafe {
        ctx.hook(
            LIST_CALL,
            &LIST_CALL_OLD,
            detours::list_stub as *const () as usize,
        )?;
    }
    if all {
        PANEL_ACTION_VA.store(ctx.va(PANEL_ACTION), Ordering::Relaxed);
        CANT_VA.store(ctx.va(CANT), Ordering::Relaxed);
        // SAFETY: the detour has 0x594370's thiscall signature and cannot unwind; the trampoline is stored
        // before the game runs.
        let t = unsafe {
            ctx.hook(
                PERFORM,
                &PERFORM_PROLOGUE,
                detours::perform_detour as *const () as usize,
            )?
        };
        PERFORM_TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log(if all {
        "a grey action (icon, right-click list, action keys) is refused; the list greys what the icon greys"
    } else {
        "the action icon's right-click list greys SPELL and AUTOHEAL for the silenced"
    });
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate's refusals for a condition set, as decompiled (combat.md, "Capability gate"), by capability.
    fn refuses(cap: u32, conds: &[usize]) -> bool {
        let has = |c| conds.contains(&c);
        match cap {
            1 | 8 | 9 => [0xF, 0x15, 7, 0x14, 8, 0x16].iter().any(|&c| has(c)),
            4 => [0x15, 0x16, 7, 8, 0x18, 0x1B].iter().any(|&c| has(c)),
            7 | 10 => [0x15, 0xD, 7, 8, 0x1B, 0x16].iter().any(|&c| has(c)),
            0x12 | 0x13 => [0xF, 0xD, 0x15, 8, 7, 0x16, 0x18, 0x1B]
                .iter()
                .any(|&c| has(c)),
            0x14 => [0xF, 0xD, 0x15, 8, 7, 0x16, 0x1B].iter().any(|&c| has(c)),
            0x16 => [0xF, 8, 7, 0xD, 0x15, 0x16].iter().any(|&c| has(c)),
            _ => false,
        }
    }

    const MODE0: [u32; 7] = [4, 6, 5, 7, 11, 10, 9];
    const MODE2: [u32; 8] = [3, 11, 12, 9, 7, 13, 14, 16];

    fn mask(ids: &[u32], conds: &[usize]) -> u32 {
        entry_mask(ids, |id| refuses(CAPS_EXPECT[id as usize], conds))
    }

    #[test]
    fn silence_alone_gives_the_s40_mask() {
        // Silence refuses only capabilities 4 and 10 (game-fixes' gate hook).
        let silenced = |id: u32| matches!(CAPS_EXPECT[id as usize], 4 | 10);
        assert_eq!(entry_mask(&MODE0, silenced), 0b1001);
        assert_eq!(entry_mask(&MODE2, silenced), 1 << 4);
        assert_eq!(entry_mask(&MODE0, crate::silence::refuses_action), 0b1001);
        assert_eq!(entry_mask(&MODE2, crate::silence::refuses_action), 1 << 4);
    }

    #[test]
    fn masks_by_condition() {
        // Blind (15): Look, Assay, Pick Lock, Equip exploring; SHIELD, EQUIP, HIDE in combat.
        assert_eq!(mask(&MODE0, &[0xF]), 0b110_0110);
        assert_eq!(mask(&MODE2, &[0xF]), 0b0100_1100);
        // Berserk (13): Autoheal, Use, Pick Lock, Equip.
        assert_eq!(mask(&MODE0, &[0xD]), 0b111_0001);
        // Lycanthrope (24): Spell, Pick Lock, Equip.
        assert_eq!(mask(&MODE0, &[0x18]), 0b110_1000);
        // Sound: nothing.
        assert_eq!(mask(&MODE0, &[]), 0);
        assert_eq!(mask(&[], &[0xF]), 0);
    }

    #[test]
    fn list_call_reaches_the_popup_thunk() {
        let o = LIST_CALL_OLD;
        let rel = i32::from_le_bytes([o[1], o[2], o[3], o[4]]);
        assert_eq!((LIST_CALL as i64 + 5 + rel as i64) as u32, LIST_FN);
        assert_eq!(LIST_BACK, LIST_CALL + 5);
    }

    #[test]
    fn caps_table_fits_before_the_mode_lists() {
        assert_eq!(CAPS + 4 * CAPS_EXPECT.len() as u32, MODE_LISTS);
    }
}
