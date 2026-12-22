//! Core of the training mod (item 2.77, core lane): the reason lookup that applies [`crate::rules::RULES`], the
//! threshold overlay written into the loaded GPC.DBS skill records ([`crate::rules::THRESHOLDS`], bytes checked
//! first), Astral Vision on resisted spells, Meditation on rests. Notes: docs/re/skills.md "The training mod".
//!
//! Every change is a replaced `call rel32` (old bytes checked by `ModCtx::patch`):
//! - 0x5F36A0 in the learn routine 0x5F35E0: `call 0x407B17` (thunk of the reason lookup 0x552BE0, thiscall on a
//!   scratch object; skill, reason; `ret 8`). The learn routine's frame holds the character at [ebp-0x10]
//!   (0x5F3666 `mov ecx, [ebp-0x10]`, checked).
//! - 0x553F22 in the GPC.DBS accessor 0x553F10: `call 0x40575E` (the pack lookup, cdecl 0xD, 1). GPC.DBS sits in
//!   the resource cache (0x565470) and may be dropped and re-read, so the overlay is checked on every return.
//! - 0x5BB84C in the spell save gate 0x5BB750(target, caster, spell, &power, skill): `call 0x407ED2` (the save
//!   0x5F0F10, thiscall on the target; type, attack, bonus; `ret 0xC`).
//! - 0x588758 in the rest loop 0x5883A0: `call 0x403E72` (thunk of 0x588370: the waking checks 0x5F6B00 on the
//!   party block [0x6C34B0]). The loop's frame holds the rest's length (`[ebp+0xC]` × 10 clock steps) and the steps
//!   left (`[ebp-0x14]`).

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use crate::ID;
use crate::rules::{self, Gate, Rule, Thresholds};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Returned by the lookup for "no rule: ask the game".
const ASK_GAME: i32 = i32::MIN;

/// Character record: class byte, flags dword (+0x18: bit 3 the combat side, bits 0 and 1 alive and present).
const CLASS: usize = 0x2C;
const FLAGS: usize = 0x18;
/// Skill n: base at +0x209 + 4n, flag byte (category bits 0..1, counter bits 2..6) at +0x20C + 4n.
const SKILL_BASE: usize = 0x209;
const SKILL_FLAGS: usize = 0x20C;
/// Attributes 1 and 2 = Intelligence and Wisdom (`@ATTRIBUTES` order).
const INT: i32 = 1;
const WIS: i32 = 2;
/// GPC.DBS: skill records from +0x13A0, 0x78 bytes each; points per +1 by class at +0x18.
const GPC_SKILLS: usize = 0x13A0;
const GPC_SKILL_SIZE: usize = 0x78;
const GPC_THRESHOLD: usize = 0x18;
/// Party block: 8 records of 0x43C bytes.
const PARTY_SLOTS: usize = 8;
const RECORD_SIZE: usize = 0x43C;
/// A rest counts for Meditation when it lasted at least this many clock steps (game minutes): 4 hours, the
/// game's own forced rest. Shorter rests (Escape at once) give nothing, so resting can't be farmed.
pub const MIN_REST_STEPS: i32 = 240;
/// Luma (`@RESISTANCES` 7).
const LUMA: i32 = 7;

// Sites and the bytes they hold.
const LOOKUP_CALL: u32 = 0x005F_36A0;
const LOOKUP_OLD: [u8; 5] = [0xE8, 0x72, 0x44, 0xE1, 0xFF];
const LOOKUP: u32 = 0x0040_7B17;
/// `mov ecx, [ebp-0x10]` in the learn routine: the character's frame slot the lookup stub reads.
const LEARN_THIS: u32 = 0x005F_3666;
const LEARN_THIS_OLD: [u8; 3] = [0x8B, 0x4D, 0xF0];
const GPC_CALL: u32 = 0x0055_3F22;
const GPC_OLD: [u8; 5] = [0xE8, 0x37, 0x18, 0xEB, 0xFF];
const PACK: u32 = 0x0040_575E;
const SAVE_CALL: u32 = 0x005B_B84C;
const SAVE_OLD: [u8; 5] = [0xE8, 0x81, 0xC6, 0xE4, 0xFF];
const SAVE: u32 = 0x0040_7ED2;
const REST_CALL: u32 = 0x0058_8758;
const REST_OLD: [u8; 5] = [0xE8, 0x15, 0xB7, 0xE7, 0xFF];
const AFTER_REST: u32 = 0x0040_3E72;
/// 0x496450(n): random 1..n (thiscall, ECX ignored, `ret 4`). 0x5F0280(attr, 0): current attribute (thiscall on
/// the character, `ret 8`).
const RANDOM: u32 = 0x0049_6450;
const ATTRIBUTE: u32 = 0x005F_0280;
const PARTY_PTR: u32 = grim_runtime::addr::PARTY_PTR;

static LOOKUP_VA: AtomicUsize = AtomicUsize::new(0);
static PACK_VA: AtomicUsize = AtomicUsize::new(0);
static SAVE_VA: AtomicUsize = AtomicUsize::new(0);
static REST_VA: AtomicUsize = AtomicUsize::new(0);
static RANDOM_VA: AtomicUsize = AtomicUsize::new(0);
static ATTRIBUTE_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);

/// The rules whose setting is on, and the threshold rows to write.
static ACTIVE: OnceLock<Vec<Rule>> = OnceLock::new();
static OVERLAY: OnceLock<Vec<&'static Thresholds>> = OnceLock::new();
/// The GPC.DBS buffer the overlay was last written to (0 = none yet).
static OVERLAID: AtomicUsize = AtomicUsize::new(0);
/// Rows that held neither the shipped nor our bytes (logged once each, by index into OVERLAY).
static ROW_SKIPPED: AtomicU32 = AtomicU32::new(0);
static ASTRAL_ON: AtomicBool = AtomicBool::new(false);
static REST_ON: AtomicBool = AtomicBool::new(false);
/// `debug_log = true` (a key not in the defaults): one log line per learn event, at most `DEBUG_LINES`.
static DEBUG: AtomicBool = AtomicBool::new(false);
static DEBUG_LOGGED: AtomicU32 = AtomicU32::new(0);
/// `debug_probe = true` (rig check, not in the defaults): after each rest, every living party member gets the
/// learn events in [`PROBES`] (the lookup's debug lines show what each gave).
static PROBE: AtomicBool = AtomicBool::new(false);
/// (skill, reason) pairs the probe sends: the game's own events the rules or thresholds change.
const PROBES: [(u8, u8); 10] = [
    (rules::BACKSTABBING, rules::R_BACKSTABBED),
    (rules::IAJITSU, rules::R_SHATTERED),
    (rules::MEDITATION, rules::R_HYPNOSIS),
    (rules::MEDITATION, rules::R_PSI),
    (rules::EVASION, rules::R_TUTORED),
    (rules::ASTRAL_VISION, rules::R_SPELL_SAVE),
    (rules::FIREARMS, rules::R_HIT),
    (rules::BERSERKING, 31),
    (rules::LETHAL_BLOW, 27),
    (rules::SHIELD, rules::R_DEFLECTED),
];
const DEBUG_LINES: u32 = 6000;
/// Learn events our rules answered (the first few are logged even without `debug_log`).
static ANSWERED: AtomicU32 = AtomicU32::new(0);

// ---- the rules, kept free of game memory for the tests ----

/// The active rule for `skill` and `reason`, if any. A rule with skill 0 and [`rules::R_HIT`] stands for every
/// weapon skill. Skill 0 (the racial skill) never matches: game-fixes and the game handle it.
pub fn find_rule(active: &[Rule], skill: u8, reason: u8) -> Option<&Rule> {
    if skill == 0 {
        return None;
    }
    active.iter().find(|r| {
        r.reason == reason
            && (r.skill == skill
                || (r.skill == 0
                    && r.reason == rules::R_HIT
                    && rules::WEAPON_SKILLS.contains(&skill)))
    })
}

/// Whether `gate` lets the points through. `attr(i)` gives the character's current attribute i, `roll(n)` a random
/// 1..n (0 for n < 1, as the game's 0x496450). Wisdom(n) passes when a roll of 1..Wisdom reaches a roll of 1..n
/// (the attribute check 0x5F1260 with that threshold), Intelligence(n) likewise.
pub fn gate_passes(
    gate: Gate,
    attr: impl FnOnce(i32) -> i32,
    mut roll: impl FnMut(i32) -> i32,
) -> bool {
    let (which, n) = match gate {
        Gate::None => return true,
        Gate::OneIn(n) => return roll(i32::from(n)) == 1,
        Gate::Wisdom(n) => (WIS, n),
        Gate::Intelligence(n) => (INT, n),
    };
    let threshold = roll(i32::from(n));
    threshold < 1 || roll(attr(which)) >= threshold
}

/// What the overlay does with one threshold row as found.
#[derive(Debug, PartialEq, Eq)]
pub enum RowState {
    /// The shipped bytes: write ours.
    Shipped,
    /// Ours already.
    Ours,
    /// Something else (another mod, another build): leave it.
    Other,
}

/// The row with `t`'s values written over `row`.
pub fn overlaid(t: &Thresholds, row: &[u8; 16]) -> [u8; 16] {
    let mut out = *row;
    for (o, v) in out.iter_mut().zip(t.per_class.iter()) {
        if let Some(v) = v {
            *o = *v;
        }
    }
    out
}

pub fn row_state(t: &Thresholds, row: &[u8; 16]) -> RowState {
    if *row == overlaid(t, &t.orig) {
        RowState::Ours
    } else if *row == t.orig {
        RowState::Shipped
    } else {
        RowState::Other
    }
}

/// Clock steps a rest lasted: its length (`hours_tenths` × 10 steps) less the steps left.
pub fn rested_steps(length: i32, left: i32) -> i32 {
    length.saturating_mul(10) - left.max(0)
}

/// The reason a resisted spell of save type `kind` teaches Astral Vision.
pub fn spell_save_reason(kind: i32) -> u8 {
    if kind == LUMA {
        rules::R_LUMA_SAVE
    } else {
        rules::R_SPELL_SAVE
    }
}

// ---- game side ----

fn rd8(a: usize) -> u8 {
    // SAFETY: callers pass addresses inside live game records or GPC.DBS.
    unsafe { *(a as *const u8) }
}

fn rd32(a: usize) -> u32 {
    // SAFETY: as above.
    unsafe { (a as *const u32).read_unaligned() }
}

#[cfg(target_arch = "x86")]
fn roll(n: i32) -> i32 {
    type RandFn = unsafe extern "thiscall" fn(usize, i32) -> i32;
    // SAFETY: 0x496450 is thiscall with ECX ignored, `ret 4` (docs/re/character.md).
    unsafe {
        let f: RandFn = std::mem::transmute(RANDOM_VA.load(Ordering::Relaxed));
        f(0, n)
    }
}

#[cfg(target_arch = "x86")]
fn attribute(ch: usize, which: i32) -> i32 {
    type AttrFn = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
    // SAFETY: 0x5F0280 is thiscall on a character record, `ret 8`.
    unsafe {
        let f: AttrFn = std::mem::transmute(ATTRIBUTE_VA.load(Ordering::Relaxed));
        f(ch, which, 0)
    }
}

/// "P<n>" for a party slot, else the record's address (combat and script copies).
fn who(ch: usize) -> String {
    let p = PARTY_VA.load(Ordering::Relaxed);
    let party = if p == 0 { 0 } else { rd32(p) as usize };
    if party != 0
        && ch >= party
        && ch < party + PARTY_SLOTS * RECORD_SIZE
        && (ch - party).is_multiple_of(RECORD_SIZE)
    {
        format!("P{}", (ch - party) / RECORD_SIZE)
    } else {
        format!("{ch:#x}")
    }
}

/// `points` after the training cost formula at the skill's trained base.
#[cfg(target_arch = "x86")]
fn scaled(ch: usize, skill: i32, reason: i32, points: i32) -> i32 {
    let Some(s) = crate::scale_in_force() else {
        return points;
    };
    grim_runtime::guard::call_or(
        ID,
        || match u8::try_from(skill) {
            Ok(sk) if ch != 0 && (1..50).contains(&sk) => {
                let base = i32::from(rd8(ch + SKILL_BASE + 4 * usize::from(sk)) as i8);
                s.points(points, sk, reason, base, roll)
            }
            _ => points,
        },
        || points,
    )
}

/// The learn routine's reason lookup (replaces its call at 0x5F36A0). `obj` is the scratch object the routine
/// passes in ECX, `ch` the character from its frame.
#[cfg(target_arch = "x86")]
extern "C" fn lookup(obj: usize, ch: usize, skill: i32, reason: i32) -> i32 {
    let game = || -> i32 {
        type LookupFn = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
        // SAFETY: the game's own lookup (thunk 0x407B17), with the routine's own arguments.
        unsafe {
            let f: LookupFn = std::mem::transmute(LOOKUP_VA.load(Ordering::Relaxed));
            f(obj, skill, reason)
        }
    };
    let ours = grim_runtime::guard::call_or(
        ID,
        || {
            let (Ok(s), Ok(r)) = (u8::try_from(skill), u8::try_from(reason)) else {
                return ASK_GAME;
            };
            let Some(rule) = ACTIVE.get().and_then(|a| find_rule(a, s, r)) else {
                return ASK_GAME;
            };
            if gate_passes(rule.gate, |a| attribute(ch, a), roll) {
                i32::from(rule.points)
            } else {
                -1
            }
        },
        || ASK_GAME,
    );
    let given = if ours == ASK_GAME { game() } else { ours };
    let points = scaled(ch, skill, reason, given);
    if ours != ASK_GAME && ANSWERED.fetch_add(1, Ordering::Relaxed) < 5 {
        grim_runtime::log(&format!(
            "{ID}: skill {skill} reason {reason}: {points} (rule)"
        ));
    }
    if DEBUG.load(Ordering::Relaxed)
        && DEBUG_LOGGED.fetch_add(1, Ordering::Relaxed) < DEBUG_LINES
        && ch != 0
    {
        let s = skill.clamp(0, 49) as usize;
        let flags = rd8(ch + SKILL_FLAGS + 4 * s);
        grim_runtime::log(&format!(
            "{ID}: learn {} class {} skill {skill} reason {reason} -> {points}{} base {} counter {} known {}",
            who(ch),
            rd8(ch + CLASS),
            if ours == ASK_GAME {
                " (game)"
            } else {
                " (rule)"
            },
            rd8(ch + SKILL_BASE + 4 * s) as i8,
            flags >> 2 & 0x1F,
            flags & 3 != 0,
        ));
    }
    points
}

/// After the GPC.DBS accessor's pack lookup: writes the threshold rows into the buffer when it holds the shipped
/// bytes (once per buffer; a re-read buffer is written again).
extern "C" fn gpc_loaded(gpc: usize) {
    grim_runtime::guard::call_or(
        ID,
        || {
            if gpc == 0 || gpc == OVERLAID.load(Ordering::Relaxed) && first_row_ours(gpc) {
                return;
            }
            let Some(rows) = OVERLAY.get() else { return };
            let mut wrote = 0;
            for (i, t) in rows.iter().enumerate() {
                let at = gpc + GPC_SKILLS + usize::from(t.skill) * GPC_SKILL_SIZE + GPC_THRESHOLD;
                // SAFETY: GPC.DBS holds 50 skill records from +0x13A0 (0x553F10's callers read them).
                let row: [u8; 16] = unsafe { *(at as *const [u8; 16]) };
                match row_state(t, &row) {
                    RowState::Ours => {}
                    RowState::Shipped => {
                        // SAFETY: as above; heap data the game only reads.
                        unsafe { *(at as *mut [u8; 16]) = overlaid(t, &row) };
                        wrote += 1;
                    }
                    RowState::Other => {
                        if ROW_SKIPPED.fetch_or(1 << i, Ordering::Relaxed) & 1 << i == 0 {
                            grim_runtime::log(&format!(
                                "{ID}: {} left alone: skill {} thresholds are {} (expected {})",
                                t.setting,
                                t.skill,
                                grim_runtime::build::hex(&row),
                                grim_runtime::build::hex(&t.orig)
                            ));
                        }
                    }
                }
            }
            if wrote > 0 {
                grim_runtime::log(&format!(
                    "{ID}: points per +1 written for {wrote} skills (GPC.DBS at {gpc:#x})"
                ));
            }
            OVERLAID.store(gpc, Ordering::Relaxed);
        },
        || (),
    );
}

/// Whether the first overlay row still holds our bytes (the cheap check on each GPC.DBS access).
fn first_row_ours(gpc: usize) -> bool {
    let Some(t) = OVERLAY.get().and_then(|r| r.first()) else {
        return true;
    };
    let at = gpc + GPC_SKILLS + usize::from(t.skill) * GPC_SKILL_SIZE + GPC_THRESHOLD;
    // SAFETY: as in gpc_loaded.
    let row: [u8; 16] = unsafe { *(at as *const [u8; 16]) };
    row_state(t, &row) != RowState::Shipped
}

/// After a spell's save in the save gate: a party member who resisted a foe's spell learns Astral Vision.
#[cfg(target_arch = "x86")]
extern "C" fn spell_saved(saved: u32, target: usize, caster: usize, kind: i32, attack: i32) {
    grim_runtime::guard::call_or(
        ID,
        || {
            // An attack below 1 saves without a roll (0x5F0F10), which teaches nothing.
            if saved & 0xFF == 0 || target == 0 || caster == 0 || kind == 0 || attack < 1 {
                return;
            }
            if (rd32(target + FLAGS) >> 3 & 1) == (rd32(caster + FLAGS) >> 3 & 1) {
                return;
            }
            if rd8(target + CLASS) >= 16 {
                return;
            }
            // SAFETY: the target the gate passed to the save, a live combatant record.
            unsafe { rules::learn(target, rules::ASTRAL_VISION, spell_save_reason(kind)) };
        },
        || (),
    );
}

/// After the waking checks of a rest: every living party member who knows Meditation may gain a point (the
/// rule's Wisdom gate), once per rest of at least [`MIN_REST_STEPS`].
#[cfg(target_arch = "x86")]
extern "C" fn rested(length: i32, left: i32) {
    grim_runtime::guard::call_or(
        ID,
        || {
            let p = PARTY_VA.load(Ordering::Relaxed);
            let party = if p == 0 { 0 } else { rd32(p) as usize };
            let steps = rested_steps(length, left);
            if DEBUG.load(Ordering::Relaxed) {
                grim_runtime::log(&format!(
                    "{ID}: rest of {steps} clock steps (party block {party:#x}, flags {:#x})",
                    if party == 0 { 0 } else { rd32(party + FLAGS) }
                ));
            }
            if party != 0 && PROBE.load(Ordering::Relaxed) {
                for i in 0..PARTY_SLOTS {
                    let ch = party + i * RECORD_SIZE;
                    if rd32(ch + FLAGS) & 3 == 3 {
                        for (skill, reason) in PROBES {
                            // SAFETY: a live party record.
                            unsafe { rules::learn(ch, skill, reason) };
                        }
                    }
                }
            }
            if party == 0 || steps < MIN_REST_STEPS {
                return;
            }
            for i in 0..PARTY_SLOTS {
                let ch = party + i * RECORD_SIZE;
                let f = rd32(ch + FLAGS);
                if f & 3 == 3 {
                    // SAFETY: a live party record (alive and present, as 0x5F6B00 tests).
                    unsafe { rules::learn(ch, rules::MEDITATION, rules::R_REST) };
                }
            }
        },
        || (),
    );
}

#[cfg(target_arch = "x86")]
mod stubs {
    use super::*;

    /// Replaces `call 0x407B17` at 0x5F36A0 (thiscall: ECX scratch object; stack: return, skill, reason;
    /// `ret 8`). EBP is the learn routine's frame: [ebp-0x10] is the character.
    #[unsafe(naked)]
    pub extern "C" fn lookup() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp + 12]", // reason: above ECX, return, skill
            "push dword ptr [esp + 12]", // skill: above reason, ECX, return
            "push dword ptr [ebp - 0x10]",
            "push ecx",
            "call {f}",
            "add esp, 16",
            "pop ecx",
            "ret 8",
            f = sym super::lookup,
        )
    }

    /// Replaces `call 0x40575E` at 0x553F22 (cdecl: 0xD, 1; returns GPC.DBS): the lookup, then the overlay check.
    #[unsafe(naked)]
    pub extern "C" fn gpc() {
        core::arch::naked_asm!(
            "push dword ptr [esp + 8]",
            "push dword ptr [esp + 8]",
            "call dword ptr [{p}]",
            "add esp, 8",
            "push eax",
            "push eax",
            "call {f}",
            "add esp, 4",
            "pop eax",
            "ret",
            p = sym PACK_VA,
            f = sym super::gpc_loaded,
        )
    }

    /// Replaces `call 0x407ED2` at 0x5BB84C (thiscall: ECX target; stack: return, type, attack, bonus; `ret 0xC`).
    /// EBP is the save gate's frame: [ebp+0xC] is the caster.
    #[unsafe(naked)]
    pub extern "C" fn save() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [esp + 16]", // bonus: above ECX, return, type, attack
            "push dword ptr [esp + 16]", // attack
            "push dword ptr [esp + 16]", // type
            "call dword ptr [{s}]",
            "mov ecx, dword ptr [esp]",
            "push eax",
            "push dword ptr [esp + 16]", // attack: above EAX, ECX, return, type
            "push dword ptr [esp + 16]", // type
            "push dword ptr [ebp + 12]",
            "push ecx",
            "push eax",
            "call {f}",
            "add esp, 20",
            "pop eax",
            "pop ecx",
            "ret 12",
            s = sym SAVE_VA,
            f = sym super::spell_saved,
        )
    }

    /// Replaces `call 0x403E72` at 0x588758 (ECX = the rest loop's object, passed on; no stack arguments; 0x588370
    /// runs the waking checks on the party block [0x6C34B0]). EBP is the rest loop's
    /// frame: [ebp+0xC] the rest's length in tens of clock steps, [ebp-0x14] the steps left.
    #[unsafe(naked)]
    pub extern "C" fn rest() {
        core::arch::naked_asm!(
            "call dword ptr [{r}]",
            "push dword ptr [ebp - 0x14]",
            "push dword ptr [ebp + 12]",
            "call {f}",
            "add esp, 8",
            "ret",
            r = sym REST_VA,
            f = sym super::rested,
        )
    }
}

#[cfg(target_arch = "x86")]
pub(crate) fn call_to(
    ctx: &mut grim_runtime::ModCtx,
    at: u32,
    old: &[u8; 5],
    stub: usize,
) -> Result<(), String> {
    let site = ctx.va(at) as u32;
    let mut new = [0xE8, 0, 0, 0, 0];
    new[1..].copy_from_slice(
        &(stub as u32)
            .wrapping_sub(site.wrapping_add(5))
            .to_le_bytes(),
    );
    ctx.patch(at, old, &new)
}

/// Checks bytes without changing them (`ModCtx::patch` with the same bytes would claim the range).
fn holds(ctx: &grim_runtime::ModCtx, at: u32, want: &[u8]) -> bool {
    let img = ctx.image();
    let off = (at - 0x40_0000) as usize;
    img.bytes().get(off..off + want.len()) == Some(want)
}

/// Installs the lookup and the overlay for the settings that are on, Astral Vision's save and the rest hook.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
    let active: Vec<Rule> = rules::RULES
        .iter()
        .filter(|r| ctx.bool(r.setting))
        .copied()
        .collect();
    let overlay: Vec<&'static Thresholds> = rules::THRESHOLDS
        .iter()
        .filter(|t| ctx.bool(t.setting))
        .collect();
    DEBUG.store(ctx.bool("debug_log"), Ordering::Relaxed);
    PROBE.store(ctx.bool("debug_probe"), Ordering::Relaxed);
    RANDOM_VA.store(ctx.va(RANDOM), Ordering::Relaxed);
    ATTRIBUTE_VA.store(ctx.va(ATTRIBUTE), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    let n_rules = active.len();
    let n_rows = overlay.len();
    if !active.is_empty() || crate::scale_in_force().is_some() {
        if !holds(ctx, LEARN_THIS, &LEARN_THIS_OLD) {
            return Err(format!(
                "{LEARN_THIS:#x}: the learn routine's frame is not as expected"
            ));
        }
        LOOKUP_VA.store(ctx.va(LOOKUP), Ordering::Relaxed);
        let _ = ACTIVE.set(active);
        call_to(
            ctx,
            LOOKUP_CALL,
            &LOOKUP_OLD,
            stubs::lookup as *const () as usize,
        )?;
    }
    if !overlay.is_empty() {
        PACK_VA.store(ctx.va(PACK), Ordering::Relaxed);
        let _ = OVERLAY.set(overlay);
        call_to(ctx, GPC_CALL, &GPC_OLD, stubs::gpc as *const () as usize)?;
    }
    if ctx.bool("train_astral_vision") {
        SAVE_VA.store(ctx.va(SAVE), Ordering::Relaxed);
        call_to(ctx, SAVE_CALL, &SAVE_OLD, stubs::save as *const () as usize)?;
        ASTRAL_ON.store(true, Ordering::Relaxed);
    }
    if ctx.bool("train_meditation_rest") {
        REST_VA.store(ctx.va(AFTER_REST), Ordering::Relaxed);
        call_to(ctx, REST_CALL, &REST_OLD, stubs::rest as *const () as usize)?;
        REST_ON.store(true, Ordering::Relaxed);
    }
    ctx.log(&format!(
        "{n_rules} training rules, {n_rows} points-per-+1 rows, Astral Vision on resisted spells {}, Meditation on rests {}",
        if ASTRAL_ON.load(Ordering::Relaxed) { "on" } else { "off" },
        if REST_ON.load(Ordering::Relaxed) { "on" } else { "off" },
    ));
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut grim_runtime::ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::*;

    fn all_on() -> Vec<Rule> {
        RULES.to_vec()
    }

    #[test]
    fn weapon_hits_match_every_weapon_skill_but_not_skill_0() {
        let a = all_on();
        for s in WEAPON_SKILLS {
            let r = find_rule(&a, s, R_HIT).expect("weapon hit rule");
            assert_eq!((r.setting, r.points), ("train_weapon_hits", 1));
        }
        assert!(find_rule(&a, 0, R_HIT).is_none());
        assert!(find_rule(&a, 0, R_TUTORED).is_none());
        assert!(find_rule(&a, BACKSTABBING, R_HIT).is_none());
    }

    #[test]
    fn rules_found_by_skill_and_reason() {
        let a = all_on();
        assert_eq!(
            find_rule(&a, BACKSTABBING, R_BACKSTABBED).unwrap().points,
            3
        );
        assert_eq!(find_rule(&a, IAJITSU, R_SHATTERED).unwrap().points, 3);
        assert_eq!(find_rule(&a, EVASION, R_TUTORED).unwrap().points, 4);
        assert_eq!(find_rule(&a, ASTRAL_VISION, R_LUMA_SAVE).unwrap().points, 3);
        // Shield and Deflection share the reason; each has its own rule.
        assert_eq!(
            find_rule(&a, SHIELD, R_DEFLECTED).unwrap().setting,
            "train_shield"
        );
        assert_eq!(
            find_rule(&a, DEFLECTION, R_DEFLECTED).unwrap().setting,
            "train_deflection"
        );
        // Meditation's saves stay with the game's list.
        assert!(find_rule(&a, MEDITATION, R_HYPNOSIS).is_none());
        // A setting turned off drops its rules.
        let off: Vec<Rule> = RULES
            .iter()
            .filter(|r| r.setting != "train_weapon_hits")
            .copied()
            .collect();
        assert!(find_rule(&off, 47, R_HIT).is_none());
    }

    #[test]
    fn gates_with_injected_rolls() {
        assert!(gate_passes(Gate::None, |_| 0, |_| panic!("no roll")));
        assert!(gate_passes(
            Gate::OneIn(3),
            |_| 0,
            |n| {
                assert_eq!(n, 3);
                1
            }
        ));
        assert!(!gate_passes(Gate::OneIn(3), |_| 0, |_| 2));
        // Wisdom(100): threshold roll first, then 1..Wisdom.
        let mut rolls = vec![40, 30].into_iter();
        assert!(!gate_passes(
            Gate::Wisdom(100),
            |_| 50,
            |_| rolls.next().unwrap()
        ));
        let mut rolls = vec![40, 40].into_iter();
        assert!(gate_passes(
            Gate::Wisdom(100),
            |_| 50,
            |_| rolls.next().unwrap()
        ));
        let mut seen = vec![];
        gate_passes(
            Gate::Wisdom(100),
            |a| {
                assert_eq!(a, WIS);
                17
            },
            |n| {
                seen.push(n);
                5
            },
        );
        assert_eq!(seen, [100, 17]);
        // Intelligence(100): the same check on the other attribute.
        let int = |a| {
            assert_eq!(a, INT);
            60
        };
        assert!(gate_passes(Gate::Intelligence(100), int, |n| n.min(55)));
        assert!(!gate_passes(Gate::Intelligence(100), int, |n| n));
    }

    #[test]
    fn overlay_writes_only_over_the_shipped_row() {
        let t = THRESHOLDS.iter().find(|t| t.skill == SHIELD).unwrap();
        assert_eq!(row_state(t, &t.orig), RowState::Shipped);
        let ours = overlaid(t, &t.orig);
        assert_eq!(ours[0], 0, "class 0 kept");
        // Classes with Shield in the shipped row 6, the others (Wizard, Thaumaturge, Necromancer, Sage) 12.
        assert_eq!(ours, [0, 6, 12, 6, 12, 12, 6, 6, 6, 6, 6, 6, 6, 6, 6, 12]);
        assert_eq!(row_state(t, &ours), RowState::Ours);
        let mut other = t.orig;
        other[5] = 9;
        assert_eq!(row_state(t, &other), RowState::Other);
        // Class-zero rows keep every other class's shipped number.
        let lb = THRESHOLDS.iter().find(|t| t.skill == LETHAL_BLOW).unwrap();
        let row = overlaid(lb, &lb.orig);
        assert_eq!(row[7], 24);
        assert_eq!(row[6], 12);
        assert_eq!(row[10], 6);
    }

    #[test]
    fn overlay_rows_start_from_the_shipped_bytes_they_change() {
        for t in THRESHOLDS {
            assert_ne!(
                overlaid(t, &t.orig),
                t.orig,
                "{} changes nothing",
                t.setting
            );
        }
    }

    #[test]
    fn rest_length_and_save_reasons() {
        assert_eq!(rested_steps(128, 0), 1280);
        assert_eq!(rested_steps(128, 1279), 1);
        assert_eq!(rested_steps(24, 0), MIN_REST_STEPS);
        assert_eq!(spell_save_reason(7), R_LUMA_SAVE);
        assert_eq!(spell_save_reason(5), R_SPELL_SAVE);
    }
}
