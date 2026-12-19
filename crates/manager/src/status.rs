//! Everything known about one game folder: build, install, launch option,
//! mods (enabled, last loader status). Read-only: gathering it never creates
//! or changes a file.

use std::path::Path;

use crate::bottle::{OverrideState, WineSetup};
use crate::config::ConfigFile;
use crate::install::{self, DllState, InstallManifest};
use crate::launch::{self, AccountLaunch};
use crate::mods::{self, ModInfo};
use crate::paths::{self, GameInstall};

pub struct ModStatus {
    pub info: ModInfo,
    pub enabled: bool,
    /// The mod's last line in `loader.log`, if any.
    pub last_log: Option<String>,
}

/// The game exe compared with the one build the mods support.
#[derive(Debug, Clone, PartialEq)]
pub enum Build {
    /// The supported build (sha256 matches).
    Supported,
    /// Another build: the loader loads no mod. Holds its sha256.
    Other(String),
}

pub struct Status {
    pub install: GameInstall,
    pub build: Result<Build, String>,
    pub manifest: Result<Option<InstallManifest>, String>,
    pub dll: DllState,
    pub config: Result<ConfigFile, String>,
    /// What Wine needs to load the loader for this install.
    pub wine: WineSetup,
    /// Empty on Windows, for a game in a Wine bottle, or when no Steam root is known.
    pub launch: Vec<AccountLaunch>,
    /// The bottle's DLL override, for a game in a Wine bottle.
    pub wine_override: Option<OverrideState>,
    pub mods: Vec<ModStatus>,
    pub log: Option<LogSummary>,
}

pub struct LogSummary {
    /// The loader's "grimoire-mods <version>: starting ..." line.
    pub loaded: Option<String>,
    /// The loader refused the game build.
    pub other_build: bool,
    pub lines: Vec<String>,
}

pub fn log_path(game_dir: &Path) -> std::path::PathBuf {
    game_dir.join(install::RUNTIME_FILES[0])
}

/// The game exe's build.
pub fn check_build(game_dir: &Path) -> Result<Build, String> {
    let exe = game_dir.join(paths::GAME_EXE);
    let hex = install::sha256_file(&exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    Ok(if hex == grim_runtime::build::KNOWN_SHA256 {
        Build::Supported
    } else {
        Build::Other(hex)
    })
}

pub fn read_log(game_dir: &Path) -> Option<LogSummary> {
    let text = std::fs::read_to_string(log_path(game_dir)).ok()?;
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    // The log is appended to: look at the last start only.
    let start = lines
        .iter()
        .rposition(|l| l.contains("grimoire-mods ") && l.contains(": starting"))
        .unwrap_or(0);
    let lines = lines[start..].to_vec();
    let loaded = lines
        .first()
        .filter(|l| l.contains(": starting"))
        .map(|l| strip_time(l));
    let other_build = lines
        .iter()
        .any(|l| l.contains("exe sha256 ") || l.contains("exe header: "));
    Some(LogSummary {
        loaded,
        other_build,
        lines,
    })
}

/// Drops the loader's timestamp (`[   1.234] `) if present.
fn strip_time(l: &str) -> String {
    match l.strip_prefix('[').and_then(|r| r.split_once("] ")) {
        Some((ts, rest)) if ts.trim().bytes().all(|b| b.is_ascii_digit() || b == b'.') => {
            rest.to_string()
        }
        _ => l.to_string(),
    }
}

/// The last log line about mod `id` (`<id>: on`, `<id>: not loaded: ...`).
pub fn last_mod_line(lines: &[String], id: &str) -> Option<String> {
    let needle = format!("{id}: ");
    lines
        .iter()
        .map(|l| strip_time(l))
        .rev()
        .find(|l| l.starts_with(&needle))
}

pub fn gather(g: &GameInstall) -> Status {
    let dir = &g.dir;
    let build = check_build(dir);
    let manifest = InstallManifest::read(dir);
    let dll = install::dll_state(dir, manifest.as_ref().ok().and_then(Option::as_ref));
    let config = ConfigFile::load(&crate::config::path(dir));
    let wine = crate::bottle::setup_for_install(g);
    let launch = match (&g.steam_root, &wine) {
        (Some(root), WineSetup::SteamLaunchOption) => launch::check(root),
        _ => Vec::new(),
    };
    let wine_override = match &wine {
        WineSetup::Bottle(prefix) => Some(crate::bottle::state(prefix)),
        _ => None,
    };
    let log = read_log(dir);
    let mods = mods::builtin()
        .into_iter()
        .map(|info| {
            let enabled = config
                .as_ref()
                .map_or(info.enabled_default, |c| c.is_enabled(&info));
            let last_log = log.as_ref().and_then(|l| last_mod_line(&l.lines, &info.id));
            ModStatus {
                info,
                enabled,
                last_log,
            }
        })
        .collect();
    Status {
        install: g.clone(),
        build,
        manifest,
        dll,
        config,
        wine,
        launch,
        wine_override,
        mods,
        log,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "[   0.000] grimoire-mods 0.0.9: starting in process 1\n\
                       [   0.001] selftest: off\n\
                       [   0.000] grimoire-mods 0.1.0: starting in process 7\n\
                       [   0.002] build check passed: Grimoire.exe 3.0.0.0-R, Steam build 4388404\n\
                       [   0.003] selftest: on\n\
                       [   9.000] selftest: 3 checks\n";

    #[test]
    fn reads_the_last_start_of_the_log() {
        let game = crate::install::tests::fake_game();
        std::fs::create_dir_all(game.path().join("mods")).unwrap();
        std::fs::write(log_path(game.path()), LOG).unwrap();
        let l = read_log(game.path()).unwrap();
        assert_eq!(
            l.loaded.as_deref(),
            Some("grimoire-mods 0.1.0: starting in process 7")
        );
        assert!(!l.other_build);
        assert_eq!(
            last_mod_line(&l.lines, "selftest").as_deref(),
            Some("selftest: 3 checks")
        );
        assert_eq!(last_mod_line(&l.lines, "music-fix"), None);
    }

    #[test]
    fn gather_on_a_fake_game_creates_nothing() {
        let game = crate::install::tests::fake_game();
        let g = GameInstall {
            dir: game.path().to_path_buf(),
            steam_root: None,
            prefix: None,
            source: "test".into(),
        };
        let s = gather(&g);
        assert!(matches!(s.build, Ok(Build::Other(_))));
        assert_eq!(s.dll, DllState::Missing);
        assert!(matches!(s.manifest, Ok(None)));
        assert!(s.log.is_none());
        assert!(!game.path().join("mods").exists());
    }
}
