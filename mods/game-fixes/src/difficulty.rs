//! **Fights don't take DIFFICULTY LEVEL as set** (`fight_difficulty`; docs/re/difficulty.md).
//!
//! The fight set-up 0x5C4FF0 (thiscall on the game object) works out the fight's level (game +0x2AA) only while
//! the field is negative: argument 4 − 1 when the caller gives one (≥ 1), else DIFFICULTY LEVEL (game.cfg +0x0C,
//! 0x6C34CC). It then hands +0x2AA to 0x5C57E0 (through 0x5C5780), which expects the caller's form (level + 1, or
//! 0 for the setting): it resets +0x2AA to −1, takes argument − 1 when it is ≥ 1, else the setting, and stores
//! that. Two slips together:
//! - nothing sets +0x2AA back to −1 after a fight (only the world's creation 0x56A390 and 0x5C57E0 itself, before
//!   it stores the level), so every later fight skips the setting and reuses the last fight's level;
//! - the level is passed as if it were level + 1, so the first fight comes out one level below the setting and
//!   each later one lower again, down to NOVICE; the one after that takes the setting itself.
//!
//! At MASTER the fights went 2, 1, 0, 3, 2, 1, 0, 3 ... ; at VETERAN 0, 1, 0, 1 (rig s50 with the fix: 3); a change in SETTINGS only
//! showed once the cycle came back round. The level drives the fight's monster cap (0x569DE0(6, 24, level × 20)),
//! each group's size (0x5CA6A0: from the monster record's +0x26..+0x28) and two more monster rolls (0x5CAD10,
//! 0x5CB9E0).
//!
//! The fix rewrites the block at 0x5C51DB: every fight takes argument 4 (when ≥ 1) or the setting + 1, keeps that
//! in the routine's own temporary [ebp−0xCC] for the call, and stores the level (one less) in +0x2AA as before;
//! the push at 0x5C5237 reads the temporary instead of +0x2AA. So 0x5C57E0 gets the form it expects and resolves
//! the level the fight is meant to have. The other fight kind (argument 1 = 1, 0x5C6210) uses +0x2AA as before.

use grim_runtime::ModCtx;

/// `cmp dword [eax+0x2AA], 0; jge 0x5C5213; cmp dword [ebp+0x14], 0; jle ...; mov ecx, [ebp+0x14];
/// sub ecx, 1; mov [ebp-0xCC], ecx; jmp ...; mov edx, [0x6C34CC]; mov [ebp-0xCC], edx; mov eax, [ebp-0x14];
/// mov ecx, [ebp-0xCC]; mov [eax+0x2AA], ecx` (56 bytes, up to 0x5C5213).
pub const RESOLVE: u32 = 0x005C_51DB;
pub const RESOLVE_OLD: [u8; 56] = [
    0x83, 0xB8, 0xAA, 0x02, 0x00, 0x00, 0x00, 0x7D, 0x2F, 0x83, 0x7D, 0x14, 0x00, 0x7E, 0x0E, 0x8B,
    0x4D, 0x14, 0x83, 0xE9, 0x01, 0x89, 0x8D, 0x34, 0xFF, 0xFF, 0xFF, 0xEB, 0x0C, 0x8B, 0x15, 0xCC,
    0x34, 0x6C, 0x00, 0x89, 0x95, 0x34, 0xFF, 0xFF, 0xFF, 0x8B, 0x45, 0xEC, 0x8B, 0x8D, 0x34, 0xFF,
    0xFF, 0xFF, 0x89, 0x88, 0xAA, 0x02, 0x00, 0x00,
];
/// The setting's global, written into the new code at its live address.
pub const SETTING: u32 = 0x006C_34CC;

/// The new block: `setting` is the live address of DIFFICULTY LEVEL.
pub fn resolve_new(setting: u32) -> [u8; 56] {
    let a = setting.to_le_bytes();
    let code: [u8; 32] = [
        0x8B, 0x4D, 0x14, // mov ecx, [ebp+0x14]      ; the caller's level + 1, or 0
        0x85, 0xC9, // test ecx, ecx
        0x7F, 0x07, // jg have
        0x8B, 0x0D, a[0], a[1], a[2], a[3], // mov ecx, [setting]
        0x41, // inc ecx                                ; setting + 1
        0x89, 0x8D, 0x34, 0xFF, 0xFF, 0xFF, // have: mov [ebp-0xCC], ecx
        0x49, // dec ecx                                ; the level
        0x8B, 0x45, 0xEC, // mov eax, [ebp-0x14]        ; this
        0x89, 0x88, 0xAA, 0x02, 0x00, 0x00, // mov [eax+0x2AA], ecx
        0xEB, 0x18, // jmp 0x5C5213
    ];
    let mut out = [0x90u8; 56];
    out[..32].copy_from_slice(&code);
    out
}

/// `mov edx, [ecx+0x2AA]` → `mov edx, [ebp-0xCC]` (the value pushed for 0x5C57E0).
pub const PASS: u32 = 0x005C_5237;
pub const PASS_OLD: [u8; 6] = [0x8B, 0x91, 0xAA, 0x02, 0x00, 0x00];
pub const PASS_NEW: [u8; 6] = [0x8B, 0x95, 0x34, 0xFF, 0xFF, 0xFF];

pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    let setting = ctx.va(SETTING) as u32;
    ctx.patch(RESOLVE, &RESOLVE_OLD, &resolve_new(setting))?;
    ctx.patch(PASS, &PASS_OLD, &PASS_NEW)?;
    ctx.log(
        "DIFFICULTY LEVEL: every fight takes the setting (fights used to come out lower each time)",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_fits_and_jumps_land() {
        let n = resolve_new(0x006C_34CC);
        assert_eq!(n.len(), RESOLVE_OLD.len());
        // jg at +5 skips to +14 (the store); jmp at +30 lands on 0x5C5213 (the end of the old block).
        assert_eq!(5 + 2 + n[6] as usize, 14);
        assert_eq!(RESOLVE as usize + 32 + n[31] as usize, 0x5C_5213);
        assert_eq!(RESOLVE as usize + RESOLVE_OLD.len(), 0x5C_5213);
        assert_eq!(&n[9..13], &0x006C_34CCu32.to_le_bytes());
        assert!(n[32..].iter().all(|&b| b == 0x90));
        // The old block read the setting at +31 (mov edx, [0x6C34CC]).
        assert_eq!(&RESOLVE_OLD[31..35], &0x006C_34CCu32.to_le_bytes());
    }
}
