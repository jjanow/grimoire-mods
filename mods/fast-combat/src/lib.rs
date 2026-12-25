//! fast-combat: one combat speed, from the game's own pace to instant, picked in the game's Configuration screen
//! (COMBAT SPEED) or the manager; important lines stay longer than routine ones; a held key plays a round out at
//! once; the fight can stop when a character falls. Notes: docs/re/combat-timing.md.
//!
//! A round's time goes to the pause after each combat line (0x5A2340, ~1 s, Enter skips it), the waits for an
//! animation to finish (0x58BCA0: one sprite step per 62 ms redraw tick) and screen shakes (62 ms steps). Every one
//! of them times itself on the game clock 0x60D770.
//!
//! - **Message pauses** inside a round (0x5CCDF0) get a length by what the lines since the last pause say: the
//!   lines pass through the pane's "add a line" 0x6114C0 as the game's templates (`[tgt] MISSED`, `CRITICAL
//!   BLOW!!`), which sort them into minor (misses, deflections), routine and major (kills, critical blows, a
//!   character falling) lines. At NORMAL every pause is the game's own; faster speeds divide it, minor lines more
//!   and major ones less (never below 0.6 s, never above the game's own). INSTANT makes each a single pass.
//! - **Animation waits** in a fight: the clock stands still inside the wait and the redraw tick 0x5A1D70 moves it
//!   63 ms per pass (just past one 62 ms step), after a real-time wait of 62 ms × 100 / speed (none at INSTANT).
//!   Every pass then redraws and every sprite takes its next step, so an animation ends where the game's own pace
//!   would have left it, and the wait's 10 s cap counts the same game time as before. music-fix's frame pace is
//!   off meanwhile (`grim_runtime::pace`); the tick's own wait paces the passes.
//! - **The monsters' approach** at a fight's start (0x58BBB0, a busy loop in the encounter set-up) is stepped like an
//!   animation wait outside the round, at the speed (INSTANT counts as 400 %); meetings keep the game's pace.
//! - **Screen shakes** run on a clock at the speed (left out at INSTANT, inside a round).
//! - Outside the round (the orders screen, the encounter's opening lines) the clock is the real one: the orders
//!   screen's timers never race. The opening lines' pauses are divided by the speed (INSTANT counts as 400 %).
//! - **The Configuration row** COMBAT SPEED: the option table (0x6C27B8, 12-byte rows: game.cfg field, value list,
//!   label; −1 ends it) gets a row for field 0x10 (game.cfg +0x40; no direct reference in the exe `[?]` none
//!   through a pointer either) before its
//!   terminator, each time the screen is built (0x4984E0, both from the main menu and the game menu). The field is
//!   set to the current speed then, in the live record and in the screen's backup (CANCEL copies that back); a
//!   different value when the screen's loop (0x499330) returns is the player's choice: it applies at once and is
//!   written to `mods\grimoire-mods.toml` (the old keys removed); the field goes back to 0 before game.cfg is
//!   written.
//! - **Hold key:** while it is down a round plays out instantly (a running pause ends through an Enter written as
//!   the key translation's (0x4B8730) result; the animation steps don't wait).
//! - **Stop on danger:** at each pause of a round the party (by name: records change places by initiative) is
//!   compared with the last look: a character who died, fell unconscious or dropped below `danger_hp_percent` of
//!   their hit points makes that pause wait for Enter (auto-repeats and the first 0.4 s ignored, the hold key doesn't end it); one stop per character and
//!   level a round (badly hurt, then down; a death changes the record over more than one line).
//! - **Stop on lost gear** (`stop_on_lost_gear`): Armor Rot and Weapon Rot (ROTARMOR, ROTWEAPONS in the spell
//!   scripts) destroy worn items and then print "ARMOR WAS DESTROYED!" / "WEAPONS WERE DESTROYED!". After such a
//!   line, the pause compares each party member's worn slots (+0x2DD + 12·slot, slots 0..10, item id word; by
//!   name) with the last pause's: a slot that held an item and now holds another or none makes that pause a
//!   danger-style stop, "NAME LOST EQUIPMENT! (ENTER)". A monster's loss never stops. The items are already gone
//!   when the spell's first line ("EFFECTED BY RUST MAGIC!") shows, so that line's pause keeps the old picture
//!   (rig s106: the first build refreshed it there and never stopped).
//! - `fast_rewards`: after a won fight the game shows VICTORY, the experience and the gold with a 1 s pause after
//!   each (their `push 1000` become `push 1001`, which the pause hook recognises), then the notices 0x576A30,
//!   0x576D40, 0x5789F0, 0x578DC0 with their own pauses (called through wrappers). All divided by the speed
//!   (none at INSTANT). The item window and the level-up screens wait for the player as before.
//! - **Traps** (`traps`): a sprung trap outside a fight runs like a round: its message pauses (Enter ends each),
//!   the trap's animation waits and its screen shake follow the speed (none at INSTANT or with the hold key down),
//!   the lines still go to the log panel. The trap routines: the lock trap spell 0x574810 (a trapped chest or
//!   door: message, animation, the spell's visual and effect), the fall 0x586400 (drop special: damage, a line
//!   and a 1 s pause per character, then broken items) and the area hurt 0x586170 (special 0x586CB0: a saving
//!   throw per character, damage, a line and 1 s; also the lava floor). No danger stops inside a trap (user s107:
//!   nothing to decide). A fight or meeting the trap starts keeps its own pacing (play modes 2, 3, 4).
//! - **Casts outside a fight** (`casts`): a spell cast while exploring (the SPELL action, AUTOHEAL, the fix
//!   mod's FIX) through the normal cast 0x5B97D0, and an item or scroll used through 0x56E7B0, play like a trap:
//!   the cast line's and the effect's message pauses, the visual's animation wait and its screen shake follow the
//!   speed (none at INSTANT or with the hold key down); the lines still go to the log panel. A fight or meeting
//!   keeps its own pacing (play modes 2, 3, 4: the same routines run there for combat casts and items).
//! - **Spell flash:** Blinding Flash and Solar Flare dissolve the 3D view to a colour and back (0x5BC250) on the clock
//!   alone; it follows the speed as the shake does (left out at INSTANT or with the hold key down).
//! - `skip_spell_animations` skips the visual of a cast (0x5BC530: the effect's sprite and its flight; its sound
//!   and screen shake stay). This also applies to spells cast outside combat.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "fast-combat";

pub static MOD: ModDef = ModDef {
    id: "fast-combat",
    about: "One combat speed from the game's own pace to instant, also in the game's Configuration screen (COMBAT SPEED); misses go by quicker than kills; a held key plays a round out at once; the fight can stop when a character falls or loses equipment.",
    enabled: true,
    defaults: "# How fast a fight plays out: \"normal\" (the game's own pace, about 38 s a round), \"fast\" (about twice as\n\
               # fast), \"faster\" (about four times), \"fastest\" (about eight times) or \"instant\" (as fast as the\n\
               # computer draws: about half a second; the log panel keeps every line). Below normal, misses go by\n\
               # quickest and kills, critical blows and a character falling stay longest. Also in the game: SETTINGS\n\
               # (main menu or game menu), COMBAT SPEED; a change there is saved here.\n\
               speed = \"instant\"\n\
               # Hold this key during a round to play it out instantly: \"shift\", \"ctrl\" or \"\" (no key).\n\
               hold_key = \"shift\"\n\
               # Stop the fight until you press Enter when a character dies, falls unconscious or drops below\n\
               # danger_hp_percent of their hit points (at every speed, also with the hold key down).\n\
               stop_on_danger = true\n\
               # The hit point share for stop_on_danger, in percent; 0 = only when a character falls (0 to 90).\n\
               danger_hp_percent = 25\n\
               # Stop the fight until you press Enter when a party member's worn armour, weapon or shield is\n\
               # destroyed (Armor Rot, Weapon Rot), at every speed.\n\
               stop_on_lost_gear = true\n\
               # After a won fight: VICTORY, experience, gold and the new spell/skill and level notices at the\n\
               # combat speed (no pauses at instant). The item window waits for you as before.\n\
               fast_rewards = true\n\
               # A sprung trap (a trapped chest or door, a fall, a hurting special) plays at the combat speed too:\n\
               # its messages, animation and screen shake (no pauses at instant; the log panel keeps the lines).\n\
               traps = true\n\
               # A spell cast or an item or scroll used outside a fight (SPELL, AUTOHEAL, the fix mod's FIX) plays\n\
               # at the combat speed too: its messages, animation and screen shake (none at instant).\n\
               casts = true\n\
               # Skip the animation of a spell being cast (its sound and the screen shake stay). Also outside combat.\n\
               skip_spell_animations = false",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The game's clock, `GetTickCount` through the import table; prologue `push ebp; mov ebp,esp; push esi;
/// mov esi,esp`.
const CLOCK: u32 = 0x0060_D770;
const CLOCK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x56, 0x8B, 0xF4];
/// Global holding the game object; its word +0x4C10 is the play mode (2 = combat, set by 0x5C4FF0). The same
/// global holds the party block: 8 character records of 0x43C bytes from its start.
const GAME_PTR: u32 = 0x006C_34B0;
const MODE: usize = 0x4C10;
const MODE_COMBAT: i16 = 2;
/// Meeting play modes (docs/re/combat.md: meetings run in modes 3 and 4).
const MODE_MEET: i16 = 3;
const MODE_MEET_2: i16 = 4;
/// Spell visual 0x5BC530: `je` past the sprite and its wait when the spell has no graphic (`cmp [ebp-0x1c],0`
/// before it). Made unconditional.
const SPELL_GFX_TEST: u32 = 0x005B_C625;
const SPELL_GFX_OLD: [u8; 6] = [0x0F, 0x84, 0x64, 0x01, 0x00, 0x00];
const SPELL_GFX_SKIP: [u8; 6] = [0xE9, 0x65, 0x01, 0x00, 0x00, 0x90];

/// `push ebp; mov ebp,esp; sub esp,imm8`.
const fn frame_prologue(n: u8) -> [u8; 6] {
    [0x55, 0x8B, 0xEC, 0x83, 0xEC, n]
}
/// `push ebp; mov ebp,esp; push -1` (an exception frame follows; its handler address is relocated).
const SEH_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

/// One round played out (thiscall, no arguments): every combatant's action, from BATTLE back to the orders.
const ROUND: u32 = 0x005C_CDF0;
/// Timed message pause (thiscall, ms; `ret 4`): pump and redraw until the clock passes now + ms; Enter ends it.
const PAUSE: u32 = 0x005A_2340;
/// WaitActiveAnimation (thiscall, sprite id; `ret 4`): pump and redraw until the sprite is idle, 10 s cap.
const ANIM_WAIT: u32 = 0x0058_BCA0;
/// The redraw tick (thiscall, no arguments): redraws when the clock has passed the last redraw + 62 ms; called
/// once per pass by the waits.
const TICK: u32 = 0x005A_1D70;
/// The encounter set-up's (0x5C57E0, its only caller) wait for the 3D view's opening animation (thiscall, no
/// arguments, plain `ret`): calls the redraw tick until the view's flag (+0x4F9 → +0x24) clears, busy, without a
/// message pass. About 0.65 s on the rig (s77), the CPU at 100 % meanwhile.
const INTRO_WAIT: u32 = 0x0058_BBB0;
/// Screen shake (thiscall, step count or -1 for 6..10; `ret 4`).
const SHAKE: u32 = 0x0057_8440;
/// A spell's colour flash (thiscall, the colour; `ret 4`; Blinding Flash and others with visual flag 3, through
/// 0x5BC210): fills the 3D view with the colour, dissolves to it and back to the scene (0x58B9C0, at most 32 steps
/// of 41 ms each time), on the clock alone, without the redraw tick.
const FLASH: u32 = 0x005B_C250;
/// `push ebp; mov ebp,esp; push ecx; mov dword [ebp-4],0xCCCCCCCC`.
const FLASH_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
/// The message pane's "add a line" (thiscall; text, a, b, subst, c; `ret 0x14`). side-panels hooks it too.
const LINE: u32 = 0x0061_14C0;
/// Lays a text out and adds it to a pane (thiscall; text, 3, 1, 0, 0xD as the game's own calls; `ret 0x14`).
const ADD_TEXT: u32 = 0x0061_18B0;
/// The victory branch of the fight routine 0x5C4FF0: `push 1000` before each of its three pauses (after
/// VICTORY, the experience, the gold).
const VICTORY_PAUSES: [u32; 3] = [0x005C_5412, 0x005C_5459, 0x005C_5478];
const PUSH_1000: [u8; 5] = [0x68, 0xE8, 0x03, 0x00, 0x00];
/// What those pushes become: a length no other pause uses, so the pause hook knows them.
const REWARD_MARK: u32 = 1001;
/// Trap routines run outside a fight (thiscall, one argument; `ret 4`; exception-frame prologues): the lock trap
/// spell (a trapped lock's spell by level, reached through the thunk 0x406EC8), the fall of the drop special
/// (thunk 0x402914, from the move handler 0x57C620 and the special dispatcher 0x586CB0) and the area hurt
/// (thunk 0x403904, from 0x586CB0).
const TRAP_SPELL: u32 = 0x0057_4810;
const TRAP_FALL: u32 = 0x0058_6400;
const TRAP_HURT: u32 = 0x0058_6170;
/// The normal cast (thiscall: screen, caster record; `ret 4`; SEH prologue): the cast line and a 1 s pause, the
/// visual 0x5BC530, the effect 0x5BA4D0 (fizzle or the spell's lines, 1 s pauses). Exploring: SPELL 0x590DD0,
/// AUTOHEAL 0x58F500, the fix mod; in a fight the round's cast action.
const CAST: u32 = 0x005B_97D0;
/// Use item (thiscall: screen, character, item; `ret 8`; SEH prologue): scrolls, wands, potions, through the
/// visual 0x5BC530 and the effect; also a fight's use-item action. game-fixes hooks it too (hooks chain).
const USE_ITEM: u32 = 0x0056_E7B0;
/// Record lookup 0x566340 (cdecl: type, entry, size, id), as 0x4280A0 calls it for item definitions (type 0x13,
/// 0x72 bytes).
const RECORD: u32 = 0x0056_6340;
const ITEM_DEFS: u32 = 0x13;
const ITEM_DEF_SIZE: u32 = 0x72;
/// Its calls of the notices: new spells or skills (thunk 0x40907F → 0x5789F0, thiscall (-1, 0), `ret 8`) and
/// levels to gain (thunk 0x4023D8 → 0x578DC0, thiscall (0), `ret 4`).
const NOTICE_SKILLS_CALL: u32 = 0x005C_548C;
const NOTICE_SKILLS: u32 = 0x0040_907F;
const NOTICE_LEVELS_CALL: u32 = 0x005C_5496;
const NOTICE_LEVELS: u32 = 0x0040_23D8;
/// And of the experience (thunk 0x404110 → 0x576A30, thiscall (party, 0x1D, 0x23), `ret 0xC`) and gold (thunk
/// 0x4088DC → 0x576D40, thiscall (gold), `ret 4`) lines, which pause 1000 ms each themselves.
const NOTICE_EXP_CALL: u32 = 0x005C_543F;
const NOTICE_EXP: u32 = 0x0040_4110;
const NOTICE_GOLD_CALL: u32 = 0x005C_5473;
const NOTICE_GOLD: u32 = 0x0040_88DC;
/// The Configuration screen's build (thiscall, the screen object; its +0x94 points at the settings record the
/// rows edit). Prologue `push ebp; mov ebp,esp; push -1`.
const CONFIG_BUILD: u32 = 0x0049_84E0;
/// The screen object's backup of the record (0x80 bytes, copied by its constructor 0x498330), which CANCEL
/// copies back over the live record.
const CONFIG_BACKUP: usize = 0x14;
/// The screen's loop (thiscall, the screen object; returns 1 for ACCEPT): rows edit the live record directly.
/// Prologue `push ebp; mov ebp,esp; push -1`.
const CONFIG_RUN: u32 = 0x0049_9330;
/// The option table's rows (field, value list, label), −1 ends; the last real row (MENU SCREEN) is at 0x6C2860
/// and the terminator at 0x6C286C. 0x6C2878.. (12 bytes) is referenced by nothing: room for the moved terminator.
const OPTION_END: u32 = 0x006C_286C;
/// The settings record (game.cfg) and the field of the new row: +0x40, referenced by nothing in the game.
const CFG_RECORD: u32 = 0x006C_34C0;
const SPEED_FIELD: u32 = 0x10;
/// How far the clock moves per pass inside an animation wait: just past one 62 ms step (the sprite timers
/// compare with `<`).
const STEP_MS: u32 = 63;
/// The game's own time per animation step.
const GAME_STEP_MS: u64 = 62;
/// A pause that waits for Enter (stop on danger): ten minutes.
const DANGER_MS: u32 = 600_000;
/// The shortest pause after a major line below normal speed.
const MAJOR_FLOOR_MS: u32 = 600;

// Party records (side-panels' notes, docs/re/side-panels-data.md).
const REC_SIZE: usize = 0x43C;
const REC_FLAGS: usize = 0x18;
const REC_NAME: usize = 4;
/// Worn slots: 11 of 12 bytes from +0x2DD, the first word the item id (0 = empty).
const REC_WORN: usize = 0x2DD;
const WORN_SLOTS: usize = 11;
const WORN_SIZE: usize = 12;
/// Condition n's current value: short at +0x40 + 0xB·n (1 hit points, 7 unconscious); its maximum at +4.
const fn cond_at(n: usize) -> usize {
    0x40 + 0xB * n
}

// ---- the speed ----

/// The speeds, in the order the Configuration row steps through them. `code` is the value stored in field 0x10
/// (0 = INSTANT, so the game's DEFAULT gives the mod's default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speed {
    pub code: u32,
    pub name: &'static str,
    pub label: &'static str,
    /// Percent of the game's pace; 0 = instant.
    pub pct: u32,
}

pub const SPEEDS: [Speed; 5] = [
    Speed {
        code: 1,
        name: "normal",
        label: "NORMAL",
        pct: 100,
    },
    Speed {
        code: 2,
        name: "fast",
        label: "FAST",
        pct: 200,
    },
    Speed {
        code: 3,
        name: "faster",
        label: "FASTER",
        pct: 400,
    },
    Speed {
        code: 4,
        name: "fastest",
        label: "FASTEST",
        pct: 800,
    },
    Speed {
        code: 0,
        name: "instant",
        label: "INSTANT",
        pct: 0,
    },
];

fn speed_by_code(code: u32) -> Option<Speed> {
    SPEEDS.iter().copied().find(|s| s.code == code)
}

fn speed_by_name(name: &str) -> Option<Speed> {
    let n = name.trim().to_ascii_lowercase();
    SPEEDS.iter().copied().find(|s| s.name == n)
}

/// The settings the single `speed` replaced (removed from the file whenever `speed` is written).
const LEGACY_KEYS: [&str; 3] = ["instant", "speed_percent", "message_pause_ms"];

/// Saves `speed` in the settings file, dropping the keys it replaced (another thread: file work).
fn save_speed(name: &'static str) {
    std::thread::spawn(move || {
        match grim_runtime::config::write_setting(ID, "speed", &format!("\"{name}\""), &LEGACY_KEYS)
        {
            Ok(()) => grim_runtime::log(&format!("{ID}: speed = \"{name}\" saved")),
            Err(e) => grim_runtime::log(&format!("{ID}: speed not saved: {e}")),
        }
    });
}

/// The speed the settings from before the single setting (`instant`, `speed_percent`, `message_pause_ms`) meant.
fn legacy_speed(instant: bool, speed_percent: i64, message_pause_ms: i64) -> Speed {
    let name = if instant {
        match message_pause_ms {
            m if m >= 400 => "fast",
            m if m >= 200 => "faster",
            m if m > 0 => "fastest",
            _ => "instant",
        }
    } else {
        match speed_percent {
            p if p <= 150 => "normal",
            p if p <= 300 => "fast",
            _ => "faster",
        }
    };
    speed_by_name(name).unwrap_or(SPEEDS[4])
}

/// What a combat line is, for its pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Minor = 1,
    Routine = 2,
    Major = 3,
}

/// Sorts a line by the game's template (the `[..]` fields not yet filled in).
pub fn classify(text: &[u8]) -> Kind {
    // A translated template sorts as its English (grim_runtime::text::english).
    let t = String::from_utf8_lossy(&grim_runtime::text::english(text)).to_ascii_uppercase();
    const MAJOR: [&str; 15] = [
        "DESTROYED",
        "SHATTERED",
        "CRITICAL",
        "DOUBLE DAMAGE",
        "TRIPLE DAMAGE",
        "B A C K F I R E",
        "UNCONSCIOUS",
        "PETRIFIED",
        "PARALYZED",
        "DESTINY PREVAILS",
        "SURRENDER",
        "REFLECTED",
        "DIES",
        "SLAIN",
        "KILLED",
    ];
    const MINOR: [&str; 19] = [
        "MISSED",
        "NO EFFECT",
        "DEFLECT",
        "NO PENETRATION",
        "BLOCKED",
        "FAILED",
        "BOUNCED",
        "REPELLED",
        "ABSORBED",
        "PROTECTED FROM",
        "F I Z Z L E",
        "SAVES V",
        "HIDES",
        "IN SHADOWS",
        "ADVANCE",
        "RETREAT",
        "GUARDS",
        "SHIELDS",
        "NOTHING HAPPENS",
    ];
    if MAJOR.iter().any(|w| t.contains(w)) {
        Kind::Major
    } else if MINOR.iter().any(|w| t.contains(w)) {
        Kind::Minor
    } else {
        Kind::Routine
    }
}

/// A round's message pause of the game's `ms` at `pct` (≥ 100; instant is handled by the caller) after lines of
/// `kind`: the game's own at 100, else divided by the speed, minor lines to 2/5 of that, major ones to 3/2 and at
/// least `MAJOR_FLOOR_MS`; never longer than the game's own.
pub fn pause_ms(ms: u32, kind: Kind, pct: u32) -> u32 {
    if pct <= 100 {
        return ms;
    }
    let base = (ms as u64 * 100 / pct as u64) as u32;
    let v = match kind {
        Kind::Minor => base * 2 / 5,
        Kind::Routine => base,
        Kind::Major => (base * 3 / 2).max(MAJOR_FLOOR_MS),
    };
    v.min(ms)
}

/// The real time between two animation steps at `pct` (0 = instant: none).
pub fn step_wait_us(pct: u32) -> u64 {
    if pct == 0 {
        0
    } else {
        GAME_STEP_MS * 1000 * 100 / pct as u64
    }
}

// ---- state ----

static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static CFG_FIELD_VA: AtomicUsize = AtomicUsize::new(0);
static CLOCK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ROUND_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TRAP_SPELL_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TRAP_FALL_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TRAP_HURT_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CAST_TRAMP: AtomicUsize = AtomicUsize::new(0);
static USE_ITEM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
/// Casts and item uses outside a fight logged so far (at most 20 a run).
static N_CASTS: AtomicU32 = AtomicU32::new(0);
static PAUSE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ANIM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TICK_TRAMP: AtomicUsize = AtomicUsize::new(0);
static INTRO_TRAMP: AtomicUsize = AtomicUsize::new(0);
static N_INTROS: AtomicU32 = AtomicU32::new(0);
/// Traps logged so far (at most 20 a run).
static N_TRAPS: AtomicU32 = AtomicU32::new(0);
static SHAKE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static FLASH_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Spell flashes logged so far (at most 5 a run).
static N_FLASHES: AtomicU32 = AtomicU32::new(0);
static LINE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static KEY_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CONFIG_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CONFIG_RUN_TRAMP: AtomicUsize = AtomicUsize::new(0);
static ADD_TEXT_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_BYTE_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_KIND_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_SKILLS_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_LEVELS_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_EXP_VA: AtomicUsize = AtomicUsize::new(0);
static NOTICE_GOLD_VA: AtomicUsize = AtomicUsize::new(0);
/// The current speed's code.
static SPEED_CODE: AtomicU32 = AtomicU32::new(0);
/// The hold key's virtual key (0 = none).
static HOLD_VK: AtomicU32 = AtomicU32::new(0);
static STOP_ON_DANGER: AtomicBool = AtomicBool::new(false);
static DANGER_PCT: AtomicU32 = AtomicU32::new(25);
static STOP_ON_GEAR: AtomicBool = AtomicBool::new(false);
/// The strongest line since the round's last pause: 0 other, 1 "EFFECTED BY RUST MAGIC" (the spell has already
/// destroyed what it destroys, its verdict line follows), 2 "... DESTROYED!".
static GEAR_LINE: AtomicU32 = AtomicU32::new(0);
static FAST_REWARDS: AtomicBool = AtomicBool::new(false);
static TRAPS: AtomicBool = AtomicBool::new(false);
/// Inside a trap routine (only counted with `traps` on).
static IN_TRAP: AtomicU32 = AtomicU32::new(0);
static CASTS: AtomicBool = AtomicBool::new(false);
/// Inside a cast or an item use (only counted with `casts` on).
static IN_CAST: AtomicU32 = AtomicU32::new(0);
/// Inside the round routine.
static IN_ROUND: AtomicU32 = AtomicU32::new(0);
/// Inside an animation wait the mod steps.
static IN_ANIM: AtomicU32 = AtomicU32::new(0);
/// Inside a screen shake or a spell's flash run at the speed: its percent (0 = none).
static SHAKE_PCT: AtomicU32 = AtomicU32::new(0);
/// Inside a round's held message pause (the hold key may end it).
static IN_HELD_PAUSE: AtomicU32 = AtomicU32::new(0);
/// Inside a stop-on-danger pause: when it began (ms since the loader started, 0 = not in one).
static DANGER_SINCE: AtomicU32 = AtomicU32::new(0);
/// Inside one of the after-fight notices.
static IN_NOTICE: AtomicU32 = AtomicU32::new(0);
/// The worst kind of line since the last pause of the round (0 = none).
static LINE_KIND: AtomicU32 = AtomicU32::new(0);
/// The pane the round's lines went to (for the danger line).
static PANE: AtomicUsize = AtomicUsize::new(0);
/// `GRIM_FASTCOMBAT_TRACE` set: lines and pauses to the log (bounded).
static TRACE: AtomicBool = AtomicBool::new(false);
static TRACE_LINES: AtomicU32 = AtomicU32::new(0);
const TRACE_MAX: u32 = 600;
/// Animation waits so far, rounds logged so far, and when the last round ended (for the log lines).
static N_ANIM_WAITS: AtomicU32 = AtomicU32::new(0);
static N_ROUND_LINES: AtomicU32 = AtomicU32::new(0);
static ROUND_END: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// When the last animation step was taken.
static LAST_STEP: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// At most this many round lines a run.
const ROUND_LINES: u32 = 40;
static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn now_ms() -> u32 {
    (EPOCH
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u32)
        .max(1)
}

fn trace(what: &str) {
    if TRACE.load(Ordering::Relaxed) && TRACE_LINES.fetch_add(1, Ordering::Relaxed) < TRACE_MAX {
        grim_runtime::log(&format!("{ID} trace: {what}"));
    }
}

fn speed() -> Speed {
    speed_by_code(SPEED_CODE.load(Ordering::Relaxed)).unwrap_or(SPEEDS[4])
}

/// The speed's percent right now inside a round: 0 (instant) while the hold key is down.
fn round_pct() -> u32 {
    if hold_down() { 0 } else { speed().pct }
}

/// Outside a round (opening lines, rewards, shakes there): instant counts as 400 %.
fn outside_pct() -> u32 {
    match speed().pct {
        0 => 400,
        p => p,
    }
}

#[cfg(target_arch = "x86")]
mod win {
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetAsyncKeyState(key: i32) -> i16;
    }
}

fn hold_down() -> bool {
    let vk = HOLD_VK.load(Ordering::Relaxed);
    if vk == 0 {
        return false;
    }
    #[cfg(target_arch = "x86")]
    {
        // SAFETY: a plain Win32 call.
        unsafe { win::GetAsyncKeyState(vk as i32) < 0 }
    }
    #[cfg(not(target_arch = "x86"))]
    false
}

fn game() -> Option<usize> {
    let at = GAME_PTR_VA.load(Ordering::Relaxed);
    if at == 0 {
        return None;
    }
    // SAFETY: the exe's global.
    let g = unsafe { (at as *const usize).read_volatile() };
    (g != 0).then_some(g)
}

/// A sprung trap or a cast (or item use) outside a round, a fight or a meeting (a fight or a meeting nested inside
/// the routine keeps its own speed).
fn in_trap() -> bool {
    (IN_TRAP.load(Ordering::Relaxed) != 0 || IN_CAST.load(Ordering::Relaxed) != 0)
        && IN_ROUND.load(Ordering::Relaxed) == 0
        && !matches!(play_mode(), Some(MODE_COMBAT | MODE_MEET | MODE_MEET_2))
}

/// The play mode word (2 fight, 3 and 4 meeting).
fn play_mode() -> Option<i16> {
    // SAFETY: the game object, once it exists, holds the mode word.
    game().map(|g| unsafe { ((g + MODE) as *const i16).read_unaligned() })
}

fn in_combat() -> bool {
    play_mode() == Some(MODE_COMBAT)
}

fn rd<T: Copy>(addr: usize) -> T {
    // SAFETY: callers pass live game addresses.
    unsafe { (addr as *const T).read_unaligned() }
}

// ---- the Configuration row ----

/// A value list as the game keeps them: 0x44-byte rows of (value, the value a click moves to, name), −1 ends.
fn value_list() -> Vec<u8> {
    let mut v = Vec::new();
    for (i, s) in SPEEDS.iter().enumerate() {
        let mut row = [0u8; 0x44];
        let next = SPEEDS[(i + 1) % SPEEDS.len()].code;
        row[0..4].copy_from_slice(&s.code.to_le_bytes());
        row[4..8].copy_from_slice(&next.to_le_bytes());
        row[8..8 + s.label.len()].copy_from_slice(s.label.as_bytes());
        v.extend_from_slice(&row);
    }
    let mut end = [0u8; 0x44];
    end[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
    end[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    v.extend_from_slice(&end);
    v
}

static VALUE_LIST: std::sync::OnceLock<Box<[u8]>> = std::sync::OnceLock::new();
static LABEL: &[u8] = b"COMBAT SPEED\0";
static OPTION_END_VA: AtomicUsize = AtomicUsize::new(0);

/// Puts the row before the option table's terminator (again: the game's own start-up code writes the table).
fn add_row() {
    let at = OPTION_END_VA.load(Ordering::Relaxed);
    let Some(list) = VALUE_LIST.get() else { return };
    if at == 0 {
        return;
    }
    let row = [SPEED_FIELD, list.as_ptr() as u32, LABEL.as_ptr() as u32];
    let first: u32 = rd(at);
    if first == SPEED_FIELD {
        return;
    }
    if first != u32::MAX {
        // Not the terminator we know: leave the table alone.
        return;
    }
    // SAFETY: the table's terminator row and the 12 unused bytes after it, in the exe's .data.
    unsafe {
        let p = at as *mut u32;
        p.add(3).write_unaligned(u32::MAX);
        p.add(4).write_unaligned(0);
        p.add(5).write_unaligned(0);
        p.write_unaligned(row[0]);
        p.add(1).write_unaligned(row[1]);
        p.add(2).write_unaligned(row[2]);
    }
}

/// Field 0x10 of the live settings record.
fn cfg_field() -> Option<*mut u32> {
    let at = CFG_FIELD_VA.load(Ordering::Relaxed);
    (at != 0).then_some(at as *mut u32)
}

/// After the Configuration screen's loop: a new value in field 0x10 is the player's choice (ACCEPT keeps the
/// edited record; CANCEL copied the screen's backup back, which holds the speed as it was); apply and save it.
fn sync_config() {
    let Some(f) = cfg_field() else { return };
    // SAFETY: the settings record's field, in the exe's .data.
    let v = unsafe { f.read_volatile() };
    let cur = SPEED_CODE.load(Ordering::Relaxed);
    if v == cur {
        return;
    }
    let Some(s) = speed_by_code(v) else { return };
    SPEED_CODE.store(s.code, Ordering::Relaxed);
    grim_runtime::log(&format!("{ID}: COMBAT SPEED set to {} in the game", s.name));
    save_speed(s.name);
}

// ---- stop on danger ----

/// A character's state for stop on danger: 0 fine, 1 below the hit point share, 2 fallen (dead or unconscious).
pub type Level = u8;
/// Characters by name (party records change places during a fight, by initiative).
type Name = [u8; 16];

/// What the last look saw, and what this round has stopped for already (the highest level per character).
static PARTY_SEEN: Mutex<Vec<(Name, Level)>> = Mutex::new(Vec::new());
static STOPPED: Mutex<Vec<(Name, Level)>> = Mutex::new(Vec::new());

/// The party now: (name, level) per present character.
fn party_now() -> Option<Vec<(Name, Level)>> {
    let g = game()?;
    let th = DANGER_PCT.load(Ordering::Relaxed) as i32;
    let mut v = Vec::with_capacity(8);
    for i in 0..8 {
        let r = g + i * REC_SIZE;
        let flags: u32 = rd(r + REC_FLAGS);
        if flags & 2 == 0 {
            continue;
        }
        let hp = i32::from(rd::<i16>(r + cond_at(1)));
        let max = i32::from(rd::<i16>(r + cond_at(1) + 4));
        let unc = rd::<i16>(r + cond_at(7)) > 0;
        let alive = flags & 1 != 0;
        let level = if !alive || unc {
            2
        } else if th > 0 && max > 0 && hp * 100 < th * max {
            1
        } else {
            0
        };
        v.push((rd::<Name>(r + REC_NAME), level));
    }
    Some(v)
}

/// A comparison's result: the character to stop for (with the new level) and what to remember as seen.
pub type Compared<K> = (Option<(K, Level)>, Vec<(K, Level)>);

/// Compares a look with the last one: the first character whose level rose above both what was seen and what
/// this round already stopped for (recorded in `stopped`), and what to remember as seen (a second character's
/// rise keeps its old level, so the next pause reports it).
pub fn compare<K: PartialEq + Clone>(
    seen: &[(K, Level)],
    now: &[(K, Level)],
    stopped: &mut Vec<(K, Level)>,
) -> Compared<K> {
    let mut hit = None;
    let mut keep = Vec::with_capacity(now.len());
    for (k, lvl) in now {
        let before = seen.iter().find(|(n, _)| n == k).map(|x| x.1);
        let done = stopped.iter().find(|(n, _)| n == k).map_or(0, |x| x.1);
        let rose = before.is_some_and(|b| *lvl > b) && *lvl > done;
        if rose && hit.is_none() {
            hit = Some((k.clone(), *lvl));
            stopped.retain(|(n, _)| n != k);
            stopped.push((k.clone(), *lvl));
            keep.push((k.clone(), *lvl));
        } else if rose {
            keep.push((k.clone(), before.unwrap_or(0)));
        } else {
            keep.push((k.clone(), *lvl));
        }
    }
    (hit, keep)
}

/// Remembers the party as it is and forgets this round's stops (start of a round).
fn look_at_party() {
    if let Some(now) = party_now() {
        if let Ok(mut seen) = PARTY_SEEN.lock() {
            *seen = now;
        }
        if let Ok(mut st) = STOPPED.lock() {
            st.clear();
        }
    }
    GEAR_LINE.store(0, Ordering::Relaxed);
    if let (Some(now), Ok(mut seen)) = (gear_now(), GEAR_SEEN.lock()) {
        *seen = now;
    }
}

// ---- stop on lost gear ----

/// Worn item ids per slot.
pub type Worn = [u16; WORN_SLOTS];
/// The party's worn items at the last pause of the round, by name.
static GEAR_SEEN: Mutex<Vec<(Name, Worn)>> = Mutex::new(Vec::new());

/// 2 for the lines that follow a destroyed item (`@SPELLTEXT` 62, 63), 1 for the rust line before them (61),
/// 0 otherwise; by their English when translated.
pub fn gear_line_kind(text: &[u8]) -> u32 {
    let t = String::from_utf8_lossy(&grim_runtime::text::english(text)).to_ascii_uppercase();
    if t.contains("WAS DESTROYED") || t.contains("WERE DESTROYED") {
        2
    } else if t.contains("RUST MAGIC") {
        1
    } else {
        0
    }
}

/// The party's worn items now.
fn gear_now() -> Option<Vec<(Name, Worn)>> {
    let g = game()?;
    let mut v = Vec::with_capacity(8);
    for i in 0..8 {
        let r = g + i * REC_SIZE;
        let flags: u32 = rd(r + REC_FLAGS);
        if flags & 2 == 0 {
            continue;
        }
        let mut w = [0u16; WORN_SLOTS];
        for (s, id) in w.iter_mut().enumerate() {
            *id = rd(r + REC_WORN + WORN_SIZE * s);
        }
        v.push((rd::<Name>(r + REC_NAME), w));
    }
    Some(v)
}

/// The first character (by key) with a slot that held an item before and holds another or none now.
pub fn gear_lost<K: PartialEq + Clone>(seen: &[(K, Worn)], now: &[(K, Worn)]) -> Option<K> {
    now.iter().find_map(|(k, w)| {
        let (_, old) = seen.iter().find(|(n, _)| n == k)?;
        old.iter()
            .zip(w)
            .any(|(a, b)| *a != 0 && a != b)
            .then(|| k.clone())
    })
}

/// The stop's line for a character whose gear was destroyed.
pub fn gear_line(name: &str) -> String {
    format!("{name} LOST EQUIPMENT! (ENTER)")
}

/// At a pause of the round: remembers the worn items, and after a "destroyed" line names a party member who lost
/// one since. The rust line's pause keeps the old picture: the items are gone before that line shows.
fn gear_check() -> Option<String> {
    // The strongest kind of line since the last pause (a later plain line can't hide a rust or DESTROYED one).
    let line = GEAR_LINE.swap(0, Ordering::Relaxed);
    if line == 1 {
        return None;
    }
    let now = gear_now()?;
    let mut seen = GEAR_SEEN.lock().ok()?;
    let hit = if line == 2 && STOP_ON_GEAR.load(Ordering::Relaxed) {
        gear_lost(&seen, &now)
    } else {
        None
    };
    *seen = now;
    let name = hit?;
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let n = grim_runtime::text::decode(&name[..end]);
    Some(gear_line(&n.to_ascii_uppercase()))
}

/// The stop's line for a character who fell or was badly hurt.
pub fn danger_line(name: &str, fell: bool) -> String {
    if fell {
        format!("{name} IS DOWN! (ENTER)")
    } else {
        format!("{name} IS BADLY HURT! (ENTER)")
    }
}

/// A character who fell or dropped below the share since the last look, not yet stopped for at that level this
/// round: the line to show.
fn danger() -> Option<String> {
    let now = party_now()?;
    let mut seen = PARTY_SEEN.lock().ok()?;
    let mut stopped = STOPPED.lock().ok()?;
    let (hit, keep) = compare(&seen, &now, &mut stopped);
    *seen = keep;
    let (name, lvl) = hit?;
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let n = grim_runtime::text::decode(&name[..end]);
    Some(danger_line(&n.to_ascii_uppercase(), lvl >= 2))
}

/// Adds a line to the round's message pane (game thread).
#[cfg(target_arch = "x86")]
fn say(text: &str) {
    let pane = PANE.load(Ordering::Relaxed);
    let f = ADD_TEXT_VA.load(Ordering::Relaxed);
    if pane == 0 || f == 0 {
        return;
    }
    let mut c = text.as_bytes().to_vec();
    c.push(0);
    type F = unsafe extern "thiscall" fn(usize, *const u8, u32, u32, u32, u32) -> u64;
    // SAFETY: the game's own layout-and-add routine on the pane it just used, with the arguments of its own
    // calls; it copies the text.
    unsafe { std::mem::transmute::<usize, F>(f)(pane, c.as_ptr(), 3, 1, 0, 0xD) };
}

// ---- the clock ----

/// The clock the game sees: real milliseconds, except inside a stepped animation wait (standing still but for one
/// step per pass) and a shake at the speed.
struct Clock {
    started: bool,
    last_real: u32,
    now: u32,
    /// Hundredths of a millisecond not yet added.
    rest: u32,
}

static STATE: Mutex<Clock> = Mutex::new(Clock {
    started: false,
    last_real: 0,
    now: 0,
    rest: 0,
});

impl Clock {
    /// Advances to the real time `real` at `pct`% (0: the time stands) and returns the game's time.
    fn tick(&mut self, real: u32, pct: u32) -> u32 {
        if !self.started {
            self.started = true;
            self.last_real = real;
            self.now = real;
            return real;
        }
        let d = real.wrapping_sub(self.last_real);
        self.last_real = real;
        // A step back (another thread's older reading) or a huge one: let the time stand.
        if d > 0x4000_0000 {
            return self.now;
        }
        let scaled = d as u64 * pct as u64 + self.rest as u64;
        self.now = self.now.wrapping_add((scaled / 100) as u32);
        self.rest = (scaled % 100) as u32;
        self.now
    }

    /// Moves the game's time on by `ms` (never back).
    fn step(&mut self, ms: u32) {
        if self.started {
            self.now = self.now.wrapping_add(ms);
        }
    }
}

/// Replaces the game's clock.
extern "C" fn clock_detour() -> u32 {
    type ClockFn = unsafe extern "C" fn() -> u32;
    // SAFETY: the trampoline runs the original wrapper.
    let real = unsafe {
        let orig: ClockFn = std::mem::transmute(CLOCK_TRAMP.load(Ordering::Relaxed));
        orig()
    };
    guard::call_or(
        ID,
        || {
            let pct = if IN_ANIM.load(Ordering::Relaxed) != 0 {
                0
            } else {
                match SHAKE_PCT.load(Ordering::Relaxed) {
                    0 => 100,
                    p => p,
                }
            };
            match STATE.lock() {
                Ok(mut c) => c.tick(real, pct),
                Err(_) => real,
            }
        },
        || real,
    )
}

// ---- detours ----

/// The round routine: marks the round, looks at the party, logs the first rounds' lengths.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn round_detour(this: usize) -> u64 {
    type F = unsafe extern "thiscall" fn(usize) -> u64;
    guard::call(ID, || {
        look_at_party();
        LINE_KIND.store(0, Ordering::Relaxed);
    });
    IN_ROUND.fetch_add(1, Ordering::Relaxed);
    let t0 = std::time::Instant::now();
    let waits0 = N_ANIM_WAITS.load(Ordering::Relaxed);
    // SAFETY: the trampoline runs the original routine with its own argument.
    let r = unsafe { std::mem::transmute::<usize, F>(ROUND_TRAMP.load(Ordering::Relaxed))(this) };
    IN_ROUND.fetch_sub(1, Ordering::Relaxed);
    guard::call(ID, || {
        if let Ok(mut t) = ROUND_END.lock() {
            *t = Some(std::time::Instant::now());
        }
        if N_ROUND_LINES.fetch_add(1, Ordering::Relaxed) < ROUND_LINES {
            grim_runtime::log(&format!(
                "{ID}: round played out in {} ms ({} animation waits, speed {})",
                t0.elapsed().as_millis(),
                N_ANIM_WAITS.load(Ordering::Relaxed) - waits0,
                speed().name
            ));
        }
    });
    r
}

/// How a pause runs: its length, whether passes run unpaced, whether the hold key may end it, a danger stop.
struct PausePlan {
    ms: u32,
    unpaced: bool,
    held: bool,
    /// Lines of a stop that waits for Enter (none = no stop).
    danger: Vec<String>,
}

fn plan_pause(ms: u32) -> PausePlan {
    let plain = |ms| PausePlan {
        ms,
        unpaced: false,
        held: false,
        danger: Vec::new(),
    };
    if IN_ROUND.load(Ordering::Relaxed) != 0 {
        let kind = match LINE_KIND.swap(0, Ordering::Relaxed) {
            1 => Kind::Minor,
            3 => Kind::Major,
            _ => Kind::Routine,
        };
        let mut stops = Vec::new();
        if STOP_ON_DANGER.load(Ordering::Relaxed)
            && let Some(who) = danger()
        {
            stops.push(who);
        }
        if let Some(who) = gear_check() {
            stops.push(who);
        }
        if !stops.is_empty() {
            return PausePlan {
                ms: DANGER_MS,
                unpaced: false,
                held: false,
                danger: stops,
            };
        }
        let pct = round_pct();
        let out = if pct == 0 { 0 } else { pause_ms(ms, kind, pct) };
        trace(&format!("pause {ms} -> {out} ({kind:?}, {pct}%)"));
        return PausePlan {
            ms: out,
            unpaced: out == 0,
            held: out != 0,
            danger: Vec::new(),
        };
    }
    if in_trap() {
        let out = trap_ms(ms, round_pct());
        trace(&format!("trap pause {ms} -> {out}"));
        return PausePlan {
            ms: out,
            unpaced: out == 0,
            held: out != 0,
            danger: Vec::new(),
        };
    }
    if ms == REWARD_MARK && FAST_REWARDS.load(Ordering::Relaxed) {
        let out = reward_ms(1000);
        return PausePlan {
            unpaced: out == 0,
            ..plain(out)
        };
    }
    if IN_NOTICE.load(Ordering::Relaxed) != 0 {
        let out = reward_ms(ms);
        return PausePlan {
            unpaced: out == 0,
            ..plain(out)
        };
    }
    if in_combat() {
        return plain((ms as u64 * 100 / outside_pct() as u64) as u32);
    }
    plain(ms)
}

/// A pause of `ms` inside a trap at `pct` (0 = instant: none; 100 = the game's own).
pub fn trap_ms(ms: u32, pct: u32) -> u32 {
    match pct {
        0 => 0,
        p => (ms as u64 * 100 / p as u64) as u32,
    }
}

/// A trap routine (thiscall, one argument): counted as a trap while it runs.
#[cfg(target_arch = "x86")]
unsafe fn trap_call(tramp: &AtomicUsize, what: &str, this: usize, arg: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let on = TRAPS.load(Ordering::Relaxed);
    let t = std::time::Instant::now();
    if on {
        IN_TRAP.fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the original routine with its own arguments.
    let r = unsafe { std::mem::transmute::<usize, F>(tramp.load(Ordering::Relaxed))(this, arg) };
    if on {
        IN_TRAP.fetch_sub(1, Ordering::Relaxed);
        if N_TRAPS.fetch_add(1, Ordering::Relaxed) < 20 {
            guard::call(ID, || {
                grim_runtime::log(&format!(
                    "{ID}: trap ({what}, {arg}) played out in {} ms (speed {})",
                    t.elapsed().as_millis(),
                    speed().name
                ));
            });
        }
    }
    r
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn trap_spell_detour(this: usize, arg: u32) -> u64 {
    // SAFETY: same convention as the hooked routine.
    unsafe { trap_call(&TRAP_SPELL_TRAMP, "lock trap spell", this, arg) }
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn trap_fall_detour(this: usize, arg: u32) -> u64 {
    // SAFETY: same convention as the hooked routine.
    unsafe { trap_call(&TRAP_FALL_TRAMP, "fall", this, arg) }
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn trap_hurt_detour(this: usize, arg: u32) -> u64 {
    // SAFETY: same convention as the hooked routine.
    unsafe { trap_call(&TRAP_HURT_TRAMP, "area hurt", this, arg) }
}

/// Starts a cast or item use: counted while it runs (unless in a fight or meeting, where the counter is ignored
/// anyway, and not counted at all with `casts` off). Returns what `cast_done` needs.
fn cast_begin() -> Option<std::time::Instant> {
    if !CASTS.load(Ordering::Relaxed)
        || matches!(play_mode(), Some(MODE_COMBAT | MODE_MEET | MODE_MEET_2))
    {
        return None;
    }
    IN_CAST.fetch_add(1, Ordering::Relaxed);
    Some(std::time::Instant::now())
}

fn cast_done(what: &str, t: Option<std::time::Instant>) {
    let Some(t) = t else { return };
    IN_CAST.fetch_sub(1, Ordering::Relaxed);
    if N_CASTS.fetch_add(1, Ordering::Relaxed) < 20 {
        guard::call(ID, || {
            grim_runtime::log(&format!(
                "{ID}: {what} outside a fight played out in {} ms (speed {})",
                t.elapsed().as_millis(),
                speed().name
            ));
        });
    }
}

/// The normal cast (thiscall: screen, caster record).
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn cast_detour(this: usize, caster: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let t = guard::call_or(ID, cast_begin, || None);
    // SAFETY: the trampoline runs the original routine with its own arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(CAST_TRAMP.load(Ordering::Relaxed))(this, caster)
    };
    cast_done("cast", t);
    r
}

/// Use item (thiscall: screen, character, item).
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn use_item_detour(this: usize, who: u32, item: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32, u32) -> u64;
    let t = guard::call_or(
        ID,
        || {
            if item_opens_page(item) {
                None
            } else {
                cast_begin()
            }
        },
        || None,
    );
    // SAFETY: the trampoline runs the original routine with its own arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(USE_ITEM_TRAMP.load(Ordering::Relaxed))(this, who, item)
    };
    cast_done("item use", t);
    r
}

/// Whether using `item` shows a text page or a map instead of a spell (0x56E7B0 in play modes 0 and 1: class `$`
/// with a page word at +0x14, 0x5A1ED0; class `<` with a map byte at +0x6E, 0x58E8C0 / 0x58E360). Those screens
/// keep their own pace.
fn is_page(class: u8, page: u16, map: u8) -> bool {
    (class == b'$' && page != 0) || (class == b'<' && map != 0)
}

fn item_opens_page(item: u32) -> bool {
    let rec = RECORD_VA.load(Ordering::Relaxed);
    if item == 0 || rec == 0 {
        return false;
    }
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: `item` is the game's item (id word at +0); the lookup is the game's own, as 0x4280A0 calls it, and
    // returns a 0x72-byte definition.
    unsafe {
        let id = *(item as *const u16);
        let def =
            std::mem::transmute::<usize, RecordFn>(rec)(ITEM_DEFS, 0, ITEM_DEF_SIZE, id as u32);
        !def.is_null()
            && is_page(
                *def.add(7),
                (def.add(0x14) as *const u16).read_unaligned(),
                *def.add(0x6E),
            )
    }
}

/// A pause of `ms` after a won fight: none at instant, else divided by the speed.
fn reward_ms(ms: u32) -> u32 {
    match speed().pct {
        0 => 0,
        p => (ms as u64 * 100 / p as u64) as u32,
    }
}

/// The message pause, at the length `plan_pause` gives.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn pause_detour(this: usize, ms: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let plan = guard::call_or(
        ID,
        || plan_pause(ms),
        || PausePlan {
            ms: if ms == REWARD_MARK { 1000 } else { ms },
            unpaced: false,
            held: false,
            danger: Vec::new(),
        },
    );
    let _unpaced = plan.unpaced.then(grim_runtime::pace::unpace);
    if !plan.danger.is_empty() {
        guard::call(ID, || {
            for who in &plan.danger {
                grim_runtime::log(&format!("{ID}: stopped: {who}"));
                say(who);
            }
            // The mod's own line doesn't count for the next pause.
            LINE_KIND.store(0, Ordering::Relaxed);
        });
        DANGER_SINCE.store(now_ms(), Ordering::Relaxed);
    }
    if plan.held {
        IN_HELD_PAUSE.fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the original pause.
    let r = unsafe {
        std::mem::transmute::<usize, F>(PAUSE_TRAMP.load(Ordering::Relaxed))(this, plan.ms)
    };
    if plan.held {
        IN_HELD_PAUSE.fetch_sub(1, Ordering::Relaxed);
    }
    if !plan.danger.is_empty() {
        DANGER_SINCE.store(0, Ordering::Relaxed);
    }
    r
}

/// WaitActiveAnimation: in a fight the clock steps once per pass, at the speed's pace.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn anim_detour(this: usize, id: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    let step = guard::call_or(ID, || in_combat() || in_trap(), || false);
    let _unpaced = step.then(grim_runtime::pace::unpace);
    if step {
        IN_ANIM.fetch_add(1, Ordering::Relaxed);
        N_ANIM_WAITS.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut t) = LAST_STEP.lock() {
            *t = None;
        }
    }
    // SAFETY: the trampoline runs the original wait.
    let r =
        unsafe { std::mem::transmute::<usize, F>(ANIM_TRAMP.load(Ordering::Relaxed))(this, id) };
    if step {
        IN_ANIM.fetch_sub(1, Ordering::Relaxed);
    }
    r
}

/// The encounter's opening animation (the monsters coming closer): in a fight, stepped like an animation wait
/// outside the round (INSTANT counts as 400 %), so it plays at the combat speed and the tick sleeps between steps
/// instead of spinning.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn intro_detour(this: usize) {
    type F = unsafe extern "thiscall" fn(usize);
    let orig = || {
        // SAFETY: the trampoline runs the original wait.
        unsafe { std::mem::transmute::<usize, F>(INTRO_TRAMP.load(Ordering::Relaxed))(this) }
    };
    // A meeting (play mode 3) goes through the same set-up: its opening keeps the game's own pace.
    if !guard::call_or(ID, in_combat, || false) {
        return orig();
    }
    let _unpaced = grim_runtime::pace::unpace();
    IN_ANIM.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut t) = LAST_STEP.lock() {
        *t = None;
    }
    let t = std::time::Instant::now();
    orig();
    IN_ANIM.fetch_sub(1, Ordering::Relaxed);
    if N_INTROS.fetch_add(1, Ordering::Relaxed) < 3 {
        guard::call(ID, || {
            let mode = game().map(|g| rd::<i16>(g + MODE));
            grim_runtime::log(&format!(
                "{ID}: encounter opening animation {} ms (play mode {mode:?}, speed {})",
                t.elapsed().as_millis(),
                speed().name
            ));
        });
    }
}

/// The redraw tick: inside a stepped animation wait, first wait out the step's real time, then move the clock one
/// step (so it redraws and the sprites take their next step).
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn tick_detour(this: usize) {
    type F = unsafe extern "thiscall" fn(usize);
    if IN_ANIM.load(Ordering::Relaxed) != 0 {
        guard::call(ID, || {
            let pct = if IN_ROUND.load(Ordering::Relaxed) != 0 || in_trap() {
                round_pct()
            } else {
                outside_pct()
            };
            let wait = std::time::Duration::from_micros(step_wait_us(pct));
            if let Ok(mut last) = LAST_STEP.lock() {
                if let Some(t) = *last {
                    let due = t + wait;
                    let now = std::time::Instant::now();
                    if due > now {
                        std::thread::sleep((due - now).min(std::time::Duration::from_millis(100)));
                    }
                }
                *last = Some(std::time::Instant::now());
            }
            if let Ok(mut c) = STATE.lock() {
                c.step(STEP_MS);
            }
        });
    }
    // SAFETY: the trampoline runs the original tick.
    unsafe { std::mem::transmute::<usize, F>(TICK_TRAMP.load(Ordering::Relaxed))(this) }
}

/// The percent a screen shake or a spell's flash runs at: `None` (left out) in an instant round, trap or cast, the
/// speed elsewhere in a fight, the game's own pace otherwise.
fn effect_pct() -> Option<u32> {
    if in_trap() || IN_ROUND.load(Ordering::Relaxed) != 0 {
        match round_pct() {
            0 => None,
            p => Some(p),
        }
    } else if !in_combat() {
        Some(100)
    } else {
        Some(outside_pct())
    }
}

/// Runs a shake or flash routine (thiscall, one argument) with the clock at `pct`.
#[cfg(target_arch = "x86")]
unsafe fn effect_call(tramp: &AtomicUsize, this: usize, arg: u32, pct: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    if pct != 100 {
        SHAKE_PCT.store(pct, Ordering::Relaxed);
    }
    // SAFETY: the trampoline runs the original routine with its own argument.
    let r = unsafe { std::mem::transmute::<usize, F>(tramp.load(Ordering::Relaxed))(this, arg) };
    SHAKE_PCT.store(0, Ordering::Relaxed);
    r
}

/// Screen shake: left out in an instant round or trap; elsewhere in a fight or a trap on a clock at the speed.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn shake_detour(this: usize, steps: u32) -> u64 {
    match guard::call_or(ID, effect_pct, || Some(100)) {
        // SAFETY: same convention as the hooked routine.
        Some(pct) => unsafe { effect_call(&SHAKE_TRAMP, this, steps, pct) },
        None => 0,
    }
}

/// A spell's colour flash: as the screen shake. Leaving it out changes nothing else: it only draws, and the next
/// redraw shows the scene.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn flash_detour(this: usize, colour: u32) -> u64 {
    let t = std::time::Instant::now();
    let pct = guard::call_or(ID, effect_pct, || Some(100));
    let r = match pct {
        // SAFETY: same convention as the hooked routine.
        Some(p) => unsafe { effect_call(&FLASH_TRAMP, this, colour, p) },
        None => 0,
    };
    if N_FLASHES.fetch_add(1, Ordering::Relaxed) < 5 {
        guard::call(ID, || {
            grim_runtime::log(&format!(
                "{ID}: spell flash {} (speed {})",
                match pct {
                    Some(_) => format!("played out in {} ms", t.elapsed().as_millis()),
                    None => "left out".into(),
                },
                speed().name
            ));
        });
    }
    r
}

/// The pane's "add a line": inside a round, sorts the line for the next pause.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn line_detour(
    this: usize,
    text: usize,
    a: u32,
    b: u32,
    subst: u32,
    c: u32,
) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32) -> u64;
    if IN_ROUND.load(Ordering::Relaxed) != 0 && text != 0 {
        guard::call(ID, || {
            let mut v = Vec::new();
            for i in 0..200 {
                let ch: u8 = rd(text + i);
                if ch == 0 {
                    break;
                }
                v.push(ch);
            }
            let k = classify(&v);
            LINE_KIND.fetch_max(k as u32, Ordering::Relaxed);
            GEAR_LINE.fetch_max(gear_line_kind(&v), Ordering::Relaxed);
            PANE.store(this, Ordering::Relaxed);
            trace(&format!("line {:?}: {}", k, String::from_utf8_lossy(&v)));
        });
    }
    // SAFETY: the trampoline runs the original with the same arguments.
    unsafe {
        std::mem::transmute::<usize, F>(LINE_TRAMP.load(Ordering::Relaxed))(
            this, text, a, b, subst, c,
        )
    }
}

/// The key translation (once per pump pass, every screen): while the hold key is down a held pause gets an Enter
/// (written as the translated key, so the hold key's own Shift column can't change it); in a danger stop only a
/// fresh Enter after 0.4 s goes on (taken from the stored key, so Enter with Shift down counts too).
#[cfg(target_arch = "x86")]
unsafe extern "C" fn key_detour() {
    type F = unsafe extern "C" fn();
    let vk = KEY_VK_VA.load(Ordering::Relaxed) as *const u32;
    let lp = KEY_LPARAM_VA.load(Ordering::Relaxed) as *const u32;
    // SAFETY: the game's stored key and its lParam, in the exe's .data (game thread).
    let (vk0, lp0) = unsafe { (vk.read_volatile(), lp.read_volatile()) };
    // SAFETY: the trampoline runs the original translation.
    unsafe { std::mem::transmute::<usize, F>(KEY_TRAMP.load(Ordering::Relaxed))() };
    guard::call(ID, || {
        let byte = KEY_BYTE_VA.load(Ordering::Relaxed) as *mut u8;
        let kind = KEY_KIND_VA.load(Ordering::Relaxed) as *mut u32;
        let since = DANGER_SINCE.load(Ordering::Relaxed);
        // SAFETY: the translated key and its kind, in the exe's .data (game thread).
        unsafe {
            if since != 0 {
                let fresh_enter = vk0 == 0x0D && lp0 & (1 << 30) == 0;
                if fresh_enter && now_ms().wrapping_sub(since) >= 400 {
                    byte.write_volatile(0x0D);
                    kind.write_volatile(1);
                } else if byte.read_volatile() == 0x0D {
                    byte.write_volatile(0);
                }
            } else if IN_HELD_PAUSE.load(Ordering::Relaxed) != 0 && hold_down() {
                byte.write_volatile(0x0D);
                kind.write_volatile(1);
            }
        }
    });
}

/// The Configuration screen's build: the COMBAT SPEED row in the table, its field set to the current speed.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn config_detour(this: usize) -> u64 {
    type F = unsafe extern "thiscall" fn(usize) -> u64;
    guard::call(ID, || {
        add_row();
        let code = SPEED_CODE.load(Ordering::Relaxed);
        if let Some(f) = cfg_field() {
            // SAFETY: the settings record's field, in the exe's .data.
            unsafe { f.write_volatile(code) };
        }
        // The screen edits the record at +0x94 (the live one) and keeps a backup at +0x14 that CANCEL copies
        // back: both get the speed.
        let rec: usize = rd(this + 0x94);
        for at in [rec, this + CONFIG_BACKUP] {
            if at != 0 {
                // SAFETY: the live settings record or the screen's backup of it (0x80 bytes each).
                unsafe { ((at + SPEED_FIELD as usize * 4) as *mut u32).write_unaligned(code) };
            }
        }
    });
    // SAFETY: the trampoline runs the original build.
    unsafe { std::mem::transmute::<usize, F>(CONFIG_TRAMP.load(Ordering::Relaxed))(this) }
}

/// The Configuration screen's loop: afterwards the speed it left in field 0x10 is applied and saved.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn config_run_detour(this: usize) -> u64 {
    type F = unsafe extern "thiscall" fn(usize) -> u64;
    // SAFETY: the trampoline runs the original loop.
    let r =
        unsafe { std::mem::transmute::<usize, F>(CONFIG_RUN_TRAMP.load(Ordering::Relaxed))(this) };
    guard::call(ID, || {
        sync_config();
        // Back to the value the game itself leaves there (0) before game.cfg is written: only the mod reads it.
        if let Some(f) = cfg_field() {
            // SAFETY: the settings record's field, in the exe's .data.
            unsafe { f.write_volatile(0) };
        }
    });
    r
}

/// The victory branch's call of the new spell/skill notices.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_skills(this: usize, which: i32, clear: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, i32, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_SKILLS_VA.load(Ordering::Relaxed))(
            this, which, clear,
        )
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the experience line.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_exp(this: usize, party: u32, a: u32, b: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32, u32, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same arguments.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_EXP_VA.load(Ordering::Relaxed))(this, party, a, b)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the gold line.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_gold(this: usize, gold: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same argument.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_GOLD_VA.load(Ordering::Relaxed))(this, gold)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    r
}

/// The victory branch's call of the level notices.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn notice_levels(this: usize, clear: u32) -> u64 {
    type F = unsafe extern "thiscall" fn(usize, u32) -> u64;
    IN_NOTICE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the routine the call went to, with the same argument.
    let r = unsafe {
        std::mem::transmute::<usize, F>(NOTICE_LEVELS_VA.load(Ordering::Relaxed))(this, clear)
    };
    IN_NOTICE.fetch_sub(1, Ordering::Relaxed);
    // The last step of the victory branch before the item window: how long the notices took since the round.
    guard::call(ID, || {
        let since = ROUND_END
            .lock()
            .ok()
            .and_then(|t| *t)
            .map(|t| t.elapsed().as_millis());
        if let Some(ms) = since
            && N_ROUND_LINES.load(Ordering::Relaxed) <= ROUND_LINES
        {
            grim_runtime::log(&format!(
                "{ID}: victory notices done {ms} ms after the last round"
            ));
        }
    });
    r
}

/// `call rel32` at `site` (preferred base) to `to` (live address).
fn call_bytes(ctx: &ModCtx, site: u32, to: usize) -> [u8; 5] {
    let rel = (to as u32).wrapping_sub(ctx.va(site) as u32 + 5);
    let r = rel.to_le_bytes();
    [0xE8, r[0], r[1], r[2], r[3]]
}

fn hold_vk(name: &str) -> Result<u32, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "" => Ok(0),
        "shift" => Ok(0x10),
        "ctrl" | "control" => Ok(0x11),
        other => Err(format!(
            "hold_key = \"{other}\": use \"shift\", \"ctrl\" or \"\""
        )),
    }
}

/// The speed from the settings; settings from before the single setting are read when `speed` is the default.
fn speed_setting(ctx: &ModCtx) -> Result<(Speed, Option<String>), String> {
    let t = ctx.settings();
    let name = t.get("speed").and_then(|v| v.as_str()).unwrap_or("instant");
    let s = speed_by_name(name).ok_or_else(|| {
        format!("speed = \"{name}\": use normal, fast, faster, fastest or instant")
    })?;
    if s.code == 0 && LEGACY_KEYS.iter().any(|k| t.contains_key(*k)) {
        let instant = t.get("instant").and_then(|v| v.as_bool()).unwrap_or(true);
        let pct = t
            .get("speed_percent")
            .and_then(|v| v.as_integer())
            .unwrap_or(400);
        let msg = t
            .get("message_pause_ms")
            .and_then(|v| v.as_integer())
            .unwrap_or(0);
        let l = legacy_speed(instant, pct, msg);
        let note = format!(
            "settings from before 2.7 (instant = {instant}, speed_percent = {pct}, message_pause_ms = {msg}) read as speed = \"{}\"",
            l.name
        );
        return Ok((l, Some(note)));
    }
    Ok((s, None))
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let (s, note) = speed_setting(ctx)?;
    if let Some(n) = note {
        ctx.log(&n);
        // Written once as `speed`, the old keys dropped, so a later choice of instant isn't read as them again.
        save_speed(s.name);
    }
    SPEED_CODE.store(s.code, Ordering::Relaxed);
    let hold = ctx
        .settings()
        .get("hold_key")
        .and_then(|v| v.as_str())
        .unwrap_or("shift")
        .to_string();
    HOLD_VK.store(hold_vk(&hold)?, Ordering::Relaxed);
    STOP_ON_DANGER.store(ctx.bool("stop_on_danger"), Ordering::Relaxed);
    STOP_ON_GEAR.store(ctx.bool("stop_on_lost_gear"), Ordering::Relaxed);
    DANGER_PCT.store(
        ctx.int("danger_hp_percent").unwrap_or(25).clamp(0, 90) as u32,
        Ordering::Relaxed,
    );
    TRAPS.store(ctx.bool("traps"), Ordering::Relaxed);
    CASTS.store(ctx.bool("casts"), Ordering::Relaxed);
    let rewards = ctx.bool("fast_rewards");
    FAST_REWARDS.store(rewards, Ordering::Relaxed);
    TRACE.store(
        std::env::var_os("GRIM_FASTCOMBAT_TRACE").is_some_and(|v| !v.is_empty()),
        Ordering::Relaxed,
    );
    GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(RECORD), Ordering::Relaxed);
    CFG_FIELD_VA.store(
        ctx.va(CFG_RECORD) + SPEED_FIELD as usize * 4,
        Ordering::Relaxed,
    );
    OPTION_END_VA.store(ctx.va(OPTION_END), Ordering::Relaxed);
    ADD_TEXT_VA.store(ctx.va(ADD_TEXT), Ordering::Relaxed);
    KEY_VK_VA.store(ctx.va(grim_runtime::addr::KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(grim_runtime::addr::KEY_LPARAM), Ordering::Relaxed);
    KEY_BYTE_VA.store(ctx.va(grim_runtime::addr::KEY_BYTE), Ordering::Relaxed);
    KEY_KIND_VA.store(ctx.va(grim_runtime::addr::KEY_KIND), Ordering::Relaxed);
    let _ = VALUE_LIST.set(value_list().into_boxed_slice());
    let _ = EPOCH.set(std::time::Instant::now());
    // The table's terminator and the room after it, as the exe has them before start-up fills the table: zeros
    // (filled by 0x675F50 at start-up). Checked when the row goes in.
    // SAFETY: a cdecl function without arguments returning EAX, like the wrapper; the trampoline is stored
    // before the game runs.
    let t = unsafe { ctx.hook(CLOCK, &CLOCK_PROLOGUE, clock_detour as *const () as usize)? };
    CLOCK_TRAMP.store(t, Ordering::Relaxed);
    #[cfg(target_arch = "x86")]
    {
        // SAFETY: each detour has the hooked routine's convention (arguments and `ret n` as listed at the
        // addresses); trampolines are stored before the game runs.
        unsafe {
            let t = ctx.hook(ROUND, &SEH_PROLOGUE, round_detour as *const () as usize)?;
            ROUND_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                PAUSE,
                &frame_prologue(0x24),
                pause_detour as *const () as usize,
            )?;
            PAUSE_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                ANIM_WAIT,
                &frame_prologue(0x24),
                anim_detour as *const () as usize,
            )?;
            ANIM_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                TICK,
                &frame_prologue(0x08),
                tick_detour as *const () as usize,
            )?;
            TICK_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                INTRO_WAIT,
                &frame_prologue(0x08),
                intro_detour as *const () as usize,
            )?;
            INTRO_TRAMP.store(t, Ordering::Relaxed);
            if TRAPS.load(Ordering::Relaxed) {
                let traps: [(u32, &AtomicUsize, usize); 3] = [
                    (
                        TRAP_SPELL,
                        &TRAP_SPELL_TRAMP,
                        trap_spell_detour as *const () as usize,
                    ),
                    (
                        TRAP_FALL,
                        &TRAP_FALL_TRAMP,
                        trap_fall_detour as *const () as usize,
                    ),
                    (
                        TRAP_HURT,
                        &TRAP_HURT_TRAMP,
                        trap_hurt_detour as *const () as usize,
                    ),
                ];
                for (at, tramp, detour) in traps {
                    tramp.store(ctx.hook(at, &SEH_PROLOGUE, detour)?, Ordering::Relaxed);
                }
            }
            if CASTS.load(Ordering::Relaxed) {
                let t = ctx.hook(CAST, &SEH_PROLOGUE, cast_detour as *const () as usize)?;
                CAST_TRAMP.store(t, Ordering::Relaxed);
                let t = ctx.hook(
                    USE_ITEM,
                    &SEH_PROLOGUE,
                    use_item_detour as *const () as usize,
                )?;
                USE_ITEM_TRAMP.store(t, Ordering::Relaxed);
            }
            let t = ctx.hook(SHAKE, &SEH_PROLOGUE, shake_detour as *const () as usize)?;
            SHAKE_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(FLASH, &FLASH_PROLOGUE, flash_detour as *const () as usize)?;
            FLASH_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(LINE, &SEH_PROLOGUE, line_detour as *const () as usize)?;
            LINE_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                grim_runtime::addr::KEY_TRANSLATE,
                &grim_runtime::addr::KEY_TRANSLATE_PROLOGUE,
                key_detour as *const () as usize,
            )?;
            KEY_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                CONFIG_BUILD,
                &SEH_PROLOGUE,
                config_detour as *const () as usize,
            )?;
            CONFIG_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                CONFIG_RUN,
                &SEH_PROLOGUE,
                config_run_detour as *const () as usize,
            )?;
            CONFIG_RUN_TRAMP.store(t, Ordering::Relaxed);
        }
    }
    ctx.log(&format!(
        "combat speed {} (COMBAT SPEED in the Configuration screen); hold key {}; stop on danger {}; stop on lost gear {}; traps {}; casts {}",
        s.name,
        if hold.is_empty() { "none" } else { &hold },
        if STOP_ON_DANGER.load(Ordering::Relaxed) {
            format!("on, below {}%", DANGER_PCT.load(Ordering::Relaxed))
        } else {
            "off".into()
        },
        if STOP_ON_GEAR.load(Ordering::Relaxed) { "on" } else { "off" },
        if TRAPS.load(Ordering::Relaxed) { "at the combat speed" } else { "game's pace" },
        if CASTS.load(Ordering::Relaxed) { "at the combat speed" } else { "game's pace" }
    ));
    #[cfg(target_arch = "x86")]
    if rewards {
        let m = REWARD_MARK.to_le_bytes();
        for at in VICTORY_PAUSES {
            ctx.patch(at, &PUSH_1000, &[0x68, m[0], m[1], m[2], m[3]])?;
        }
        let sites: [(u32, u32, &AtomicUsize, usize); 4] = [
            (
                NOTICE_EXP_CALL,
                NOTICE_EXP,
                &NOTICE_EXP_VA,
                notice_exp as *const () as usize,
            ),
            (
                NOTICE_GOLD_CALL,
                NOTICE_GOLD,
                &NOTICE_GOLD_VA,
                notice_gold as *const () as usize,
            ),
            (
                NOTICE_SKILLS_CALL,
                NOTICE_SKILLS,
                &NOTICE_SKILLS_VA,
                notice_skills as *const () as usize,
            ),
            (
                NOTICE_LEVELS_CALL,
                NOTICE_LEVELS,
                &NOTICE_LEVELS_VA,
                notice_levels as *const () as usize,
            ),
        ];
        for (site, target, slot, wrapper) in sites {
            slot.store(ctx.va(target), Ordering::Relaxed);
            let old = call_bytes(ctx, site, ctx.va(target));
            let new = call_bytes(ctx, site, wrapper);
            ctx.patch(site, &old, &new)?;
        }
        ctx.log("after a won fight: notices at the combat speed");
    }
    if ctx.bool("skip_spell_animations") {
        ctx.patch(SPELL_GFX_TEST, &SPELL_GFX_OLD, &SPELL_GFX_SKIP)?;
        ctx.log("spell animations skipped");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_items_keep_their_pace() {
        assert!(is_page(b'$', 3, 0));
        assert!(is_page(b'<', 0, 2));
        assert!(!is_page(b'$', 0, 0));
        assert!(!is_page(b'<', 5, 0));
        assert!(!is_page(19, 7, 7));
    }

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["speed"].as_str(), Some("instant"));
        assert_eq!(t["hold_key"].as_str(), Some("shift"));
        assert_eq!(t["stop_on_danger"].as_bool(), Some(true));
        assert_eq!(t["danger_hp_percent"].as_integer(), Some(25));
        assert_eq!(t["stop_on_lost_gear"].as_bool(), Some(true));
        assert_eq!(t["skip_spell_animations"].as_bool(), Some(false));
        assert_eq!(t["fast_rewards"].as_bool(), Some(true));
        assert_eq!(t["traps"].as_bool(), Some(true));
        assert_eq!(t["casts"].as_bool(), Some(true));
        assert!(!t.contains_key("instant"));
    }

    #[test]
    fn trap_pauses_follow_speed() {
        assert_eq!(trap_ms(1000, 0), 0);
        assert_eq!(trap_ms(1000, 100), 1000);
        assert_eq!(trap_ms(1000, 400), 250);
        assert_eq!(trap_ms(250, 800), 31);
    }

    #[test]
    fn speeds_cycle_and_name() {
        assert_eq!(speed_by_name("Faster").unwrap().pct, 400);
        assert_eq!(speed_by_code(0).unwrap().name, "instant");
        assert!(speed_by_name("warp").is_none());
        let l = value_list();
        assert_eq!(l.len(), 0x44 * 6);
        // NORMAL (1) moves to FAST (2); INSTANT (0) back to NORMAL.
        assert_eq!(&l[0..8], &[1, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(&l[4 * 0x44..4 * 0x44 + 8], &[0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&l[4 * 0x44 + 8..4 * 0x44 + 15], b"INSTANT");
        assert_eq!(&l[5 * 0x44..5 * 0x44 + 4], &[0xFF; 4]);
    }

    #[test]
    fn legacy_settings() {
        assert_eq!(legacy_speed(true, 400, 0).name, "instant");
        assert_eq!(legacy_speed(true, 400, 300).name, "faster");
        assert_eq!(legacy_speed(true, 400, 150).name, "fastest");
        assert_eq!(legacy_speed(true, 400, 500).name, "fast");
        assert_eq!(legacy_speed(false, 100, 0).name, "normal");
        assert_eq!(legacy_speed(false, 200, 0).name, "fast");
        assert_eq!(legacy_speed(false, 400, 0).name, "faster");
    }

    #[test]
    fn lines_sort() {
        assert_eq!(classify(b"[tgt] MISSED"), Kind::Minor);
        assert_eq!(classify(b"[tgt] MISSED?"), Kind::Minor);
        assert_eq!(classify(b"DEFLECTED!"), Kind::Minor);
        assert_eq!(classify(b"NO EFFECT!"), Kind::Minor);
        assert_eq!(classify(b"NO PENETRATION!"), Kind::Minor);
        assert_eq!(classify(b"[tgt] KILLED"), Kind::Major);
        assert_eq!(classify(b"[des] [num] ([val]%)"), Kind::Routine);
        assert_eq!(classify(b"!! F I Z Z L E !!"), Kind::Minor);
        assert_eq!(classify(b"[sub] ATTACKS [tgt]!"), Kind::Routine);
        assert_eq!(classify(b"[tgt] HIT!!"), Kind::Routine);
        assert_eq!(classify(b"CRITICAL BLOW!!"), Kind::Major);
        assert_eq!(classify(b"[tgt] is Unconscious!"), Kind::Major);
        assert_eq!(classify(b"!! B A C K F I R E !!"), Kind::Major);
    }

    #[test]
    fn pauses_by_kind() {
        // Normal: the game's own.
        assert_eq!(pause_ms(1000, Kind::Minor, 100), 1000);
        assert_eq!(pause_ms(1000, Kind::Routine, 200), 500);
        assert_eq!(pause_ms(1000, Kind::Minor, 200), 200);
        assert_eq!(pause_ms(1000, Kind::Major, 200), 750);
        assert_eq!(pause_ms(1000, Kind::Major, 800), 600);
        // Never longer than the game's own.
        assert_eq!(pause_ms(250, Kind::Major, 400), 250);
        assert_eq!(pause_ms(1000, Kind::Routine, 800), 125);
    }

    #[test]
    fn danger_by_name_and_level() {
        let mut st = Vec::new();
        // Records swapped places: no event.
        let (h, keep) = compare(&[("a", 0), ("b", 1)], &[("b", 1), ("a", 0)], &mut st);
        assert_eq!(h, None);
        assert_eq!(keep, [("b", 1), ("a", 0)]);
        // Hurt, then fallen in the same round: two stops; fallen again (dead after unconscious): none.
        let (h, keep) = compare(&keep, &[("b", 1), ("a", 1)], &mut st);
        assert_eq!(h, Some(("a", 1)));
        let (h, keep) = compare(&keep, &[("b", 1), ("a", 2)], &mut st);
        assert_eq!(h, Some(("a", 2)));
        let (h, keep) = compare(&keep, &[("b", 1), ("a", 2)], &mut st);
        assert_eq!(h, None);
        // Healed and hurt again in the round: already stopped at that level.
        let (h, keep) = compare(&keep, &[("b", 1), ("a", 0)], &mut st);
        assert_eq!(h, None);
        let (h, _) = compare(&keep, &[("b", 1), ("a", 1)], &mut st);
        assert_eq!(h, None);
        // Two at once: the first now, the second at the next look.
        let mut st = Vec::new();
        let (h, keep) = compare(&[("a", 0), ("b", 0)], &[("a", 2), ("b", 2)], &mut st);
        assert_eq!(h, Some(("a", 2)));
        assert_eq!(keep, [("a", 2), ("b", 0)]);
        let (h, _) = compare(&keep, &[("a", 2), ("b", 2)], &mut st);
        assert_eq!(h, Some(("b", 2)));
        // Someone who joined mid-round: no event.
        let (h, _) = compare(&[("a", 0)], &[("a", 0), ("c", 2)], &mut Vec::new());
        assert_eq!(h, None);
    }

    #[test]
    fn lost_gear() {
        assert_eq!(gear_line_kind(b"ARMOR WAS DESTROYED!"), 2);
        assert_eq!(gear_line_kind(b"WEAPONS WERE DESTROYED!"), 2);
        assert_eq!(gear_line_kind(b"[tgt] EFFECTED BY RUST MAGIC!"), 1);
        assert_eq!(gear_line_kind(b"NO EFFECT!"), 0);
        let mut w = [0u16; WORN_SLOTS];
        w[0] = 12;
        w[6] = 40;
        let seen = vec![("A", w), ("B", w)];
        assert_eq!(gear_lost(&seen, &seen), None);
        // A slot that was empty and now holds something: not a loss.
        let mut more = w;
        more[1] = 5;
        assert_eq!(gear_lost(&seen, &[("A", more), ("B", w)]), None);
        let mut lost = w;
        lost[0] = 0;
        assert_eq!(gear_lost(&seen, &[("A", w), ("B", lost)]), Some("B"));
        // Records change places: by name.
        assert_eq!(gear_lost(&seen, &[("B", lost), ("A", w)]), Some("B"));
        // Someone not seen before (joined mid-fight): nothing to compare.
        assert_eq!(gear_lost(&seen, &[("C", lost)]), None);
        let mut swapped = w;
        swapped[6] = 41;
        assert_eq!(gear_lost(&seen, &[("A", swapped)]), Some("A"));
        assert_eq!(gear_line("FLINT"), "FLINT LOST EQUIPMENT! (ENTER)");
    }

    #[test]
    fn step_waits() {
        assert_eq!(step_wait_us(0), 0);
        assert_eq!(step_wait_us(100), 62_000);
        assert_eq!(step_wait_us(400), 15_500);
    }

    #[test]
    fn hold_keys() {
        assert_eq!(hold_vk("Shift"), Ok(0x10));
        assert_eq!(danger_line("FLINT", true), "FLINT IS DOWN! (ENTER)");
        assert_eq!(danger_line("FLINT", false), "FLINT IS BADLY HURT! (ENTER)");
        assert_eq!(hold_vk(""), Ok(0));
        assert!(hold_vk("alt").is_err());
    }

    #[test]
    fn clock_stands_in_animation_waits_but_steps() {
        let mut c = Clock {
            started: false,
            last_real: 0,
            now: 0,
            rest: 0,
        };
        assert_eq!(c.tick(1000, 100), 1000);
        assert_eq!(c.tick(1500, 0), 1000);
        c.step(STEP_MS);
        assert_eq!(c.tick(1600, 0), 1063);
        assert_eq!(c.tick(1610, 100), 1073);
    }

    #[test]
    fn clock_runs_faster_and_never_back() {
        let mut c = Clock {
            started: false,
            last_real: 0,
            now: 0,
            rest: 0,
        };
        assert_eq!(c.tick(1000, 100), 1000);
        assert_eq!(c.tick(1200, 200), 1400);
        assert_eq!(c.tick(1100, 100), 1400);
        let mut w = Clock {
            started: true,
            last_real: u32::MAX - 10,
            now: u32::MAX - 10,
            rest: 0,
        };
        assert_eq!(w.tick(9, 100), 9);
    }
}
