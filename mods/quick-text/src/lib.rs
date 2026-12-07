//! quick-text: message boxes without the fades, and no wait on the title card (docs/re/message-box.md).
//!
//! The message box 0x570430 (every narrative box in the game, e.g. the Quick Start messages) fades each page in
//! and the box out when it closes: up to 17 blend steps, each followed by a 41 ms spin on the clock
//! (0x5705BF and 0x5706ED, `add eax, 0x29`). Keys and clicks are only read in the wait after the fade, so a
//! press during the ~0.7 s fade is lost. `instant_messages` sets both spins to 0 ms: all 17 steps still run, in
//! one go, so the page ends up the same.
//!
//! Every game start (new game, Quick Start, loading a save) goes through 0x5A3E70, which shows the title card in
//! the 3D view and waits 3 000 ms or until Enter (0x5A4011, `add eax, 3000`). `skip_title_card` sets that wait
//! to 0; the jingle started just before it still plays.

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "quick-text",
    about: "Message boxes show their text at once; no wait on the title card when a game starts.",
    enabled: true,
    defaults: "# Message boxes (all of them, in the whole game) show each page at once instead of fading it in.\ninstant_messages = true\n\
               # Skip the 3-second title card shown when a game starts or a save is loaded.\nskip_title_card = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Message box 0x570430, page fade-in: `add eax, 41` after `GetTickCount` (spin at 0x5705C5).
const FADE_IN_WAIT: u32 = 0x0057_05BF;
/// Message box 0x570430, box fade-out: `add eax, 41` after `GetTickCount` (spin at 0x5706F3).
const FADE_OUT_WAIT: u32 = 0x0057_06ED;
const FADE_WAIT_OLD: [u8; 3] = [0x83, 0xC0, 0x29];
const FADE_WAIT_NEW: [u8; 3] = [0x83, 0xC0, 0x00];
/// Game start 0x5A3E70, title card: `add eax, 3000` after `GetTickCount` (spin at 0x5A4019).
const TITLE_WAIT: u32 = 0x005A_4011;
const TITLE_WAIT_OLD: [u8; 5] = [0x05, 0xB8, 0x0B, 0x00, 0x00];
const ADD_EAX_0: [u8; 5] = [0x05, 0x00, 0x00, 0x00, 0x00];

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("instant_messages") {
        ctx.patch(FADE_IN_WAIT, &FADE_WAIT_OLD, &FADE_WAIT_NEW)?;
        ctx.patch(FADE_OUT_WAIT, &FADE_WAIT_OLD, &FADE_WAIT_NEW)?;
        ctx.log("message box fades cut");
    }
    if ctx.bool("skip_title_card") {
        ctx.patch(TITLE_WAIT, &TITLE_WAIT_OLD, &ADD_EAX_0)?;
        ctx.log("title card wait cut");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["instant_messages"].as_bool(), Some(true));
        assert_eq!(t["skip_title_card"].as_bool(), Some(true));
    }
}
