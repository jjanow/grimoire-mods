//! Game addresses used by more than one mod (build 4388404, preferred base 0x400000; PLAN 1.5). Each with the
//! bytes a hook replaces, where it is hooked. Notes: docs/re/escape-back.md (key input, exploring screen),
//! docs/re/key-map.md (key translation table, the exploring screen's keys).

/// Key translation, once per pump pass (finput.cpp): turns the stored virtual key into the key byte, the press
/// kind and, for a few keys, an event code. Void, no arguments.
pub const KEY_TRANSLATE: u32 = 0x004B_8730;
/// `push ebp; mov ebp, esp; sub esp, 0x10`
pub const KEY_TRANSLATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];
/// The last `WM_KEYDOWN`'s virtual key (0 = none); the translation clears it.
pub const KEY_VK: u32 = 0x006C_30F4;
/// That message's lParam (bit 30: auto-repeat).
pub const KEY_LPARAM: u32 = 0x006C_30F8;
/// The translated key of this pump pass (0 = none, 1 = Escape, 0x0D = Enter, ...).
pub const KEY_BYTE: u32 = 0x006C_3438;
/// 1 = fresh press, 2 = auto-repeat (bit 30 of the message's lParam).
pub const KEY_KIND: u32 = 0x006C_3434;

/// One pass of the exploring screen (thiscall, game object): pump, panels, F-keys, the 3D view's move keys, the
/// six icons at the bottom. Returns EDX:EAX.
pub const EXPLORE_PASS: u32 = 0x005A_3900;
/// `push ebp; mov ebp, esp; sub esp, 0x30`
pub const EXPLORE_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x30];
/// Game object byte: 1 while the exploring screen takes input (the icons are polled only then).
pub const EXPLORE_READY: usize = 0x2E2;
/// Runs bottom icon N (thiscall, game object, N; `ret 4`). 0 rest, 1 map, 2 quest notes, 3 game menu, 4 workshop.
pub const ICON_ACTION: u32 = 0x0059_8BE0;
pub const ICON_GAME_MENU: u32 = 3;
pub const ICON_WORKSHOP: u32 = 4;

// ---- character panels and their action icons (docs/re/action-icon.md) ----

/// Global holding the game's party block: 8 character records of `RECORD_SIZE` bytes from its start.
pub const PARTY_PTR: u32 = 0x006C_34B0;
pub const RECORD_SIZE: usize = 0x43C;
/// Record dword: bit 1 set while the slot holds a character.
pub const RECORD_FLAGS: usize = 0x18;
/// Record byte +0x3F0 + mode: the index of the chosen action in that mode's list.
pub const RECORD_CHOICE: usize = 0x3F0;
/// Panel mode the panel code reads (0 = exploring, 2 = combat).
pub const PANEL_MODE: u32 = 0x006C_4EF8;
/// Per mode: (pointer to the list of action ids, count), 8 bytes each.
pub const ACTION_LISTS: u32 = 0x006B_5524;
/// Exploring screen object (the exploring pass's `this`): the eight panel objects, a pointer per character.
pub const SCREEN_PANELS: usize = 0x178;
/// Panel object: the character's record (pointer).
pub const PANEL_RECORD: usize = 0xC1;
/// Panel object: the action icon widget (pointer); its rectangle at +0x1C x, +0x20 y, +0x24 width, +0x28 height.
pub const PANEL_ICON: usize = 0xA1;
/// Sets dirty bits in a record's +0x1C (thiscall: record, bits; `ret 4`); bit 2 (4) = the action icon.
pub const RECORD_DIRTY: u32 = 0x005E_FF70;
/// Redraws a panel's parts named by its record's dirty bits (thiscall: panel).
pub const PANEL_REFRESH: u32 = 0x0055_71B0;
/// Performs the action a character's icon shows (thiscall: screen, character; `ret 4`).
pub const PERFORM: u32 = 0x0059_4370;
/// `push ebp; mov ebp, esp; sub esp, 0xC`
pub const PERFORM_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
