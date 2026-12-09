//! `cast_last_spell`: one key casts a character's last spell again, exploring and in combat (community R14;
//! docs/re/spell-window.md, "Cast last spell").
//!
//! The game remembers each character's last spell, one for exploring (record +0x3CD spell, +0x3D1 power) and one
//! for combat (+0x3D9, +0x3DD: the SPELL order's own fields, cleared by any other action and by the order check
//! when the magic runs short, so combat SPELL orders are also noted here by character name while they hold). The
//! SPELL action's state builder 0x58EB50 copies the spell into the CHOOSE SPELL window, but without selecting its
//! list row, so CAST stays disabled until the spell is clicked again. The key performs SPELL for one character,
//! as the icon does, with two hooks armed:
//! - after the state builder: the spell, the power of the mode (combat's own power) and the spell's school; a
//!   power the character's spell points no longer cover is left open;
//! - the window's run 0x60C3F0: when the spell is known and its power is covered, the window is not run and
//!   answers CAST at once, so the handler goes on to its target list and casts (exploring) or gives the order
//!   (combat). With the power left open the window runs on the spell (row selected, dice with their costs).
//!   Without a last spell the window opens as the SPELL action opens it.
//!
//! Which character: the one whose panel holds the pointer; else, exploring, the first with a last spell to cast;
//! in combat the first who can act, has no order yet and has a last combat spell. In combat a character the key
//! leaves without a SPELL order (CANCEL, a spell not castable here) gets the order it had back.

use super::*;
use std::sync::Mutex;

/// The spell window's state builder (thiscall: screen; stack: state, party index; `ret 8`).
pub const STATE_BUILD: u32 = 0x0058_EB50;
/// `push ebp; mov ebp, esp; sub esp, 0x14`
pub const STATE_BUILD_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x14];
/// The spell window's run loop (thiscall: window; 1 = CAST, -1 = CANCEL).
pub const WINDOW_RUN: u32 = 0x0060_C3F0;
/// `push ebp; mov ebp, esp; sub esp, 0x1C`
pub const WINDOW_RUN_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x1C];
/// The spell window's refresh after a pick (thiscall: window): list, description, dice with their costs, icons.
const WINDOW_REFRESH: u32 = 0x0060_C560;
/// The spell list (window +0xC6, a group of rows whose data is the spell id): the row holding a value (thiscall:
/// list, value; `ret 4`; null = none), and select that row as a click does (thiscall: list, row; `ret 4`). CAST
/// is enabled only with a row and a die selected (0x60A970).
const WINDOW_LIST: usize = 0xC6;
const WINDOW_SPELL: usize = 0x30;
const LIST_FIND: u32 = 0x004C_0B50;
const LIST_SELECT: u32 = 0x004C_0BE0;
/// The combat orders screen's BATTLE/REVIEW/ENDGAME row result (thiscall: row; 0, 1, 2, -1 = none), once per pass
/// of the orders loop 0x5C5CE0.
pub const ROW_RESULT: u32 = 0x005D_81D0;
/// `push ebp; mov ebp, esp; push ecx; mov dword [ebp-4], 0xCCCCCCCC`
pub const ROW_RESULT_PROLOGUE: [u8; 11] = [
    0x55, 0x8B, 0xEC, 0x51, 0xC7, 0x45, 0xFC, 0xCC, 0xCC, 0xCC, 0xCC,
];
/// Screen object: the combat button row (pointer).
const SCREEN_ROW: usize = 0x505;
/// Capability gate (thiscall: record; stack: capability; `ret 4`): nonzero = can.
const GATE: u32 = 0x005F_3EC0;
const CAP_SPELL: u32 = 4;
const CAP_ACT: u32 = 0x10;
/// "<name> can't …" through its thunk (thiscall: screen; stack: action id, party index; `ret 8`).
const CANT: u32 = 0x0040_5033;
/// Data pack record (cdecl: type, entry, size, id): SPELLDAT is type 0xD, entry 4, 16 bytes.
const PACK_RECORD: u32 = 0x0056_6340;
const SPELLDAT_COST: usize = 7;
const SPELLDAT_SCHOOL: usize = 8;
/// Order blocks the right-click list clears on a changed combat action: attacks (+0x37D) and spell (+0x3D9).
const CLEAR_ATTACKS: u32 = 0x0055_8A10;
const CLEAR_SPELL: u32 = 0x0055_8B00;

const ACTION_SPELL: u8 = 7;
const MODE_COMBAT: u16 = 2;
/// Game mode, short at the party block + 0x4C10 (0 exploring, 2 combat).
const GAME_MODE: usize = 0x4C10;
/// Record: last spell and power (+0xC in combat), known-spell set (256 bits), order type, order valid flag.
const R_LAST_SPELL: usize = 0x3CD;
const R_LAST_POWER: usize = 0x3D1;
const R_KNOWN: usize = 0x35D;
const R_NAME: usize = 4;
const R_ORDER_A: usize = 0x37D;
const A_LEN: usize = 0x28;
const R_ORDER_B: usize = 0x3D9;
const B_LEN: usize = 0xC;
const R_TYPE: usize = 0x399;
const ORDER_VALID: u32 = 1 << 6;
const T_SPELL: u32 = 3;
/// State (0x21 bytes): spell, power, spell points, school, ..., +0x14 the known-spell set.
const S_SPELL: usize = 0;
const S_POWER: usize = 4;
const S_POINTS: usize = 8;
const S_SCHOOL: usize = 0xC;

/// While the key performs SPELL: the spell and power to show (spell 0 = leave the game's state).
static ARMED: AtomicBool = AtomicBool::new(false);
static PRESET: AtomicU32 = AtomicU32::new(0);
/// The state builder found the spell known and its power covered: the window answers CAST at once.
static CAST_NOW: AtomicBool = AtomicBool::new(false);
/// The spell is set but its power is not covered: the window is refreshed before it runs, so it shows the spell's
/// description and the dice with their costs.
static PICK_POWER: AtomicBool = AtomicBool::new(false);
/// The key was pressed (fresh) in the latest key read outside the exploring pass.
pub static OTHER_KEY: AtomicBool = AtomicBool::new(false);
/// The exploring screen (the exploring pass's `this`); the combat orders loop runs on the same object.
pub static SCREEN: AtomicUsize = AtomicUsize::new(0);
pub static STATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
pub static RUN_TRAMP: AtomicUsize = AtomicUsize::new(0);
pub static ROW_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Combat SPELL orders seen on the orders screen, by character name: the game's own combat fields (+0x3D9) are
/// the order itself, cleared by any other action (0x558B00) and by the order check 0x5D2D30 when the magic no
/// longer covers the spell, so the spell is noted while the order holds.
static MEMORY: Mutex<Memory> = Mutex::new(Memory::new());

const NAME_LEN: usize = 16;

/// Each character's last combat spell (name, spell, power), the latest first; at most `Memory::LEN`.
pub struct Memory {
    rows: [([u8; NAME_LEN], u32, u32); Memory::LEN],
    used: usize,
}

impl Memory {
    const LEN: usize = 16;

    pub const fn new() -> Self {
        Memory {
            rows: [([0; NAME_LEN], 0, 0); Memory::LEN],
            used: 0,
        }
    }

    pub fn note(&mut self, name: [u8; NAME_LEN], spell: u32, power: u32) {
        let at = match self.rows[..self.used].iter().position(|r| r.0 == name) {
            Some(i) => i,
            None => {
                self.used = (self.used + 1).min(Memory::LEN);
                self.used - 1
            }
        };
        self.rows[..=at].rotate_right(1);
        self.rows[0] = (name, spell, power);
    }

    pub fn get(&self, name: &[u8; NAME_LEN]) -> Option<(u32, u32)> {
        self.rows[..self.used]
            .iter()
            .find(|r| r.0 == *name)
            .map(|r| (r.1, r.2))
    }
}

/// Log lines already written this run (bit per kind).
static NOTED: AtomicU32 = AtomicU32::new(0);

fn note(bit: u32, line: impl FnOnce() -> String) {
    if NOTED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: cast_last_spell: {}", line()));
    }
}

/// Whether `id` is set in a 256-bit spell set.
pub fn has_bit(set: &[u8; 32], id: u32) -> bool {
    id < 256 && set[(id >> 3) as usize] & (1 << (id & 7)) != 0
}

/// What the key does with a character's last spell: cast it at once, open the window on it with no power
/// chosen (the power costs more than the spell points left), or open the window as the game does.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    Cast,
    PickPower,
    Window,
}

pub fn plan(spell: u32, power: u32, known: &[u8; 32], cost_per_power: u32, points: i32) -> Plan {
    if !(1..=254).contains(&spell) || !has_bit(known, spell) {
        return Plan::Window;
    }
    if (1..=7).contains(&power) && (cost_per_power * power) as i64 <= points as i64 {
        Plan::Cast
    } else {
        Plan::PickPower
    }
}

/// The character the key acts on, from per character: in the party, can cast now, has a last spell it knows,
/// and (combat) has no valid order yet.
pub fn pick(
    in_party: [bool; 8],
    ready: [bool; 8],
    under_pointer: Option<usize>,
    can: [bool; 8],
) -> Option<usize> {
    under_pointer
        .filter(|&i| i < 8 && in_party[i])
        .or_else(|| (0..8).find(|&i| in_party[i] && ready[i] && can[i]))
}

#[cfg(target_arch = "x86")]
pub mod game {
    use super::*;

    type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    type ArgFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type GateFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;
    type CantFn = unsafe extern "thiscall" fn(*mut u8, u32, u32);
    type PackFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    type StateFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, u32);
    type FindFn = unsafe extern "thiscall" fn(*mut u8, u32) -> *mut u8;
    type RunFn = unsafe extern "thiscall" fn(*mut u8) -> i32;

    fn f<T: Copy>(addr: u32) -> T {
        // SAFETY: callers name a game routine whose type T matches; the address is relocated.
        unsafe { std::mem::transmute_copy(&grim_runtime::va(addr)) }
    }
    fn rd32(p: *const u8) -> u32 {
        // SAFETY: callers pass game memory.
        unsafe { (p as *const u32).read_unaligned() }
    }
    fn wr32(p: *mut u8, v: u32) {
        // SAFETY: as above.
        unsafe { (p as *mut u32).write_unaligned(v) }
    }

    fn party() -> usize {
        // SAFETY: the party pointer global.
        unsafe { *(grim_runtime::va(PARTY_PTR) as *const u32) as usize }
    }
    fn record(c: usize) -> *mut u8 {
        (party() + c * RECORD_SIZE) as *mut u8
    }
    fn combat() -> bool {
        // SAFETY: the game-mode short in the party block.
        party() != 0 && unsafe { *((party() + GAME_MODE) as *const u16) } == MODE_COMBAT
    }
    fn known(r: *const u8) -> [u8; 32] {
        let mut s = [0u8; 32];
        // SAFETY: the record's known-spell set.
        unsafe { std::ptr::copy_nonoverlapping(r.add(R_KNOWN), s.as_mut_ptr(), 32) };
        s
    }
    fn name(r: *const u8) -> [u8; NAME_LEN] {
        let mut n = [0u8; NAME_LEN];
        // SAFETY: the record's name field.
        unsafe { std::ptr::copy_nonoverlapping(r.add(R_NAME), n.as_mut_ptr(), NAME_LEN) };
        n
    }
    /// The mode's last spell: the game's field, in combat else the last SPELL order noted.
    fn last(r: *const u8, combat: bool) -> (u32, u32) {
        let o = if combat { 0xC } else { 0 };
        // SAFETY: record fields.
        let (s, p) = unsafe { (rd32(r.add(R_LAST_SPELL + o)), rd32(r.add(R_LAST_POWER + o))) };
        if !combat || (1..=254).contains(&s) {
            return (s, p);
        }
        let m = MEMORY.lock().ok().and_then(|m| m.get(&name(r)));
        m.unwrap_or((s, p))
    }
    /// Notes every valid SPELL order of the party.
    fn note_orders() {
        if party() == 0 {
            return;
        }
        let Ok(mut m) = MEMORY.lock() else { return };
        for c in 0..8 {
            let r = record(c);
            let f = rd32(r.wrapping_add(RECORD_FLAGS));
            if f & 2 == 0 || f & ORDER_VALID == 0 || rd32(r.wrapping_add(R_TYPE)) != T_SPELL {
                continue;
            }
            let (s, p) = (
                rd32(r.wrapping_add(R_ORDER_B)),
                rd32(r.wrapping_add(R_ORDER_B + 4)),
            );
            if (1..=254).contains(&s) && m.get(&name(r)) != Some((s, p)) {
                m.note(name(r), s, p);
            }
        }
    }
    fn spelldat(id: u32) -> *const u8 {
        // SAFETY: the game's own record lookup (as 0x4F0740 calls it).
        unsafe { f::<PackFn>(PACK_RECORD)(0xD, 4, 0x10, id) }
    }
    fn gate(r: *mut u8, cap: u32) -> bool {
        // SAFETY: thiscall (record, capability); the answer is a byte (AL), the rest of EAX is left over.
        unsafe { f::<GateFn>(GATE)(r, cap) & 0xFF != 0 }
    }
    fn panel(screen: *mut u8, c: usize) -> *mut u8 {
        // SAFETY: the screen's panel pointers.
        unsafe { rd32(screen.add(SCREEN_PANELS + 4 * c)) as *mut u8 }
    }

    /// The key: picks the character and performs SPELL with the hooks armed.
    pub fn run(screen: *mut u8) {
        if party() == 0 || screen.is_null() {
            return;
        }
        // Exploring (game and panel mode 0) or the combat orders screen (both 2) only: in a meeting the icon
        // shows that mode's actions, which the SPELL entry of these lists would not match.
        // SAFETY: the game-mode short in the party block and the panel-mode global.
        let (gm, pm) = unsafe {
            (
                *((party() + GAME_MODE) as *const u16),
                *(grim_runtime::va(PANEL_MODE) as *const u32),
            )
        };
        let cb = match (gm, pm) {
            (0, 0) => false,
            (2, 2) => true,
            _ => {
                note(7, || {
                    format!(
                        "not exploring or in combat (game mode {gm}, panel mode {pm}): nothing done"
                    )
                });
                return;
            }
        };
        let mut in_party = [false; 8];
        let mut ready = [false; 8];
        let mut can = [false; 8];
        for c in 0..8 {
            let r = record(c);
            in_party[c] =
                rd32(r.wrapping_add(RECORD_FLAGS)) & 2 != 0 && !panel(screen, c).is_null();
            if !in_party[c] {
                continue;
            }
            let (s, _) = last(r, cb);
            ready[c] = (1..=254).contains(&s) && has_bit(&known(r), s);
            can[c] = gate(r, CAP_SPELL)
                && (!cb
                    || (gate(r, CAP_ACT) && rd32(r.wrapping_add(RECORD_FLAGS)) & ORDER_VALID == 0));
        }
        let (px, py) = (
            rd32(grim_runtime::va(POINTER_X) as *const u8) as i32,
            rd32(grim_runtime::va(POINTER_Y) as *const u8) as i32,
        );
        let under = (0..8).find(|&i| {
            let p = panel(screen, i);
            if p.is_null() {
                return false;
            }
            let g = |o: usize| rd32(p.wrapping_add(PANEL_RECT + o)) as i32;
            let (x, y, w, h) = (g(0), g(4), g(8), g(12));
            x <= px && px < x + w && y <= py && py < y + h
        });
        let Some(c) = pick(in_party, ready, under, can) else {
            note(0, || "nobody with a last spell to cast".into());
            return;
        };
        let r = record(c);
        if !gate(r, CAP_SPELL) || (cb && !gate(r, CAP_ACT)) {
            note(1, || format!("character {c} can't cast now"));
            // SAFETY: the game's own "can't" line (as game-fixes' silence check calls it).
            unsafe { f::<CantFn>(CANT)(screen, ACTION_SPELL as u32, c as u32) };
            return;
        }
        if known(r).iter().all(|&b| b == 0) {
            note(2, || format!("character {c} knows no spells"));
            return;
        }
        // The mode's action list: the SPELL entry's index.
        let mode = if cb { 2 } else { 0 };
        // SAFETY: the (pointer, count) pair per mode, as key-map's action keys read it.
        let index = unsafe {
            let lists = grim_runtime::va(ACTION_LISTS) as *const u32;
            let (list, count) = (
                *lists.add(2 * mode) as *const u32,
                *lists.add(2 * mode + 1) as usize,
            );
            if list.is_null() || count > 32 {
                return;
            }
            (0..count).find(|&k| *list.add(k) == ACTION_SPELL as u32)
        };
        let Some(index) = index else { return };
        let (s, p) = last(r, cb);
        PRESET.store(s | (p << 16), Ordering::Relaxed);
        // SAFETY: record fields and game routines, in the right-click list's order (0x594CF0).
        unsafe {
            let choice = r.add(RECORD_CHOICE + mode);
            let mut a = [0u8; A_LEN];
            let mut b = [0u8; B_LEN];
            std::ptr::copy_nonoverlapping(r.add(R_ORDER_A), a.as_mut_ptr(), A_LEN);
            std::ptr::copy_nonoverlapping(r.add(R_ORDER_B), b.as_mut_ptr(), B_LEN);
            let (old, flags) = (*choice, rd32(r.add(RECORD_FLAGS)));
            *choice = index as u8;
            let dirty = if cb { 4 | 0x260 } else { 4 };
            if cb && old != index as u8 {
                wr32(r.add(RECORD_FLAGS), flags & !ORDER_VALID);
                f::<ThisFn>(CLEAR_ATTACKS)(r.add(R_ORDER_A));
                f::<ThisFn>(CLEAR_SPELL)(r.add(R_ORDER_B));
            }
            f::<ArgFn>(RECORD_DIRTY)(r, dirty);
            f::<ThisFn>(PANEL_REFRESH)(panel(screen, c));
            ARMED.store(true, Ordering::Relaxed);
            f::<ArgFn>(PERFORM)(screen, c as u32);
            ARMED.store(false, Ordering::Relaxed);
            CAST_NOW.store(false, Ordering::Relaxed);
            PICK_POWER.store(false, Ordering::Relaxed);
            let given =
                rd32(r.add(RECORD_FLAGS)) & ORDER_VALID != 0 && rd32(r.add(R_TYPE)) == T_SPELL;
            if cb && !given {
                // CANCEL, or a spell the handler refused: the order the character had.
                *choice = old;
                std::ptr::copy_nonoverlapping(a.as_ptr(), r.add(R_ORDER_A), A_LEN);
                std::ptr::copy_nonoverlapping(b.as_ptr(), r.add(R_ORDER_B), B_LEN);
                let now = rd32(r.add(RECORD_FLAGS));
                wr32(
                    r.add(RECORD_FLAGS),
                    (now & !ORDER_VALID) | (flags & ORDER_VALID),
                );
                f::<ArgFn>(RECORD_DIRTY)(r, dirty);
                f::<ThisFn>(PANEL_REFRESH)(panel(screen, c));
                note(3, || "no spell order given: the old order is back".into());
            }
        }
        note(4, || {
            format!("first use this run (character {c}, spell {s}, power {p})")
        });
    }

    pub unsafe extern "thiscall" fn state_detour(screen: *mut u8, state: *mut u8, c: u32) {
        // SAFETY: the trampoline runs the original with the same arguments.
        unsafe {
            let orig: StateFn = std::mem::transmute(STATE_TRAMP.load(Ordering::Relaxed));
            orig(screen, state, c);
        }
        if !ARMED.load(Ordering::Relaxed) || state.is_null() {
            return;
        }
        guard::call_or(
            ID,
            || {
                let v = PRESET.load(Ordering::Relaxed);
                let (s, p) = (v & 0xFFFF, v >> 16);
                // SAFETY: the state the builder just filled: its known-spell set pointer and points.
                let set = unsafe { rd32(state.add(0x14)) as *const [u8; 32] };
                if set.is_null() || !(1..=254).contains(&s) {
                    return;
                }
                let d = spelldat(s);
                if d.is_null() {
                    return;
                }
                // SAFETY: a 16-byte SPELLDAT record; the set is the record's +0x35D.
                let (cost, school, known) =
                    unsafe { (*d.add(SPELLDAT_COST) as u32, *d.add(SPELLDAT_SCHOOL), *set) };
                let points = rd32(state.wrapping_add(S_POINTS)) as i32;
                match plan(s, p, &known, cost, points) {
                    Plan::Window => {}
                    k => {
                        wr32(state.wrapping_add(S_SPELL), s);
                        wr32(
                            state.wrapping_add(S_POWER),
                            if k == Plan::Cast { p } else { u32::MAX },
                        );
                        if (1..=12).contains(&school) {
                            wr32(state.wrapping_add(S_SCHOOL), school as u32);
                        }
                        CAST_NOW.store(k == Plan::Cast, Ordering::Relaxed);
                        PICK_POWER.store(k == Plan::PickPower, Ordering::Relaxed);
                        if k == Plan::PickPower {
                            note(5, || {
                                format!(
                                    "spell {s} power {p}: not enough spell points, power left open"
                                )
                            });
                        }
                    }
                }
            },
            || (),
        );
    }

    pub unsafe extern "thiscall" fn run_detour(window: *mut u8) -> i32 {
        if CAST_NOW.swap(false, Ordering::Relaxed) {
            return 1;
        }
        if PICK_POWER.swap(false, Ordering::Relaxed) {
            // SAFETY: the window is built (the handler calls run after building its widgets).
            unsafe {
                f::<ThisFn>(WINDOW_REFRESH)(window);
                let list = rd32(window.add(WINDOW_LIST)) as *mut u8;
                if !list.is_null() {
                    let row = f::<FindFn>(LIST_FIND)(list, rd32(window.add(WINDOW_SPELL)));
                    if !row.is_null() {
                        f::<ArgFn>(LIST_SELECT)(list, row as u32);
                    }
                }
            }
        }
        // SAFETY: as above.
        unsafe {
            let orig: RunFn = std::mem::transmute(RUN_TRAMP.load(Ordering::Relaxed));
            orig(window)
        }
    }

    pub unsafe extern "thiscall" fn row_detour(row: *mut u8) -> i32 {
        // SAFETY: as above.
        let r = unsafe {
            let orig: RunFn = std::mem::transmute(ROW_TRAMP.load(Ordering::Relaxed));
            orig(row)
        };
        guard::call_or(ID, note_orders, || ());
        if r == -1 && OTHER_KEY.swap(false, Ordering::Relaxed) {
            let screen = SCREEN.load(Ordering::Relaxed) as *mut u8;
            if !screen.is_null()
                && rd32(screen.wrapping_add(SCREEN_ROW)) as *mut u8 == row
                && combat()
            {
                guard::call_or(ID, || run(screen), || ());
            } else {
                note(6, || {
                    "combat key: the orders screen is not the exploring screen object".into()
                });
            }
        }
        r
    }

    pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
        // SAFETY: thiscall detours with the functions' signatures; they call the trampolines.
        unsafe {
            let t = ctx.hook(
                STATE_BUILD,
                &STATE_BUILD_PROLOGUE,
                state_detour as *const () as usize,
            )?;
            STATE_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                WINDOW_RUN,
                &WINDOW_RUN_PROLOGUE,
                run_detour as *const () as usize,
            )?;
            RUN_TRAMP.store(t, Ordering::Relaxed);
            let t = ctx.hook(
                ROW_RESULT,
                &ROW_RESULT_PROLOGUE,
                row_detour as *const () as usize,
            )?;
            ROW_TRAMP.store(t, Ordering::Relaxed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans() {
        let mut k = [0u8; 32];
        k[40 >> 3] |= 1 << (40 & 7);
        assert_eq!(plan(40, 2, &k, 4, 8), Plan::Cast);
        assert_eq!(plan(40, 3, &k, 4, 8), Plan::PickPower);
        assert_eq!(plan(40, 0, &k, 4, 8), Plan::PickPower);
        assert_eq!(plan(41, 1, &k, 4, 8), Plan::Window);
        assert_eq!(plan(0, 1, &k, 4, 8), Plan::Window);
        assert_eq!(plan(u32::MAX, 1, &k, 4, 8), Plan::Window);
    }

    #[test]
    fn memory() {
        let mut m = Memory::new();
        let n = |b: u8| [b; NAME_LEN];
        m.note(n(1), 40, 1);
        m.note(n(2), 41, 2);
        m.note(n(1), 42, 3);
        assert_eq!(m.get(&n(1)), Some((42, 3)));
        assert_eq!(m.get(&n(2)), Some((41, 2)));
        assert_eq!(m.get(&n(3)), None);
        for b in 10..40 {
            m.note(n(b), b as u32, 1);
        }
        assert_eq!(m.get(&n(39)), Some((39, 1)));
        assert_eq!(m.get(&n(1)), None);
        assert_eq!(m.used, Memory::LEN);
    }

    #[test]
    fn picks() {
        let party = [true, true, true, false, false, false, false, false];
        let none = [false; 8];
        let mut ready = none;
        ready[2] = true;
        let all = [true; 8];
        assert_eq!(pick(party, ready, Some(1), all), Some(1));
        assert_eq!(pick(party, ready, Some(4), all), Some(2));
        assert_eq!(pick(party, ready, None, all), Some(2));
        let mut can = all;
        can[2] = false;
        assert_eq!(pick(party, ready, None, can), None);
        assert_eq!(pick(party, none, None, all), None);
    }
}
