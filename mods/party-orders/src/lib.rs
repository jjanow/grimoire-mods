//! party-orders: the whole party's combat orders on one screen, with presets and saved plans (PLAN 2.18,
//! docs/re/orders.md).
//!
//! On the combat orders screen, `P` (setting `key`) or a right-click on BATTLE opens **PARTY ORDERS**, a pick box
//! drawn by the game's own menu code (the one ENDGAME's "are you sure" uses: 0x558FE0 build, 0x5591F0 add a
//! button, 0x559360 lay out, 0x559EE0 run, 0x559E10 close). It lists:
//! - each character with the order they have now ("FLINT: FIGHT - STAB"), greyed when they can't act. A click
//!   opens that character's eight orders, each greyed when the game's own gate (0x5F3EC0, the routine that greys
//!   the action icon) says the character can't take it now; a pick sets and gives the order exactly as the
//!   right-click list on the icon does (0x594CF0's steps, then the action's own handler with its lists);
//! - EVERYONE FIGHTS: every character who can act and has no valid FIGHT order gets FIGHT with their first attack
//!   at the first group (the handler runs with its attack and group lists answered "first");
//! - SAME AS LAST ROUND: the orders as they were when BATTLE was last clicked (a cast can clear its own order
//!   during the round, so they are noted at BATTLE);
//! - CASTERS: LAST SPELL, OTHERS: FIGHT: whoever cast a spell in an earlier round (this run) casts it again, at
//!   the same power and target; everyone else fights as above;
//! - SAVED PLANS: three plans, each the party's orders saved by name (`mods/party-orders-plans.toml`; the plan
//!   names can be edited there), applied in one click.
//!
//! - SHIELD kept from fight to fight (setting `remember_shield`): the game keeps every order into the next fight
//!   but clears SHIELD's target when a fight ends (0x5D3810 zeroes +0x39D), so a guard starts the next fight with
//!   SHIELD on the icon and no order. At the next fight's orders screen, a guard whose SHIELD lost its target that
//!   way gets the one it shielded at the last BATTLE again, if that character is still in the party, alive and
//!   in the guard's rank; else it stays unset, as the game has it.
//!
//! A preset writes the order fields the game's handlers write (character record +0x37D..+0x3A5 and
//! +0x3D9..+0x3E5, the icon's entry +0x3F2) and lets the game's own check 0x5D2D30 decide whether it holds, as it
//! does after every action: an order that no longer fits (a spell without the magic for it, a shield for someone
//! gone) stays unset, as the game shows it today. A FIGHT or spell target group beyond the fight's groups becomes
//! group 1.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

use grim_runtime::{ModCtx, ModDef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "party-orders";

pub static MOD: ModDef = ModDef {
    id: "party-orders",
    about: "Party orders: every character's combat order on one screen, with presets (all fight, last round, by role) and saved plans.",
    enabled: true,
    defaults: "# On the combat orders screen this key (a letter or a digit) opens PARTY ORDERS: every character's\n\
               # order in one list, click one to change it, plus presets (everyone fights, same as last round,\n\
               # casters repeat their last spell) and three saved plans. \"\" = no key.\n\
               key = \"P\"\n\
               # A right-click on BATTLE opens it too.\n\
               right_click_battle = true\n\
               # A SHIELD order carries into the next fight with the same character shielded (the game drops the\n\
               # target when a fight ends, so the guard had to be given SHIELD again).\n\
               remember_shield = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000; docs/re/orders.md) ----

/// In the orders loop 0x5C5CE0: `call` the button row's result (0x5D81D0 through its thunk; ecx = the row,
/// [ebp-4] = the screen). 0 BATTLE, 1 REVIEW, 2 ENDGAME, -1 none.
const ROW_CALL: u32 = 0x005C_5E95;
const ROW_THUNK: u32 = 0x0040_16A4;
/// Screen object: parent window of its pick boxes; the BATTLE/REVIEW/ENDGAME row; the panels.
const SCREEN_PARENT: usize = 0x170;
const SCREEN_ROW: usize = 0x505;
const SCREEN_PANELS: usize = 0x178;
/// Button row: the BATTLE widget (rectangle at +0x1C x, +0x20 y, +0x24 width, +0x28 height).
const ROW_BATTLE: usize = 0xA1;
/// List pop-up (thiscall: screen, x, y, ?, string list, flags; `ret 0x14`): the picked index or -1. Used by
/// FIGHT for the attack list. `push ebp; mov ebp, esp; push -1`
const LIST_POPUP: u32 = 0x0059_5040;
/// Group list (thiscall: screen, x, y, ?, reach; `ret 0x10`): the picked group (1 = the first) or -1.
const GROUP_POPUP: u32 = 0x0059_5530;
const POPUP_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Can the character do capability N now (thiscall: record, N; `ret 4`; low byte).
const GATE: u32 = 0x005F_3EC0;
const CAP_ACT: u32 = 0x10;
/// Checks a record's order and sets or clears its valid bit (thiscall: screen, record; `ret 4`).
const VALIDATE: u32 = 0x005D_2D30;
/// Clear a record's attack blocks (thiscall: record + 0x37D) and spell fields (thiscall: record + 0x3D9), as
/// the right-click list does when the action changes.
const CLEAR_ATTACKS: u32 = 0x0055_8A10;
const CLEAR_SPELL: u32 = 0x0055_8B00;
/// Redraw all eight panels (thiscall: screen).
const REFRESH_ALL: u32 = 0x0056_C4F0;
/// Pick box (Pickbox.cpp): operator new; build (thiscall: box, parent, title, flags, x, y, w, h; `ret 0x1C`);
/// add a button (thiscall: box, label, id, enabled, font; `ret 0x10`); lay out; run (the clicked id, -1 for
/// CANCEL or Escape); close; delete (thiscall: box, 1).
const NEW: u32 = 0x0062_B491;
const PICK_SIZE: usize = 0x65;
const PICK_BUILD: u32 = 0x0055_8FE0;
const PICK_ADD: u32 = 0x0055_91F0;
const PICK_LAYOUT: u32 = 0x0055_9360;
const PICK_RUN: u32 = 0x0055_9EE0;
const PICK_CLOSE: u32 = 0x0055_9E10;
const PICK_DELETE: u32 = 0x004F_0510;
/// The pick box's last button label (a GString, "CANCEL").
const PICK_CANCEL_LABEL: usize = 0x10;
/// GString (vtable, buffer, capacity, length): construct, set from a C string, destroy (all thiscall).
const GS_NEW: u32 = 0x004F_A340;
const GS_SET: u32 = 0x004F_A4E0;
const GS_DROP: u32 = 0x0041_2A40;
/// Text manager (global pointer) and its lookups (thiscall: manager, group, id, GString*; `ret 0xC`): the raw
/// text, and the name form 0x60EA00 (spells: group 0xE). Attack names: group 0x39, the id from the item's
/// definition (+0x2E + kind - 1; the attack list builder 0x56D910 does the same).
const TEXT_MGR: u32 = 0x006C_34A8;
const TEXT_GET: u32 = 0x0060_E980;
const TEXT_NAME: u32 = 0x0060_EA00;
const TEXT_SPELL: u32 = 0xE;
const TEXT_ATTACK: u32 = 0x39;
/// A data pack record (cdecl: type, 0, record size, index): item definitions are type 0x13, 0x72 bytes.
const PACK_RECORD: u32 = 0x0056_6340;
const PACK_ITEMS: u32 = 0x13;
const ITEM_DEF_SIZE: u32 = 0x72;
const ITEM_ATTACK_NAMES: usize = 0x2E;
/// Combat object (global pointer): number of monster groups.
const COMBAT_PTR: u32 = 0x006C_36B8;
const COMBAT_GROUPS: usize = 0x27A;
/// Right mouse button down (byte), the pointer's latest position in game pixels.
const RIGHT_DOWN: u32 = 0x006C_3114;
const POINTER_X: u32 = 0x006C_311C;
const POINTER_Y: u32 = 0x006C_3120;

// ---- character record (docs/re/orders.md, "Where an order is stored") ----

const PARTY_PTR: u32 = grim_runtime::addr::PARTY_PTR;
const RECORD_SIZE: usize = grim_runtime::addr::RECORD_SIZE;
const R_NAME: usize = 4;
const NAME_LEN: usize = 16;
const R_FLAGS: usize = 0x18;
const IN_PARTY: u32 = 1 << 1;
const ORDER_VALID: u32 = 1 << 6;
const R_CLASS: usize = 0x2C;
const CLASS_BERSERKER: u8 = 9;
/// Order block A: both hands' attacks (2 × 0xE from +0x37D), the order type +0x399, the target combatant
/// +0x39D, the target group +0x3A1.
const R_ORDER_A: usize = 0x37D;
pub const A_LEN: usize = 0x28;
/// Order block B: spell +0x3D9, power +0x3DD, kind +0x3E1.
const R_ORDER_B: usize = 0x3D9;
pub const B_LEN: usize = 0xC;
/// Offsets inside block A.
const A_TYPE: usize = 0x399 - R_ORDER_A;
const A_TARGET: usize = 0x39D - R_ORDER_A;
const A_GROUP: usize = 0x3A1 - R_ORDER_A;
const HAND: usize = 0xE;
/// The character this one shields is told who shields it here (the guard's combatant id).
const R_SHIELDED_BY: usize = 0x3BD;
/// The record's combatant id (+0x39D and +0x3BD hold these). It moves with the record when the game sorts the
/// dead to the end (0x5F6160) and is handed out anew between fights (rig s55: 1..8 in the first fight, 9..16 in
/// the next), so it is not index + 1.
const R_ID: usize = 0;
/// Alive (+0x18 bit 0; the SHIELD handler 0x592AB0 refuses a target without it).
const ALIVE: u32 = 1;
/// The action icon's entry in combat (+0x3F0 + mode 2).
const R_CHOICE: usize = 0x3F2;
const R_RACIAL: usize = 0x3ED;

/// Combat actions in the icon's list order (mode 2: ids 3, 11, 12, 9, 7, 13, 14, 16), their capability for the
/// gate (0x6B54E0 by id) and names.
const ACTIONS: [(&str, u32); 8] = [
    ("FIGHT", 16),
    ("USE", 7),
    ("SHIELD", 20),
    ("EQUIP", 18),
    ("SPELL", 4),
    ("RETREAT", 17),
    ("HIDE", 22),
    ("USE POWER", 12),
];
const ACT_FIGHT: u8 = 0;
const ACT_USE_POWER: usize = 7;

/// Order types (+0x399).
const T_FIGHT: u32 = 1;
const T_SPELL: u32 = 3;
const T_CAST: u32 = 4;
const T_POWER: u32 = 5;
const T_HIDE: u32 = 6;
const T_SHIELD: u32 = 7;
const T_USE: u32 = 8;
const T_RETREAT: u32 = 10;
const T_EQUIP: u32 = 11;

/// Pick box ids.
const ID_CHAR: i32 = 100;
const ID_FIGHT: i32 = 1;
const ID_LAST: i32 = 2;
const ID_ROLE: i32 = 3;
const ID_PLANS: i32 = 4;
const ID_USE_PLAN: i32 = 10;
const ID_SAVE_PLAN: i32 = 20;
pub const PLANS: usize = 3;

/// One character's order as the game stores it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Order {
    pub choice: u8,
    pub a: [u8; A_LEN],
    pub b: [u8; B_LEN],
    /// SHIELD: whom (by name), since a plan outlives the party's order.
    pub shield: Option<String>,
}

impl Order {
    pub fn kind(&self) -> u32 {
        u32::from_le_bytes(self.a[A_TYPE..A_TYPE + 4].try_into().unwrap())
    }
    pub fn group(&self) -> u32 {
        u32::from_le_bytes(self.a[A_GROUP..A_GROUP + 4].try_into().unwrap())
    }
    pub fn set_group(&mut self, g: u32) {
        self.a[A_GROUP..A_GROUP + 4].copy_from_slice(&g.to_le_bytes());
    }
    pub fn target(&self) -> u32 {
        u32::from_le_bytes(self.a[A_TARGET..A_TARGET + 4].try_into().unwrap())
    }
    pub fn set_target(&mut self, t: u32) {
        self.a[A_TARGET..A_TARGET + 4].copy_from_slice(&t.to_le_bytes());
    }
    /// Hand `hand`'s attack kind (1..8, 0 = none).
    pub fn attack(&self, hand: usize) -> u32 {
        let o = hand * HAND;
        u32::from_le_bytes(self.a[o..o + 4].try_into().unwrap())
    }
    /// The item that attack is made with (+0x385 of its block).
    pub fn attack_item(&self, hand: usize) -> u32 {
        let o = hand * HAND + 8;
        u32::from_le_bytes(self.a[o..o + 4].try_into().unwrap())
    }
    pub fn spell(&self) -> (u32, u32) {
        (
            u32::from_le_bytes(self.b[0..4].try_into().unwrap()),
            u32::from_le_bytes(self.b[4..8].try_into().unwrap()),
        )
    }
}

/// A group beyond the fight's `groups` becomes the first; group 0 (no group) stays.
pub fn fit_group(group: u32, groups: u32) -> u32 {
    if group > groups.max(1) { 1 } else { group }
}

/// A FIGHT order's +0x39D is the monster the round hit (0x20..), written by the round; a given order has 0 there,
/// so a recorded one is kept that way (it may come from another fight).
pub fn normalise(o: &mut Order) {
    if o.kind() == T_FIGHT {
        o.set_target(0);
    }
}

/// A plan's name as its button shows it: capitals, at most `PLAN_NAME_MAX` characters (the box is as wide as
/// its widest button).
pub fn plan_name(name: &str, slot: usize) -> String {
    let n: String = label(name).trim().chars().take(PLAN_NAME_MAX).collect();
    if n.is_empty() {
        format!("PLAN {slot}")
    } else {
        n
    }
}
const PLAN_NAME_MAX: usize = 24;

/// Order types whose fields were seen on the rig (s31): only these are noted at BATTLE, saved in plans and
/// written back. EQUIP (11) and the targeted cast (4) `[?]` are left to the game.
pub fn recordable(kind: u32) -> bool {
    matches!(
        kind,
        T_FIGHT | T_SPELL | T_POWER | T_HIDE | T_SHIELD | T_USE | T_RETREAT
    )
}

/// Does this order type aim at a monster group?
pub fn aims_at_group(kind: u32) -> bool {
    matches!(kind, T_FIGHT | T_SPELL | T_CAST)
}

/// A saved plan: a name and orders by character name.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plan {
    pub name: String,
    pub orders: Vec<(String, Order)>,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// The plans file's text.
pub fn plans_to_toml(plans: &[Option<Plan>; PLANS]) -> String {
    let mut s = String::from(
        "# party-orders: saved combat plans (SAVED PLANS on the PARTY ORDERS screen). The game writes this file;\n\
         # a plan's name may be edited here (shown in capitals). Delete a [planN] table to empty that slot.\n",
    );
    for (i, p) in plans.iter().enumerate() {
        let Some(p) = p else { continue };
        let mut t = toml::Table::new();
        t.insert("name".into(), p.name.clone().into());
        let mut list = Vec::new();
        for (who, o) in &p.orders {
            let mut e = toml::Table::new();
            e.insert("character".into(), who.clone().into());
            e.insert("choice".into(), i64::from(o.choice).into());
            e.insert("a".into(), hex(&o.a).into());
            e.insert("b".into(), hex(&o.b).into());
            if let Some(sh) = &o.shield {
                e.insert("shield".into(), sh.clone().into());
            }
            list.push(toml::Value::Table(e));
        }
        t.insert("order".into(), toml::Value::Array(list));
        let mut top = toml::Table::new();
        top.insert(format!("plan{}", i + 1), toml::Value::Table(t));
        s.push('\n');
        s.push_str(&toml::to_string(&top).unwrap_or_default());
    }
    s
}

/// Reads the plans file; slots it can't read stay empty.
pub fn plans_from_toml(text: &str) -> [Option<Plan>; PLANS] {
    let mut out: [Option<Plan>; PLANS] = Default::default();
    let Ok(top) = text.parse::<toml::Table>() else {
        return out;
    };
    for (i, slot) in out.iter_mut().enumerate() {
        let Some(t) = top
            .get(&format!("plan{}", i + 1))
            .and_then(|v| v.as_table())
        else {
            continue;
        };
        let name = t
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut orders = Vec::new();
        for e in t
            .get("order")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let Some(e) = e.as_table() else { continue };
            let get = |k: &str| e.get(k).and_then(|v| v.as_str());
            let (Some(who), Some(a), Some(b)) = (get("character"), get("a"), get("b")) else {
                continue;
            };
            let (Some(a), Some(b)) = (unhex::<A_LEN>(a), unhex::<B_LEN>(b)) else {
                continue;
            };
            let choice = e.get("choice").and_then(|v| v.as_integer()).unwrap_or(0);
            if !(0..ACTIONS.len() as i64).contains(&choice) {
                continue;
            }
            orders.push((
                who.to_string(),
                Order {
                    choice: choice as u8,
                    a,
                    b,
                    shield: get("shield").map(str::to_string),
                },
            ));
        }
        *slot = Some(Plan { name, orders });
    }
    out
}

/// Text for a pick box button: capitals, plain ASCII, no quotes or control characters.
pub fn label(s: &str) -> String {
    s.chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .collect()
}

/// The order's text after "NAME: ". `attack(kind, item)` / `spell(id)` name them; `who(id)` names a party member by
/// combatant id; `groups` is the fight's group count.
pub fn describe(
    o: &Order,
    valid: bool,
    groups: u32,
    attack: impl Fn(u32, u32) -> String,
    spell: impl Fn(u32) -> String,
    who: impl Fn(u32) -> String,
) -> String {
    if !valid {
        return "NO ORDER".into();
    }
    let at_group = |s: String| {
        if groups > 1 && o.group() > 0 {
            format!("{s} > GROUP {}", o.group())
        } else {
            s
        }
    };
    match o.kind() {
        T_FIGHT => {
            let names: Vec<String> = (0..2)
                .filter(|&h| o.attack(h) > 0)
                .map(|h| attack(o.attack(h), o.attack_item(h)))
                .collect();
            if names.is_empty() {
                at_group("FIGHT".into())
            } else {
                at_group(format!("FIGHT - {}", names.join(" + ")))
            }
        }
        T_SPELL | T_CAST => {
            let (s, p) = o.spell();
            at_group(format!("SPELL - {} {p}", spell(s)))
        }
        T_POWER => {
            let (s, p) = o.spell();
            format!("USE POWER - {} {p}", spell(s))
        }
        T_HIDE => "HIDE".into(),
        T_SHIELD => format!("SHIELD {}", who(o.target())),
        T_USE => "USE".into(),
        T_RETREAT => "RETREAT".into(),
        T_EQUIP => "EQUIP".into(),
        k => format!("ORDER {k}"),
    }
}

// ---- state ----

static KEY: AtomicU32 = AtomicU32::new(0);
static RIGHT_CLICK: AtomicBool = AtomicBool::new(false);
static RIGHT_WAS_DOWN: AtomicBool = AtomicBool::new(false);
/// While a preset gives FIGHT through the game's handler: its attack list answers 0, its group list 1.
static AUTO: AtomicBool = AtomicBool::new(false);
static ROW_THUNK_VA: AtomicUsize = AtomicUsize::new(0);
static LIST_TRAMP: AtomicUsize = AtomicUsize::new(0);
static GROUP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);
/// Recorded orders that didn't hold (the first few are logged).
static FAILS: AtomicU32 = AtomicU32::new(0);
static REMEMBER_SHIELD: AtomicBool = AtomicBool::new(false);

struct Memory {
    /// The orders at the last BATTLE, by character name.
    last: Vec<(String, Order)>,
    /// Each character's last SPELL order (any round this run).
    spells: Vec<(String, Order)>,
    /// The SHIELD orders at the last BATTLE (guard's name, order), each restored at most once.
    shields: Vec<(String, Order)>,
    plans: Option<[Option<Plan>; PLANS]>,
}

static MEMORY: Mutex<Memory> = Mutex::new(Memory {
    last: Vec::new(),
    spells: Vec::new(),
    shields: Vec::new(),
    plans: None,
});

fn memory() -> std::sync::MutexGuard<'static, Memory> {
    MEMORY.lock().unwrap_or_else(|e| e.into_inner())
}

fn note_first(bit: u32, what: &str) {
    if LOGGED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: first {what} this run"));
    }
}

const PLANS_FILE: &str = "party-orders-plans.toml";

fn plans_path() -> Option<std::path::PathBuf> {
    Some(grim_runtime::mods_dir()?.join(PLANS_FILE))
}

fn load_plans() -> [Option<Plan>; PLANS] {
    plans_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| plans_from_toml(&t))
        .unwrap_or_default()
}

/// Written to a temporary file first, then renamed over the old one.
fn save_plans(plans: &[Option<Plan>; PLANS]) {
    let Some(p) = plans_path() else { return };
    let tmp = p.with_extension("toml.tmp");
    let res = std::fs::write(&tmp, plans_to_toml(plans)).and_then(|_| std::fs::rename(&tmp, &p));
    if let Err(e) = res {
        grim_runtime::log(&format!("{ID}: can't write {}: {e}", p.display()));
    }
}

fn upsert(list: &mut Vec<(String, Order)>, who: &str, o: Order) {
    match list.iter_mut().find(|(n, _)| n == who) {
        Some(e) => e.1 = o,
        None => list.push((who.to_string(), o)),
    }
}

fn find<'a>(list: &'a [(String, Order)], who: &str) -> Option<&'a Order> {
    list.iter().find(|(n, _)| n == who).map(|(_, o)| o)
}

#[cfg(target_arch = "x86")]
mod game {
    use super::*;
    use std::ffi::CString;

    type GateFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;
    type RecFn = unsafe extern "thiscall" fn(*mut u8, *mut u8);
    type ThisFn = unsafe extern "thiscall" fn(*mut u8);
    type ThisRetFn = unsafe extern "thiscall" fn(*mut u8) -> i32;
    type ArgFn = unsafe extern "thiscall" fn(*mut u8, u32);
    type NewFn = unsafe extern "C" fn(usize) -> *mut u8;
    type BuildFn = unsafe extern "thiscall" fn(
        *mut u8,
        *mut u8,
        *const u8,
        u32,
        u32,
        u32,
        u32,
        u32,
    ) -> *mut u8;
    type AddFn = unsafe extern "thiscall" fn(*mut u8, *mut u8, i32, u32, i32);
    type SetFn = unsafe extern "thiscall" fn(*mut u8, *const u8);
    type TextFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, *mut u8);
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    pub type ListFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, u32, u32, u32) -> i32;
    pub type GroupFn = unsafe extern "thiscall" fn(*mut u8, u32, u32, u32, u32) -> i32;

    fn f<T: Copy>(addr: u32) -> T {
        let va = grim_runtime::va(addr);
        // SAFETY: T is the fn pointer type of the routine at `addr` (stated next to each constant).
        unsafe { std::mem::transmute_copy(&va) }
    }

    unsafe fn rd32(p: *const u8) -> u32 {
        unsafe { (p as *const u32).read_unaligned() }
    }
    unsafe fn wr32(p: *mut u8, v: u32) {
        unsafe { (p as *mut u32).write_unaligned(v) }
    }

    pub fn record(c: usize) -> *mut u8 {
        // SAFETY: the game's party block pointer; eight records follow it.
        unsafe {
            let base = rd32(grim_runtime::va(PARTY_PTR) as *const u8) as *mut u8;
            if base.is_null() {
                return base;
            }
            base.add(c * RECORD_SIZE)
        }
    }

    pub fn flags(c: usize) -> u32 {
        let r = record(c);
        if r.is_null() {
            return 0;
        }
        // SAFETY: a record of the party block.
        unsafe { rd32(r.add(R_FLAGS)) }
    }

    pub fn in_party(c: usize) -> bool {
        flags(c) & IN_PARTY != 0
    }

    pub fn valid(c: usize) -> bool {
        flags(c) & ORDER_VALID != 0
    }

    pub fn name(c: usize) -> String {
        let r = record(c);
        if r.is_null() {
            return String::new();
        }
        // SAFETY: the record's name field, NAME_LEN bytes.
        let b = unsafe { std::slice::from_raw_parts(r.add(R_NAME), NAME_LEN) };
        let end = b.iter().position(|&x| x == 0).unwrap_or(NAME_LEN);
        String::from_utf8_lossy(&b[..end]).trim().to_string()
    }

    pub fn id(c: usize) -> u32 {
        let r = record(c);
        if r.is_null() {
            return 0;
        }
        // SAFETY: a record of the party block.
        unsafe { rd32(r.add(R_ID)) }
    }

    pub fn party() -> Vec<usize> {
        (0..8).filter(|&c| in_party(c)).collect()
    }

    pub fn gate(c: usize, cap: u32) -> bool {
        let r = record(c);
        // SAFETY: thiscall (record, capability).
        !r.is_null() && unsafe { f::<GateFn>(GATE)(r, cap) } & 0xFF != 0
    }

    pub fn can_act(c: usize) -> bool {
        in_party(c) && gate(c, CAP_ACT)
    }

    /// Whether the character could take combat action `k` now.
    pub fn can_take(c: usize, k: usize) -> bool {
        if !can_act(c) || !gate(c, ACTIONS[k].1) {
            return false;
        }
        if k == ACT_USE_POWER {
            let r = record(c);
            // SAFETY: record bytes.
            return unsafe { *r.add(R_CLASS) == CLASS_BERSERKER || *r.add(R_RACIAL) != 0 };
        }
        true
    }

    pub fn groups() -> u32 {
        // SAFETY: the combat object pointer (null outside combat).
        unsafe {
            let c = rd32(grim_runtime::va(COMBAT_PTR) as *const u8) as *const u8;
            if c.is_null() {
                1
            } else {
                rd32(c.add(COMBAT_GROUPS)).clamp(1, 16)
            }
        }
    }

    pub fn capture(c: usize) -> Order {
        let r = record(c);
        let mut o = Order {
            choice: 0,
            a: [0; A_LEN],
            b: [0; B_LEN],
            shield: None,
        };
        // SAFETY: record fields.
        unsafe {
            o.choice = *r.add(R_CHOICE);
            std::ptr::copy_nonoverlapping(r.add(R_ORDER_A), o.a.as_mut_ptr(), A_LEN);
            std::ptr::copy_nonoverlapping(r.add(R_ORDER_B), o.b.as_mut_ptr(), B_LEN);
        }
        if o.kind() == T_SHIELD {
            let t = o.target();
            if let Some(t) = party().into_iter().find(|&p| t != 0 && id(p) == t) {
                o.shield = Some(name(t));
            }
        }
        normalise(&mut o);
        o
    }

    struct GStr([u32; 8]);

    impl GStr {
        fn new() -> GStr {
            let mut g = GStr([0; 8]);
            // SAFETY: GString's constructor on our buffer (it uses 0x10 bytes).
            unsafe { f::<ThisFn>(GS_NEW)(g.0.as_mut_ptr() as *mut u8) };
            g
        }
        fn ptr(&mut self) -> *mut u8 {
            self.0.as_mut_ptr() as *mut u8
        }
        fn set(&mut self, s: &str) {
            let c = CString::new(label(s)).unwrap_or_default();
            // SAFETY: GString assign from a C string (copied).
            unsafe { f::<SetFn>(GS_SET)(self.ptr(), c.as_ptr() as *const u8) };
        }
        fn text(&self) -> String {
            let p = self.0[1] as *const std::ffi::c_char;
            if p.is_null() {
                return String::new();
            }
            // SAFETY: the GString's buffer, NUL-terminated.
            unsafe { std::ffi::CStr::from_ptr(p) }
                .to_string_lossy()
                .into_owned()
        }
    }

    impl Drop for GStr {
        fn drop(&mut self) {
            // SAFETY: GString's destructor (frees its buffer).
            unsafe { f::<ThisFn>(GS_DROP)(self.ptr()) };
        }
    }

    fn text(lookup: u32, group: u32, id: u32) -> String {
        let mut g = GStr::new();
        // SAFETY: the text manager's lookup into our GString.
        unsafe {
            let tm = rd32(grim_runtime::va(TEXT_MGR) as *const u8) as *mut u8;
            if tm.is_null() {
                return String::new();
            }
            f::<TextFn>(lookup)(tm, group, id, g.ptr());
        }
        label(&g.text())
    }

    /// The attack's name as the attack list shows it.
    fn attack_name(kind: u32, item: u32) -> String {
        if !(1..=8).contains(&kind) || item == 0 || item > 0xFFFF {
            return String::new();
        }
        // SAFETY: the data pack's item definition record (the routine checks the index) and its name bytes.
        let id = unsafe {
            let def = f::<RecordFn>(PACK_RECORD)(PACK_ITEMS, 0, ITEM_DEF_SIZE, item);
            if def.is_null() {
                return String::new();
            }
            *def.add(ITEM_ATTACK_NAMES + kind as usize - 1)
        };
        text(TEXT_GET, TEXT_ATTACK, u32::from(id))
    }

    pub fn order_text(c: usize) -> String {
        describe(
            &capture(c),
            valid(c),
            groups(),
            attack_name,
            |s| text(TEXT_NAME, TEXT_SPELL, s),
            |t| {
                if (1..=8).contains(&t) {
                    name(t as usize - 1)
                } else {
                    String::new()
                }
            },
        )
    }

    /// Runs a pick box over the screen: (id, label, enabled) per button; the last button reads `done`. Returns
    /// the clicked id, -1 for that last button or Escape.
    pub fn pick(screen: *mut u8, title: &str, items: &[(i32, String, bool)], done: &str) -> i32 {
        // SAFETY: the game's own pick box sequence (as ENDGAME's 0x595990 uses it) on a box of its own size from
        // its own allocator; strings are copied by the box.
        unsafe {
            let parent = rd32(screen.add(SCREEN_PARENT)) as *mut u8;
            let pb = f::<NewFn>(NEW)(PICK_SIZE);
            if pb.is_null() {
                return -1;
            }
            let t = CString::new(label(title)).unwrap_or_default();
            f::<BuildFn>(PICK_BUILD)(pb, parent, t.as_ptr() as *const u8, 3, 0, 0, 0, 0);
            let d = CString::new(label(done)).unwrap_or_default();
            f::<SetFn>(GS_SET)(pb.add(PICK_CANCEL_LABEL), d.as_ptr() as *const u8);
            for (id, text, on) in items {
                let mut g = GStr::new();
                g.set(text);
                f::<AddFn>(PICK_ADD)(pb, g.ptr(), *id, u32::from(*on), -1);
            }
            f::<ThisFn>(PICK_LAYOUT)(pb);
            let r = f::<ThisRetFn>(PICK_RUN)(pb);
            f::<ThisFn>(PICK_CLOSE)(pb);
            f::<ArgFn>(PICK_DELETE)(pb, 1);
            r
        }
    }

    fn panel(screen: *mut u8, c: usize) -> *mut u8 {
        // SAFETY: the screen's panel pointers.
        unsafe { rd32(screen.add(SCREEN_PANELS + 4 * c)) as *mut u8 }
    }

    fn redraw(screen: *mut u8, c: usize) {
        let r = record(c);
        // SAFETY: dirty bits as the right-click list sets them (icon 4, hands and order 0x260), panel refresh.
        unsafe {
            f::<ArgFn>(grim_runtime::addr::RECORD_DIRTY)(r, 4 | 0x260);
            let p = panel(screen, c);
            if !p.is_null() {
                f::<ThisFn>(grim_runtime::addr::PANEL_REFRESH)(p);
            }
        }
    }

    pub fn refresh_all(screen: *mut u8) {
        // SAFETY: thiscall (screen).
        unsafe { f::<ThisFn>(REFRESH_ALL)(screen) };
    }

    /// Sets combat action `k` on the icon and gives it, as the right-click list does (0x594CF0): a changed
    /// action clears the order first; then the action's handler runs with its own lists. `auto`: those lists
    /// answer "first" by themselves.
    pub fn give(screen: *mut u8, c: usize, k: u8, auto: bool) {
        let r = record(c);
        if r.is_null() {
            return;
        }
        // SAFETY: record fields and the game's routines, in 0x594CF0's order.
        unsafe {
            let old = *r.add(R_CHOICE);
            *r.add(R_CHOICE) = k;
            if old != k {
                wr32(r.add(R_FLAGS), rd32(r.add(R_FLAGS)) & !ORDER_VALID);
                f::<ThisFn>(CLEAR_ATTACKS)(r.add(R_ORDER_A));
                f::<ThisFn>(CLEAR_SPELL)(r.add(R_ORDER_B));
            }
            redraw(screen, c);
            AUTO.store(auto, Ordering::Relaxed);
            f::<ArgFn>(grim_runtime::addr::PERFORM)(screen, c as u32);
            AUTO.store(false, Ordering::Relaxed);
        }
    }

    /// Writes a recorded order and lets the game check it. Returns whether it holds.
    pub fn apply(screen: *mut u8, c: usize, o: &Order) -> bool {
        if !can_act(c) || (o.choice as usize) >= ACTIONS.len() || !recordable(o.kind()) {
            return false;
        }
        let r = record(c);
        let mut o = o.clone();
        normalise(&mut o);
        if aims_at_group(o.kind()) {
            o.set_group(fit_group(o.group(), groups()));
        }
        let shield = if o.kind() == T_SHIELD {
            let who = o.shield.as_deref().unwrap_or("");
            // Anyone in the party who is alive, the guard included (SHIELD on oneself), as 0x592AB0 allows.
            match party()
                .into_iter()
                .find(|&t| name(t) == who && flags(t) & ALIVE != 0)
            {
                Some(t) => {
                    o.set_target(id(t));
                    Some(t)
                }
                None => return false,
            }
        } else {
            None
        };
        // SAFETY: record fields; then the game's check (thiscall: screen, record).
        unsafe {
            *r.add(R_CHOICE) = o.choice;
            std::ptr::copy_nonoverlapping(o.a.as_ptr(), r.add(R_ORDER_A), A_LEN);
            std::ptr::copy_nonoverlapping(o.b.as_ptr(), r.add(R_ORDER_B), B_LEN);
            if let Some(t) = shield {
                wr32(record(t).add(R_SHIELDED_BY), id(c));
            }
            wr32(r.add(R_FLAGS), rd32(r.add(R_FLAGS)) & !ORDER_VALID);
            f::<RecFn>(VALIDATE)(screen, r);
        }
        redraw(screen, c);
        let held = valid(c);
        if !held && FAILS.fetch_add(1, Ordering::Relaxed) < 20 {
            grim_runtime::log(&format!(
                "{ID}: {}'s recorded order (type {}) doesn't hold now; left unset",
                name(c),
                o.kind()
            ));
        }
        held
    }

    pub fn battle_rect(screen: *mut u8) -> Option<(i32, i32, i32, i32)> {
        // SAFETY: the screen's button row and its BATTLE widget.
        unsafe {
            let row = rd32(screen.add(SCREEN_ROW)) as *const u8;
            if row.is_null() {
                return None;
            }
            let b = rd32(row.add(ROW_BATTLE)) as *const u8;
            if b.is_null() {
                return None;
            }
            Some((
                rd32(b.add(0x1C)) as i32,
                rd32(b.add(0x20)) as i32,
                rd32(b.add(0x24)) as i32,
                rd32(b.add(0x28)) as i32,
            ))
        }
    }

    pub fn byte(addr: u32) -> u8 {
        // SAFETY: a game global.
        unsafe { *(grim_runtime::va(addr) as *const u8) }
    }

    pub fn dword(addr: u32) -> u32 {
        // SAFETY: a game global.
        unsafe { rd32(grim_runtime::va(addr) as *const u8) }
    }
}

#[cfg(target_arch = "x86")]
mod screen {
    use super::game::*;
    use super::*;

    /// At BATTLE: every valid order, and each SPELL order as that character's last spell.
    pub fn snapshot() {
        note_first(4, "BATTLE with orders noted");
        let mut m = memory();
        m.last.clear();
        m.shields.clear();
        for c in party() {
            if !valid(c) {
                continue;
            }
            let o = capture(c);
            if !recordable(o.kind()) {
                continue;
            }
            let who = name(c);
            if o.kind() == T_SPELL {
                upsert(&mut m.spells, &who, o.clone());
            }
            if o.kind() == T_SHIELD && o.shield.is_some() {
                m.shields.push((who.clone(), o.clone()));
            }
            m.last.push((who, o));
        }
    }

    /// `remember_shield`: a guard whose SHIELD lost its target at the last fight's end (type 7, +0x39D 0: within a
    /// fight the handler always writes a target, and a changed action clears the type) gets the SHIELD it had at
    /// the last BATTLE back. Each noted SHIELD is tried once.
    pub fn restore_shields(screen: *mut u8) {
        if memory().shields.is_empty() {
            return;
        }
        for c in party() {
            if !can_act(c) {
                continue;
            }
            let now = capture(c);
            if now.kind() != T_SHIELD || now.target() != 0 {
                continue;
            }
            let who = name(c);
            let o = {
                let mut m = memory();
                let Some(i) = m.shields.iter().position(|(n, _)| *n == who) else {
                    continue;
                };
                m.shields.remove(i).1
            };
            let held = apply(screen, c, &o);
            grim_runtime::log(&format!(
                "{ID}: {who} shields {} again: {}",
                o.shield.as_deref().unwrap_or("?"),
                if held {
                    "holds"
                } else {
                    "doesn't hold (gone, dead or in another rank); left unset"
                }
            ));
        }
    }

    fn fight(screen: *mut u8, c: usize) {
        if !can_act(c) || (valid(c) && capture(c).kind() == T_FIGHT) {
            return;
        }
        if can_take(c, ACT_FIGHT as usize) {
            give(screen, c, ACT_FIGHT, true);
        }
    }

    fn character(screen: *mut u8, c: usize) {
        let who = name(c);
        let last = find(&memory().last, &who).cloned();
        let mut items: Vec<(i32, String, bool)> = ACTIONS
            .iter()
            .enumerate()
            .map(|(k, (n, _))| (k as i32, n.to_string(), can_take(c, k)))
            .collect();
        if last.is_some() {
            items.push((ID_LAST, "SAME AS LAST ROUND".into(), can_act(c)));
        }
        let r = pick(screen, &format!("ORDERS FOR {who}"), &items, "BACK");
        if r == ID_LAST {
            if let Some(o) = last {
                apply(screen, c, &o);
            }
        } else if (0..ACTIONS.len() as i32).contains(&r) {
            give(screen, c, r as u8, false);
        }
    }

    fn plans(screen: *mut u8) {
        let mut items = Vec::new();
        let plans = {
            let mut m = memory();
            if m.plans.is_none() {
                m.plans = Some(load_plans());
            }
            m.plans.clone().unwrap_or_default()
        };
        for (i, p) in plans.iter().enumerate() {
            let n = i + 1;
            items.push(match p {
                Some(p) => (
                    ID_USE_PLAN + n as i32,
                    format!("USE {}", plan_name(&p.name, n)),
                    true,
                ),
                None => (ID_USE_PLAN + n as i32, format!("PLAN {n}: EMPTY"), false),
            });
        }
        let any = party().into_iter().any(valid);
        for n in 1..=PLANS {
            items.push((
                ID_SAVE_PLAN + n as i32,
                format!("SAVE THESE ORDERS AS PLAN {n}"),
                any,
            ));
        }
        let r = pick(screen, "SAVED PLANS", &items, "BACK");
        if (ID_USE_PLAN + 1..=ID_USE_PLAN + PLANS as i32).contains(&r) {
            let i = (r - ID_USE_PLAN - 1) as usize;
            if let Some(p) = &plans[i] {
                note_first(3, "saved plan used");
                for c in party() {
                    if let Some(o) = find(&p.orders, &name(c)) {
                        apply(screen, c, o);
                    }
                }
            }
        } else if (ID_SAVE_PLAN + 1..=ID_SAVE_PLAN + PLANS as i32).contains(&r) {
            let i = (r - ID_SAVE_PLAN - 1) as usize;
            let orders: Vec<(String, Order)> = party()
                .into_iter()
                .filter(|&c| valid(c))
                .map(|c| (name(c), capture(c)))
                .filter(|(_, o)| recordable(o.kind()))
                .collect();
            let mut m = memory();
            let mut all = m.plans.clone().unwrap_or_default();
            let keep = all[i].as_ref().map(|p| p.name.clone()).unwrap_or_default();
            all[i] = Some(Plan {
                name: if keep.trim().is_empty() {
                    format!("PLAN {}", i + 1)
                } else {
                    keep
                },
                orders,
            });
            save_plans(&all);
            m.plans = Some(all);
            grim_runtime::log(&format!("{ID}: plan {} saved", i + 1));
        }
    }

    pub fn run(screen: *mut u8) {
        note_first(0, "PARTY ORDERS screen");
        loop {
            let mut items: Vec<(i32, String, bool)> = party()
                .into_iter()
                .map(|c| {
                    (
                        ID_CHAR + c as i32,
                        format!("{}: {}", name(c), order_text(c)),
                        can_act(c),
                    )
                })
                .collect();
            let has_last = !memory().last.is_empty();
            let has_spells = !memory().spells.is_empty();
            items.push((ID_FIGHT, "EVERYONE FIGHTS".into(), true));
            items.push((ID_LAST, "SAME AS LAST ROUND".into(), has_last));
            items.push((
                ID_ROLE,
                "CASTERS: LAST SPELL, OTHERS: FIGHT".into(),
                has_spells,
            ));
            items.push((ID_PLANS, "SAVED PLANS".into(), true));
            let r = pick(screen, "PARTY ORDERS", &items, "DONE");
            match r {
                ID_FIGHT => {
                    note_first(1, "preset");
                    for c in party() {
                        fight(screen, c);
                    }
                }
                ID_LAST => {
                    note_first(1, "preset");
                    let last = memory().last.clone();
                    for c in party() {
                        if let Some(o) = find(&last, &name(c)) {
                            apply(screen, c, o);
                        }
                    }
                }
                ID_ROLE => {
                    note_first(1, "preset");
                    let spells = memory().spells.clone();
                    for c in party() {
                        let held = find(&spells, &name(c)).is_some_and(|o| apply(screen, c, o));
                        if !held {
                            fight(screen, c);
                        }
                    }
                }
                ID_PLANS => plans(screen),
                r if (ID_CHAR..ID_CHAR + 8).contains(&r) => {
                    character(screen, (r - ID_CHAR) as usize)
                }
                _ => break,
            }
        }
        refresh_all(screen);
    }
}

/// After the orders loop asked the button row for its result: notes the orders at BATTLE, opens the screen on
/// the key or a right-click on BATTLE. Returns the result the loop goes on with.
#[cfg(target_arch = "x86")]
extern "C" fn after_row(screen: *mut u8, result: i32) -> i32 {
    grim_runtime::guard::call_or(
        ID,
        || {
            use game::*;
            let down = byte(RIGHT_DOWN) != 0;
            let was = RIGHT_WAS_DOWN.swap(down, Ordering::Relaxed);
            if result == 0 {
                screen::snapshot();
                return result;
            }
            if result != -1 || screen.is_null() {
                return result;
            }
            if REMEMBER_SHIELD.load(Ordering::Relaxed) {
                screen::restore_shields(screen);
            }
            let key = KEY.load(Ordering::Relaxed) as u8;
            let k = byte(grim_runtime::addr::KEY_BYTE);
            let pressed = key != 0
                && byte(grim_runtime::addr::KEY_KIND) == 1
                && k.to_ascii_lowercase() == key;
            let clicked = RIGHT_CLICK.load(Ordering::Relaxed)
                && was
                && !down
                && battle_rect(screen).is_some_and(|(x, y, w, h)| {
                    let (px, py) = (dword(POINTER_X) as i32, dword(POINTER_Y) as i32);
                    px >= x && px < x + w && py >= y && py < y + h
                });
            if pressed || clicked {
                screen::run(screen);
            }
            result
        },
        || result,
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// The button row's result call: the original through its thunk (ecx = the row), then `after_row` with the
    /// loop's screen ([ebp-4] of 0x5C5CE0).
    #[unsafe(naked)]
    pub extern "C" fn row_stub() {
        core::arch::naked_asm!(
            "call dword ptr [{t}]",
            "push eax",
            "push dword ptr [ebp - 4]",
            "call {f}",
            "add esp, 8",
            "ret",
            t = sym ROW_THUNK_VA,
            f = sym after_row,
        )
    }

    pub unsafe extern "thiscall" fn list_detour(
        this: *mut u8,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        e: u32,
    ) -> i32 {
        if AUTO.load(Ordering::Relaxed) {
            note_first(5, "attack list answered by a preset");
            return 0;
        }
        // SAFETY: the trampoline runs the original with the same arguments.
        unsafe {
            let f: game::ListFn = std::mem::transmute(LIST_TRAMP.load(Ordering::Relaxed));
            f(this, a, b, c, d, e)
        }
    }

    pub unsafe extern "thiscall" fn group_detour(
        this: *mut u8,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
    ) -> i32 {
        if AUTO.load(Ordering::Relaxed) {
            note_first(6, "group list answered by a preset");
            return 1;
        }
        // SAFETY: as above.
        unsafe {
            let f: game::GroupFn = std::mem::transmute(GROUP_TRAMP.load(Ordering::Relaxed));
            f(this, a, b, c, d)
        }
    }
}

/// The `call rel32` at `at` to `target` (both live).
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

/// The key setting as the game's key byte (lower-case ASCII letter or digit), 0 = none.
pub fn key_byte(s: &str) -> Option<u8> {
    let t = s.trim();
    if t.is_empty() {
        return Some(0);
    }
    let mut ch = t.chars();
    let c = ch.next()?;
    (ch.next().is_none() && c.is_ascii_alphanumeric()).then(|| c.to_ascii_lowercase() as u8)
}

#[cfg(target_arch = "x86")]
fn install(ctx: &mut ModCtx) -> Result<(), String> {
    ROW_THUNK_VA.store(ctx.va(ROW_THUNK), Ordering::Relaxed);
    let expect = call_bytes(ROW_CALL as usize, ROW_THUNK as usize);
    let at = ctx.va(ROW_CALL);
    ctx.patch(
        ROW_CALL,
        &expect,
        &call_bytes(at, detours::row_stub as *const () as usize),
    )?;
    // SAFETY: thiscall detours with the functions' signatures; they call the trampolines.
    let t = unsafe {
        ctx.hook(
            LIST_POPUP,
            &POPUP_PROLOGUE,
            detours::list_detour as *const () as usize,
        )?
    };
    LIST_TRAMP.store(t, Ordering::Relaxed);
    let t = unsafe {
        ctx.hook(
            GROUP_POPUP,
            &POPUP_PROLOGUE,
            detours::group_detour as *const () as usize,
        )?
    };
    GROUP_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let key = ctx
        .settings()
        .get("key")
        .and_then(|v| v.as_str())
        .unwrap_or("P")
        .to_string();
    let k = match key_byte(&key) {
        Some(k) => k,
        None => {
            ctx.log(&format!(
                "key = \"{key}\" is not one letter or digit: using P"
            ));
            b'p'
        }
    };
    KEY.store(u32::from(k), Ordering::Relaxed);
    RIGHT_CLICK.store(ctx.bool("right_click_battle"), Ordering::Relaxed);
    REMEMBER_SHIELD.store(ctx.bool("remember_shield"), Ordering::Relaxed);
    if REMEMBER_SHIELD.load(Ordering::Relaxed) {
        ctx.log("SHIELD orders carry into the next fight");
    }
    if k == 0 && !RIGHT_CLICK.load(Ordering::Relaxed) && !REMEMBER_SHIELD.load(Ordering::Relaxed) {
        ctx.log("no key, no right-click, no remembered SHIELD: nothing to do, not installed");
        return Ok(());
    }
    install(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(kind: u32, group: u32) -> Order {
        let mut o = Order {
            choice: 0,
            a: [0; A_LEN],
            b: [0; B_LEN],
            shield: None,
        };
        o.a[A_TYPE..A_TYPE + 4].copy_from_slice(&kind.to_le_bytes());
        o.set_group(group);
        o
    }

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["key"].as_str(), Some("P"));
        assert_eq!(t["right_click_battle"].as_bool(), Some(true));
        assert_eq!(t["remember_shield"].as_bool(), Some(true));
    }

    #[test]
    fn keys() {
        assert_eq!(key_byte("P"), Some(b'p'));
        assert_eq!(key_byte("o"), Some(b'o'));
        assert_eq!(key_byte("7"), Some(b'7'));
        assert_eq!(key_byte(""), Some(0));
        assert_eq!(key_byte("F1"), None);
        assert_eq!(key_byte("-"), None);
    }

    #[test]
    fn groups_fit() {
        assert_eq!(fit_group(3, 2), 1);
        assert_eq!(fit_group(2, 2), 2);
        assert_eq!(fit_group(0, 2), 0);
        assert_eq!(fit_group(1, 0), 1);
    }

    #[test]
    fn record_layout() {
        // Flint's FIGHT (rig s31): hand 0 kind 2, slot 6, item 0x87, in hand; type 1; group 1.
        let mut o = order(T_FIGHT, 1);
        o.a[0] = 2;
        o.a[4] = 6;
        o.a[8] = 0x87;
        o.a[12] = 1;
        assert_eq!(o.attack(0), 2);
        assert_eq!(o.attack(1), 0);
        assert_eq!(A_TYPE, 0x1C);
        assert_eq!(A_GROUP, 0x24);
        assert_eq!(R_ORDER_A + A_LEN, 0x3A5);
    }

    #[test]
    fn describes() {
        let atk = |k: u32, _item: u32| ["", "THRUST", "STAB"][k as usize].to_string();
        let sp = |s: u32| {
            if s == 40 {
                "ENERGY BOLT".into()
            } else {
                format!("#{s}")
            }
        };
        let who = |t: u32| if t == 3 { "AGATHA".into() } else { "?".into() };
        let mut f = order(T_FIGHT, 1);
        f.a[0] = 2;
        assert_eq!(describe(&f, true, 1, atk, sp, who), "FIGHT - STAB");
        assert_eq!(
            describe(&f, true, 2, atk, sp, who),
            "FIGHT - STAB > GROUP 1"
        );
        assert_eq!(describe(&f, false, 2, atk, sp, who), "NO ORDER");
        let mut s = order(T_SPELL, 1);
        s.b[0] = 40;
        s.b[4] = 1;
        assert_eq!(describe(&s, true, 1, atk, sp, who), "SPELL - ENERGY BOLT 1");
        let mut sh = order(T_SHIELD, 0);
        sh.set_target(3);
        assert_eq!(describe(&sh, true, 1, atk, sp, who), "SHIELD AGATHA");
        assert_eq!(describe(&order(T_HIDE, 0), true, 3, atk, sp, who), "HIDE");
    }

    #[test]
    fn plans_round_trip() {
        let mut f = order(T_FIGHT, 2);
        f.a[0] = 2;
        f.choice = 0;
        let mut sh = order(T_SHIELD, 0);
        sh.choice = 2;
        sh.shield = Some("AGATHA".into());
        let plans: [Option<Plan>; PLANS] = [
            Some(Plan {
                name: "FIRST ROUND".into(),
                orders: vec![("FLINT".into(), f), ("KING KULL".into(), sh)],
            }),
            None,
            Some(Plan::default()),
        ];
        let text = plans_to_toml(&plans);
        assert_eq!(plans_from_toml(&text), plans);
    }

    #[test]
    fn plans_bad_entries_skipped() {
        let t = "[plan2]\nname = \"X\"\n[[plan2.order]]\ncharacter = \"A\"\nchoice = 9\na = \"00\"\nb = \"00\"\n";
        let p = plans_from_toml(t);
        assert!(p[0].is_none());
        assert_eq!(p[1].as_ref().unwrap().orders.len(), 0);
        assert!(plans_from_toml("not toml [").iter().all(Option::is_none));
    }

    #[test]
    fn fight_target_dropped() {
        let mut f = order(T_FIGHT, 1);
        f.set_target(0x20);
        normalise(&mut f);
        assert_eq!(f.target(), 0);
        let mut sh = order(T_SHIELD, 0);
        sh.set_target(3);
        normalise(&mut sh);
        assert_eq!(sh.target(), 3);
    }

    #[test]
    fn recorded_types() {
        for k in [
            T_FIGHT, T_SPELL, T_POWER, T_HIDE, T_SHIELD, T_USE, T_RETREAT,
        ] {
            assert!(recordable(k));
        }
        for k in [0, T_CAST, T_EQUIP, 9, 13] {
            assert!(!recordable(k));
        }
    }

    #[test]
    fn plan_names() {
        assert_eq!(plan_name("first round", 1), "FIRST ROUND");
        assert_eq!(plan_name("  ", 2), "PLAN 2");
        assert_eq!(plan_name(&"x".repeat(40), 3).len(), PLAN_NAME_MAX);
    }

    #[test]
    fn labels() {
        assert_eq!(label("Energy Bolt"), "ENERGY BOLT");
        assert_eq!(label("a\u{e9}b\n"), "AB");
    }

    #[test]
    fn row_call_rebuilds() {
        assert_eq!(
            call_bytes(ROW_CALL as usize, ROW_THUNK as usize),
            [0xE8, 0x0A, 0xB8, 0xE3, 0xFF]
        );
    }
}
