//! The attack roll and where a blow lands (notes: docs/re/combat.md, "Attack" steps 4 and 9).
//!
//! **Weapon to-hit counted twice** (`weapon_to_hit_once`). The attack 0x5CF0F0 builds the to-hit score from the
//! attacker's Agility, the to-hit bonus 0x5F07B0 (clamp(0, 40, +0x3C + +0x3D + +0x3E + +0x3F)), the skill, ... and
//! then adds the weapon definition's +0x27 itself (at 0x5CFC40). +0x3F already is the sum of +0x27 over every
//! equipped item (0x5F3B40, slots 0..10, the hands included), so an equipped weapon's bonus counted twice, once
//! past the cap of 40. Monsters too: 0x5F3B40 also runs when a monster is made (call at 0x54A248), and on the
//! rig a flower's +0x3F was its weapon's 25. The fix drops the direct add when the attack's item is one of the
//! attacker's own equipment slots (attacker +0x2DD + 12 * slot, slots 0..10): the weapon then counts once,
//! through the capped bonus. Natural attacks (+0x2D1) and item-bar items are not in +0x3F and keep the direct
//! add.
//!
//! **Hit locations** (`hit_locations`). 0x5F3280 (thiscall on the target; Agility, skill) picks the slot struck from
//! chances the race row copied into the target's slot headers (+0x2D9 + 12 * slot, slots 1..4 only): for most
//! races the Lower armour almost always, Head, Arms and Feet never, and the name shown (+0x2DA + 12 * slot,
//! `@HITLOCS`) is the race's ("Chest" for the Lower armour). The fix, for a party member struck: slot by a fixed
//! spread, Upper 30 %, Lower 30 %, Arms 15 %, Feet 15 %, Head 10 % (the game's own rand), and the name read at
//! 0x5D1BAA is that slot's (`@HITLOCS` Head, Arm, Upper Body, Lower Body, Foot). The armour piece of that slot
//! (+0x2DD + 12 * slot) protects and wears as before. Monsters keep their own body parts and chances.
//!
//! **Developer log** (`hit_log`, not in the defaults; works with `hit_locations` on or off): every blow that
//! reaches the hit location on a party member (name, Sleep value, the game's slot, the slot used) and every
//! damage line's location name (the read at 0x5D1BAA comes right before the line is shown), and every
//! message line shown in combat (0x6118B0, the raw text with its `[..]` fields), at most `HIT_LOG_MAX` lines a
//! run.

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once each fix is in (the `info` mod describes the fixed game then).
pub static TO_HIT_ONCE_ON: AtomicBool = AtomicBool::new(false);
pub static HIT_LOCATIONS_ON: AtomicBool = AtomicBool::new(false);
static HIT_LOG: AtomicBool = AtomicBool::new(false);
#[cfg(target_arch = "x86")]
static HIT_LOGGED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(target_arch = "x86")]
const HIT_LOG_MAX: u32 = 1500;
/// The message box's show-a-line routine (thiscall: message object; stack: text, four values; `ret 0x14`):
/// `push ebp; mov ebp, esp; push ecx; push esi`.
#[cfg(target_arch = "x86")]
const MSG_SHOW: u32 = 0x0061_18B0;
#[cfg(target_arch = "x86")]
const MSG_SHOW_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x51, 0x56];
#[cfg(target_arch = "x86")]
static MSG_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// 0x5CF0F0: `movsx edx, word [eax+0x27]; add edx, [ebp-0xc4]` (weapon def +0x27 into the to-hit score).
#[cfg(target_arch = "x86")]
const TO_HIT_ADD: u32 = 0x005C_FC40;
#[cfg(target_arch = "x86")]
const TO_HIT_ADD_OLD: [u8; 10] = [0x0F, 0xBF, 0x50, 0x27, 0x03, 0x95, 0x3C, 0xFF, 0xFF, 0xFF];
#[cfg(target_arch = "x86")]
const TO_HIT_BACK: u32 = 0x005C_FC4A;

/// 0x5CF0F0: `call 0x40905C` (thunk of 0x5F3280, the hit location; ECX = target, Agility and skill pushed).
#[cfg(target_arch = "x86")]
const HITLOC_CALL: u32 = 0x005D_11D4;
#[cfg(target_arch = "x86")]
const HITLOC_CALL_OLD: [u8; 5] = [0xE8, 0x83, 0x7E, 0xE3, 0xFF];
#[cfg(target_arch = "x86")]
const HITLOC_FN: u32 = 0x0040_905C;
#[cfg(target_arch = "x86")]
const HITLOC_BACK: u32 = 0x005D_11D9;

/// 0x5CF0F0: `movzx ecx, byte [eax+edx+0x2da]` (EAX = target, EDX = slot * 12): the hit location's name.
#[cfg(target_arch = "x86")]
const HITNAME_READ: u32 = 0x005D_1BAA;
#[cfg(target_arch = "x86")]
const HITNAME_READ_OLD: [u8; 8] = [0x0F, 0xB6, 0x8C, 0x10, 0xDA, 0x02, 0x00, 0x00];
#[cfg(target_arch = "x86")]
const HITNAME_BACK: u32 = 0x005D_1BB2;

/// The C runtime's `rand()` (0..0x7FFF), as the game's own dice 0x496450 call it.
#[cfg(target_arch = "x86")]
const CRT_RAND: u32 = 0x0062_C42A;

/// Character record: flags (+0x18; bit 1 = party member) and the equipment slots (item record of slot s at
/// +0x2DD + 12 * s, s = 0..10).
const FLAGS: usize = 0x18;
const SLOTS: usize = 0x2DD;
const SLOT_SIZE: usize = 12;
const SLOT_COUNT: usize = 11;

/// Equipment slots (`@EQUIP`): 1 Head, 2 Arms, 3 Upper, 4 Lower, 5 Feet.
const HEAD: u32 = 1;
const ARMS: u32 = 2;
const UPPER: u32 = 3;
const LOWER: u32 = 4;
const FEET: u32 = 5;

/// The slot struck for a roll `r` in 0..100: Upper 30, Lower 30, Arms 15, Feet 15, Head 10.
pub fn slot_for_roll(r: u32) -> u32 {
    match r {
        0..30 => UPPER,
        30..60 => LOWER,
        60..75 => ARMS,
        75..90 => FEET,
        _ => HEAD,
    }
}

/// `@HITLOCS` entry naming slot `s` (1-based ids as the slot headers hold them): Head 20, Arm 1, Upper Body 48,
/// Lower Body 26, Foot 16.
pub fn slot_name(s: u32) -> Option<u32> {
    Some(match s {
        HEAD => 20,
        ARMS => 1,
        UPPER => 48,
        LOWER => 26,
        FEET => 16,
        _ => return None,
    })
}

/// Whether the item record at `rec` is one of the equipment slots of the record at `who` (summed into +0x3F).
pub fn in_own_slots(who: usize, rec: usize) -> bool {
    let first = who + SLOTS;
    rec >= first && rec < first + SLOT_COUNT * SLOT_SIZE && (rec - first).is_multiple_of(SLOT_SIZE)
}

#[cfg(target_arch = "x86")]
static RAND_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static HITLOC_FN_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static HITLOC_BACK_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static HITNAME_BACK_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static TO_HIT_BACK_VA: AtomicUsize = AtomicUsize::new(0);

/// A party member's record (flags +0x18 bit 1).
#[cfg(target_arch = "x86")]
fn party_member(rec: usize) -> bool {
    // SAFETY: `rec` is a live character record the game passes to its own attack code.
    rec != 0 && unsafe { ((rec + FLAGS) as *const u32).read_unaligned() } & 2 != 0
}

/// The record's name (+4, 16 bytes, NUL-padded).
#[cfg(target_arch = "x86")]
fn name_of(rec: usize) -> String {
    // SAFETY: a live character record.
    let b = unsafe { std::slice::from_raw_parts((rec + 4) as *const u8, 16) };
    let n = b.iter().position(|&c| c == 0).unwrap_or(16);
    String::from_utf8_lossy(&b[..n]).into_owned()
}

/// Condition 8 (Sleep) of a record (+0x40 + 11 * 8, a word).
#[cfg(target_arch = "x86")]
fn sleep_of(rec: usize) -> i16 {
    // SAFETY: a live character record.
    unsafe { ((rec + 0x40 + 11 * 8) as *const i16).read_unaligned() }
}

#[cfg(target_arch = "x86")]
fn hit_log(what: impl FnOnce() -> String) {
    if HIT_LOG.load(Ordering::Relaxed) && HIT_LOGGED.fetch_add(1, Ordering::Relaxed) < HIT_LOG_MAX {
        grim_runtime::log(&format!("{}: hit_log {}", super::ID, what()));
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// After the game's own hit location `slot` on `target`: the slot to use.
    pub extern "C" fn hit_slot(target: usize, slot: u32) -> u32 {
        if !party_member(target) {
            return slot;
        }
        let used = if HIT_LOCATIONS_ON.load(Ordering::Relaxed) {
            // SAFETY: the C runtime's rand, cdecl, no arguments.
            let rand: extern "C" fn() -> i32 =
                unsafe { std::mem::transmute(RAND_VA.load(Ordering::Relaxed)) };
            slot_for_roll(rand() as u32 % 100)
        } else {
            slot
        };
        hit_log(|| {
            format!(
                "blow on {} (Sleep {}): game slot {slot}, used {used}",
                name_of(target),
                sleep_of(target)
            )
        });
        used
    }

    /// The `@HITLOCS` id shown for slot `off / 12` of `target`.
    pub extern "C" fn hit_name(target: usize, off: usize) -> u32 {
        let party = party_member(target);
        let slot = (off / SLOT_SIZE) as u32;
        let n = match slot_name(slot) {
            Some(n) if party && HIT_LOCATIONS_ON.load(Ordering::Relaxed) => n,
            // SAFETY: the byte the replaced instruction read.
            _ => u32::from(unsafe { *((target + off + 0x2DA) as *const u8) }),
        };
        if party {
            hit_log(|| {
                format!(
                    "damage line for {} (Sleep {}): slot {slot}, HITLOCS {n}",
                    name_of(target),
                    sleep_of(target)
                )
            });
        }
        n
    }

    type MsgFn = unsafe extern "thiscall" fn(*mut u8, *const u8, u32, u32, u32, u32) -> u32;

    /// Message line shown: logged in combat (play mode 2), then the game's routine.
    pub extern "thiscall" fn msg_show(
        o: *mut u8,
        text: *const u8,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
    ) -> u32 {
        let g = crate::game();
        // SAFETY: the game object's play mode word, and the text the game is about to show (a C string).
        if !g.is_null() && unsafe { *(g.add(0x4C10) as *const i16) } == 2 && !text.is_null() {
            let t = unsafe { std::ffi::CStr::from_ptr(text as *const std::ffi::c_char) };
            hit_log(|| format!("message {:?} ({a}, {b}, {c}, {d})", t.to_string_lossy()));
        }
        let f = MSG_TRAMP.load(Ordering::Relaxed);
        // SAFETY: the trampoline of 0x6118B0, called with the game's own arguments.
        unsafe { std::mem::transmute::<usize, MsgFn>(f)(o, text, a, b, c, d) }
    }

    /// Whether the weapon's +0x27 is added to the to-hit score directly (not already in the attacker's +0x3F).
    pub extern "C" fn add_weapon_to_hit(attacker: usize, rec: usize) -> u32 {
        u32::from(!in_own_slots(attacker, rec))
    }

    /// Replaces `call 0x40905C`: ECX = target, [esp] = Agility, [esp+4] = skill. Calls it, then `hit_slot`;
    /// leaves ESP as the callee (`ret 8`) would.
    #[unsafe(naked)]
    pub extern "C" fn hitloc_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp+8]",
            "push dword ptr [esp+8]",
            "call dword ptr [{f}]",
            "pop ecx",
            "push eax",
            "push ecx",
            "call {h}",
            "add esp, 16",
            "jmp dword ptr [{b}]",
            f = sym HITLOC_FN_VA,
            h = sym hit_slot,
            b = sym HITLOC_BACK_VA,
        )
    }

    /// Replaces `movzx ecx, byte [eax+edx+0x2da]`.
    #[unsafe(naked)]
    pub extern "C" fn hitname_stub() {
        core::arch::naked_asm!(
            "push eax",
            "push edx",
            "push edx",
            "push eax",
            "call {h}",
            "add esp, 8",
            "mov ecx, eax",
            "pop edx",
            "pop eax",
            "jmp dword ptr [{b}]",
            h = sym hit_name,
            b = sym HITNAME_BACK_VA,
        )
    }

    /// Replaces `movsx edx, word [eax+0x27]; add edx, [ebp-0xc4]` (EAX = weapon definition, [ebp+8] = attacker,
    /// [ebp-0x74] = the attack's item record, [ebp-0xc4] = the to-hit score so far).
    #[unsafe(naked)]
    pub extern "C" fn to_hit_stub() {
        core::arch::naked_asm!(
            "push eax",
            "push dword ptr [ebp-0x74]",
            "push dword ptr [ebp+8]",
            "call {h}",
            "add esp, 8",
            "test eax, eax",
            "pop eax",
            "movsx edx, word ptr [eax+0x27]",
            "jnz 2f",
            "xor edx, edx",
            "2:",
            "add edx, dword ptr [ebp-0xc4]",
            "jmp dword ptr [{b}]",
            h = sym add_weapon_to_hit,
            b = sym TO_HIT_BACK_VA,
        )
    }
}

#[cfg(target_arch = "x86")]
fn hook_to_hit(ctx: &mut ModCtx) -> Result<(), String> {
    TO_HIT_BACK_VA.store(ctx.va(TO_HIT_BACK), Ordering::Relaxed);
    // SAFETY: the stub does what the two replaced instructions did (but for the weapon's +0x27 when it is in
    // +0x3F already) and returns right after them; the trampoline is not used.
    unsafe {
        ctx.hook(
            TO_HIT_ADD,
            &TO_HIT_ADD_OLD,
            detours::to_hit_stub as *const () as usize,
        )?
    };
    Ok(())
}

#[cfg(target_arch = "x86")]
fn hook_hit_locations(ctx: &mut ModCtx) -> Result<(), String> {
    RAND_VA.store(ctx.va(CRT_RAND), Ordering::Relaxed);
    HITLOC_FN_VA.store(ctx.va(HITLOC_FN), Ordering::Relaxed);
    HITLOC_BACK_VA.store(ctx.va(HITLOC_BACK), Ordering::Relaxed);
    HITNAME_BACK_VA.store(ctx.va(HITNAME_BACK), Ordering::Relaxed);
    // SAFETY: both stubs do what the replaced instruction did (the call with the same registers and stack, the
    // byte read), adjust the result and return right after it; the trampolines are not used.
    unsafe {
        ctx.hook(
            HITLOC_CALL,
            &HITLOC_CALL_OLD,
            detours::hitloc_stub as *const () as usize,
        )?;
        ctx.hook(
            HITNAME_READ,
            &HITNAME_READ_OLD,
            detours::hitname_stub as *const () as usize,
        )?;
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_to_hit(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
fn hook_hit_locations(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

/// Installs the fixes whose option is on (each defaults to true).
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("weapon_to_hit_once") {
        hook_to_hit(ctx)?;
        TO_HIT_ONCE_ON.store(true, Ordering::Relaxed);
        ctx.log("an equipped weapon's to-hit bonus counts once, in the capped to-hit bonus");
    }
    let (on, log) = (ctx.bool("hit_locations"), ctx.bool("hit_log"));
    if on || log {
        hook_hit_locations(ctx)?;
    }
    if on {
        HIT_LOCATIONS_ON.store(true, Ordering::Relaxed);
        ctx.log("blows on party members land Upper 30%, Lower 30%, Arms 15%, Feet 15%, Head 10%, named by slot");
    }
    if log {
        #[cfg(target_arch = "x86")]
        {
            // SAFETY: the detour has 0x6118B0's convention (thiscall, five stack arguments, `ret 0x14`) and
            // calls the trampoline, stored before the game runs.
            let t = unsafe {
                ctx.hook(
                    MSG_SHOW,
                    &MSG_SHOW_PROLOGUE,
                    detours::msg_show as *const () as usize,
                )?
            };
            MSG_TRAMP.store(t, Ordering::Relaxed);
            super::GAME_PTR_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
        }
        HIT_LOG.store(true, Ordering::Relaxed);
        ctx.log("hit_log: logging blows on party members (developer key)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread() {
        let mut n = [0u32; 6];
        for r in 0..100 {
            n[slot_for_roll(r) as usize] += 1;
        }
        assert_eq!(n, [0, 10, 15, 30, 30, 15]);
        for s in HEAD..=FEET {
            assert!(slot_name(s).is_some());
        }
        assert_eq!(slot_name(0), None);
    }

    #[test]
    fn own_slots() {
        let who = 0x1000;
        assert!(in_own_slots(who, who + 0x2DD + 6 * 12));
        assert!(in_own_slots(who, who + 0x2DD + 10 * 12));
        assert!(!in_own_slots(who, who + 0x2D1)); // natural attack
        assert!(!in_own_slots(who, who + 0x2DD + 11 * 12));
        assert!(!in_own_slots(who, 0x6000_0000)); // item bar
    }
}
