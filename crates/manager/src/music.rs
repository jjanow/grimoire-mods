//! Music instruments for Proton and Wine bottles: Microsoft's General MIDI set `gm.dls` in the game's Wine prefix.
//!
//! The game's music is a MIDI file played through DirectMusic, which needs a General MIDI instrument set. On
//! Windows that is `C:\Windows\System32\drivers\gm.dls`. A Proton prefix has none, and Proton's fallback (a
//! soundfont in the host's `/usr/share/sounds/sf2`) can't be seen from Steam's runtime container, so the music
//! is silent. (The loader's music-fix makes Wine load the instruments; this provides them.)
//!
//! The file comes from Microsoft's DirectX redistributable of April 2006, the same file and checksum winetricks'
//! `gmdls` verb uses (a winetricks/protontricks download already in the cache is reused). The redistributable is
//! a self-extracting cabinet holding `DirectX.cab`, which holds `gm16.dls`; that becomes `gm.dls` in the
//! prefix's `syswow64\drivers` (what the 32-bit game sees as System32 in a 64-bit prefix) and
//! `system32\drivers`. A `gm.dls` already there is never replaced. Uninstall removes only copies we wrote that
//! are unchanged.
//!
//! A game inside a Wine bottle (CrossOver, Whisky, Wineskin on a Mac; a Windows Steam in a plain Wine prefix)
//! gets the file in that bottle's own `windows` folder. Whether a Mac wrapper's Wine lacks the instruments the
//! same way is not checked `[?]`; a bottle that has a `gm.dls` keeps it.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use crate::install::{sha256_hex, write_atomic};
use crate::tr;

pub const APP_ID: &str = "650670";
pub const REDIST_URL: &str = "https://web.archive.org/web/20100920035904/https://download.microsoft.com/download/3/9/7/3972f80c-5711-4e14-9483-959d48a2d03b/directx_apr2006_redist.exe";
pub const REDIST_SHA256: &str = "dd8c3d401efe4561b67bd88475201b2f62f43cd23e4acc947bb34a659fa74952";
const REDIST_NAME: &str = "directx_apr2006_redist.exe";
pub const GM_DLS_SHA256: &str = "3229b09b9d7d9f3f4793b0d9b34fe6abc75cfa4a2503c0c90f43ff651ba7f2c0";

/// The game's Wine prefix, if it exists: the Proton prefix (`steamapps/compatdata/650670/pfx` of the library
/// holding the game; made the first time the game runs under Proton), else the bottle the game sits in, else
/// the prefix a launcher keeps apart from a GOG copy (Heroic).
pub fn prefix(game_dir: &Path) -> Option<PathBuf> {
    let proton = game_dir
        .parent()
        .and_then(Path::parent)
        .map(|steamapps| steamapps.join("compatdata").join(APP_ID).join("pfx"))
        .filter(|pfx| pfx.join("drive_c").join("windows").is_dir());
    proton
        .or_else(|| crate::bottle::prefix_of(game_dir))
        .or_else(|| crate::gog::launcher_prefix(game_dir))
        .filter(|pfx| pfx.join("drive_c").join("windows").is_dir())
}

/// Where `gm.dls` goes in `pfx`: `syswow64\drivers` if the prefix has one (64-bit), and `system32\drivers`.
pub fn targets(pfx: &Path) -> Vec<PathBuf> {
    let win = pfx.join("drive_c").join("windows");
    let mut v = Vec::new();
    if win.join("syswow64").is_dir() {
        v.push(win.join("syswow64").join("drivers").join("gm.dls"));
    }
    v.push(win.join("system32").join("drivers").join("gm.dls"));
    v
}

#[derive(Debug, PartialEq)]
pub enum State {
    /// No Proton prefix next to the game (not Proton, or the game never ran).
    NoPrefix,
    /// The 32-bit game's `gm.dls` is there (ours or not).
    Present,
    Missing,
}

pub fn state(game_dir: &Path) -> State {
    match prefix(game_dir) {
        None => State::NoPrefix,
        Some(pfx) if targets(&pfx)[0].is_file() => State::Present,
        Some(_) => State::Missing,
    }
}

/// Finds the cabinet (`MSCF` header, version 1.3) inside a self-extracting exe.
fn find_cab(bytes: &[u8]) -> Option<&[u8]> {
    let mut i = 0;
    while let Some(off) = bytes[i..].windows(4).position(|w| w == b"MSCF") {
        let at = i + off;
        let h = &bytes[at..];
        if h.len() >= 36 && h[4..8] == [0; 4] && h[24] == 3 && h[25] == 1 {
            let size = u32::from_le_bytes([h[8], h[9], h[10], h[11]]) as usize;
            if size >= 36 && size <= h.len() {
                return Some(&h[..size]);
            }
        }
        i = at + 1;
    }
    None
}

/// One file out of a cabinet, by name (case ignored).
fn cab_file(cab_bytes: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let mut cab =
        cab::Cabinet::new(Cursor::new(cab_bytes)).map_err(|e| tr!("err_music_extract", e))?;
    let mut found = None;
    for folder in cab.folder_entries() {
        for f in folder.file_entries() {
            if f.name().eq_ignore_ascii_case(name) {
                found = Some(f.name().to_string());
            }
        }
    }
    let found = found.ok_or_else(|| tr!("err_music_extract", name))?;
    let mut out = Vec::new();
    cab.read_file(&found)
        .and_then(|mut r| r.read_to_end(&mut out))
        .map_err(|e| tr!("err_music_extract", e))?;
    Ok(out)
}

/// `gm16.dls` out of the redistributable, checked.
pub fn extract_gm_dls(redist: &[u8]) -> Result<Vec<u8>, String> {
    let outer = find_cab(redist).ok_or_else(|| tr!("err_music_extract", "no cabinet"))?;
    let inner = cab_file(outer, "DirectX.cab")?;
    let dls = cab_file(&inner, "gm16.dls")?;
    let got = sha256_hex(&dls);
    if got != GM_DLS_SHA256 {
        return Err(tr!("err_update_corrupt", GM_DLS_SHA256, got));
    }
    Ok(dls)
}

/// A winetricks / protontricks download of the redistributable, if one is cached.
fn cached_redist() -> Option<Vec<u8>> {
    let home = dirs::home_dir()?;
    let cache = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));
    let candidates = [
        cache.join("winetricks").join("directx9").join(REDIST_NAME),
        crate::paths::flatpak_data(&home, "com.github.Matoking.protontricks")
            .join("..")
            .join("cache")
            .join("winetricks")
            .join("directx9")
            .join(REDIST_NAME),
    ];
    candidates
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .find(|b| sha256_hex(b) == REDIST_SHA256)
}

/// Gets the redistributable (cache or download, checked).
fn redist() -> Result<Vec<u8>, String> {
    if let Some(b) = cached_redist() {
        return Ok(b);
    }
    println!("{}", tr!("note_music_downloading"));
    let bytes = crate::update::download(REDIST_URL)?;
    crate::update::verify(&bytes, REDIST_SHA256)?;
    Ok(bytes)
}

/// Writes `dls` to every missing target in `pfx`; returns the paths written.
pub fn place(pfx: &Path, dls: &[u8]) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for t in targets(pfx) {
        if t.exists() {
            continue;
        }
        if let Some(dir) = t.parent() {
            std::fs::create_dir_all(dir).map_err(|e| tr!("err_write", dir.display(), e))?;
        }
        write_atomic(&t, dls)?;
        written.push(t);
    }
    Ok(written)
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    NoPrefix,
    AlreadyThere,
    Installed(Vec<PathBuf>),
}

/// Puts `gm.dls` into the game's prefix unless it is there; records what it wrote in the install manifest.
pub fn ensure(game_dir: &Path) -> Result<Outcome, String> {
    let Some(pfx) = prefix(game_dir) else {
        return Ok(Outcome::NoPrefix);
    };
    if targets(&pfx).iter().all(|t| t.exists()) {
        return Ok(Outcome::AlreadyThere);
    }
    let dls = extract_gm_dls(&redist()?)?;
    let written = place(&pfx, &dls)?;
    if let Some(mut m) = crate::install::InstallManifest::read(game_dir)? {
        for p in &written {
            m.prefix_files
                .insert(p.display().to_string(), GM_DLS_SHA256.into());
        }
        m.write(game_dir)?;
    }
    Ok(Outcome::Installed(written))
}

/// The message for an `ensure` result (`None`: nothing to say).
pub fn outcome_text(r: &Result<Outcome, String>) -> Option<String> {
    match r {
        Ok(Outcome::NoPrefix) => Some(tr!("music_no_prefix")),
        Ok(Outcome::AlreadyThere) => None,
        Ok(Outcome::Installed(_)) => Some(tr!("music_installed")),
        Err(e) => Some(tr!("music_failed", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_game_with_prefix(wow64: bool) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("steamapps/common/Grimoire");
        std::fs::create_dir_all(&game).unwrap();
        let pfx = t.path().join("steamapps/compatdata/650670/pfx");
        std::fs::create_dir_all(pfx.join("drive_c/windows/system32")).unwrap();
        if wow64 {
            std::fs::create_dir_all(pfx.join("drive_c/windows/syswow64")).unwrap();
        }
        (t, game, pfx)
    }

    #[test]
    fn prefix_and_targets() {
        let (_t, game, pfx) = fake_game_with_prefix(true);
        assert_eq!(prefix(&game).as_deref(), Some(pfx.as_path()));
        let ts = targets(&pfx);
        assert_eq!(ts.len(), 2);
        assert!(ts[0].ends_with("syswow64/drivers/gm.dls"));
        assert_eq!(state(&game), State::Missing);
        let written = place(&pfx, b"dls").unwrap();
        assert_eq!(written.len(), 2);
        assert_eq!(state(&game), State::Present);
        // Nothing replaced on a second run.
        assert!(place(&pfx, b"other").unwrap().is_empty());
        assert_eq!(std::fs::read(&ts[1]).unwrap(), b"dls");

        let (_t2, game32, pfx32) = fake_game_with_prefix(false);
        assert_eq!(targets(&pfx32).len(), 1);
        assert_eq!(state(&game32), State::Missing);
        let none = tempfile::tempdir().unwrap();
        assert_eq!(state(&none.path().join("a/b/c")), State::NoPrefix);
    }

    #[test]
    fn bottle_prefix() {
        if cfg!(windows) {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let bottle = t.path().join("Bottles/Steam");
        std::fs::create_dir_all(bottle.join("drive_c/windows/syswow64")).unwrap();
        let game = bottle.join("drive_c/Program Files (x86)/Steam/steamapps/common/G");
        std::fs::create_dir_all(&game).unwrap();
        let bottle = std::fs::canonicalize(bottle).unwrap();
        assert_eq!(prefix(&game).as_deref(), Some(bottle.as_path()));
        assert_eq!(state(&game), State::Missing);
        assert_eq!(place(&bottle, b"dls").unwrap().len(), 2);
        assert_eq!(state(&game), State::Present);
    }

    #[test]
    fn finds_embedded_cab() {
        let mut exe = b"MZ....MSCF but not a header....".to_vec();
        let mut cab = b"MSCF".to_vec();
        cab.extend([0u8; 4]);
        cab.extend(40u32.to_le_bytes());
        cab.extend([0u8; 12]);
        cab.extend([3, 1]);
        cab.extend([0u8; 14]);
        exe.extend(&cab);
        exe.extend(b"trailer");
        assert_eq!(find_cab(&exe), Some(&cab[..]));
        assert_eq!(find_cab(b"no cab here"), None);
    }

    /// The real redistributable, if a winetricks cache or `GRIM_DX_REDIST` has it.
    #[test]
    fn extracts_real_gm_dls() {
        let bytes = std::env::var_os("GRIM_DX_REDIST")
            .and_then(|p| std::fs::read(p).ok())
            .or_else(cached_redist);
        let Some(bytes) = bytes else {
            eprintln!("no DirectX April 2006 redistributable here; skipped");
            return;
        };
        assert_eq!(extract_gm_dls(&bytes).unwrap().len(), 3_440_660);
    }
}
