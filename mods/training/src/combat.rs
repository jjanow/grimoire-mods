//! Skill training events in combat (item 2.77, combat lane): parries (Deflection, Shield, Iajitsu's try), dodges
//! and saved retreats (Evasion), thrown or shot kills (Accuracy), fist bonuses (Ninjitsu, Iron Hands). Each event
//! calls `crate::rules::learn` with its `R_*` reason; the rules and settings live in rules.rs. Sites and the
//! attack routine's frame: docs/re/combat.md, "Training events (2.77)".
//!
//! All sites are in the attack 0x5CF0F0 (frame: attacker A = [ebp+8], target T = [ebp-0x3C], mode [ebp-0x19C]
//! 0-based, 4 THROW, 5 SHOOT) except the retreat roll, which is in 0x5C4AA0. Each is a `call` whose target the
//! stub reaches itself, so registers and flags the game uses afterwards are those of the game's own call:
//! - dodge: the miss sound `call 0x402FEA` at 0x5D0D31 (cdecl), first thing of the miss block; the block is
//!   also reached by the needs-a-magic-weapon miss, so the event wants defence [ebp-0xD0] > attack roll
//!   [ebp-0xCC] and a real defence roll (the two rolls [ebp-0xDC], [ebp-0xE0] are 0 when T can't dodge and the
//!   flat 10 is used).
//! - deflected: the parry sound `call 0x402FEA` at 0x5D1490 (cdecl), first thing of the Deflected block.
//! - fist bonus: the Ninjitsu and Iron Hands `call 0x404B88` (0x569D50, thiscall, `ret 0xC`) at 0x5D1920 and
//!   0x5D1952 in the Hand-to-Hand branch; the stub makes the call and looks at the extra damage it returned.
//! - ranged kill: the Slayed Monster `call 0x4073BA` (learn, thiscall, `ret 8`) at 0x5D1FEB.
//! - retreat save: the Evasion roll `call 0x403CD8` (0x5F1260, thiscall, `ret 0xC`) at 0x5C4B0A.
//!
//! Developer log (`combat_log = true`, not in the defaults): each event (who, skill, counter and base before and
//! after the learn call), at most `LOG_MAX` lines a run.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::ModCtx;

/// Installs the event hooks whose settings are on.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    imp::install(ctx)
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}

// ---- sites (build 4388404, preferred base 0x400000) ----

/// 0x5C4AA0: `call 0x403CD8` (0x5F1260(7, attacker's Agility, target +0x3B1): the retreater's Evasion roll).
const RETREAT_ROLL: u32 = 0x005C_4B0A;
const RETREAT_ROLL_OLD: [u8; 5] = [0xE8, 0xC9, 0xF1, 0xE3, 0xFF];
const ATTR_CHECK: u32 = 0x0040_3CD8;
/// Return address of the target picker 0x5D2590's call of 0x5C4AA0 (at 0x5D2654).
const PICKER_TEST_RET: u32 = 0x005D_2659;
/// Return address of the attack's call of the target picker (at 0x5CF85E).
const ATTACK_PICK_RET: u32 = 0x005C_F863;

/// 0x5CF0F0, the miss block: `call 0x402FEA` (sound, cdecl, two arguments).
const DODGE_SOUND: u32 = 0x005D_0D31;
const DODGE_SOUND_OLD: [u8; 5] = [0xE8, 0xB4, 0x22, 0xE3, 0xFF];
/// 0x5CF0F0, the Deflected block: `push 1; push 8; call 0x402FEA` (the call at 0x5D1490).
const DEFLECT_SOUND: u32 = 0x005D_1490;
const DEFLECT_SOUND_OLD: [u8; 5] = [0xE8, 0x55, 0x1B, 0xE3, 0xFF];
const SOUND: u32 = 0x0040_2FEA;

/// 0x5CF0F0, Hand-to-Hand: `call 0x404B88` (0x569D50(Ninjitsu, 4N, S)).
const NINJITSU_BONUS: u32 = 0x005D_1920;
const NINJITSU_BONUS_OLD: [u8; 5] = [0xE8, 0x63, 0x32, 0xE3, 0xFF];
/// 0x5CF0F0, Hand-to-Hand: `call 0x404B88` (0x569D50(Iron Hands, 8N, S)).
const IRON_HANDS_BONUS: u32 = 0x005D_1952;
const IRON_HANDS_BONUS_OLD: [u8; 5] = [0xE8, 0x31, 0x32, 0xE3, 0xFF];
const BONUS_DICE: u32 = 0x0040_4B88;

/// 0x5CF0F0, the kill: `call 0x4073BA` (learn(weapon skill, Slayed Monster 12)).
const KILL_LEARN: u32 = 0x005D_1FEB;
const KILL_LEARN_OLD: [u8; 5] = [0xE8, 0xCA, 0x53, 0xE3, 0xFF];
const LEARN_THUNK: u32 = 0x0040_73BA;

/// Capability test 0x5F3EC0 (thiscall on the combatant, one argument, `ret 4`; byte).
const CAPABLE: u32 = 0x0040_20B3;
/// Skill value 0x5F0020 (thiscall on the character; skill, 0; `ret 8`).
const SKILL: u32 = 0x0040_8396;

/// Attack modes (0-based, `@ATKTYPE`).
const THROW: i32 = 4;
const SHOOT: i32 = 5;

/// Lines of the developer log a run.
const LOG_MAX: u32 = 400;

/// What happened, for the log and the counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Event {
    ParryTry = 0,
    Deflected,
    ShieldParry,
    Dodged,
    RetreatSave,
    RangedKill,
    NinjitsuBonus,
    IronHandsBonus,
}

impl Event {
    #[cfg(test)]
    pub const ALL: [Event; 8] = [
        Event::ParryTry,
        Event::Deflected,
        Event::ShieldParry,
        Event::Dodged,
        Event::RetreatSave,
        Event::RangedKill,
        Event::NinjitsuBonus,
        Event::IronHandsBonus,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Event::ParryTry => "parried (Iajitsu try)",
            Event::Deflected => "deflected (Deflection)",
            Event::ShieldParry => "deflected (Shield)",
            Event::Dodged => "dodged (Evasion)",
            Event::RetreatSave => "retreat saved (Evasion)",
            Event::RangedKill => "ranged kill (Accuracy)",
            Event::NinjitsuBonus => "fist bonus (Ninjitsu)",
            Event::IronHandsBonus => "fist bonus (Iron Hands)",
        }
    }
}

/// A dodge for training: the defence beat the attack roll and came from a real roll (T could dodge).
pub fn is_dodge(defence: i32, attack: i32, roll_a: i32, roll_b: i32) -> bool {
    defence > attack && (roll_a != 0 || roll_b != 0)
}

/// T took the blow as another's SHIELD guard ("DEFENDS", 0x5CFAB8): the attacker aimed at someone else (A +0x39D,
/// written at 0x5CF8B0 before the guard steps in) and the guard this attack looked up ([ebp-0x44], the frame's
/// fill 0xCCCCCCCC when it looked up none) is T (rig s81).
pub fn took_blow(aimed_id: u32, t_id: u32, guard: usize, t: usize) -> bool {
    aimed_id != t_id && guard == t
}

/// A thrown or shot attack.
pub fn is_ranged(mode: i32) -> bool {
    mode == THROW || mode == SHOOT
}

#[cfg(target_arch = "x86")]
mod imp {
    use super::*;
    use crate::rules::{
        self, ACCURACY, DEFLECTION, EVASION, IAJITSU, IRON_HANDS, NINJITSU, SHIELD,
    };
    use grim_runtime::guard;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    const ID: &str = crate::ID;

    static ATTR_CHECK_VA: AtomicUsize = AtomicUsize::new(0);
    static SOUND_VA: AtomicUsize = AtomicUsize::new(0);
    static BONUS_VA: AtomicUsize = AtomicUsize::new(0);
    static LEARN_THUNK_VA: AtomicUsize = AtomicUsize::new(0);
    static CAPABLE_VA: AtomicUsize = AtomicUsize::new(0);
    static SKILL_VA: AtomicUsize = AtomicUsize::new(0);
    static PICKER_TEST_RET_VA: AtomicUsize = AtomicUsize::new(0);
    static ATTACK_PICK_RET_VA: AtomicUsize = AtomicUsize::new(0);

    static IAJITSU_ON: AtomicBool = AtomicBool::new(false);
    static DEFLECTION_ON: AtomicBool = AtomicBool::new(false);
    static SHIELD_ON: AtomicBool = AtomicBool::new(false);
    static LOG_ON: AtomicBool = AtomicBool::new(false);
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    static COUNTS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

    // ---- game reads and calls ----

    fn rd(at: usize) -> u32 {
        // SAFETY: callers pass live frame slots or fields of records the attack is working on.
        unsafe { std::ptr::read_unaligned(at as *const u32) }
    }

    fn rd8(at: usize) -> u8 {
        // SAFETY: as rd.
        unsafe { std::ptr::read_unaligned(at as *const u8) }
    }

    /// A party member (+0x18 bit 1).
    fn party(ch: usize) -> bool {
        ch != 0 && rd(ch + 0x18) & 2 != 0
    }

    fn capable(ch: usize, what: i32) -> bool {
        // SAFETY: 0x5F3EC0 is thiscall (ECX combatant; one argument; `ret 4`), as game-fixes shield_guard calls it.
        unsafe {
            let f: unsafe extern "thiscall" fn(usize, i32) -> u8 =
                std::mem::transmute(CAPABLE_VA.load(Ordering::Relaxed));
            f(ch, what) != 0
        }
    }

    fn skill(ch: usize, sk: u8) -> i32 {
        // SAFETY: 0x5F0020 is thiscall (ECX character; skill, 0; `ret 8`), as the attack calls it.
        unsafe {
            let f: unsafe extern "thiscall" fn(usize, i32, i32) -> i32 =
                std::mem::transmute(SKILL_VA.load(Ordering::Relaxed));
            f(ch, i32::from(sk), 0)
        }
    }

    fn name(ch: usize) -> String {
        let b: Vec<u8> = (0..20)
            .map(|i| rd8(ch + 4 + i))
            .take_while(|&c| c != 0)
            .collect();
        String::from_utf8_lossy(&b).into_owned()
    }

    /// Skill `sk`'s base and training counter (+0x209 + 4·sk; counter in bits 2..6 of +0x20C + 4·sk).
    fn state(ch: usize, sk: u8) -> (u8, u8) {
        let at = ch + 0x209 + 4 * usize::from(sk);
        (rd8(at), (rd8(at + 3) >> 2) & 0x1F)
    }

    /// A developer-log line about a site reached (no event), within the same cap.
    fn trace(msg: impl FnOnce() -> String) {
        if LOG_ON.load(Ordering::Relaxed) && LOGGED.fetch_add(1, Ordering::Relaxed) < LOG_MAX {
            grim_runtime::log(&format!("{ID}: trace: {}", msg()));
        }
    }

    /// The event: counted, logged (developer key), then the learn call.
    fn event(ev: Event, ch: usize, sk: u8, reason: u8) {
        let n = COUNTS[ev as usize].fetch_add(1, Ordering::Relaxed) + 1;
        let log =
            LOG_ON.load(Ordering::Relaxed) && LOGGED.fetch_add(1, Ordering::Relaxed) < LOG_MAX;
        let before = state(ch, sk);
        // SAFETY: `ch` is the live record of the party member the attack is working on (game thread).
        unsafe { rules::learn(ch, sk, reason) };
        if log {
            let after = state(ch, sk);
            grim_runtime::log(&format!(
                "{ID}: {} #{n}: {} skill {sk} reason {reason}: base {} -> {}, counter {} -> {}",
                ev.name(),
                name(ch),
                before.0,
                after.0,
                before.1,
                after.1
            ));
        }
    }

    // ---- the stubs' Rust halves (cdecl) ----

    /// The retreat roll returned `res` (non-zero: the retreater passed, not a target). Only the roll of the
    /// attack's own target, in the target picker the attack calls (the one that decides the blow).
    extern "C" fn on_retreat_roll(frame: usize, res: u32) {
        guard::call_or(
            ID,
            || {
                trace(|| {
                    format!(
                        "retreat roll {res:#x}: {} ret {:#x}",
                        name(rd(frame + 0xC) as usize),
                        rd(frame + 4)
                    )
                });
                if res & 0xFF == 0
                    || rd(frame + 4) as usize != PICKER_TEST_RET_VA.load(Ordering::Relaxed)
                {
                    return;
                }
                let picker = rd(frame) as usize;
                if rd(picker + 4) as usize != ATTACK_PICK_RET_VA.load(Ordering::Relaxed) {
                    return;
                }
                let attack = rd(picker) as usize;
                let (a, t) = (rd(frame + 8) as usize, rd(frame + 0xC) as usize);
                if t != 0 && t == rd(attack - 0x3C) as usize && party(t) && !party(a) {
                    event(Event::RetreatSave, t, EVASION, rules::R_RETREAT_SAVE);
                }
            },
            || (),
        )
    }

    extern "C" fn on_dodge(frame: usize) {
        guard::call_or(
            ID,
            || {
                let (a, t) = (rd(frame + 8) as usize, rd(frame - 0x3C) as usize);
                let def = rd(frame - 0xD0) as i32;
                let roll = rd(frame - 0xCC) as i32;
                if is_dodge(def, roll, rd(frame - 0xDC) as i32, rd(frame - 0xE0) as i32)
                    && party(t)
                    && !party(a)
                {
                    event(Event::Dodged, t, EVASION, rules::R_DODGED);
                }
            },
            || (),
        )
    }

    extern "C" fn on_deflected(frame: usize) {
        guard::call_or(
            ID,
            || {
                let (a, t) = (rd(frame + 8) as usize, rd(frame - 0x3C) as usize);
                trace(|| {
                    format!(
                        "deflected: {} -> {} (A tgt {}, T id {}, T guard {}, T tgt {}, ebp-0x44 {:#x})",
                        name(a),
                        name(t),
                        rd(a + 0x39D),
                        rd(t),
                        rd(t + 0x3BD),
                        rd(t + 0x39D),
                        rd(frame - 0x44)
                    )
                });
                if party(a) && !party(t) {
                    if IAJITSU_ON.load(Ordering::Relaxed) && skill(a, IAJITSU) > 0 {
                        event(Event::ParryTry, a, IAJITSU, rules::R_PARRY_TRY);
                    }
                    return;
                }
                if !party(t) || party(a) {
                    return;
                }
                // Deflection is in the pool when T can act (capability 0x10, as at 0x5D11FA).
                if DEFLECTION_ON.load(Ordering::Relaxed)
                    && capable(t, 0x10)
                    && skill(t, DEFLECTION) > 0
                {
                    event(Event::Deflected, t, DEFLECTION, rules::R_DEFLECTED);
                }
                if SHIELD_ON.load(Ordering::Relaxed) && skill(t, SHIELD) > 0 {
                    let id = rd(t);
                    // Self-guard (step 3): T's guard is T, pointing back at T, and T could (capability 0x14).
                    let self_guard = rd(t + 0x3BD) == id && rd(t + 0x39D) == id && capable(t, 0x14);
                    if self_guard || took_blow(rd(a + 0x39D), id, rd(frame - 0x44) as usize, t) {
                        event(Event::ShieldParry, t, SHIELD, rules::R_DEFLECTED);
                    }
                }
            },
            || (),
        )
    }

    extern "C" fn on_fist(frame: usize, sk: u32, added: i32) {
        guard::call_or(
            ID,
            || {
                let a = rd(frame + 8) as usize;
                if added > 0 && party(a) {
                    let ev = if sk == u32::from(NINJITSU) {
                        Event::NinjitsuBonus
                    } else {
                        Event::IronHandsBonus
                    };
                    event(ev, a, sk as u8, rules::R_FIST_BONUS);
                }
            },
            || (),
        )
    }

    extern "C" fn on_kill(frame: usize) {
        guard::call_or(
            ID,
            || {
                let (a, t) = (rd(frame + 8) as usize, rd(frame - 0x3C) as usize);
                if is_ranged(rd(frame - 0x19C) as i32) && party(a) && !party(t) {
                    event(Event::RangedKill, a, ACCURACY, rules::R_RANGED_KILL);
                }
            },
            || (),
        )
    }

    // ---- stubs ----

    /// Replaces the retreat roll's `call` (ECX = the retreater, three arguments): the game's roll, then the check.
    #[unsafe(naked)]
    extern "C" fn retreat_stub() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 12]",
            "push dword ptr [esp + 12]",
            "push dword ptr [esp + 12]",
            "call dword ptr [{roll}]",
            "push eax",
            "push eax",
            "push ebp",
            "call {f}",
            "add esp, 8",
            "pop eax",
            "ret 12",
            roll = sym ATTR_CHECK_VA,
            f = sym on_retreat_roll,
        )
    }

    /// Replaces a sound `call` (cdecl, arguments on the stack): the check with every register kept, then the
    /// sound as a tail call (it returns to the game's site, which pops the arguments).
    macro_rules! sound_stub {
        ($name:ident, $f:ident) => {
            #[unsafe(naked)]
            extern "C" fn $name() {
                core::arch::naked_asm!(
                    "pushfd",
                    "pushad",
                    "push ebp",
                    "call {f}",
                    "add esp, 4",
                    "popad",
                    "popfd",
                    "jmp dword ptr [{s}]",
                    f = sym $f,
                    s = sym SOUND_VA,
                )
            }
        };
    }
    sound_stub!(dodge_stub, on_dodge);
    sound_stub!(deflect_stub, on_deflected);

    /// Replaces a bonus-dice `call` (thiscall: ECX scratch object; chance, tries, sides; `ret 0xC`): the game's
    /// dice, then the check with the damage they added; EAX as the game's call left it.
    macro_rules! fist_stub {
        ($name:ident, $sk:expr) => {
            #[unsafe(naked)]
            extern "C" fn $name() {
                core::arch::naked_asm!(
                    "push dword ptr [esp + 12]",
                    "push dword ptr [esp + 12]",
                    "push dword ptr [esp + 12]",
                    "call dword ptr [{d}]",
                    "push eax",
                    "push eax",
                    "push {sk}",
                    "push ebp",
                    "call {f}",
                    "add esp, 12",
                    "pop eax",
                    "ret 12",
                    d = sym BONUS_VA,
                    sk = const $sk,
                    f = sym on_fist,
                )
            }
        };
    }
    fist_stub!(ninjitsu_stub, NINJITSU as u32);
    fist_stub!(iron_hands_stub, IRON_HANDS as u32);

    /// Replaces the kill's learn `call` (thiscall, ECX = A; skill, reason; `ret 8`): the check with every
    /// register kept, then the game's learn as a tail call (its AL goes to the game).
    #[unsafe(naked)]
    extern "C" fn kill_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push ebp",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{l}]",
            f = sym on_kill,
            l = sym LEARN_THUNK_VA,
        )
    }

    fn call_to(ctx: &mut ModCtx, at: u32, old: &[u8; 5], stub: usize) -> Result<(), String> {
        let site = ctx.va(at) as u32;
        let mut new = [0xE8, 0, 0, 0, 0];
        new[1..].copy_from_slice(
            &(stub as u32)
                .wrapping_sub(site.wrapping_add(5))
                .to_le_bytes(),
        );
        ctx.patch(at, old, &new)
    }

    pub(super) fn install(ctx: &mut ModCtx) -> Result<(), String> {
        let iajitsu = ctx.bool("train_iajitsu");
        let deflection = ctx.bool("train_deflection");
        let shield = ctx.bool("train_shield");
        let evasion = ctx.bool("train_evasion");
        let accuracy = ctx.bool("train_accuracy");
        let ninjitsu = ctx.bool("train_ninjitsu");
        let iron_hands = ctx.bool("train_iron_hands");
        LOG_ON.store(ctx.bool("combat_log"), Ordering::Relaxed);
        for (va, at) in [
            (&ATTR_CHECK_VA, ATTR_CHECK),
            (&SOUND_VA, SOUND),
            (&BONUS_VA, BONUS_DICE),
            (&LEARN_THUNK_VA, LEARN_THUNK),
            (&CAPABLE_VA, CAPABLE),
            (&SKILL_VA, SKILL),
            (&PICKER_TEST_RET_VA, PICKER_TEST_RET),
            (&ATTACK_PICK_RET_VA, ATTACK_PICK_RET),
        ] {
            va.store(ctx.va(at), Ordering::Relaxed);
        }
        IAJITSU_ON.store(iajitsu, Ordering::Relaxed);
        DEFLECTION_ON.store(deflection, Ordering::Relaxed);
        SHIELD_ON.store(shield, Ordering::Relaxed);
        if iajitsu || deflection || shield {
            call_to(
                ctx,
                DEFLECT_SOUND,
                &DEFLECT_SOUND_OLD,
                deflect_stub as *const () as usize,
            )?;
            ctx.log("combat: parries train Iajitsu (the attacker's try), Deflection and Shield (the defender's)");
        }
        if evasion {
            call_to(
                ctx,
                DODGE_SOUND,
                &DODGE_SOUND_OLD,
                dodge_stub as *const () as usize,
            )?;
            call_to(
                ctx,
                RETREAT_ROLL,
                &RETREAT_ROLL_OLD,
                retreat_stub as *const () as usize,
            )?;
            ctx.log("combat: dodged blows and saved retreats train Evasion");
        }
        if accuracy {
            call_to(
                ctx,
                KILL_LEARN,
                &KILL_LEARN_OLD,
                kill_stub as *const () as usize,
            )?;
            ctx.log("combat: thrown and shot kills train Accuracy");
        }
        if ninjitsu {
            call_to(
                ctx,
                NINJITSU_BONUS,
                &NINJITSU_BONUS_OLD,
                ninjitsu_stub as *const () as usize,
            )?;
            ctx.log("combat: Ninjitsu's extra fist damage trains it");
        }
        if iron_hands {
            call_to(
                ctx,
                IRON_HANDS_BONUS,
                &IRON_HANDS_BONUS_OLD,
                iron_hands_stub as *const () as usize,
            )?;
            ctx.log("combat: Iron Hands' extra fist damage trains it");
        }
        Ok(())
    }

    /// Events counted this run, by kind (for the log and the rig).
    #[allow(dead_code)]
    pub fn counts() -> [u32; 8] {
        std::array::from_fn(|i| COUNTS[i].load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_reach_their_targets() {
        for (at, old, to) in [
            (RETREAT_ROLL, RETREAT_ROLL_OLD, ATTR_CHECK),
            (DODGE_SOUND, DODGE_SOUND_OLD, SOUND),
            (DEFLECT_SOUND, DEFLECT_SOUND_OLD, SOUND),
            (NINJITSU_BONUS, NINJITSU_BONUS_OLD, BONUS_DICE),
            (IRON_HANDS_BONUS, IRON_HANDS_BONUS_OLD, BONUS_DICE),
            (KILL_LEARN, KILL_LEARN_OLD, LEARN_THUNK),
        ] {
            assert_eq!(old[0], 0xE8);
            let rel = i32::from_le_bytes([old[1], old[2], old[3], old[4]]);
            assert_eq!((at as i64 + 5 + rel as i64) as u32, to, "{at:#x}");
        }
    }

    #[test]
    fn sites_are_apart_from_other_mods() {
        // Patched elsewhere in the attack and the retreat test: game-fixes 0x5C4AC2 (5), 0x5CFA98 (6), 0x5CFA9E
        // (3), 0x5CFB26 (3), 0x5CFC40 (10), 0x5D11D4 (5), 0x5D1BAA (8), 0x5D20F3; lethal-blow 0x5D1E57,
        // 0x5D1E98, 0x5D1EBC (5 each).
        let others: [(u32, u32); 11] = [
            (0x5C_4AC2, 5),
            (0x5C_FA98, 6),
            (0x5C_FA9E, 3),
            (0x5C_FB26, 3),
            (0x5C_FC40, 10),
            (0x5D_11D4, 5),
            (0x5D_1BAA, 8),
            (0x5D_20F3, 8),
            (0x5D_1E57, 5),
            (0x5D_1E98, 5),
            (0x5D_1EBC, 5),
        ];
        let ours = [
            RETREAT_ROLL,
            DODGE_SOUND,
            DEFLECT_SOUND,
            NINJITSU_BONUS,
            IRON_HANDS_BONUS,
            KILL_LEARN,
        ];
        for a in ours {
            for (b, n) in others {
                assert!(a + 5 <= b || b + n <= a, "{a:#x} overlaps {b:#x}");
            }
        }
    }

    #[test]
    fn dodge_needs_a_real_roll() {
        assert!(is_dodge(30, 20, 30, 12));
        assert!(!is_dodge(20, 20, 20, 5));
        // T could not dodge: the flat 10, both rolls 0.
        assert!(!is_dodge(10, 3, 0, 0));
    }

    #[test]
    fn guard_took_the_blow() {
        // Rig s81: aimed at Agatha (3), taken by Kull (5).
        assert!(took_blow(3, 5, 0x2433E00, 0x2433E00));
        // Aimed at Kull himself, no guard looked up.
        assert!(!took_blow(5, 5, 0xCCCC_CCCC, 0x2433E00));
        // Guarding himself: the self-guard test's case.
        assert!(!took_blow(5, 5, 0x2433E00, 0x2433E00));
        // The guard failed its roll: Agatha parried herself.
        assert!(!took_blow(3, 3, 0x2433E00, 0x2433588));
    }

    #[test]
    fn ranged_modes() {
        assert!(is_ranged(THROW) && is_ranged(SHOOT));
        assert!((0..8).filter(|&m| is_ranged(m)).count() == 2);
    }

    #[test]
    fn events_named() {
        assert_eq!(Event::ALL.len(), 8);
        for (i, e) in Event::ALL.iter().enumerate() {
            assert_eq!(*e as usize, i);
            assert!(!e.name().is_empty());
        }
    }
}
