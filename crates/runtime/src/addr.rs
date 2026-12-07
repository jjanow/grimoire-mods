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
