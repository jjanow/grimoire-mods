//! **Spell scripts that stop half-way** (community: "Suffocation never ever works"). Every spell's effect is a
//! small text script in the data pack (`SPL` entries, one per spell id; notes: docs/re/spells.md). The spell
//! routine 0x5BCA60 copies the script and runs it through 0x516DC0, which evaluates it line by line and **stops
//! at the first line that has an error** (0x5169D0 longjmps out; the error goes nowhere in play). Six scripts
//! have such a line, so everything from it on never happens:
//!
//! - SUFFOCATE: `CLEARCND(HITPOINTS)` gives CLEARCND one argument where it takes two (keyword table 0x689AC8,
//!   argument count checked at 0x516806): the target never dies and the "NO EFFECT!" set at the top stays.
//! - DETECT INVISIBLE: `INVISIBLE` is no keyword (the condition is `INVISIBILITY`): the spell does nothing.
//! - DRAIN CLOUD: the drain is stored in `VDMG` and read as `VMG`: no vitality drained, water creatures not
//!   killed.
//! - GLORY TRUMPET, POWER NIMBUS, CRYPT CLARION, COMET OF DOOM, MAGIC DRINK: `ADDCND(CASTEE,MORALE,…)`, and no
//!   MORALE exists to the interpreter: the morale change never happened, and Glory Trumpet's fear cure and Power
//!   Nimbus's magic restore after it never ran. MORALE is the condition SPIRIT (Miracle writes
//!   `ADDCND(CASTEE,SPIRIT,CURE)` and its description says it renews morale; Bless and Famine use SPIRIT as these
//!   use MORALE), so the lines get SPIRIT.
//! - COSMIC GATE, HOLY WORD: the "BANISHED!" message reads an unset `DAMAGE` (the kill itself happens before it).
//! - SHRILL SOUND: the last `IFTHEN(…)` lacks its closing bracket (error 2 in the operand parser 0x5165D0), so
//!   crystal creatures were never shattered. (Lines with one bracket too many, as in Life Drain and the death
//!   spells, are harmless: the evaluator stops at the end of the expression and never looks at the rest.)
//! - REVEALER MIST (a monster spell, listed with Detect Invisible in the monsters' spell groups): `INVISIBLE` is
//!   no keyword, and the amount has no minus. Corrected to take invisibility away, as Detect Invisible does.
//!   (That script never ran either: see the target kinds below.)
//!
//! Not a broken line but a bug all the same: MAGIC DRAIN ends with `ADDMAXCND(CASTER,MAGIC,POWER)`, which raised
//! the caster's *maximum* spell points by the power on every cast, hit or miss (players farmed it). Its
//! description only promises the drained points back, and `ADDCND` already caps those at the maximum
//! (0x5F17E0 clamps to the slot's +0x42..+0x44), so that line becomes a remark. LIFE DRAIN did the same with the
//! maximum hit points on each successful drain; same fix.
//!
//! RAINBOW RAYS (84) adds its damage to the target's hit points (`ADDCND(CASTEE,HITPOINTS,DAMAGE)`, where every
//! other damage spell writes `-DAMAGE`): it healed the target while its line said "[tgt] DAMAGE [num]!" (community
//! B22). Now `-DAMAGE`. (Energy Bolt, Leaping Sparks and Lightning Bolt's positive line is inside
//! `CASE(ELECTRICAL)`: electrical creatures are healed by them on purpose.)
//!
//! Lines that run but do the wrong thing (keyword notes: docs/re/spell-scripts.md, "Script bugs"):
//!
//! - HOLD MONSTERS, HOLD BEASTS, HOLD UNDEAD: `ADDCND(CASTEE,PARALYSIS,…)` passes the resistance PARALYSIS (16),
//!   which as a condition is CURSED: the target was cursed, not held. They get PARALYZED (22), as the Paralysis
//!   spell has it. Their `EFX(CASTEE,PARALYSIS,…)` (the "IS HELD!" text kept on the condition) gets the same
//!   condition; HOLD, BEHOLDEN and DRAGON CONTROL add BEHOLDEN and put the text on Curse, so theirs get BEHOLDEN
//!   (every other script puts EFX on the condition its ADDCND just added).
//! - MENTAL LAW, UNIVERSAL LAW: `BOOST(CASTEE,MENTAL,…)`. MENTAL is in the keyword table twice and the first,
//!   the resistance 5, always wins; BOOST wants the skill category (Mental = 3), so no skill was boosted. The
//!   lines get the number 3.
//! - AQUAGENESIS: `PACKBYTES(0,MARINE)` is `low byte of 0 | MARINE >> 8` = 0 (0x517C20 shifts the wrong way), so
//!   SUMMON got "nothing" and the spell never summoned. The line gets `MARINE*256`: any type, subtype Marine,
//!   the way 0x5BCCE0 unpacks it. PACKBYTES itself is left alone.
//! - The interpreter puts comparisons and `& |` on one level with `* /`, above `+ -`. SUMMON ELEMENTAL,
//!   HELLSPAWN and UNDEAD tested `(RAND < SPELLSKILL) + MODIFIER` (a caster of the matching type always
//!   succeeded); VENTRILOQUISM `(NOT(save) & IQ) > 15` (never true: the spell only ever said "does not believe");
//!   CRYPT CLARION and COMET OF DOOM `(NOT(save) | IQ) < 20` (the save ignored). The lines get brackets (the
//!   parser takes them; Mindflay and Psyonic Blast already write `IFTHEN((ATTRIBUTE(CASTEE,IQ)<20))`).
//!   COMET OF DOOM's line also follows its description ("Less intelligent monsters will be unaffected by this
//!   portent"): it lands on a failed save **and** IQ 20 or more (`& (IQ>19)`), where the script had `| IQ<20`.
//!   Crypt Clarion's description says nothing of intelligence; it keeps "failed save or IQ < 20".
//! - CRYPT CLARION, DEVIL WIND, DREAD, COMET OF DOOM, VENTRILOQUISM: `RESIST(CASTEE,FEAR)` cut the fear by the
//!   resistance numbered FEAR (10), which is Cold; no fear resistance exists. The lines read MENTAL (5), the
//!   resistance Ventriloquism's description names ("the resistance of the monsters to mental attacks").
//! - SUMMON ELEMENTAL, SUMMON UNDEAD, SUMMONING II: after a failed summon, a second roll *below* the skill
//!   brought the summons in hostile (the better the caster, the likelier the backfire). Summon Hellspawn and
//!   Aquagenesis backfire when the roll is *above* the skill; these three now do too (`<` becomes `>`; in
//!   Summoning II only the second of its two identical rolls).
//! - DEATH CLOUD: `ISRACE(CASTEE,GOLEM)` (no race 26: golems died) → `ISTYPE`. SUFFOCATE:
//!   `ISSUBTYPE(CASTEE,ELEMENTAL)` tests subtype 24 (Robot, already excluded), so elementals suffocated → `ISTYPE`.
//!
//! Not a script line: SUMMON ELEMENTAL (109) never ran its script at all. Its SPELLDAT target kind (byte +9) is 6,
//! "special", so 0x5BA900 marks the cast for the special-spell handler 0x5C10E0, which has no case for 109 and
//! says "NOTHING HAPPENS". No character learns the spell and no monster casts it; it is the INCANT spell of the
//! Sack Of Elementals (item 766), whose twin the Sack Of Evil casts Summon Hellspawn (target kind 8, summon). The
//! target-kind getter 0x5B3290 now gives 8 for spell 109 (stored 6), so the cast takes the summon path every
//! working summon takes, and its script runs.
//!
//! REVEALER MIST (90) has target kind 6 too and no case in 0x5C10E0 either, so monsters casting it got "NOTHING
//! HAPPENS". It gets kind 4, the kind of Detect Invisible, its neighbour in the monsters' spell lists: 0x5BA900
//! sets only the side for kind 4, so every combatant of the other side is a candidate (kind 5 adds the target's
//! group), and the monsters' spell choice 0x5C95A0 picks a target first only for kinds 1, 3 and 5, through the
//! picker 0x5D2590 and its concealment test, so a reveal spell of kind 5 could not be ordered against a party it
//! cannot see. Destroyer Vortex and Earthquake are kind-4 clouds as well.
//!
//! Alone among the cloud scripts, REVEALER MIST sets no `EFFECTED` (the number of targets, read after a dry run;
//! 1 when unset), so each cast and each round-end recast of its mist reached one party member. It gets
//! `EFFECTED = 100` before its `CLOUD` line, as Detect Invisible, Destroyer Vortex and Earthquake have it (user
//! s43: the whole party).
//!
//! COUNTER-SPELLS: a monster's action 15 answers a spell the party cast this fight with one listed for that spell
//! (SPELLGRP row = spell id, category 13: Invisibility → Detect Invisible, Revealer Mist, True Seeing). 0x5BAC70
//! drew one of the party's last eight casts and then read the entry past them, so monsters answered whatever byte
//! lay there; it now reads the drawn one (0x5BAD81).
//!
//! `spell_scripts` replaces 0x516DC0's entry: a script whose first line is one of those titles gets the bad
//! line corrected in a copy, and the copy runs. Every other script, and every other line, runs as stored.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// Run a script (cdecl: NUL-terminated text, changed in place by `strtok`) → 0 done, -1 stopped at an error.
/// Prologue `push ebp; mov ebp, esp; sub esp, 0x20`.
const RUN_SCRIPT: u32 = 0x0051_6DC0;
const RUN_SCRIPT_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x20];

static RUN_SCRIPT_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// The spell's target kind (thiscall, one stack argument: the spell id; returns SPELLDAT byte +9, `ret 4`).
/// Prologue `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`.
const TARGET_KIND: u32 = 0x005B_3290;
const TARGET_KIND_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
static TARGET_KIND_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Spells stored as special (kind 6) that 0x5C10E0 has no case for: (id, name, the kind they get).
/// Summon Elemental takes the summon path (8); Revealer Mist the whole enemy side (4, as Detect Invisible).
const KIND_SPECIAL: u32 = 6;
const KIND_FIXES: [(u32, &str, u32); 2] = [(109, "Summon Elemental", 8), (90, "Revealer Mist", 4)];
/// Which `KIND_FIXES` entries were logged this run (bit per entry).
static KIND_LOGGED: AtomicU64 = AtomicU64::new(0);

/// The target kind the game should use: the `KIND_FIXES` kind where the data has 6, else the stored one.
pub fn target_kind(spell: u32, stored: u32) -> u32 {
    kind_fix(spell, stored).map_or(stored, |i| KIND_FIXES[i].2)
}

/// The `KIND_FIXES` entry that applies to this spell and stored kind.
fn kind_fix(spell: u32, stored: u32) -> Option<usize> {
    if stored != KIND_SPECIAL {
        return None;
    }
    KIND_FIXES.iter().position(|f| f.0 == spell)
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn target_kind_detour(this: usize, spell: u32) -> u32 {
    type KindFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    // SAFETY: the trampoline runs the game's own getter with the same `this` and argument.
    let stored = unsafe {
        let f: KindFn = std::mem::transmute(TARGET_KIND_TRAMP.load(Ordering::Relaxed));
        f(this, spell)
    };
    guard::call_or(
        ID,
        || {
            let Some(i) = kind_fix(spell, stored) else {
                return stored;
            };
            let (_, name, kind) = KIND_FIXES[i];
            if KIND_LOGGED.fetch_or(1 << i, Ordering::Relaxed) & (1 << i) == 0 {
                grim_runtime::log(&format!(
                    "{ID}: {name} cast with target kind {kind} (stored {stored})"
                ));
            }
            kind
        },
        || stored,
    )
}

#[cfg(target_arch = "x86")]
fn hook_target_kind(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detour has the getter's thiscall signature and cannot panic; the trampoline is stored before
    // the game runs.
    let t = unsafe {
        ctx.hook(
            TARGET_KIND,
            &TARGET_KIND_PROLOGUE,
            target_kind_detour as *const () as usize,
        )?
    };
    TARGET_KIND_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_target_kind(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}
/// The monsters' counter-spell choice 0x5BAC70 (action 15, SPELLGRP category 13 of the *spell's* row) lists the
/// used entries of the combat object's ring of the party's last eight casts (+0x206, 0x26-byte records, spell id
/// first, filled by 0x5BAB40), draws one into [ebp-0x88], then indexes the ring with the loop counter [ebp-0x84]
/// instead (8 after the loop: the byte past the ring). `mov edx, [ebp-0x84]` → `[ebp-0x88]`.
const REVEAL_PICK: u32 = 0x005B_AD81;
const REVEAL_PICK_OLD: [u8; 6] = [0x8B, 0x95, 0x7C, 0xFF, 0xFF, 0xFF];
const REVEAL_PICK_NEW: [u8; 6] = [0x8B, 0x95, 0x78, 0xFF, 0xFF, 0xFF];

/// The cast line of a SPELL order (0x5B97D0, monsters' spells from SPELLGRP categories 5..10 and 13 too) is
/// `@SPELLTAG` entry n, n = SPELLDAT byte +0 of the spell. 35 monster and item spells (Curse, Insanity, Nausea,
/// Web, Beholden, Acid Splash, Firebreath ...) have 0 there, and entry 0 of a text group is the group's own name:
/// the line read "@SPELLTAG". At 0x5B993A, `movzx ecx, byte [eax]; mov [ebp-0x54], ecx` (ECX is reloaded at
/// 0x5B9943); the stub makes a 0 into 1, "[sub] CASTS [des]", and goes on at 0x5B9940.
///
/// A monster's own SPELLGRP row (group = monster id, byte +0x20 + i next to spell i) carries a cast verb for each
/// entry too, which the spell choice 0x5C95A0 reads (0x5B9580 copies it) and drops. Nearly all are 1 (CASTS);
/// seven category-7 entries name the monster's own way (DreamDuster and Siren SING, Torpedo-Bot FIRES CANNONS, Crusher Brother YELLS, Dark Fairy INVOKES, DreamDuster BLOWS KISS).
/// Actions 4/5 (0x5C9D50, 0x5C9F80) keep theirs in +0x3E1 and their line 0x5B9AA0 shows it. The stub asks
/// `cast_tag`: in combat, for a monster, its row's verb for this spell when that verb is not plain CASTS (2 and
/// above); otherwise SPELLDAT's, 0 read as 1.
#[cfg(target_arch = "x86")]
const CAST_TAG: u32 = 0x005B_993A;
#[cfg(target_arch = "x86")]
const CAST_TAG_OLD: [u8; 6] = [0x0F, 0xB6, 0x08, 0x89, 0x4D, 0xAC];
#[cfg(target_arch = "x86")]
const CAST_TAG_BACK: u32 = 0x005B_9940;
#[cfg(target_arch = "x86")]
static CAST_TAG_BACK_VA: AtomicUsize = AtomicUsize::new(0);

/// The combat object (pointer at 0x6C36B8, its one writer 0x4CEA5F); its +0x1FE points at the SPELLGRP table the
/// monsters' spell choice reads (0x5B9580): 0x50-byte groups, 16 spells, 16 categories at +0x10, 16 verbs at
/// +0x20.
const COMBAT_PTR: u32 = 0x006C_36B8;
const COMBAT_SPELLGRP: usize = 0x1FE;
static COMBAT_PTR_VA: AtomicUsize = AtomicUsize::new(0);
const SPELLGRP_SIZE: usize = 0x50;
/// Combatant: +0x18 bit 3 = the monsters' side; +0x20 byte = monster id (= its SPELLGRP group).
const SIDE: usize = 0x18;
const MONSTER_ID: usize = 0x20;
/// `@SPELLTAG` entries 1..56 (1 = "[sub] CASTS [des]").
const TAG_LAST: u32 = 56;
static VERBS_LOGGED: AtomicU64 = AtomicU64::new(0);

/// The verb a monster's SPELLGRP row gives this spell, when it is more than plain CASTS: an entry with the spell
/// in categories 5..10 (the spell actions; 13 is the spell-id rows of counter-spells, 1 and 4 actions 4/5).
pub fn own_verb(row: &[u8], spell: u32) -> Option<u32> {
    (0..16).find_map(|i| {
        let (s, cat, tag) = (row[i] as u32, row[0x10 + i], row[0x20 + i] as u32);
        (s == spell && s != 0 && (5..=10).contains(&cat) && (2..=TAG_LAST).contains(&tag))
            .then_some(tag)
    })
}

/// The cast line's `@SPELLTAG` entry: the monster's own verb, else SPELLDAT's with 0 read as 1.
extern "C" fn cast_tag(caster: usize, combat: u32, spell: u32, stored: u32) -> u32 {
    let plain = if stored == 0 { 1 } else { stored };
    guard::call_or(
        ID,
        || {
            if combat != 1 || caster == 0 || spell > 0xFF {
                return plain;
            }
            // SAFETY: the caster record 0x5B97D0 works on; in combat the combat object and its SPELLGRP table (256
            // groups, the monster id a byte) are loaded.
            let row = unsafe {
                let side = std::ptr::read_unaligned((caster + SIDE) as *const u32);
                if side >> 3 & 1 == 0 {
                    return plain;
                }
                let id = *((caster + MONSTER_ID) as *const u8) as usize;
                let combat = *(COMBAT_PTR_VA.load(Ordering::Relaxed) as *const usize);
                if combat == 0 {
                    return plain;
                }
                let table = std::ptr::read_unaligned((combat + COMBAT_SPELLGRP) as *const usize);
                if table == 0 {
                    return plain;
                }
                (
                    id,
                    std::slice::from_raw_parts(
                        (table + id * SPELLGRP_SIZE) as *const u8,
                        SPELLGRP_SIZE,
                    ),
                )
            };
            let Some(tag) = own_verb(row.1, spell) else {
                return plain;
            };
            let bit = 1u64 << (row.0 & 63);
            if VERBS_LOGGED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                grim_runtime::log(&format!(
                    "{ID}: monster {} casts spell {spell} with its own verb (@SPELLTAG {tag}, was {plain})",
                    row.0
                ));
            }
            tag
        },
        || plain,
    )
}

#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn cast_tag_stub() {
    core::arch::naked_asm!(
        // EAX = the SPELLDAT record; EAX, ECX, EDX are free here (0x5B9940 on reloads them).
        "movzx ecx, byte ptr [eax]",
        "push ecx",
        "push dword ptr [ebp-0x44]", // spell id
        "push dword ptr [ebp-0x5c]", // 1 in combat
        "push dword ptr [ebp+8]",    // the caster
        "call {f}",
        "add esp, 16",
        "mov dword ptr [ebp-0x54], eax",
        "jmp dword ptr [{back}]",
        f = sym cast_tag,
        back = sym CAST_TAG_BACK_VA,
    )
}

#[cfg(target_arch = "x86")]
fn hook_cast_tag(ctx: &mut ModCtx) -> Result<(), String> {
    // The stub returns there: check it holds the instruction it expects (`mov edx, [ebp-0x10]`).
    ctx.patch(CAST_TAG_BACK, &[0x8B, 0x55, 0xF0], &[0x8B, 0x55, 0xF0])?;
    CAST_TAG_BACK_VA.store(ctx.va(CAST_TAG_BACK), Ordering::Relaxed);
    COMBAT_PTR_VA.store(ctx.va(COMBAT_PTR), Ordering::Relaxed);
    // SAFETY: the stub does the two replaced instructions (tag 0 read as 1) with the same registers and frame and
    // jumps back after them; the trampoline is not used.
    unsafe { ctx.hook(CAST_TAG, &CAST_TAG_OLD, cast_tag_stub as *const () as usize)? };
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_cast_tag(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}

/// Which fixes were applied this run (bit per entry of `FIXES`), so each is logged once.
static LOGGED: AtomicU64 = AtomicU64::new(0);
/// Whether the first script of this run was logged (shows the hook runs at all).
static FIRST: AtomicBool = AtomicBool::new(false);

type Fix = (&'static str, &'static str, &'static str, u8);

/// (script title as its first line, the line as stored, the corrected line, which occurrence of the stored line
/// to correct: 0 every one, n only the n-th).
const FIXES: &[Fix] = &[
    (
        "\"SUFFOCATE\"",
        "CLEARCND(HITPOINTS)",
        "CLEARCND(CASTEE,HITPOINTS)",
        0,
    ),
    (
        "\"DETECT INVISIBLE\"",
        "RESULT = ADDCND(CASTEE,INVISIBLE,-DECREASE)",
        "RESULT = ADDCND(CASTEE,INVISIBILITY,-DECREASE)",
        0,
    ),
    (
        "\"DRAIN CLOUD\"",
        "RESULT = ADDCND(CASTEE,VITALITY,-VMG)",
        "RESULT = ADDCND(CASTEE,VITALITY,-VDMG)",
        0,
    ),
    (
        "\"DRAIN CLOUD\"",
        "SETTEXT(FREESLOT(0),TEXT,CASTEE,VMG)",
        "SETTEXT(FREESLOT(0),TEXT,CASTEE,VDMG)",
        0,
    ),
    (
        "\"GLORY TRUMPET\"",
        "ADDCND(CASTEE,MORALE,INCREASE)",
        "ADDCND(CASTEE,SPIRIT,INCREASE)",
        0,
    ),
    (
        "\"POWER NIMBUS\"",
        "ADDCND(CASTEE,MORALE,CURE)",
        "ADDCND(CASTEE,SPIRIT,CURE)",
        0,
    ),
    (
        "\"CRYPT CLARION\"",
        " ADDCND(CASTEE,MORALE,-DOOM)",
        " ADDCND(CASTEE,SPIRIT,-DOOM)",
        0,
    ),
    (
        "\"COMET OF DOOM\"",
        " ADDCND(CASTEE,MORALE,-DOOM)",
        " ADDCND(CASTEE,SPIRIT,-DOOM)",
        0,
    ),
    (
        "\"MAGIC DRINK\"",
        "ADDCND(CASTEE,MORALE,INCREASE)",
        "ADDCND(CASTEE,SPIRIT,INCREASE)",
        0,
    ),
    (
        "\"MAGIC DRAIN\"",
        "ADDMAXCND(CASTER,MAGIC,POWER)",
        "REM ADDMAXCND(CASTER,MAGIC,POWER)",
        0,
    ),
    (
        "\"LIFE DRAIN\"",
        "ADDMAXCND(CASTER,HITPOINTS,POWER)",
        "REM ADDMAXCND(CASTER,HITPOINTS,POWER)",
        0,
    ),
    (
        "\"SHRILL SOUND\"",
        "IFTHEN(ISSUBTYPE(CASTEE,CRYSTAL) & NOT(SAVEVS(CASTEE,SONIC,FULLSAVE))",
        "IFTHEN(ISSUBTYPE(CASTEE,CRYSTAL) & NOT(SAVEVS(CASTEE,SONIC,FULLSAVE)))",
        0,
    ),
    (
        "\"REVEALER MIST\"",
        "RESULT = ADDCND(CASTEE,INVISIBLE,DECREASE)",
        "RESULT = ADDCND(CASTEE,INVISIBILITY,-DECREASE)",
        0,
    ),
    (
        "\"REVEALER MIST\"",
        "CLOUD(POWER,50,0,0)",
        "EFFECTED = 100\r\n\r\nCLOUD(POWER,50,0,0)",
        0,
    ),
    (
        "\"COSMIC GATE\"",
        "SETTEXT(TXTDEAD,(029),CASTEE,DAMAGE)",
        "SETTEXT(TXTDEAD,(029),CASTEE,0)",
        0,
    ),
    (
        "\"HOLY WORD\"",
        "SETTEXT(TXTDEAD,(029),CASTEE,DAMAGE)",
        "SETTEXT(TXTDEAD,(029),CASTEE,0)",
        0,
    ),
    (
        "\"HOLD MONSTERS\"",
        "RESULT=ADDCND(CASTEE,PARALYSIS,DEGREE)",
        "RESULT=ADDCND(CASTEE,PARALYZED,DEGREE)",
        0,
    ),
    (
        "\"HOLD MONSTERS\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,PARALYZED,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"HOLD BEASTS\"",
        "RESULT=ADDCND(CASTEE,PARALYSIS,DEGREE)",
        "RESULT=ADDCND(CASTEE,PARALYZED,DEGREE)",
        0,
    ),
    (
        "\"HOLD BEASTS\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,PARALYZED,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"HOLD UNDEAD\"",
        "RESULT=ADDCND(CASTEE,PARALYSIS,DEGREE)",
        "RESULT=ADDCND(CASTEE,PARALYZED,DEGREE)",
        0,
    ),
    (
        "\"HOLD UNDEAD\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,PARALYZED,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"HOLD\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,BEHOLDEN,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"BEHOLDEN\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,BEHOLDEN,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"DRAGON CONTROL\"",
        "EFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))",
        "EFX(CASTEE,BEHOLDEN,IF(RESULT,0,(014)))",
        0,
    ),
    (
        "\"MENTAL LAW\"",
        "BOOST(CASTEE,MENTAL,POWER*SLICE)",
        "BOOST(CASTEE,3,POWER*SLICE)",
        0,
    ),
    (
        "\"UNIVERSAL LAW\"",
        "BOOST(CASTEE,MENTAL,POWER*SLICE)",
        "BOOST(CASTEE,3,POWER*SLICE)",
        0,
    ),
    (
        "\"AQUAGENESIS\"",
        "SUBCRITTER=PACKBYTES(0,MARINE)",
        "SUBCRITTER=MARINE*256",
        0,
    ),
    (
        "\"SUMMON ELEMENTAL\"",
        "IFTHEN(RAND(1,100)<SPELLSKILL+MODIFIER)",
        "IFTHEN(RAND(1,100)<(SPELLSKILL+MODIFIER))",
        0,
    ),
    (
        "\"SUMMON HELLSPAWN\"",
        "IFTHEN(RAND(1,100)<SPELLSKILL+MODIFIER)",
        "IFTHEN(RAND(1,100)<(SPELLSKILL+MODIFIER))",
        0,
    ),
    (
        "\"SUMMON UNDEAD\"",
        "IFTHEN(RAND(1,25)<SPELLSKILL+MODIFIER)",
        "IFTHEN(RAND(1,25)<(SPELLSKILL+MODIFIER))",
        0,
    ),
    (
        "\"VENTRILOQUISM\"",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) & ATTRIBUTE(CASTEE,IQ)>15)",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) & (ATTRIBUTE(CASTEE,IQ)>15))",
        0,
    ),
    (
        "\"CRYPT CLARION\"",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,HALF)) | ATTRIBUTE(CASTEE,IQ)<20)",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,HALF)) | (ATTRIBUTE(CASTEE,IQ)<20))",
        0,
    ),
    (
        "\"COMET OF DOOM\"",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) | ATTRIBUTE(CASTEE,IQ)<20)",
        "IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) & (ATTRIBUTE(CASTEE,IQ)>19))",
        0,
    ),
    (
        "\"DEATH CLOUD\"",
        "EXIT=ISRACE(CASTEE,GOLEM)",
        "EXIT=ISTYPE(CASTEE,GOLEM)",
        0,
    ),
    (
        "\"SUFFOCATE\"",
        "EXIT=ISSUBTYPE(CASTEE,ELEMENTAL)",
        "EXIT=ISTYPE(CASTEE,ELEMENTAL)",
        0,
    ),
    (
        "\"CRYPT CLARION\"",
        " RES = RESIST(CASTEE,FEAR)",
        " RES = RESIST(CASTEE,MENTAL)",
        0,
    ),
    (
        "\"DEVIL WIND\"",
        "RES = RESIST(CASTEE,FEAR)",
        "RES = RESIST(CASTEE,MENTAL)",
        0,
    ),
    (
        "\"DREAD\"",
        "RES = RESIST(CASTEE,FEAR)",
        "RES = RESIST(CASTEE,MENTAL)",
        0,
    ),
    (
        "\"COMET OF DOOM\"",
        " RES = RESIST(CASTEE,FEAR)",
        " RES = RESIST(CASTEE,MENTAL)",
        0,
    ),
    (
        "\"VENTRILOQUISM\"",
        " RES = RESIST(CASTEE,FEAR)",
        " RES = RESIST(CASTEE,MENTAL)",
        0,
    ),
    (
        "\"SUMMON ELEMENTAL\"",
        "IFTHEN(RAND(1,100)<SPELLSKILL)",
        "IFTHEN(RAND(1,100)>SPELLSKILL)",
        0,
    ),
    (
        "\"SUMMON UNDEAD\"",
        "IFTHEN(RAND(1,25)<SPELLSKILL)",
        "IFTHEN(RAND(1,25)>SPELLSKILL)",
        0,
    ),
    (
        "\"RAINBOW RAYS\"",
        "RESULT=ADDCND(CASTEE,HITPOINTS,DAMAGE)",
        "RESULT=ADDCND(CASTEE,HITPOINTS,-DAMAGE)",
        0,
    ),
    (
        "\"SUMMONING II\"",
        "IFTHEN(RAND(1,100)<SPELLSKILL)",
        "IFTHEN(RAND(1,100)>SPELLSKILL)",
        2,
    ),
];

/// The script with its known bad lines corrected, or `None` if it has none. Lines are compared whole, as
/// stored (the separators `\r` and `\n` are kept); the title is the first line, trailing blanks ignored.
pub fn fix_script(text: &[u8]) -> Option<(Vec<u8>, u64)> {
    let first = text.split(|&c| c == b'\r' || c == b'\n').next()?;
    let title = first.trim_ascii_end();
    let fixes: Vec<(usize, &Fix)> = FIXES
        .iter()
        .enumerate()
        .filter(|(_, f)| f.0.as_bytes() == title)
        .collect();
    if fixes.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() + 64);
    let mut applied = 0u64;
    let mut rest = text;
    // Lines already seen that some row names, with their count (for rows that fix one occurrence only).
    let mut seen: Vec<(&[u8], u8)> = Vec::new();
    while !rest.is_empty() {
        let end = rest
            .iter()
            .position(|&c| c == b'\r' || c == b'\n')
            .unwrap_or(rest.len());
        let (line, tail) = rest.split_at(end);
        let nth = if fixes.iter().any(|(_, f)| f.1.as_bytes() == line) {
            match seen.iter_mut().find(|(l, _)| *l == line) {
                Some((_, n)) => {
                    *n = n.saturating_add(1);
                    *n
                }
                None => {
                    seen.push((line, 1));
                    1
                }
            }
        } else {
            0
        };
        match fixes
            .iter()
            .find(|(_, f)| f.1.as_bytes() == line && (f.3 == 0 || f.3 == nth))
        {
            Some((i, f)) => {
                out.extend_from_slice(f.2.as_bytes());
                applied |= 1u64 << i;
            }
            None => out.extend_from_slice(line),
        }
        let seps = tail
            .iter()
            .take_while(|&&c| c == b'\r' || c == b'\n')
            .count();
        out.extend_from_slice(&tail[..seps]);
        rest = &tail[seps..];
    }
    (applied != 0).then_some((out, applied))
}

extern "C" fn run_script(text: *mut u8) -> u64 {
    let fixed = guard::call_or(
        ID,
        || {
            if text.is_null() {
                return None;
            }
            // SAFETY: the game passes a NUL-terminated copy of the script (0x5BCA60 allocates size + 1).
            let s = unsafe { std::ffi::CStr::from_ptr(text as *const std::ffi::c_char) };
            if !FIRST.swap(true, Ordering::Relaxed) {
                let title = s
                    .to_bytes()
                    .split(|&c| c == b'\r' || c == b'\n')
                    .next()
                    .unwrap_or(b"");
                grim_runtime::log(&format!(
                    "{ID}: first spell script this run: {}",
                    String::from_utf8_lossy(title)
                ));
            }
            let (mut out, applied) = fix_script(s.to_bytes())?;
            out.push(0);
            let new = applied & !LOGGED.fetch_or(applied, Ordering::Relaxed);
            for (i, f) in FIXES.iter().enumerate() {
                if new & (1u64 << i) != 0 {
                    grim_runtime::log(&format!(
                        "{ID}: spell script {} runs with `{}`",
                        f.0,
                        f.2.replace("\r\n\r\n", " / ")
                    ));
                }
            }
            Some(out)
        },
        || None,
    );
    type RunFn = extern "C" fn(*mut u8) -> u64;
    // SAFETY: the trampoline runs the game's own function; the copy lives until it returns (the runner keeps no
    // pointer into the text afterwards: the next run starts `strtok` on its own text).
    let f: RunFn = unsafe { std::mem::transmute(RUN_SCRIPT_TRAMP.load(Ordering::Relaxed)) };
    match fixed {
        Some(mut buf) => f(buf.as_mut_ptr()),
        None => f(text),
    }
}

/// Set once the corrected scripts are in use (the `info` mod shows the corrected lines then).
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn hook(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: `run_script` has the hooked function's cdecl signature; the trampoline is stored before the game
    // runs.
    let t = unsafe {
        ctx.hook(
            RUN_SCRIPT,
            &RUN_SCRIPT_PROLOGUE,
            run_script as *const () as usize,
        )?
    };
    RUN_SCRIPT_TRAMP.store(t, Ordering::Relaxed);
    hook_target_kind(ctx)?;
    ctx.patch(REVEAL_PICK, &REVEAL_PICK_OLD, &REVEAL_PICK_NEW)?;
    hook_cast_tag(ctx)?;
    ON.store(true, Ordering::Relaxed);
    ctx.log("spell scripts with a broken line run corrected (Suffocate, Detect Invisible, Drain Cloud, …)");
    ctx.log("fear spells resisted by Mental, Comet of Doom spares low IQ, summons backfire above the skill");
    ctx.log("Summon Elemental (Sack Of Elementals) summons instead of \"nothing happens\"");
    ctx.log("Revealer Mist (monster spell) reaches the whole party instead of \"nothing happens\"");
    ctx.log("monsters' counter-spells answer a spell the party cast this fight (was one read past the list)");
    ctx.log("a spell with no cast text (Curse, Web, Insanity ...) says \"CASTS\" instead of \"@SPELLTAG\"");
    ctx.log("monsters' cast lines use their own verb where their spell list has one (SINGS, YELLS, FIRES CANNONS ...)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_verb_only_above_casts() {
        let mut row = [0u8; 0x50];
        // DreamDuster-like row: Insanity (194) sung in category 7, a spell with plain CASTS, a category-13 entry.
        row[0] = 194;
        row[0x10] = 7;
        row[0x20] = 33;
        row[1] = 15;
        row[0x11] = 7;
        row[0x21] = 1;
        row[2] = 21;
        row[0x12] = 13;
        row[0x22] = 33;
        assert_eq!(own_verb(&row, 194), Some(33));
        assert_eq!(own_verb(&row, 15), None);
        assert_eq!(own_verb(&row, 21), None);
        assert_eq!(own_verb(&row, 99), None);
        row[0x20] = 57;
        assert_eq!(own_verb(&row, 194), None);
    }

    #[test]
    fn rainbow_rays_damages() {
        let s = b"\"RAINBOW RAYS\"\r\n\r\nRESULT=ADDCND(CASTEE,HITPOINTS,DAMAGE)\r\n\r\nRESULT=ADDCND(CASTEE,CND,DEGREE)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 1);
        assert_eq!(
            out,
            b"\"RAINBOW RAYS\"\r\n\r\nRESULT=ADDCND(CASTEE,HITPOINTS,-DAMAGE)\r\n\r\nRESULT=ADDCND(CASTEE,CND,DEGREE)\r\n"
        );
    }

    #[test]
    fn fixes_only_the_named_line() {
        let s = b"\"SUFFOCATE\"\r\n\r\nEXIT=X\r\n\r\nCLEARCND(HITPOINTS)\r\n\r\nSETTEXT(1)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied, 1);
        assert_eq!(
            out,
            b"\"SUFFOCATE\"\r\n\r\nEXIT=X\r\n\r\nCLEARCND(CASTEE,HITPOINTS)\r\n\r\nSETTEXT(1)\r\n"
        );
    }

    #[test]
    fn other_scripts_untouched() {
        assert!(fix_script(b"\"UNDEAD WARD\"\r\nCLEARCND(HITPOINTS)\r\n").is_none());
        assert!(fix_script(b"\"SUFFOCATE\"\r\nCLEARCND(CASTEE,HITPOINTS)\r\n").is_none());
        assert!(fix_script(b"").is_none());
    }

    #[test]
    fn title_with_trailing_blank_and_two_fixes() {
        let s = b"\"DRAIN CLOUD\" \nRESULT = ADDCND(CASTEE,VITALITY,-VMG)\nSETTEXT(FREESLOT(0),TEXT,CASTEE,VMG)";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            b"\"DRAIN CLOUD\" \nRESULT = ADDCND(CASTEE,VITALITY,-VDMG)\nSETTEXT(FREESLOT(0),TEXT,CASTEE,VDMG)"
        );
    }

    #[test]
    fn table_fits_and_has_no_duplicates() {
        // One bit per row in LOGGED and in fix_script's result.
        assert!(FIXES.len() <= 64);
        for (i, a) in FIXES.iter().enumerate() {
            for b in &FIXES[i + 1..] {
                assert!(
                    !(a.0 == b.0 && a.1 == b.1 && (a.3 == 0 || b.3 == 0 || a.3 == b.3)),
                    "{} {}",
                    a.0,
                    a.1
                );
            }
            // A corrected line must not be another row's stored line of the same script (fixed once only).
            for b in FIXES {
                assert!(!(a.0 == b.0 && a.2 == b.1), "{} {}", a.0, a.2);
            }
        }
    }

    #[test]
    fn revealer_mist_reaches_everyone() {
        let s = b"\"REVEALER MIST\"\r\n\r\nCLOUD(POWER,50,0,0)\r\n\r\nRESULT = ADDCND(CASTEE,INVISIBLE,DECREASE)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            &b"\"REVEALER MIST\"\r\n\r\nEFFECTED = 100\r\n\r\nCLOUD(POWER,50,0,0)\r\n\r\nRESULT = ADDCND(CASTEE,INVISIBILITY,-DECREASE)\r\n"[..]
        );
    }

    #[test]
    fn hold_gets_paralyzed_on_both_lines() {
        let s = b"\"HOLD MONSTERS\"\r\nRESULT=ADDCND(CASTEE,PARALYSIS,DEGREE)\r\nTEXT=X\r\nEFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            b"\"HOLD MONSTERS\"\r\nRESULT=ADDCND(CASTEE,PARALYZED,DEGREE)\r\nTEXT=X\r\nEFX(CASTEE,PARALYZED,IF(RESULT,0,(014)))\r\n"
        );
        // HOLD (a different title, trailing blank) puts the text on BEHOLDEN.
        let (out, _) =
            fix_script(b"\"HOLD\" \r\nEFX(CASTEE,PARALYSIS,IF(RESULT,0,(014)))").unwrap();
        assert_eq!(out, b"\"HOLD\" \r\nEFX(CASTEE,BEHOLDEN,IF(RESULT,0,(014)))");
    }

    #[test]
    fn crypt_clarion_precedence_and_morale() {
        let s = b"\"CRYPT CLARION\"\r\nIFTHEN(NOT(SAVEVS(CASTEE,MENTAL,HALF)) | ATTRIBUTE(CASTEE,IQ)<20)\r\n DOOM=1\r\n ADDCND(CASTEE,MORALE,-DOOM)\r\nENDIF(0)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            b"\"CRYPT CLARION\"\r\nIFTHEN(NOT(SAVEVS(CASTEE,MENTAL,HALF)) | (ATTRIBUTE(CASTEE,IQ)<20))\r\n DOOM=1\r\n ADDCND(CASTEE,SPIRIT,-DOOM)\r\nENDIF(0)\r\n"
        );
    }

    #[test]
    fn comet_follows_its_description_and_fear_reads_mental() {
        let s = b"\"COMET OF DOOM\"\r\nIFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) | ATTRIBUTE(CASTEE,IQ)<20)\r\n RES = RESIST(CASTEE,FEAR)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            b"\"COMET OF DOOM\"\r\nIFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) & (ATTRIBUTE(CASTEE,IQ)>19))\r\n RES = RESIST(CASTEE,MENTAL)\r\n"
        );
        // Unindented in Dread; Devil Wind's other RESIST line (Air) is kept.
        let (out, _) = fix_script(b"\"DREAD\" \r\nRES = RESIST(CASTEE,FEAR)\r\n").unwrap();
        assert_eq!(out, b"\"DREAD\" \r\nRES = RESIST(CASTEE,MENTAL)\r\n");
        let (out, _) =
            fix_script(b"\"DEVIL WIND\"\nRES = RESIST(CASTEE,AIR)\nRES = RESIST(CASTEE,FEAR)\n")
                .unwrap();
        assert_eq!(
            out,
            b"\"DEVIL WIND\"\nRES = RESIST(CASTEE,AIR)\nRES = RESIST(CASTEE,MENTAL)\n"
        );
    }

    #[test]
    fn summoning_ii_turns_only_its_second_roll() {
        let s = b"\"SUMMONING II\"\r\nIFTHEN(RAND(1,100)<SPELLSKILL)\r\n SUMMON(A)\r\nENDIF(0)\r\nIFTHEN(RAND(1,100)<SPELLSKILL)\r\n SUMMON(B)\r\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 1);
        assert_eq!(
            out,
            b"\"SUMMONING II\"\r\nIFTHEN(RAND(1,100)<SPELLSKILL)\r\n SUMMON(A)\r\nENDIF(0)\r\nIFTHEN(RAND(1,100)>SPELLSKILL)\r\n SUMMON(B)\r\n"
        );
        // Summon Elemental: the allied roll gets brackets, the backfire roll turns.
        let s = b"\"SUMMON ELEMENTAL\"\nIFTHEN(RAND(1,100)<SPELLSKILL+MODIFIER)\nIFTHEN(RAND(1,100)<SPELLSKILL)\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert_eq!(
            out,
            b"\"SUMMON ELEMENTAL\"\nIFTHEN(RAND(1,100)<(SPELLSKILL+MODIFIER))\nIFTHEN(RAND(1,100)>SPELLSKILL)\n"
        );
    }

    #[test]
    fn last_rows_have_high_bits() {
        // Rows past 31 still report (the mask is 64 bits wide).
        let s = b"\"SUFFOCATE\"\nEXIT=ISSUBTYPE(CASTEE,ELEMENTAL)\nCLEARCND(HITPOINTS)\n";
        let (out, applied) = fix_script(s).unwrap();
        assert_eq!(applied.count_ones(), 2);
        assert!(applied >> 32 != 0);
        assert_eq!(
            out,
            b"\"SUFFOCATE\"\nEXIT=ISTYPE(CASTEE,ELEMENTAL)\nCLEARCND(CASTEE,HITPOINTS)\n"
        );
    }

    #[test]
    fn only_the_listed_specials_change_target_kind() {
        assert_eq!(target_kind(109, 6), 8);
        assert_eq!(target_kind(109, 8), 8);
        assert_eq!(target_kind(90, 6), 4);
        assert_eq!(target_kind(90, 4), 4);
        assert_eq!(target_kind(90, 5), 5);
        assert_eq!(target_kind(112, 8), 8);
        assert_eq!(target_kind(88, 6), 6);
        assert_eq!(target_kind(32, 4), 4);
        assert!(KIND_FIXES.len() <= 64);
    }

    #[test]
    fn every_fix_changes_its_line() {
        for f in FIXES {
            assert_ne!(f.1, f.2);
            assert!(f.0.starts_with('"') && f.0.ends_with('"'));
        }
    }
}
