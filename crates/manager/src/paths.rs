//! Finding Grimoire's Steam installs (GOG's are in [`crate::gog`]) on Windows, Linux (native Steam,
//! Flatpak, Snap, Proton, Wine prefixes) and macOS (a Windows Steam inside a
//! CrossOver, Whisky or Wineskin bottle). Library folders and app manifests
//! are read with the VDF parser in [`crate::vdf`].
//!
//! The macOS bottle folders below are the wrappers' usual places: CrossOver
//! and Whisky as in the sibling underkeep-qol manager, Wineskin / Kegworks
//! from the wrapper layout as remembered, not looked up. None was checked on
//! a Mac `[?]`. A bottle elsewhere is found by picking the game folder by
//! hand.

use std::path::{Path, PathBuf};

use crate::vdf;

pub const APP_ID: &str = "650670";
pub const GAME_EXE: &str = "Grimoire.exe";

/// One Grimoire install.
#[derive(Clone, Debug, PartialEq)]
pub struct GameInstall {
    pub dir: PathBuf,
    /// The Steam installation that owns it (has `userdata/`), if known.
    pub steam_root: Option<PathBuf>,
    /// The Wine prefix it runs in, when a launcher's config names one that
    /// isn't simply around the game folder (Heroic keeps them apart).
    pub prefix: Option<PathBuf>,
    /// Short origin, e.g. "Steam (Flatpak)".
    pub source: String,
}

/// Does this folder hold the game?
pub fn is_game_dir(p: &Path) -> bool {
    p.join(GAME_EXE).is_file()
}

fn push_unique(v: &mut Vec<PathBuf>, p: PathBuf) {
    let canon = std::fs::canonicalize(&p).unwrap_or(p);
    if !v.contains(&canon) {
        v.push(canon);
    }
}

/// Wine prefixes under `home` that might contain a Windows Steam install:
/// `~/.wine`, Bottles (Linux), CrossOver and Whisky bottles, and Wineskin /
/// Kegworks wrappers (macOS).
pub(crate) fn wine_prefixes(home: &Path) -> Vec<PathBuf> {
    let mut out = vec![home.join(".wine")];
    let bottle_parents = [
        home.join(".local/share/bottles/bottles"),
        flatpak_data(home, "com.usebottles.bottles").join("data/bottles/bottles"),
        home.join("Library/Application Support/CrossOver/Bottles"),
        home.join("Library/Containers/com.isaacmarovitz.Whisky/Bottles"),
        home.join("Library/Application Support/com.isaacmarovitz.Whisky/Bottles"),
    ];
    for parent in bottle_parents {
        if let Ok(rd) = std::fs::read_dir(&parent) {
            for e in rd.flatten() {
                let p = e.path();
                if p.join("drive_c").is_dir() {
                    out.push(p);
                } else if p.join("pfx/drive_c").is_dir() {
                    out.push(p.join("pfx"));
                }
            }
        }
    }
    // A Wineskin (or Kegworks) wrapper is an app bundle holding its prefix.
    for parent in [
        home.join("Applications/Wineskin"),
        home.join("Applications/Kegworks"),
    ] {
        if let Ok(rd) = std::fs::read_dir(&parent) {
            for e in rd.flatten() {
                let p = e.path().join("Contents/SharedSupport/prefix");
                if p.join("drive_c").is_dir() {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// A Flatpak app's private home: its folder under `~/.var`, then `app`, then the app id.
pub fn flatpak_data(home: &Path, app: &str) -> PathBuf {
    home.join(".var").join("app").join(app)
}

/// Candidate Steam installation roots for the current platform.
pub fn steam_roots() -> Vec<PathBuf> {
    steam_roots_in(dirs::home_dir().as_deref())
}

/// [`steam_roots`] with the home folder given (tests use a fake one).
fn steam_roots_in(home: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();

    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam")
            && let Ok(p) = k.get_value::<String, _>("SteamPath")
        {
            push_unique(&mut out, PathBuf::from(p));
        }
        for sub in [
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "SOFTWARE\\Valve\\Steam",
        ] {
            if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(sub)
                && let Ok(p) = k.get_value::<String, _>("InstallPath")
            {
                push_unique(&mut out, PathBuf::from(p));
            }
        }
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Ok(pf) = std::env::var(var) {
                push_unique(&mut out, PathBuf::from(pf).join("Steam"));
            }
        }
    }

    if let Some(home) = home {
        for rel in [
            ".steam/steam",
            ".steam/root",
            ".local/share/Steam",
            "snap/steam/common/.local/share/Steam",
        ] {
            let p = home.join(rel);
            if p.is_dir() {
                push_unique(&mut out, p);
            }
        }
        let flatpak = flatpak_data(home, "com.valvesoftware.Steam").join(".local/share/Steam");
        if flatpak.is_dir() {
            push_unique(&mut out, flatpak);
        }
        for prefix in wine_prefixes(home) {
            for rel in [
                "drive_c/Program Files (x86)/Steam",
                "drive_c/Program Files/Steam",
            ] {
                let p = prefix.join(rel);
                if p.is_dir() {
                    push_unique(&mut out, p);
                }
            }
        }
    }

    out.retain(|p| p.is_dir());
    out
}

/// Library paths listed in a `libraryfolders.vdf` text. Handles the current
/// format (`"0" { "path" "..." }`) and the old one (`"1" "D:\\Lib"`).
pub fn parse_library_folders(text: &str) -> Vec<String> {
    let Ok(doc) = vdf::parse(text) else {
        return Vec::new();
    };
    let Some(vdf::Entry {
        value: vdf::Value::Obj(libs),
        ..
    }) = vdf::find(&doc, "libraryfolders").or_else(|| vdf::find(&doc, "LibraryFolders"))
    else {
        return Vec::new();
    };
    libs.iter()
        .filter(|e| e.key.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|e| match &e.value {
            vdf::Value::Str(s) => Some(s.clone()),
            vdf::Value::Obj(o) => vdf::str_at(o, &["path"]).map(str::to_string),
        })
        .collect()
}

/// A Windows path read by a native (non-Windows) build inside a Wine bottle:
/// maps `C:\...` onto the bottle's `drive_c`.
fn map_wine_path(root: &Path, raw: &str) -> PathBuf {
    if !cfg!(windows)
        && raw.len() > 2
        && &raw[1..2] == ":"
        && raw[..1].eq_ignore_ascii_case("c")
        && let Some(drive_c) = root.ancestors().find(|a| a.ends_with("drive_c"))
    {
        return drive_c.join(raw[3..].replace('\\', "/"));
    }
    PathBuf::from(raw)
}

/// Steam library folders of `root`, the root itself first.
pub fn library_folders(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    for file in [
        root.join("steamapps/libraryfolders.vdf"),
        root.join("config/libraryfolders.vdf"),
    ] {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for raw in parse_library_folders(&text) {
            let p = map_wine_path(root, &raw);
            if p.is_dir() {
                push_unique(&mut out, p);
            }
        }
    }
    out
}

/// The game's folder name from `appmanifest_650670.acf`, if present.
pub fn parse_installdir(acf: &str) -> Option<String> {
    let doc = vdf::parse(acf).ok()?;
    vdf::str_at(&doc, &["AppState", "installdir"])
        .filter(|s| !s.is_empty() && !s.contains(['/', '\\']) && *s != "..")
        .map(str::to_string)
}

/// Where the game would be in library `lib`.
fn game_dir_in_library(lib: &Path) -> PathBuf {
    let acf = lib.join(format!("steamapps/appmanifest_{APP_ID}.acf"));
    let name = std::fs::read_to_string(acf)
        .ok()
        .and_then(|t| parse_installdir(&t))
        .unwrap_or_else(|| "Grimoire_Heralds_of_the_Winged_Exemplar".into());
    lib.join("steamapps/common").join(name)
}

/// "Steam", "Steam (Flatpak)", ... for a Steam root.
pub fn source_label(root: &Path) -> String {
    let s = root.to_string_lossy();
    let kind = if root.ancestors().any(|a| a.ends_with("drive_c")) {
        Some(crate::bottle::wrapper_name(root))
    } else if s.contains("com.valvesoftware.Steam") {
        Some("Flatpak")
    } else if s.contains("/snap/steam/") {
        Some("Snap")
    } else {
        None
    };
    match kind {
        Some(k) => format!("Steam ({k})"),
        None => "Steam".into(),
    }
}

/// Every Grimoire install found: Steam's in Steam root order, then GOG's.
pub fn find_installs() -> Vec<GameInstall> {
    let mut out = installs_in(steam_roots());
    for g in crate::gog::find() {
        if !out.iter().any(|s| s.dir == g.dir) {
            out.push(g);
        }
    }
    out
}

/// The Grimoire installs in the libraries of `roots`.
fn installs_in(roots: Vec<PathBuf>) -> Vec<GameInstall> {
    let mut out: Vec<GameInstall> = Vec::new();
    for root in roots {
        for lib in library_folders(&root) {
            let dir = game_dir_in_library(&lib);
            if !is_game_dir(&dir) {
                continue;
            }
            let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
            if out.iter().any(|g| g.dir == dir) {
                continue;
            }
            out.push(GameInstall {
                dir,
                steam_root: Some(root.clone()),
                prefix: None,
                source: source_label(&root),
            });
        }
    }
    out
}

/// Describes a folder the user picked: finds the Steam root that owns it, if
/// it sits in a Steam library.
pub fn describe(dir: &Path) -> GameInstall {
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if let Some(g) = find_installs().into_iter().find(|g| g.dir == dir) {
        return g;
    }
    // <lib>/steamapps/common/<game>: is <lib> a library of a known root?
    let lib = dir.parent().and_then(Path::parent).and_then(Path::parent);
    let steam_root = lib.and_then(|lib| {
        steam_roots()
            .into_iter()
            .find(|r| library_folders(r).iter().any(|l| l == lib))
    });
    GameInstall {
        source: steam_root
            .as_deref()
            .map_or_else(|| "folder".into(), source_label),
        dir,
        steam_root,
        prefix: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_folders_both_formats() {
        let new = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/data/Steam"
		"label"		""
		"apps"
		{
			"650670"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        assert_eq!(
            parse_library_folders(new),
            vec!["/data/Steam".to_string(), r"D:\SteamLibrary".to_string()]
        );
        let old = r#"
"LibraryFolders"
{
	"TimeNextStatsReport"		"1"
	"ContentStatsID"		"2"
	"1"		"E:\\Games\\Steam"
}"#;
        assert_eq!(
            parse_library_folders(old),
            vec![r"E:\Games\Steam".to_string()]
        );
        assert!(parse_library_folders("garbage {").is_empty());
    }

    #[test]
    fn installdir_from_app_manifest() {
        let acf = r#"
"AppState"
{
	"appid"		"650670"
	"name"		"Grimoire"
	"installdir"		"Grimoire"
}"#;
        assert_eq!(parse_installdir(acf).as_deref(), Some("Grimoire"));
        assert_eq!(
            parse_installdir("\"AppState\" { \"installdir\" \"../x\" }"),
            None
        );
    }

    #[test]
    fn finds_game_in_fake_library() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path();
        assert!(!is_game_dir(&game_dir_in_library(lib)));
        std::fs::create_dir_all(lib.join("steamapps/common/UK")).unwrap();
        std::fs::write(
            lib.join(format!("steamapps/appmanifest_{APP_ID}.acf")),
            "\"AppState\" { \"installdir\" \"UK\" }",
        )
        .unwrap();
        std::fs::write(lib.join("steamapps/common/UK").join(GAME_EXE), b"MZ").unwrap();
        assert!(is_game_dir(&game_dir_in_library(lib)));
    }

    #[test]
    fn labels() {
        assert_eq!(
            source_label(
                &flatpak_data(Path::new("/h/u"), "com.valvesoftware.Steam")
                    .join(".local/share/Steam")
            ),
            "Steam (Flatpak)"
        );
        assert_eq!(
            source_label(Path::new("/h/u/.wine/drive_c/Program Files (x86)/Steam")),
            "Steam (Wine)"
        );
        assert_eq!(source_label(Path::new("/opt/steam")), "Steam");
    }

    /// Puts a Windows Steam with the game into the bottle `prefix`.
    fn steam_in_bottle(prefix: &Path) -> PathBuf {
        let game = prefix.join(
            "drive_c/Program Files (x86)/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar",
        );
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(prefix.join("drive_c/windows")).unwrap();
        std::fs::write(game.join(GAME_EXE), b"MZ").unwrap();
        game
    }

    #[test]
    fn finds_games_in_mac_bottles() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        steam_in_bottle(&home.join("Library/Application Support/CrossOver/Bottles/Steam"));
        steam_in_bottle(&home.join("Library/Containers/com.isaacmarovitz.Whisky/Bottles/5A1B"));
        steam_in_bottle(
            &home.join("Applications/Wineskin/Grimoire.app/Contents/SharedSupport/prefix"),
        );
        // A bottle without the game, and a wrapper without a prefix.
        std::fs::create_dir_all(
            home.join("Library/Application Support/CrossOver/Bottles/Empty/drive_c"),
        )
        .unwrap();
        std::fs::create_dir_all(home.join("Applications/Wineskin/Other.app/Contents")).unwrap();
        let mut sources: Vec<String> = installs_in(steam_roots_in(Some(home)))
            .into_iter()
            .map(|g| {
                assert!(is_game_dir(&g.dir));
                assert!(g.steam_root.is_some());
                g.source
            })
            .collect();
        sources.sort();
        assert_eq!(
            sources,
            ["Steam (CrossOver)", "Steam (Whisky)", "Steam (Wineskin)"]
        );
        let picked = describe(
            &home.join("Library/Application Support/CrossOver/Bottles/Steam/drive_c/Program Files (x86)/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar"),
        );
        assert!(
            picked
                .dir
                .ends_with("Grimoire_Heralds_of_the_Winged_Exemplar")
        );
    }

    #[test]
    fn wine_paths_map_to_drive_c() {
        let root = Path::new("/b/drive_c/Program Files (x86)/Steam");
        if cfg!(windows) {
            return;
        }
        assert_eq!(
            map_wine_path(root, r"C:\Games\Lib"),
            PathBuf::from("/b/drive_c/Games/Lib")
        );
        assert_eq!(map_wine_path(root, "/x"), PathBuf::from("/x"));
    }
}
