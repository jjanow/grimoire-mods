//! A game inside a Wine bottle: CrossOver, Whisky or Wineskin on a Mac, or a
//! plain Wine prefix with a Windows Steam on Linux.
//!
//! There the Steam client is the Windows one. Setting an environment variable
//! before `%command%` (`WINEDLLOVERRIDES="..." %command%`) is a feature of the
//! Linux Steam client; the Windows one is not expected to understand it (not
//! tried in a bottle `[?]`), so the launch option isn't offered there. A DLL
//! override in the bottle's registry makes Wine load our `version.dll`: the same entry
//! Wine's configuration tool (winecfg) writes, kept to the game alone:
//!
//! ```text
//! [Software\\Wine\\AppDefaults\\Grimoire.exe\\DllOverrides]
//! "version"="native,builtin"
//! ```
//!
//! in the bottle's `user.reg` (HKEY_CURRENT_USER). Wine reads that file when
//! the bottle starts and writes its own copy back when the bottle's
//! wineserver exits, so the file is only changed while no Wine program runs.
//! The writer was checked against Wine's own `reg query` in a scratch prefix
//! on Linux, not in CrossOver, Whisky or Wineskin on a Mac `[?]`.

use std::path::{Path, PathBuf};

use crate::tr;

/// The registry key of the game's own DLL overrides, as written in `user.reg`
/// (backslashes doubled).
pub const APP_KEY: &str = r"Software\\Wine\\AppDefaults\\Grimoire.exe\\DllOverrides";
/// The bottle-wide DLL overrides (what winecfg's Libraries tab edits).
pub const GLOBAL_KEY: &str = r"Software\\Wine\\DllOverrides";
/// The value we write: Wine's spelling of "native, then built-in".
pub const VALUE: &str = "native,builtin";

/// The Wine prefix (bottle) holding `game_dir`: the folder above the
/// `drive_c` the game sits in, if that `drive_c` has a `windows` folder.
pub fn prefix_of(game_dir: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let dir = std::fs::canonicalize(game_dir).unwrap_or_else(|_| game_dir.to_path_buf());
    let drive_c = dir.ancestors().find(|a| a.ends_with("drive_c"))?;
    let prefix = drive_c.parent()?;
    drive_c
        .join("windows")
        .is_dir()
        .then(|| prefix.to_path_buf())
}

/// "CrossOver", "Whisky", "Wineskin" or "Wine", from a path inside a bottle.
pub fn wrapper_name(p: &Path) -> &'static str {
    let s = p.to_string_lossy();
    if s.contains("/CrossOver/") {
        "CrossOver"
    } else if s.contains("Whisky") {
        "Whisky"
    } else if s.contains(".app/Contents/SharedSupport/") {
        "Wineskin"
    } else {
        "Wine"
    }
}

pub fn user_reg(prefix: &Path) -> PathBuf {
    prefix.join("user.reg")
}

#[derive(Debug, Clone, PartialEq)]
pub enum OverrideState {
    /// Wine loads a native `version.dll` first for the game.
    Set,
    Missing,
    /// Another mode is set for `version` (e.g. `builtin`).
    Other(String),
    /// No readable `user.reg` (the bottle was never started?).
    Unreadable(String),
}

/// One `[...]` section of a `.reg` text: its key (as written) and the byte
/// range of its body (the lines after the header, up to the next header).
struct Section<'a> {
    key: &'a str,
    body: std::ops::Range<usize>,
}

fn sections(text: &str) -> Vec<Section<'_>> {
    let mut out: Vec<Section> = Vec::new();
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let t = line.trim_end();
        if let Some(rest) = t.strip_prefix('[')
            && let Some(close) = rest.rfind(']')
        {
            if let Some(last) = out.last_mut() {
                last.body.end = start;
            }
            out.push(Section {
                key: &rest[..close],
                body: pos..text.len(),
            });
        }
    }
    out
}

fn find_section<'a>(text: &'a str, key: &str) -> Option<Section<'a>> {
    sections(text)
        .into_iter()
        .find(|s| s.key.eq_ignore_ascii_case(key))
}

/// The `version` (or `*version`) value in a section body, if it is a string.
fn version_value(body: &str) -> Option<String> {
    body.lines().find_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix('"')?;
        let (name, rest) = rest.split_once('"')?;
        if !(name.eq_ignore_ascii_case("version") || name.eq_ignore_ascii_case("*version")) {
            return None;
        }
        let v = rest.trim_start().strip_prefix('=')?.trim_start();
        Some(v.trim_matches('"').to_string())
    })
}

/// Wine takes the first letter of each entry: `n`ative comes first.
fn native_first(v: &str) -> bool {
    v.trim_start().starts_with(['n', 'N'])
}

pub fn state_of(text: &str) -> OverrideState {
    // The game's own key wins over the bottle-wide one.
    let value = find_section(text, APP_KEY)
        .and_then(|s| version_value(&text[s.body]))
        .or_else(|| find_section(text, GLOBAL_KEY).and_then(|s| version_value(&text[s.body])));
    match value {
        None => OverrideState::Missing,
        Some(v) if native_first(&v) => OverrideState::Set,
        Some(v) => OverrideState::Other(v),
    }
}

pub fn state(prefix: &Path) -> OverrideState {
    match std::fs::read_to_string(user_reg(prefix)) {
        Ok(t) => state_of(&t),
        Err(e) => OverrideState::Unreadable(e.to_string()),
    }
}

/// Adds our override to a `user.reg` text, changing nothing else. Unchanged
/// if it is already in effect; refuses if the game's own key sets `version`
/// another way (someone chose that).
pub fn set_in_text(text: &str, unix_time: u64) -> Result<String, String> {
    if state_of(text) == OverrideState::Set {
        return Ok(text.to_string());
    }
    let line = format!("\"version\"=\"{VALUE}\"\n");
    if let Some(s) = find_section(text, APP_KEY) {
        if let Some(v) = version_value(&text[s.body.clone()]) {
            return Err(tr!("err_override_other", v));
        }
        // After the header's `#time=` / `#class=` lines.
        let mut at = s.body.start;
        for l in text[s.body.clone()].split_inclusive('\n') {
            if !l.starts_with('#') {
                break;
            }
            at += l.len();
        }
        return Ok(format!("{}{line}{}", &text[..at], &text[at..]));
    }
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push('\n');
    }
    out.push_str(&format!("[{APP_KEY}] {unix_time}\n{line}"));
    Ok(out)
}

/// Sets the override in the bottle's `user.reg`, after copying it to
/// `user.reg.grimoire-mods-<unix time>.bak`. Returns the backup path, or
/// `None` if it was already set. Refuses while any Wine program runs (Wine
/// would write its own copy over ours on exit).
pub fn set(prefix: &Path) -> Result<Option<PathBuf>, String> {
    if crate::process::wine_running() {
        return Err(tr!("override_wine_running"));
    }
    set_unchecked(prefix)
}

fn set_unchecked(prefix: &Path) -> Result<Option<PathBuf>, String> {
    let reg = user_reg(prefix);
    let text = std::fs::read_to_string(&reg).map_err(|e| tr!("err_read", reg.display(), e))?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let new = set_in_text(&text, secs)?;
    if new == text {
        return Ok(None);
    }
    let backup = prefix.join(format!("user.reg.grimoire-mods-{secs}.bak"));
    std::fs::copy(&reg, &backup).map_err(|e| tr!("err_write", backup.display(), e))?;
    crate::install::write_atomic(&reg, new.as_bytes())?;
    Ok(Some(backup))
}

/// What to do so Wine loads our `version.dll`, for the game in `game_dir`.
#[derive(Debug, Clone, PartialEq)]
pub enum WineSetup {
    /// Windows: nothing (the game folder's DLL wins anyway).
    None,
    /// Linux Steam with Proton: the Steam launch option (`launch.rs`).
    SteamLaunchOption,
    /// The game sits in this bottle: the registry override.
    Bottle(PathBuf),
    /// macOS, or a GOG copy, with no bottle found around the game folder:
    /// set the override in the wrapper's or launcher's settings by hand.
    ByHand,
}

/// [`setup_for`] for a found install: a launcher's own prefix (Heroic) wins,
/// and a GOG copy outside any prefix the manager knows is set up by hand (the
/// Steam launch option can't reach it).
pub fn setup_for_install(g: &crate::paths::GameInstall) -> WineSetup {
    if cfg!(windows) {
        return WineSetup::None;
    }
    if let Some(p) = &g.prefix {
        return WineSetup::Bottle(p.clone());
    }
    match setup_for(&g.dir) {
        WineSetup::SteamLaunchOption
            if g.steam_root.is_none() && crate::gog::is_gog_dir(&g.dir) =>
        {
            WineSetup::ByHand
        }
        other => other,
    }
}

pub fn setup_for(game_dir: &Path) -> WineSetup {
    if cfg!(windows) {
        WineSetup::None
    } else if let Some(p) = prefix_of(game_dir) {
        WineSetup::Bottle(p)
    } else if cfg!(target_os = "macos") {
        WineSetup::ByHand
    } else {
        WineSetup::SteamLaunchOption
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::GAME_EXE;

    /// The start of a `user.reg` as Wine 9 writes it.
    const REG: &str = "WINE REGISTRY Version 2\n;; All keys relative to \\\\User\\\\S-1-5-21-0-0-0-1000\n\n#arch=win64\n\n[Control Panel\\\\Desktop] 1733700000\n#time=1db4a0000000000\n\"FontSmoothing\"=\"2\"\n\n[Software\\\\Wine\\\\Explorer] 1733700000\n#time=1db4a0000000000\n\"Desktop\"=\"Default\"\n";

    #[test]
    fn adds_the_game_key_once() {
        assert_eq!(state_of(REG), OverrideState::Missing);
        let out = set_in_text(REG, 1_765_000_000).unwrap();
        assert!(out.starts_with(REG));
        assert!(out.ends_with(
            "\n\n[Software\\\\Wine\\\\AppDefaults\\\\Grimoire.exe\\\\DllOverrides] 1765000000\n\"version\"=\"native,builtin\"\n"
        ));
        assert_eq!(state_of(&out), OverrideState::Set);
        assert_eq!(set_in_text(&out, 1).unwrap(), out);
    }

    #[test]
    fn fills_an_existing_game_key() {
        let reg = format!(
            "{REG}\n[software\\\\wine\\\\appdefaults\\\\grimoire.exe\\\\dlloverrides] 1\n#time=1\n\"d3d9\"=\"native\"\n\n[Software\\\\Wine\\\\X] 1\n"
        );
        let out = set_in_text(&reg, 2).unwrap();
        assert!(out.contains("#time=1\n\"version\"=\"native,builtin\"\n\"d3d9\"=\"native\"\n"));
        assert_eq!(
            out.len(),
            reg.len() + "\"version\"=\"native,builtin\"\n".len()
        );
        assert_eq!(state_of(&out), OverrideState::Set);
    }

    #[test]
    fn reads_both_keys_game_first() {
        let global = format!(
            "{REG}\n[Software\\\\Wine\\\\DllOverrides] 1\n\"version\"=\"native,builtin\"\n"
        );
        assert_eq!(state_of(&global), OverrideState::Set);
        assert_eq!(set_in_text(&global, 1).unwrap(), global);
        let n = format!("{REG}\n[Software\\\\Wine\\\\DllOverrides] 1\n\"*version\"=\"n,b\"\n");
        assert_eq!(state_of(&n), OverrideState::Set);
        let builtin =
            format!("{REG}\n[Software\\\\Wine\\\\DllOverrides] 1\n\"version\"=\"builtin\"\n");
        assert_eq!(state_of(&builtin), OverrideState::Other("builtin".into()));
        // The game's own key overrides a bottle-wide "builtin".
        let fixed = set_in_text(&builtin, 5).unwrap();
        assert_eq!(state_of(&fixed), OverrideState::Set);
        // ...but a game key that says otherwise is left alone.
        let chosen = format!(
            "{REG}\n[Software\\\\Wine\\\\AppDefaults\\\\Grimoire.exe\\\\DllOverrides] 1\n\"version\"=\"builtin\"\n"
        );
        assert!(set_in_text(&chosen, 1).is_err());
        assert_eq!(state_of(&chosen), OverrideState::Other("builtin".into()));
    }

    #[test]
    fn a_file_without_trailing_newline() {
        let out = set_in_text("WINE REGISTRY Version 2", 3).unwrap();
        assert_eq!(
            out,
            "WINE REGISTRY Version 2\n\n[Software\\\\Wine\\\\AppDefaults\\\\Grimoire.exe\\\\DllOverrides] 3\n\"version\"=\"native,builtin\"\n"
        );
    }

    /// A fake CrossOver bottle with a Windows Steam and the game.
    fn fake_bottle(home: &Path) -> (PathBuf, PathBuf) {
        let bottle = home.join("Library/Application Support/CrossOver/Bottles/Steam");
        std::fs::create_dir_all(bottle.join("drive_c/windows/system32")).unwrap();
        let game = bottle.join(
            "drive_c/Program Files (x86)/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar",
        );
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(GAME_EXE), b"MZ").unwrap();
        std::fs::write(user_reg(&bottle), REG).unwrap();
        (bottle, game)
    }

    #[test]
    fn finds_the_bottle_and_writes_with_a_backup() {
        if cfg!(windows) {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let (bottle, game) = fake_bottle(t.path());
        let bottle = std::fs::canonicalize(bottle).unwrap();
        assert_eq!(prefix_of(&game).as_deref(), Some(bottle.as_path()));
        assert_eq!(setup_for(&game), WineSetup::Bottle(bottle.clone()));
        assert_eq!(wrapper_name(&game), "CrossOver");
        assert_eq!(state(&bottle), OverrideState::Missing);
        let backup = set_unchecked(&bottle).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(backup).unwrap(), REG);
        assert_eq!(state(&bottle), OverrideState::Set);
        assert_eq!(set_unchecked(&bottle).unwrap(), None);
        // A folder outside any bottle.
        assert_eq!(prefix_of(t.path()), None);
        assert!(matches!(
            state(&t.path().join("nope")),
            OverrideState::Unreadable(_)
        ));
    }

    /// Writes the override into a real Wine prefix named by `GRIM_TEST_WINEPREFIX` (a scratch one, with its
    /// wineserver stopped). Recipe used in s44 (Wine 10): `wineboot -i` a scratch prefix with DISPLAY unset; build
    /// a 32-bit `Grimoire.exe` with MinGW that calls `GetFileVersionInfoSizeA`, and a stub `version.dll` whose
    /// `GetFileVersionInfoSizeA` returns 4242; put both in `drive_c/Games/G`; run it with `WINEDEBUG=+loaddll`
    /// (`VERSION.dll ... builtin`, size 0), `wineserver -w`, run this test, run it again (`... native`, 4242);
    /// `wine reg query 'HKCU\Software\Wine\AppDefaults\Grimoire.exe\DllOverrides'` shows the value.
    #[test]
    #[ignore = "needs GRIM_TEST_WINEPREFIX, a scratch Wine prefix"]
    fn writes_a_real_prefix() {
        let prefix = PathBuf::from(std::env::var_os("GRIM_TEST_WINEPREFIX").unwrap());
        let before = std::fs::read_to_string(user_reg(&prefix)).unwrap();
        set_unchecked(&prefix).unwrap();
        assert_eq!(state(&prefix), OverrideState::Set);
        let after = std::fs::read_to_string(user_reg(&prefix)).unwrap();
        assert!(after.starts_with(&before));
    }

    #[test]
    fn key_names_the_game() {
        assert!(APP_KEY.contains(&format!("\\\\{GAME_EXE}\\\\")));
    }

    #[test]
    fn wrapper_names() {
        assert_eq!(
            wrapper_name(Path::new(
                "/Users/u/Library/Containers/com.isaacmarovitz.Whisky/Bottles/X/drive_c"
            )),
            "Whisky"
        );
        assert_eq!(
            wrapper_name(Path::new(
                "/Users/u/Applications/Wineskin/G.app/Contents/SharedSupport/prefix/drive_c"
            )),
            "Wineskin"
        );
        assert_eq!(wrapper_name(Path::new("/h/u/.wine/drive_c")), "Wine");
    }

    #[test]
    fn launcher_prefix_and_gog_copies() {
        if cfg!(windows) {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Games/Heroic/Grimoire");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(GAME_EXE), b"MZ").unwrap();
        let mut g = crate::paths::GameInstall {
            dir: game.clone(),
            steam_root: None,
            prefix: None,
            source: "test".into(),
        };
        // A plain folder picked by hand keeps the old answer.
        assert_eq!(setup_for_install(&g), setup_for(&game));
        // A GOG copy with no prefix known: by hand, never the Steam option.
        std::fs::write(game.join("goggame-1569130440.info"), b"{}").unwrap();
        assert_eq!(setup_for_install(&g), WineSetup::ByHand);
        // Heroic named its prefix: that one.
        let pfx = t.path().join("pfx");
        g.prefix = Some(pfx.clone());
        assert_eq!(setup_for_install(&g), WineSetup::Bottle(pfx));
    }
}
