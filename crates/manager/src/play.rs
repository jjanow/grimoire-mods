//! Starting the game from the manager: the Play button and `grimoire-mods play`.
//!
//! Each copy is started the way its owner starts it, so everything the mods need comes along:
//! - A Steam copy (Windows, or Linux with a native, Flatpak or Snap Steam): `steam://rungameid/650670`,
//!   handed to the Steam that owns the copy. On Linux that brings Proton and the launch option that
//!   loads the mods; Grimoire.exe started by hand would have neither.
//! - A GOG copy on Windows: Grimoire.exe in the game folder.
//! - A GOG copy on Linux that Heroic or Lutris lists: `heroic://launch/gog/1569130440` or
//!   `lutris:rungame/<slug>` (both from the launchers' own protocol handlers, read in their source
//!   s110; not run against a real Heroic or Lutris here `[?]`).
//! - Anything else (a Steam or GOG copy in a plain Wine prefix or a Bottles bottle, every macOS
//!   bottle): not started. Running our own `wine` on a prefix another Wine or Proton owns can upgrade
//!   and break it; the player starts those from their launcher.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use crate::bottle::OverrideState;
use crate::install::DllState;
use crate::launch::LaunchState;
use crate::paths::{APP_ID, GAME_EXE, GameInstall};
use crate::status::{Build, Status};
use crate::tr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Os {
    Windows,
    Linux,
    Other,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "linux") {
            Os::Linux
        } else {
            Os::Other
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SteamKind {
    Windows,
    Native,
    Flatpak,
    Snap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Steam(SteamKind),
    Exe,
    Heroic,
    Lutris(String),
    Unsupported,
}

impl Route {
    /// "Starts Grimoire through Steam." and the like, for the button's hover text.
    pub fn describe(&self) -> String {
        match self {
            Route::Steam(_) => tr!("play_how_steam"),
            Route::Exe => tr!("play_how_exe"),
            Route::Heroic => tr!("play_how_heroic"),
            Route::Lutris(_) => tr!("play_how_lutris"),
            Route::Unsupported => tr!("play_unsupported"),
        }
    }

    /// How long the game may take to show up after a start: a launcher may first have to start
    /// itself (Steam logs in and updates).
    pub fn patience(&self) -> Duration {
        match self {
            Route::Exe => Duration::from_secs(15),
            _ => Duration::from_secs(90),
        }
    }
}

/// How to start this copy here.
pub fn route(g: &GameInstall) -> Route {
    route_for(g, Os::current(), dirs::home_dir().as_deref())
}

pub fn route_for(g: &GameInstall, os: Os, home: Option<&Path>) -> Route {
    match os {
        Os::Other => Route::Unsupported,
        Os::Windows if g.steam_root.is_some() => Route::Steam(SteamKind::Windows),
        Os::Windows => Route::Exe,
        Os::Linux => {
            if let Some(root) = &g.steam_root {
                return match steam_kind(root) {
                    Some(k) => Route::Steam(k),
                    None => Route::Unsupported,
                };
            }
            let Some(home) = home else {
                return Route::Unsupported;
            };
            if crate::gog::heroic_owns(home, &g.dir) {
                Route::Heroic
            } else if let Some(slug) = crate::gog::lutris_slug_for(home, &g.dir) {
                Route::Lutris(slug)
            } else {
                Route::Unsupported
            }
        }
    }
}

/// Which Linux Steam owns this Steam root; `None` for a Windows Steam inside a Wine prefix.
/// The root is resolved first: `~/.steam/steam` is often a link into the Flatpak or Snap folder.
fn steam_kind(root: &Path) -> Option<SteamKind> {
    let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let root = real.as_path();
    if root.ancestors().any(|a| a.ends_with("drive_c")) {
        return None;
    }
    let s = root.to_string_lossy();
    Some(if s.contains("com.valvesoftware.Steam") {
        SteamKind::Flatpak
    } else if s.contains("/snap/steam/") {
        SteamKind::Snap
    } else {
        SteamKind::Native
    })
}

/// One way to run a start: program, arguments, working folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Cmd {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub dir: Option<PathBuf>,
}

fn cmd(program: &str, args: &[&str]) -> Cmd {
    Cmd {
        program: program.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        dir: None,
    }
}

/// The commands for a route, in order: the first that can be started is used (a native Steam
/// falls back to the desktop's handler when `steam` isn't on the PATH). Only a failed spawn moves
/// on to the next; a command that starts and then fails is reported as it is.
pub fn commands(route: &Route, game_dir: &Path) -> Vec<Cmd> {
    let steam_url = format!("steam://rungameid/{APP_ID}");
    match route {
        Route::Steam(SteamKind::Windows) => vec![cmd("cmd", &["/C", "start", "", &steam_url])],
        Route::Steam(SteamKind::Native) => {
            vec![cmd("steam", &[&steam_url]), cmd("xdg-open", &[&steam_url])]
        }
        Route::Steam(SteamKind::Flatpak) => {
            vec![cmd(
                "flatpak",
                &["run", "com.valvesoftware.Steam", &steam_url],
            )]
        }
        Route::Steam(SteamKind::Snap) => vec![cmd("snap", &["run", "steam", &steam_url])],
        Route::Exe => vec![Cmd {
            program: game_dir.join(GAME_EXE),
            args: Vec::new(),
            dir: Some(game_dir.to_path_buf()),
        }],
        Route::Heroic => vec![cmd(
            "xdg-open",
            &[&format!("heroic://launch/gog/{}", crate::gog::GOG_ID)],
        )],
        Route::Lutris(slug) => vec![cmd("xdg-open", &[&format!("lutris:rungame/{slug}")])],
        Route::Unsupported => Vec::new(),
    }
}

/// Why the game would start without the mods, if it would: the setup page has the details.
pub fn mods_warning(st: &Status) -> Option<String> {
    if matches!(st.build, Ok(Build::Other(_))) {
        return Some(tr!("play_warn_build"));
    }
    if matches!(st.dll, DllState::Missing | DllState::Foreign) {
        return Some(tr!("play_warn_loader"));
    }
    if st
        .launch
        .iter()
        .any(|a| !matches!(a.state, LaunchState::Set | LaunchState::NoApp))
    {
        return Some(tr!("play_warn_launch"));
    }
    if st
        .wine_override
        .as_ref()
        .is_some_and(|o| *o != OverrideState::Set)
    {
        return Some(tr!("play_warn_override"));
    }
    None
}

/// A start in progress: a failure of the launcher (no handler for the link, Steam missing) arrives
/// on `failed`. Nothing arrives when it went well.
pub struct Started {
    pub failed: Receiver<String>,
}

/// Starts the game by `route`. The child is waited for in a thread (no zombie left behind); a
/// launcher that exits with an error is reported on [`Started::failed`]. The game itself (route
/// Exe) is not watched: its exit code says nothing about the start.
pub fn start(route: &Route, game_dir: &Path) -> Result<Started, String> {
    let cmds = commands(route, game_dir);
    if cmds.is_empty() {
        return Err(tr!("play_unsupported"));
    }
    let watch_exit = *route != Route::Exe;
    let mut last_err = String::new();
    for c in &cmds {
        let mut command = Command::new(&c.program);
        command.args(&c.args);
        if let Some(d) = &c.dir {
            command.current_dir(d);
        }
        background(&mut command);
        match command.spawn() {
            Ok(mut child) => {
                let (tx, rx) = mpsc::channel();
                let name = c.program.display().to_string();
                std::thread::spawn(move || {
                    if let Ok(status) = child.wait()
                        && watch_exit
                        && !status.success()
                    {
                        let _ = tx.send(tr!("err_play_failed", name, status));
                    }
                });
                return Ok(Started { failed: rx });
            }
            Err(e) => last_err = tr!("err_play_spawn", c.program.display(), e),
        }
    }
    Err(last_err)
}

/// Keeps the started program out of the manager's terminal: its own process group on Unix (a
/// Ctrl-C in the terminal doesn't reach Steam), no console window on Windows, and no std handles:
/// the window has none to pass on once it has left its console, and inheriting them fails there.
pub(crate) fn background(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(dir: &str, steam_root: Option<&str>) -> GameInstall {
        GameInstall {
            dir: dir.into(),
            steam_root: steam_root.map(PathBuf::from),
            prefix: None,
            source: String::new(),
        }
    }

    fn argv(c: &Cmd) -> Vec<String> {
        std::iter::once(c.program.display().to_string())
            .chain(c.args.iter().cloned())
            .collect()
    }

    #[test]
    fn steam_copies_go_through_their_own_steam() {
        let home = Path::new("/nonexistent-home");
        let u = Path::new("/h/u");
        let flatpak =
            crate::paths::flatpak_data(u, "com.valvesoftware.Steam").join(".local/share/Steam");
        let cases = [
            (
                u.join(".local/share/Steam"),
                Route::Steam(SteamKind::Native),
            ),
            (flatpak, Route::Steam(SteamKind::Flatpak)),
            (
                u.join("snap/steam/common/.local/share/Steam"),
                Route::Steam(SteamKind::Snap),
            ),
            (
                u.join(".wine/drive_c/Program Files (x86)/Steam"),
                Route::Unsupported,
            ),
        ];
        for (root, want) in cases {
            let root = root.to_str().unwrap();
            let g = install("/games/Grimoire", Some(root));
            assert_eq!(route_for(&g, Os::Linux, Some(home)), want, "{root}");
        }
        let g = install("C:\\Steam\\steamapps\\common\\Grimoire", Some("C:\\Steam"));
        assert_eq!(
            route_for(&g, Os::Windows, None),
            Route::Steam(SteamKind::Windows)
        );
        assert_eq!(route_for(&g, Os::Other, None), Route::Unsupported);
    }

    #[cfg(unix)]
    #[test]
    fn linked_steam_root_is_resolved() {
        let t = tempfile::tempdir().unwrap();
        let flat = crate::paths::flatpak_data(t.path(), "com.valvesoftware.Steam")
            .join(".local/share/Steam");
        std::fs::create_dir_all(&flat).unwrap();
        std::fs::create_dir_all(t.path().join(".steam")).unwrap();
        let link = t.path().join(".steam/steam");
        std::os::unix::fs::symlink(&flat, &link).unwrap();
        let g = install("/games/Grimoire", Some(link.to_str().unwrap()));
        assert_eq!(
            route_for(&g, Os::Linux, Some(Path::new("/nonexistent-home"))),
            Route::Steam(SteamKind::Flatpak)
        );
    }

    #[test]
    fn other_copies() {
        let home = Path::new("/nonexistent-home");
        let g = install("/games/Grimoire", None);
        assert_eq!(route_for(&g, Os::Windows, Some(home)), Route::Exe);
        // On Linux only a launcher that lists the copy can start it.
        assert_eq!(route_for(&g, Os::Linux, Some(home)), Route::Unsupported);
        assert_eq!(route_for(&g, Os::Linux, None), Route::Unsupported);
        assert_eq!(route_for(&g, Os::Other, Some(home)), Route::Unsupported);
    }

    #[test]
    fn launchers_found_by_their_configs() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let game = home.join("Games/Grimoire");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(GAME_EXE), b"MZ").unwrap();
        let g = install(game.to_str().unwrap(), None);

        let lutris = home.join(".config/lutris/games");
        std::fs::create_dir_all(&lutris).unwrap();
        std::fs::write(
            lutris.join("grimoire-heralds-1700000000.yml"),
            format!("game:\n  exe: {}/Grimoire.exe\n", game.display()),
        )
        .unwrap();
        assert_eq!(
            route_for(&g, Os::Linux, Some(home)),
            Route::Lutris("grimoire-heralds".into())
        );

        let heroic = home.join(".config/heroic/gog_store");
        std::fs::create_dir_all(&heroic).unwrap();
        std::fs::write(
            heroic.join("installed.json"),
            format!(
                r#"{{"installed":[{{"appName":"1569130440","install_path":"{}"}}]}}"#,
                game.display()
            ),
        )
        .unwrap();
        // Heroic first when both list it.
        assert_eq!(route_for(&g, Os::Linux, Some(home)), Route::Heroic);
    }

    #[test]
    fn exact_commands() {
        let dir = Path::new("/games/Grimoire");
        let url = "steam://rungameid/650670";
        let first = |r: Route| argv(&commands(&r, dir)[0]);
        assert_eq!(
            first(Route::Steam(SteamKind::Windows)),
            ["cmd", "/C", "start", "", url]
        );
        let native = commands(&Route::Steam(SteamKind::Native), dir);
        assert_eq!(argv(&native[0]), ["steam", url]);
        assert_eq!(argv(&native[1]), ["xdg-open", url]);
        assert_eq!(
            first(Route::Steam(SteamKind::Flatpak)),
            ["flatpak", "run", "com.valvesoftware.Steam", url]
        );
        assert_eq!(
            first(Route::Steam(SteamKind::Snap)),
            ["snap", "run", "steam", url]
        );
        assert_eq!(
            first(Route::Heroic),
            ["xdg-open", "heroic://launch/gog/1569130440"]
        );
        assert_eq!(
            first(Route::Lutris("grimoire".into())),
            ["xdg-open", "lutris:rungame/grimoire"]
        );
        let exe = &commands(&Route::Exe, dir)[0];
        assert_eq!(exe.program, dir.join(GAME_EXE));
        assert_eq!(exe.dir.as_deref(), Some(dir));
        assert!(commands(&Route::Unsupported, dir).is_empty());
        assert!(start(&Route::Unsupported, dir).is_err());
    }

    #[test]
    fn launcher_failure_is_reported() {
        // A program that can't be found: the error names it.
        let e = start(&Route::Exe, Path::new("/nonexistent-dir"))
            .err()
            .unwrap();
        assert!(e.contains(GAME_EXE), "{e}");
    }
}
