//! game-fixes: plain bugs in the game, fixed (each fix can be turned off).
//!
//! **HIGHLIGHT KEYWORDS works backwards** (community B23: "underlines with NONE"). The Configuration option is
//! game.cfg field 0xB (0x6C34EC); its value list (0x6B4090) is 0 = UNDERLINE (the default), 1 = NONE. The two
//! text routines that use it (0x5D98C0, 0x5D9E70) run the keyword marker 0x5D9500 (each word looked up in the
//! keyword table, matches marked) only when the field is 1, so UNDERLINE marked nothing and NONE marked the
//! keywords. The fix compares with 0 instead (`cmp dword [0x6C34EC], 1` → `, 0` at 0x5D9B31 and 0x5D9FE6).
//! Notes: docs/re/keywords.md.

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "game-fixes",
    about: "Fixes plain bugs in the game: the HIGHLIGHT KEYWORDS setting works the right way round.",
    enabled: true,
    defaults: "# HIGHLIGHT KEYWORDS (Configuration) did the opposite of what it said: UNDERLINE marked nothing and\n\
               # NONE marked the keywords. true = fixed.\n\
               keyword_setting = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The immediate of `cmp dword [0x6C34EC], 1` (83 3D EC 34 6C 00 01) in 0x5D98C0 and 0x5D9E70: the last byte.
const KEYWORD_CMP: [u32; 2] = [0x005D_9B37, 0x005D_9FEC];

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("keyword_setting") {
        for site in KEYWORD_CMP {
            ctx.patch(site, &[0x01], &[0x00])?;
        }
        ctx.log("HIGHLIGHT KEYWORDS: UNDERLINE marks keywords, NONE doesn't");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["keyword_setting"].as_bool(), Some(true));
    }
}
