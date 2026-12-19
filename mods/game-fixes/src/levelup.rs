//! **Level-ups on demand** (`levelup_on_demand`, on; a taste option, not a bug; notes: docs/re/character.md,
//! "Level-ups on demand"). The game levels characters in one routine, 0x589C10 (thiscall: the screen; no stack
//! arguments): when a living party member's experience (+0x404) reached Next Level (+0x408) it runs the level-up
//! screen 0x588920 for every such member, one after another, as often as each has levels due. It is called from
//! two places only: the exploring screen's per-pass party check (0x5A12E8 in 0x5A1070), which catches experience
//! from scripts, quests and the figurine's LEVELUP, and the end of a won fight (0x5C5620 in 0x5C4FF0).
//!
//! With the option on, both calls go to the mod instead (bytes checked). Neither levels anyone: a character whose
//! experience reached Next Level is "due" (derived from the record, nothing stored). The exploring call tells the
//! player once per character and level ("ZOLTAN CAN GAIN A LEVEL", a line added under the message line's text, the
//! level-up sound); the fight call and loading a game (0x58DA30) make everyone due be told again. Opening a due character's review screen (0x5939E0: a
//! portrait click, the panel's small icon, side-panels' party rows, the character mod's REVIEW SCREEN button)
//! runs that character's level-ups instead, in the game's own screen, with the same calls 0x589C10 makes for one
//! member. Class changes are refused while a level is due (else the experience earned in the old class would buy
//! the new class's cheap first levels): the party menu's CHANGE PROFESSION (0x596950) says why on the message
//! line, the review screen's (0x4F2A60) buzzes.

use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[cfg(target_arch = "x86")]
use super::ID;

/// Set once the option is in.
pub static LEVELUP_ON_DEMAND: AtomicBool = AtomicBool::new(false);

const GAME_PTR: u32 = 0x006C_34B0;
const CHAR_SIZE: usize = 0x43C;
const FLAGS: usize = 0x18;
const NAME: usize = 4;
const EXPERIENCE: usize = 0x404;
const NEXT_LEVEL: usize = 0x408;
/// Game +0x4C10: the play mode (0 = exploring).
const PLAY_MODE: usize = 0x4C10;
/// Exploring screen: +0x2E2 set while it runs (0x5A4159), the message object +0x4FD.
const SCREEN_RUNNING: usize = 0x2E2;
const SCREEN_MSG: usize = 0x4FD;
/// Review screen: the character shown.
const REVIEW_RECORD: usize = 0x1C1;

/// The two calls of the level check 0x589C10 (`call 0x404449`, its thunk).
const EXPLORE_CALL: u32 = 0x005A_12E8;
const EXPLORE_CALL_OLD: [u8; 5] = [0xE8, 0x5C, 0x31, 0xE6, 0xFF];
const FIGHT_CALL: u32 = 0x005C_5620;
const FIGHT_CALL_OLD: [u8; 5] = [0xE8, 0x24, 0xEE, 0xE3, 0xFF];

/// The review screen (thiscall: exploring screen, party index; `ret 4`; EDX:EAX), and the two class changes:
/// the party menu's (thiscall: exploring screen, party index; `ret 4`) and the review screen's button (thiscall:
/// review screen; plain `ret`). All three start `push ebp; mov ebp, esp; push -1`.
const REVIEW: u32 = 0x0059_39E0;
const MENU_CLASS: u32 = 0x0059_6950;
const REVIEW_CLASS: u32 = 0x004F_2A60;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];

/// What 0x589C10 calls around one member's level-ups: cdecl 0x4B91E0(0, 1); the music now (cdecl 0x5B3610) and
/// the music set (cdecl 0x609A40: 1 = level-up, then the saved one back); the level-up (thiscall: screen;
/// character; `ret 4`), then thiscall 0x5EFF70(character; 0x7FF; `ret 4`) and 0x56C4F0(screen).
const PREPARE: u32 = 0x004B_91E0;
const MUSIC_NOW: u32 = 0x005B_3610;
const MUSIC_SET: u32 = 0x0060_9A40;
const LEVEL_UP: u32 = 0x0058_8920;
const REFRESH: u32 = 0x005E_FF70;
const PANELS: u32 = 0x0056_C4F0;
/// Sound (cdecl: id, 1): 0x41 the level-up's, 0x2E the review screen's "no".
const SOUND: u32 = 0x0060_9710;
const SOUND_LEVEL: i32 = 0x41;
const SOUND_NO: i32 = 0x2E;
/// The message line, as traps.rs uses it: 0x610C90 and 0x6113B0 start a message, 0x6118B0 adds a line.
const MSG_A: u32 = 0x0061_0C90;
const MSG_B: u32 = 0x0061_13B0;
const MSG_SHOW: u32 = 0x0061_18B0;
/// The game's key byte and mouse event (every pump pass rewrites them): cleared after a level-up so its closing
/// click doesn't reach the exploring screen.
const KEY_BYTE: u32 = 0x006C_3438;
const MOUSE_EVENT: u32 = 0x006C_3428;
/// One click never runs more level-ups than this (the game's own loop has no cap).
const MAX_LEVELS: u32 = 100;

static REVIEW_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOAD_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Loading a saved game (thiscall: screen, file; `ret 4`; `push ebp; mov ebp, esp; push -1`, chained with
/// quest_bags' hook): the characters due in it are told again.
const LOAD: u32 = 0x0058_DA30;
static MENU_CLASS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static REVIEW_CLASS_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// A level is waiting: in the party (+0x18 bit 1), alive (bit 0), experience at Next Level or more.
pub fn is_due(flags: u32, exp: u32, next: u32) -> bool {
    flags & 3 == 3 && next > 0 && exp >= next
}

/// Record `rec` (a party record's address) has a level waiting for the player, with the option on.
pub fn due(rec: usize) -> bool {
    if !LEVELUP_ON_DEMAND.load(Ordering::Relaxed) || rec == 0 {
        return false;
    }
    // SAFETY: a party record the caller holds (inside the game object's eight records).
    unsafe {
        is_due(
            rd::<u32>(rec + FLAGS),
            rd::<u32>(rec + EXPERIENCE),
            rd::<u32>(rec + NEXT_LEVEL),
        )
    }
}

/// The message for a character whose level is due.
pub fn due_line(name: &[u8]) -> Vec<u8> {
    let mut v = name_bytes(name);
    v.extend_from_slice(b" CAN GAIN A LEVEL");
    v
}

/// The message line holds about 38 characters (centred and cut, not wrapped: critical-items.md).
const LINE_MAX: usize = 36;

/// The message for everyone newly due in one check: names packed into lines ("FLINT, ZOLTAN, AGATHA,"), the
/// last ending "CAN GAIN A LEVEL", so a whole party fits in three lines.
pub fn due_lines(names: &[Vec<u8>]) -> Vec<Vec<u8>> {
    const TAIL: &[u8] = b" CAN GAIN A LEVEL";
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let last = i + 1 == names.len();
        let mut piece = n.clone();
        if !last {
            piece.push(b',');
        }
        if !cur.is_empty() && cur.len() + 1 + piece.len() > LINE_MAX {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(b' ');
        }
        cur.extend(piece);
    }
    if cur.is_empty() {
        return out;
    }
    if cur.len() + TAIL.len() > LINE_MAX {
        out.push(cur);
        out.push(TAIL[1..].to_vec());
    } else {
        cur.extend_from_slice(TAIL);
        out.push(cur);
    }
    out
}

/// The message when a class change is refused.
pub fn class_line(name: &[u8]) -> Vec<u8> {
    let mut v = b"LEVEL UP ".to_vec();
    v.extend(name_bytes(name));
    v.extend_from_slice(b" FIRST");
    v
}

fn name_bytes(name: &[u8]) -> Vec<u8> {
    let n: Vec<u8> = name.iter().take_while(|&&b| b != 0).copied().collect();
    if n.is_empty() { b"SOMEONE".to_vec() } else { n }
}

/// Characters already told about, as (name hash, Next Level): by name, since a marching-order swap moves records.
pub struct Told {
    keys: [u64; 16],
    n: usize,
}

impl Told {
    pub const fn new() -> Self {
        Self {
            keys: [0; 16],
            n: 0,
        }
    }
    pub fn clear(&mut self) {
        self.n = 0;
    }
    /// True the first time `key` is seen (then remembered; the oldest goes when full).
    pub fn first(&mut self, key: u64) -> bool {
        if self.keys[..self.n].contains(&key) {
            return false;
        }
        if self.n == self.keys.len() {
            self.keys.copy_within(1.., 0);
            self.n -= 1;
        }
        self.keys[self.n] = key;
        self.n += 1;
        true
    }
}

impl Default for Told {
    fn default() -> Self {
        Self::new()
    }
}

pub fn told_key(name: &[u8], next: u32) -> u64 {
    // FNV-1a over the name, then the threshold.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in name.iter().take_while(|&&b| b != 0) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (u64::from(next) << 1 | 1)
}

static TOLD: std::sync::Mutex<Told> = std::sync::Mutex::new(Told::new());

unsafe fn rd<T: Copy>(a: usize) -> T {
    // SAFETY: the caller's address.
    unsafe { (a as *const T).read_unaligned() }
}

fn game() -> usize {
    // SAFETY: the game object pointer's address in the exe's data.
    unsafe { rd::<usize>(grim_runtime::va(GAME_PTR)) }
}

fn name_of(rec: usize) -> [u8; 32] {
    let mut n = [0u8; 32];
    for (i, b) in n.iter_mut().enumerate().take(31) {
        // SAFETY: the record's name field, NUL-terminated inside the record.
        *b = unsafe { rd::<u8>(rec + NAME + i) };
        if *b == 0 {
            break;
        }
    }
    n
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    use grim_runtime::guard;

    type Void0 = unsafe extern "thiscall" fn(usize);
    type Show = unsafe extern "thiscall" fn(usize, *const u8, i32, i32, i32, i32) -> i32;
    type Sound = unsafe extern "C" fn(i32, i32);

    fn f<T>(a: u32) -> T {
        // SAFETY: the callers name a routine's address and its convention.
        unsafe { std::mem::transmute_copy::<usize, T>(&grim_runtime::va(a)) }
    }

    /// Text on the exploring screen's message line (a new message, or a line under the shown ones), with a
    /// sound.
    unsafe fn say(screen: usize, text: &[u8], sound: i32, new: bool) {
        // SAFETY: the exploring screen; its message object; the routines' own conventions; the text is copied.
        unsafe {
            let msg = rd::<usize>(screen + SCREEN_MSG);
            if msg == 0 {
                return;
            }
            let mut z = text.to_vec();
            z.push(0);
            f::<Sound>(SOUND)(sound, 1);
            if new {
                f::<Void0>(MSG_A)(msg);
                f::<Void0>(MSG_B)(msg);
            }
            f::<Show>(MSG_SHOW)(msg, z.as_ptr(), 0x15, 1, 0, 0xC);
        }
    }

    /// In place of the exploring pass's level check: tell about characters newly due.
    pub unsafe extern "thiscall" fn explore_check(screen: usize) {
        // SAFETY: the exploring screen the check runs for. Lines are added under what is shown (never a new
        // message): several characters due in one pass all show, and the text that granted the experience stays.
        unsafe { announce(screen, false) }
    }

    /// Characters newly due, each a message line.
    unsafe fn announce(screen: usize, new: bool) {
        guard::call_or(
            ID,
            || {
                let g = game();
                if g == 0 {
                    return;
                }
                let mut names: Vec<Vec<u8>> = Vec::new();
                for i in 0..8 {
                    let rec = g + i * CHAR_SIZE;
                    if !due(rec) {
                        continue;
                    }
                    let name = name_of(rec);
                    // SAFETY: as in `due`.
                    let next = unsafe { rd::<u32>(rec + NEXT_LEVEL) };
                    let first = TOLD
                        .lock()
                        .map(|mut t| t.first(told_key(&name, next)))
                        .unwrap_or(false);
                    if first {
                        names.push(name_bytes(&name));
                        grim_runtime::log(&format!(
                            "{ID}: party member {i}: a level is due (experience {} of {next})",
                            // SAFETY: as above.
                            unsafe { rd::<u32>(rec + EXPERIENCE) }
                        ));
                    }
                }
                for (k, line) in due_lines(&names).iter().enumerate() {
                    // SAFETY: the exploring screen this pass runs for.
                    unsafe { say(screen, line, SOUND_LEVEL, new && k == 0) };
                }
            },
            || (),
        )
    }

    /// In place of the won fight's level check: nobody levels; everyone due is told again, under the victory
    /// lines (the fight routine 0x5C4FF0 runs on the exploring screen: its message object is +0x4FD too).
    pub unsafe extern "thiscall" fn fight_check(screen: usize) {
        if let Ok(mut t) = TOLD.lock() {
            t.clear();
        }
        // SAFETY: the exploring screen the fight ran on.
        unsafe { announce(screen, false) }
    }

    /// A game loaded: forget who was told, so the next exploring check tells everyone due in it.
    pub unsafe extern "thiscall" fn load(screen: usize, file: u32) -> u32 {
        type LoadFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
        // SAFETY: the next hook or the game's load, same arguments.
        let r = unsafe {
            let f: LoadFn = std::mem::transmute(LOAD_TRAMP.load(Ordering::Relaxed));
            f(screen, file)
        };
        if let Ok(mut t) = TOLD.lock() {
            t.clear();
        }
        r
    }

    /// Record `rec`'s level-ups, as 0x589C10 runs them for one member.
    unsafe fn level_one(screen: usize, rec: usize) -> u32 {
        type Prepare = unsafe extern "C" fn(i32, i32) -> u32;
        type MusicNow = unsafe extern "C" fn() -> u32;
        type MusicSet = unsafe extern "C" fn(u32);
        type Level = unsafe extern "thiscall" fn(usize, usize);
        type Refresh = unsafe extern "thiscall" fn(usize, u32);
        let mut n = 0;
        // SAFETY: the routines' own conventions; the exploring screen and a living party record, as the
        // exploring pass passes them to 0x589C10.
        unsafe {
            f::<Prepare>(PREPARE)(0, 1);
            let music = f::<MusicNow>(MUSIC_NOW)();
            f::<MusicSet>(MUSIC_SET)(1);
            while n < MAX_LEVELS && rd::<u32>(rec + EXPERIENCE) >= rd::<u32>(rec + NEXT_LEVEL) {
                f::<Level>(LEVEL_UP)(screen, rec);
                n += 1;
            }
            f::<Refresh>(REFRESH)(rec, 0x7FF);
            f::<Void0>(PANELS)(screen);
            f::<MusicSet>(MUSIC_SET)(music);
            *(grim_runtime::va(KEY_BYTE) as *mut u8) = 0;
            *(grim_runtime::va(MOUSE_EVENT) as *mut u8) = 0;
        }
        n
    }

    /// The review screen: a due character's level-ups instead (exploring only, as the game's own check).
    pub unsafe extern "thiscall" fn review(screen: usize, k: u32) -> u64 {
        type ReviewFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
        let rec = guard::call_or(
            ID,
            || {
                let g = game();
                // SAFETY: the exploring screen the call came from; the game object.
                let ok = g != 0
                    && k < 8
                    && unsafe { rd::<u8>(screen + SCREEN_RUNNING) } != 0
                    && unsafe { rd::<u16>(g + PLAY_MODE) } == 0;
                let rec = g + k as usize * CHAR_SIZE;
                (ok && due(rec)).then_some(rec)
            },
            || None,
        );
        if let Some(rec) = rec {
            // SAFETY: as in `level_one`.
            let n = unsafe { level_one(screen, rec) };
            grim_runtime::log(&format!(
                "{ID}: party member {k}: {n} level-up(s) taken from the review screen"
            ));
            return 0;
        }
        // SAFETY: the next hook or the game's routine, same arguments.
        unsafe {
            let next: ReviewFn = std::mem::transmute(REVIEW_TRAMP.load(Ordering::Relaxed));
            next(screen, k)
        }
    }

    /// The party menu's CHANGE PROFESSION: refused while a level is due.
    pub unsafe extern "thiscall" fn menu_class(screen: usize, k: u32) {
        type ClassFn = unsafe extern "thiscall" fn(usize, u32);
        let rec = guard::call_or(
            ID,
            || {
                let g = game();
                let rec = g + k as usize * CHAR_SIZE;
                (g != 0 && k < 8 && due(rec)).then_some(rec)
            },
            || None,
        );
        if let Some(rec) = rec {
            // SAFETY: the exploring screen the menu runs on.
            unsafe { say(screen, &class_line(&name_of(rec)), SOUND_NO, true) };
            grim_runtime::log(&format!(
                "{ID}: party member {k}: class change refused, a level is due"
            ));
            return;
        }
        // SAFETY: the next hook or the game's routine.
        unsafe {
            let next: ClassFn = std::mem::transmute(MENU_CLASS_TRAMP.load(Ordering::Relaxed));
            next(screen, k)
        }
    }

    /// The review screen's CHANGE PROFESSION: refused (a buzz) while a level is due.
    pub unsafe extern "thiscall" fn review_class(review: usize) {
        type ClassFn = unsafe extern "thiscall" fn(usize);
        // SAFETY: the review screen's character pointer.
        let refuse = guard::call_or(
            ID,
            || due(unsafe { rd::<usize>(review + REVIEW_RECORD) }),
            || false,
        );
        if refuse {
            // SAFETY: the game's sound routine.
            unsafe { f::<Sound>(SOUND)(SOUND_NO, 1) };
            grim_runtime::log(&format!(
                "{ID}: review screen: class change refused, a level is due"
            ));
            return;
        }
        // SAFETY: the next hook or the game's routine.
        unsafe {
            let next: ClassFn = std::mem::transmute(REVIEW_CLASS_TRAMP.load(Ordering::Relaxed));
            next(review)
        }
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    for (at, old, to) in [
        (
            EXPLORE_CALL,
            EXPLORE_CALL_OLD,
            detours::explore_check as *const () as usize,
        ),
        (
            FIGHT_CALL,
            FIGHT_CALL_OLD,
            detours::fight_check as *const () as usize,
        ),
    ] {
        let from = ctx.va(at) as u32;
        let rel = (to as u32).wrapping_sub(from.wrapping_add(5));
        let mut new = [0xE8u8; 5];
        new[1..].copy_from_slice(&rel.to_le_bytes());
        ctx.patch(at, &old, &new)?;
    }
    // SAFETY: thiscall detours with the routines' signatures; trampolines stored before the game runs.
    unsafe {
        let t = ctx.hook(REVIEW, &PROLOGUE, detours::review as *const () as usize)?;
        REVIEW_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            MENU_CLASS,
            &PROLOGUE,
            detours::menu_class as *const () as usize,
        )?;
        MENU_CLASS_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            REVIEW_CLASS,
            &PROLOGUE,
            detours::review_class as *const () as usize,
        )?;
        REVIEW_CLASS_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(LOAD, &PROLOGUE, detours::load as *const () as usize)?;
        LOAD_TRAMP.store(t, Ordering::Relaxed);
    }
    LEVELUP_ON_DEMAND.store(true, Ordering::Relaxed);
    ctx.log(
        "level-ups on demand: no level-up screens after fights; a character whose level is due levels when its \
         review screen is opened (portrait click)",
    );
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_needs_party_alive_and_experience() {
        assert!(is_due(3, 1000, 1000));
        assert!(is_due(0x4000_0003, 5000, 1000));
        assert!(!is_due(3, 999, 1000));
        assert!(!is_due(2, 1000, 1000), "dead");
        assert!(!is_due(1, 1000, 1000), "not in the party");
        assert!(!is_due(3, 0, 0), "empty record");
    }

    #[test]
    fn lines() {
        assert_eq!(due_line(b"ZOLTAN\0junk"), b"ZOLTAN CAN GAIN A LEVEL");
        assert_eq!(class_line(b"FLINT\0"), b"LEVEL UP FLINT FIRST");
        assert_eq!(due_line(b"\0"), b"SOMEONE CAN GAIN A LEVEL");
    }

    #[test]
    fn whole_party_in_three_lines() {
        let n = |s: &str| s.as_bytes().to_vec();
        let party: Vec<Vec<u8>> = [
            "FLINT",
            "ZOLTAN",
            "AGATHA",
            "GALEN",
            "KING KULL",
            "TRYST",
            "ROBIN HOOD",
            "LUCIA",
        ]
        .map(n)
        .to_vec();
        let l = due_lines(&party);
        let t: Vec<String> = l
            .iter()
            .map(|v| String::from_utf8_lossy(v).into())
            .collect();
        assert_eq!(
            t,
            [
                "FLINT, ZOLTAN, AGATHA, GALEN,",
                "KING KULL, TRYST, ROBIN HOOD, LUCIA",
                "CAN GAIN A LEVEL"
            ]
        );
        assert!(l.iter().all(|v| v.len() <= LINE_MAX));
        assert_eq!(due_lines(&[n("ZOLTAN")]), [due_line(b"ZOLTAN")]);
        assert!(due_lines(&[]).is_empty());
        let long = due_lines(&[n("ABCDEFGHIJKLMNOPQRSTUVWX")]);
        assert_eq!(long.len(), 2, "the tail goes on its own line");
    }

    #[test]
    fn told_once_per_name_and_level() {
        let mut t = Told::new();
        let a = told_key(b"ZOLTAN\0x", 1000);
        assert!(t.first(a));
        assert!(!t.first(a));
        assert!(
            !t.first(told_key(b"ZOLTAN\0y", 1000)),
            "bytes after the NUL don't count"
        );
        assert!(t.first(told_key(b"ZOLTAN", 2250)), "the next level is news");
        assert!(t.first(told_key(b"FLINT", 1000)));
        t.clear();
        assert!(t.first(a));
        for i in 0..40 {
            t.first(told_key(b"X", i));
        }
        assert!(t.first(a), "the oldest were dropped");
    }
}
