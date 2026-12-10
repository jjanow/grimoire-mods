//! skip-intro: cuts the timed waits at launch (docs/findings/startup.md).
//!
//! The startup routine 0x4CA380 shows two screens before the main menu:
//! - the Golden Era Games splash: after the sound system and input are set up it fades the picture in, starts the
//!   splash tune and then spins on `GetTickCount` for 10 000 ms (0x4CA6AE..0x4CA6CB) with nothing else running;
//! - the box-art screen with the LOADING bar: it registers 9 998 narrative text entries, redrawing the bar and
//!   copying the whole screen to the window after each one, then spins until 3 000 ms have passed since the loop
//!   began (0x4CA991..0x4CA99E).
//!
//! `skip_splash` sets the splash wait to 0 ms. `skip_loading_screen` sets the 3 000 ms minimum to 0. The loading
//! bar itself tracks real work and stays: on the test rig the loop takes ~4.6 s, so the minimum never binds there;
//! it does on a machine that loads faster than 3 s. Drawing the bar only once (a jump at 0x4CA8D0 to 0x4CA956)
//! saved only ~0.9 s of those 4.6 s and left a frozen bar, so it is not done here (fast-load, s22, makes the loop
//! itself ~0.7 s and redraws the bar at a capped rate).

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "skip-intro",
    about: "Shorter launch: cuts the timed waits on the splash and loading screens.",
    enabled: true,
    defaults: "# Skip the 10-second wait on the Golden Era Games splash screen.\nskip_splash = true\n\
               # Skip the 3-second minimum on the loading screen (the loading itself still runs).\nskip_loading_screen = true",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Splash: `add eax, 10000` after `GetTickCount` (deadline of the spin at 0x4CA6BE).
const SPLASH_WAIT: u32 = 0x004C_A6B3;
const SPLASH_WAIT_OLD: [u8; 5] = [0x05, 0x10, 0x27, 0x00, 0x00];
const ADD_EAX_0: [u8; 5] = [0x05, 0x00, 0x00, 0x00, 0x00];
/// Loading screen: `add eax, 3000` after `GetTickCount` (deadline of the spin at 0x4CA991).
const LOADING_MIN: u32 = 0x004C_A807;
const LOADING_MIN_OLD: [u8; 5] = [0x05, 0xB8, 0x0B, 0x00, 0x00];

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("skip_splash") {
        ctx.patch(SPLASH_WAIT, &SPLASH_WAIT_OLD, &ADD_EAX_0)?;
        ctx.log("splash wait cut");
    }
    if ctx.bool("skip_loading_screen") {
        ctx.patch(LOADING_MIN, &LOADING_MIN_OLD, &ADD_EAX_0)?;
        ctx.log("loading screen minimum cut");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["skip_splash"].as_bool(), Some(true));
        assert_eq!(t["skip_loading_screen"].as_bool(), Some(true));
    }
}
