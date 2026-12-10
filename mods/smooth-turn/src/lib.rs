//! smooth-turn: turns and side-steps animate under Proton as they do on Windows (docs/findings/walk-frames.md).
//!
//! One routine, 0x598490, plays every move on the exploring screen: case 1 turn left, 3 turn right, 2 forward,
//! 5 back, 4 and 6 the two side-steps. Each draws 16 frames and, after each, spins on the `GetTickCount` wrapper
//! 0x60D770 until a deadline: the previous frame's end plus 16 ms for forward and back, plus **1 ms** for turns and
//! side-steps. On Windows `GetTickCount` moves in ~15.6 ms ticks, so "plus 1" waits a whole tick and a turn takes
//! ~0.25 s, like a step. Wine's `GetTickCount` counts single milliseconds, so under Proton a turn's 16 frames go
//! out in ~18 ms and the view jumps (before fast-blit the slow screen copy hid this).
//!
//! The mod changes the 1 to `frame_ms` (default 15) at the eight `add eax, 1` that set those deadlines. 15 keeps
//! Windows as it was (every tick is 15 or 16 ms, so the deadline still falls on the next tick) and gives ~0.24 s
//! turns under Proton. 1 is the game's own value.

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "smooth-turn",
    about: "Turns and side-steps animate (about a quarter second) instead of jumping under Proton.",
    enabled: true,
    defaults: "# Milliseconds per frame of a turn or side-step (16 frames each). 15 matches Windows and the\n\
               # forward step; 1 is the game's own value (an instant jump under Proton). 1 to 100.\n\
               frame_ms = 15",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// `add eax, 1` after the clock read, setting a frame's deadline: turn left (0x59858F before the loop, 0x598613 in
/// it), turn right (0x5986DE, 0x598764), side-steps (0x5989B1, 0x598A4D and 0x598AF0, 0x598B8C).
const SITES: [u32; 8] = [
    0x0059_858F,
    0x0059_8613,
    0x0059_86DE,
    0x0059_8764,
    0x0059_89B1,
    0x0059_8A4D,
    0x0059_8AF0,
    0x0059_8B8C,
];
const ADD_EAX_1: [u8; 3] = [0x83, 0xC0, 0x01];

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let ms = ctx.int("frame_ms").unwrap_or(15).clamp(1, 100) as u8;
    if ms == 1 {
        ctx.log("frame_ms = 1: left as the game has it");
        return Ok(());
    }
    for site in SITES {
        ctx.patch(site, &ADD_EAX_1, &[0x83, 0xC0, ms])?;
    }
    ctx.log(&format!("turns and side-steps: {ms} ms a frame"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["frame_ms"].as_integer(), Some(15));
    }
}
