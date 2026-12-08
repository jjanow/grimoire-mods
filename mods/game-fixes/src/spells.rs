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
//! - GLORY TRUMPET, POWER NIMBUS: `ADDCND(CASTEE,MORALE,…)`, and no MORALE exists to the interpreter: the fear
//!   cure (Glory Trumpet) and the magic restore (Power Nimbus) after it never run. CRYPT CLARION, COMET OF DOOM
//!   and MAGIC DRINK end on the same line (only the morale change is lost; what MORALE was meant to be, `[?]`).
//! - COSMIC GATE, HOLY WORD: the "BANISHED!" message reads an unset `DAMAGE` (the kill itself happens before it).
//!
//! `spell_scripts` replaces 0x516DC0's entry: a script whose first line is one of those titles gets the bad
//! line corrected (MORALE lines are turned into remarks) in a copy, and the copy runs. Every other script, and
//! every other line, runs as stored.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Run a script (cdecl: NUL-terminated text, changed in place by `strtok`) → 0 done, -1 stopped at an error.
/// Prologue `push ebp; mov ebp, esp; sub esp, 0x20`.
const RUN_SCRIPT: u32 = 0x0051_6DC0;
const RUN_SCRIPT_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x20];

static RUN_SCRIPT_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Which fixes were applied this run (bit per entry of `FIXES`), so each is logged once.
static LOGGED: AtomicU32 = AtomicU32::new(0);
/// Whether the first script of this run was logged (shows the hook runs at all).
static FIRST: AtomicBool = AtomicBool::new(false);

/// (script title as its first line, the line as stored, the corrected line).
const FIXES: &[(&str, &str, &str)] = &[
    (
        "\"SUFFOCATE\"",
        "CLEARCND(HITPOINTS)",
        "CLEARCND(CASTEE,HITPOINTS)",
    ),
    (
        "\"DETECT INVISIBLE\"",
        "RESULT = ADDCND(CASTEE,INVISIBLE,-DECREASE)",
        "RESULT = ADDCND(CASTEE,INVISIBILITY,-DECREASE)",
    ),
    (
        "\"DRAIN CLOUD\"",
        "RESULT = ADDCND(CASTEE,VITALITY,-VMG)",
        "RESULT = ADDCND(CASTEE,VITALITY,-VDMG)",
    ),
    (
        "\"DRAIN CLOUD\"",
        "SETTEXT(FREESLOT(0),TEXT,CASTEE,VMG)",
        "SETTEXT(FREESLOT(0),TEXT,CASTEE,VDMG)",
    ),
    (
        "\"GLORY TRUMPET\"",
        "ADDCND(CASTEE,MORALE,INCREASE)",
        "REM ADDCND(CASTEE,MORALE,INCREASE)",
    ),
    (
        "\"POWER NIMBUS\"",
        "ADDCND(CASTEE,MORALE,CURE)",
        "REM ADDCND(CASTEE,MORALE,CURE)",
    ),
    (
        "\"CRYPT CLARION\"",
        " ADDCND(CASTEE,MORALE,-DOOM)",
        " REM ADDCND(CASTEE,MORALE,-DOOM)",
    ),
    (
        "\"COMET OF DOOM\"",
        " ADDCND(CASTEE,MORALE,-DOOM)",
        " REM ADDCND(CASTEE,MORALE,-DOOM)",
    ),
    (
        "\"MAGIC DRINK\"",
        "ADDCND(CASTEE,MORALE,INCREASE)",
        "REM ADDCND(CASTEE,MORALE,INCREASE)",
    ),
    (
        "\"COSMIC GATE\"",
        "SETTEXT(TXTDEAD,(029),CASTEE,DAMAGE)",
        "SETTEXT(TXTDEAD,(029),CASTEE,0)",
    ),
    (
        "\"HOLY WORD\"",
        "SETTEXT(TXTDEAD,(029),CASTEE,DAMAGE)",
        "SETTEXT(TXTDEAD,(029),CASTEE,0)",
    ),
];

/// The script with its known bad lines corrected, or `None` if it has none. Lines are compared whole, as
/// stored (the separators `\r` and `\n` are kept); the title is the first line, trailing blanks ignored.
fn fix_script(text: &[u8]) -> Option<(Vec<u8>, u32)> {
    let first = text.split(|&c| c == b'\r' || c == b'\n').next()?;
    let title = first.trim_ascii_end();
    let fixes: Vec<(usize, &(&str, &str, &str))> = FIXES
        .iter()
        .enumerate()
        .filter(|(_, f)| f.0.as_bytes() == title)
        .collect();
    if fixes.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() + 64);
    let mut applied = 0u32;
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest
            .iter()
            .position(|&c| c == b'\r' || c == b'\n')
            .unwrap_or(rest.len());
        let (line, tail) = rest.split_at(end);
        match fixes.iter().find(|(_, f)| f.1.as_bytes() == line) {
            Some((i, f)) => {
                out.extend_from_slice(f.2.as_bytes());
                applied |= 1 << i;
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
                if new & (1 << i) != 0 {
                    grim_runtime::log(&format!("{ID}: spell script {} runs with `{}`", f.0, f.2));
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
    ctx.log("spell scripts with a broken line run corrected (Suffocate, Detect Invisible, Drain Cloud, …)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn every_fix_changes_its_line() {
        for f in FIXES {
            assert_ne!(f.1, f.2);
            assert!(f.0.starts_with('"') && f.0.ends_with('"'));
        }
    }
}
