//! translation (2.79): plays the game in another language.
//!
//! - **Text** ([`load`]): the language's `.po` files (written by `grimoire-mods export-text` and translated) are
//!   read from `mods\translation\<language>\` (and its `npc\` folder). Every text entry of the data pack goes
//!   through the loader 0x565470 (reads the entry into a cached buffer at slot +0x1E and decodes it): when it has
//!   just read a text entry the language translates, the mod puts a translated copy of the decoded entry in its
//!   place (built once by `grim_text::build`: tables by index, messages re-wrapped to the box, English for every
//!   gap). docs/re/data-pack.md, "Translations".
//! - **Letters** ([`draw`]): the game's FGF fonts hold the 96 ASCII glyphs only. The game draws all its text
//!   through Fastgraph/Fonts (print 0x622E1C, clipped print 0x623504, width 0x623490, height 0x6230F8); for a
//!   string with letters outside ASCII, and every string in the game's fonts but the tiny one when the language has
//!   such letters (`own_font`: one typeface per box, 2.118), the hooks draw it themselves: each
//!   letter rendered once by Windows' GDI in a font of the system (Georgia, with fallbacks for scripts it lacks),
//!   as a one-colour bitmap at the game font's height, drawn with Fastgraph's own bitmap routine 0x626F9C at the
//!   text cursor, in the current colour, clipped as the game clips. docs/re/text-drawing.md.

#[cfg(target_arch = "x86")]
mod draw;
// Used by the drawing hooks (32-bit only); tested on the host.
#[cfg_attr(not(target_arch = "x86"), allow(dead_code))]
mod glyphs;
mod load;

use grim_runtime::{ModCtx, ModDef};

pub static MOD: ModDef = ModDef {
    id: "translation",
    about: "Plays the game in another language: translated text from mods\\translation\\<language>, and letters the game's fonts lack.",
    enabled: true,
    defaults: "# The language to play in: the name of a folder in mods\\translation holding the translated .po files\n\
               # (made from an export-text export, see its README.txt). Empty: the game's own English.\n\
               language = \"\"\n\
               # The font letters outside ASCII are drawn in (the game's own fonts have none): any font installed in\n\
               # Windows or, under Proton, in the game's prefix. Scripts it lacks come from fallback fonts.\n\
               font = \"Georgia\"\n\
               # Letter size in percent of the game font's height (50 to 200).\n\
               size = 115\n\
               # Bold letters: \"auto\" (where the game's font is heavy), \"on\", \"off\".\n\
               bold = \"auto\"\n\
               # Which text that font draws: \"needed\" (all text, if the language has letters the game's fonts lack),\n\
               # \"all\" (all text, in any language), \"line\" (only lines with such letters: one box can mix two\n\
               # typefaces). The tiny HPS/SPI/VIT/MAG labels keep the game's font unless a line needs other letters.\n\
               own_font = \"needed\"",
    init,
};

fn text_setting(ctx: &ModCtx, key: &str) -> String {
    ctx.settings()
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Checks that the exe holds `expect` at `addr` (a routine the mod calls without hooking it; no relocated bytes).
#[cfg(target_arch = "x86")]
fn expect_bytes(ctx: &ModCtx, addr: u32, expect: &[u8]) -> Result<(), String> {
    let img = ctx.image();
    let rva = (addr - 0x40_0000) as usize;
    match img.bytes().get(rva..rva + expect.len()) {
        Some(b) if b == expect => Ok(()),
        b => Err(format!(
            "{addr:#x}: found {b:02X?} where {expect:02X?} was expected"
        )),
    }
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let language = text_setting(ctx, "language");
    let font = text_setting(ctx, "font");
    let mode = match text_setting(ctx, "own_font").to_ascii_lowercase().as_str() {
        "all" => glyphs::OWN_ALL,
        "needed" | "" => glyphs::OWN_NEEDED,
        "line" => glyphs::OWN_LINE,
        other => {
            return Err(format!(
                "own_font = \"{other}\": use \"needed\", \"all\" or \"line\""
            ));
        }
    };
    let size = match ctx.int("size") {
        Some(n @ 50..=200) => n as u32,
        Some(n) => return Err(format!("size = {n}: 50 to 200")),
        None => 115,
    };
    let bold = match text_setting(ctx, "bold").to_ascii_lowercase().as_str() {
        "off" => 0,
        "on" => 1,
        "auto" | "" => 2,
        other => {
            return Err(format!(
                "bold = \"{other}\": use \"auto\", \"on\" or \"off\""
            ));
        }
    };
    if language.is_empty() && mode != glyphs::OWN_ALL {
        ctx.log("no language set: the game's English");
        return Ok(());
    }
    let dir = if language.is_empty() {
        None
    } else {
        let d = load::language_dir(&language)?;
        Some(d)
    };
    install(ctx, dir, font, mode, size, bold)
}

#[cfg(target_arch = "x86")]
fn install(
    ctx: &mut ModCtx,
    dir: Option<std::path::PathBuf>,
    font: String,
    mode: u8,
    size: u32,
    bold: u8,
) -> Result<(), String> {
    draw::install(ctx, font, mode, size, bold)?;
    if let Some(dir) = dir {
        load::install(ctx, dir)?;
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn install(
    _: &mut ModCtx,
    _: Option<std::path::PathBuf>,
    _: String,
    _: u8,
    _: u32,
    _: u8,
) -> Result<(), String> {
    Err("the translation mod runs only in the 32-bit game".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["language"].as_str(), Some(""));
        assert_eq!(t["font"].as_str(), Some("Georgia"));
        assert_eq!(t["size"].as_integer(), Some(115));
        assert_eq!(t["bold"].as_str(), Some("auto"));
        assert_eq!(t["own_font"].as_str(), Some("needed"));
    }
}
