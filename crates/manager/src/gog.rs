//! Finding Grimoire's GOG installs (GOG game id 1569130440; the GOG build is
//! byte for byte the Steam build, reference.md section 0).
//!
//! - Windows: GOG Galaxy and the offline installer record the folder in the
//!   registry (`GOG.com\Games\1569130440`, value `path`); the usual folders
//!   (`C:\GOG Games`, `GOG Galaxy\Games`) are also looked through.
//! - Heroic (Linux, Flatpak, macOS): `gog_store/installed.json` lists the
//!   folder; `GamesConfig/1569130440.json` names its Wine prefix (`winePrefix`;
//!   with a Proton build the prefix is its `pfx` folder).
//! - Lutris: a game's `.yml` names the exe (`exe:`) and prefix (`prefix:`).
//! - Any Wine prefix or bottle the Steam search knows, plus the folders under
//!   `~/Games` (Lutris' and Heroic's default prefixes): `drive_c/GOG Games/*`
//!   and `GOG Galaxy/Games/*`.
//!
//! The Heroic and Lutris file layouts are taken from those launchers' current
//! versions as remembered, not checked against a real GOG install `[?]`; a
//! copy that isn't found is picked by hand, as before.

use std::path::{Path, PathBuf};

use crate::paths::{GameInstall, is_game_dir};

pub const GOG_ID: &str = "1569130440";

/// Does this game folder come from GOG? (Its installer leaves `goggame-<id>.info`.)
pub fn is_gog_dir(dir: &Path) -> bool {
    dir.join(format!("goggame-{GOG_ID}.info")).is_file()
}

/// Every GOG install found for the current user.
pub fn find() -> Vec<GameInstall> {
    find_in(dirs::home_dir().as_deref())
}

/// [`find`] with the home folder given (tests use a fake one).
pub fn find_in(home: Option<&Path>) -> Vec<GameInstall> {
    let mut out: Vec<GameInstall> = Vec::new();

    #[cfg(windows)]
    windows_installs(&mut out);

    if let Some(home) = home {
        for cfg in heroic_config_dirs(home) {
            heroic_installs(&cfg, &mut out);
        }
        for dir in lutris_game_dirs(home) {
            lutris_installs(&dir, &mut out);
        }
        for prefix in prefixes(home) {
            for parent in [
                "drive_c/GOG Games",
                "drive_c/Program Files (x86)/GOG Galaxy/Games",
                "drive_c/Program Files/GOG Galaxy/Games",
            ] {
                for dir in game_dirs_under(&prefix.join(parent)) {
                    let label = format!("GOG ({})", crate::bottle::wrapper_name(&dir));
                    push(&mut out, dir, Some(prefix.clone()), label);
                }
            }
        }
    }
    out
}

/// The Wine prefix a launcher (Heroic, Lutris) names for the game copy in
/// `game_dir`, if any. Kept for a few seconds per folder: the GUI asks often,
/// and a launcher may make or name the prefix while the manager is open.
pub fn launcher_prefix(game_dir: &Path) -> Option<PathBuf> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    type Cache = HashMap<PathBuf, (Instant, Option<PathBuf>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    if cfg!(windows) {
        return None;
    }
    let dir = std::fs::canonicalize(game_dir).unwrap_or_else(|_| game_dir.to_path_buf());
    let cache = CACHE.get_or_init(Default::default);
    if let Some((at, hit)) = cache.lock().ok()?.get(&dir)
        && at.elapsed() < Duration::from_secs(10)
    {
        return hit.clone();
    }
    let found = find()
        .into_iter()
        .find(|g| g.dir == dir)
        .and_then(|g| g.prefix);
    cache
        .lock()
        .ok()?
        .insert(dir, (Instant::now(), found.clone()));
    found
}

fn push(out: &mut Vec<GameInstall>, dir: PathBuf, prefix: Option<PathBuf>, source: String) {
    if !is_game_dir(&dir) {
        return;
    }
    let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
    if out.iter().any(|g| g.dir == dir) {
        return;
    }
    // Kept even before the launcher has made it (the game never started):
    // the override step then says the prefix isn't ready yet.
    out.push(GameInstall {
        dir,
        steam_root: None,
        prefix,
        source,
    });
}

/// The folders directly in `parent` that hold the game.
fn game_dirs_under(parent: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_game_dir(p))
        .collect();
    v.sort();
    v
}

#[cfg(windows)]
fn windows_installs(out: &mut Vec<GameInstall>) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    for (hive, sub) in [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\GOG.com\\Games\\",
        ),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\GOG.com\\Games\\"),
        (HKEY_CURRENT_USER, "SOFTWARE\\GOG.com\\Games\\"),
    ] {
        if let Ok(k) = RegKey::predef(hive).open_subkey(format!("{sub}{GOG_ID}")) {
            for name in ["path", "workingDir"] {
                if let Ok(p) = k.get_value::<String, _>(name) {
                    push(out, PathBuf::from(p), None, "GOG".into());
                }
            }
        }
    }
    let mut parents = vec![PathBuf::from("C:\\GOG Games")];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(pf) = std::env::var(var) {
            parents.push(PathBuf::from(&pf).join("GOG Galaxy\\Games"));
            parents.push(PathBuf::from(pf).join("GOG Games"));
        }
    }
    for parent in parents {
        for dir in game_dirs_under(&parent) {
            push(out, dir, None, "GOG".into());
        }
    }
}

/// Heroic's config folders: native, Flatpak, macOS, Windows (`%APPDATA%`).
fn heroic_config_dirs(home: &Path) -> Vec<PathBuf> {
    let mut v = vec![
        home.join(".config/heroic"),
        crate::paths::flatpak_data(home, "com.heroicgameslauncher.hgl").join("config/heroic"),
        home.join("Library/Application Support/heroic"),
    ];
    if cfg!(windows)
        && let Some(roaming) = dirs::config_dir()
    {
        v.push(roaming.join("heroic"));
    }
    v
}

fn heroic_installs(cfg: &Path, out: &mut Vec<GameInstall>) {
    let Ok(text) = std::fs::read_to_string(cfg.join("gog_store/installed.json")) else {
        return;
    };
    let prefix = std::fs::read_to_string(cfg.join(format!("GamesConfig/{GOG_ID}.json")))
        .ok()
        .and_then(|t| heroic_prefix(&t));
    for dir in heroic_install_paths(&text) {
        push(out, dir, prefix.clone(), "GOG (Heroic)".into());
    }
}

/// The install folders of our game in Heroic's `installed.json`.
pub fn heroic_install_paths(text: &str) -> Vec<PathBuf> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let list = v.get("installed").unwrap_or(&v);
    let Some(arr) = list.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter(|e| e.get("appName").and_then(|a| a.as_str()) == Some(GOG_ID))
        .filter_map(|e| e.get("install_path").and_then(|p| p.as_str()))
        .map(PathBuf::from)
        .collect()
}

/// The Wine prefix in Heroic's per-game config: `winePrefix`, or its `pfx`
/// folder when the runner (`wineVersion.type`) is Proton, which keeps the real
/// prefix there. Without a runner type, whichever of the two exists.
pub fn heroic_prefix(text: &str) -> Option<PathBuf> {
    let v = serde_json::from_str::<serde_json::Value>(text).ok()?;
    let game = v.get(GOG_ID).unwrap_or(&v);
    let p = PathBuf::from(game.get("winePrefix")?.as_str()?);
    let proton = match game.pointer("/wineVersion/type").and_then(|t| t.as_str()) {
        Some(t) => t.eq_ignore_ascii_case("proton"),
        None => p.join("pfx/drive_c").is_dir(),
    };
    Some(if proton { p.join("pfx") } else { p })
}

/// Lutris' game config folders: current and older layouts, native and Flatpak.
fn lutris_game_dirs(home: &Path) -> Vec<PathBuf> {
    let fp = crate::paths::flatpak_data(home, "net.lutris.Lutris");
    vec![
        home.join(".config/lutris/games"),
        home.join(".local/share/lutris/games"),
        fp.join("config/lutris/games"),
        fp.join("data/lutris/games"),
    ]
}

/// Lutris' configs for Grimoire in `dir`: (config file, exe, prefix), by file name.
fn lutris_configs(dir: &Path) -> Vec<(PathBuf, PathBuf, Option<PathBuf>)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "yml"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|f| {
            let text = std::fs::read_to_string(&f).ok()?;
            let (exe, prefix) = lutris_game(&text)?;
            Some((f, exe, prefix))
        })
        .collect()
}

fn lutris_installs(dir: &Path, out: &mut Vec<GameInstall>) {
    for (_, exe, prefix) in lutris_configs(dir) {
        let source = if exe.parent().is_some_and(is_gog_dir) {
            "GOG (Lutris)"
        } else {
            "Lutris"
        };
        if let Some(dir) = exe.parent() {
            push(out, dir.to_path_buf(), prefix, source.into());
        }
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(a) == canon(b)
}

/// Does Heroic list `game_dir` as its install of the game? (`home`: the home folder.)
pub fn heroic_owns(home: &Path, game_dir: &Path) -> bool {
    heroic_config_dirs(home).iter().any(|cfg| {
        std::fs::read_to_string(cfg.join("gog_store/installed.json")).is_ok_and(|t| {
            heroic_install_paths(&t)
                .iter()
                .any(|p| same_dir(p, game_dir))
        })
    })
}

/// The Lutris game id (slug) whose config runs the Grimoire.exe in `game_dir`, if any.
pub fn lutris_slug_for(home: &Path, game_dir: &Path) -> Option<String> {
    lutris_game_dirs(home).iter().find_map(|d| {
        lutris_configs(d)
            .into_iter()
            .find(|(_, exe, _)| exe.parent().is_some_and(|p| same_dir(p, game_dir)))
            .and_then(|(f, _, _)| lutris_slug(&f))
    })
}

/// The game slug in a Lutris config file name: Lutris names it `<slug>-<unix time>.yml`
/// (its `configpath`); the slug is what `lutris:rungame/<slug>` takes.
pub fn lutris_slug(config: &Path) -> Option<String> {
    let stem = config.file_stem()?.to_str()?;
    let slug = match stem.rsplit_once('-') {
        Some((slug, time)) if !time.is_empty() && time.bytes().all(|b| b.is_ascii_digit()) => slug,
        _ => stem,
    };
    (!slug.is_empty()).then(|| slug.to_string())
}

/// The exe and prefix of a Lutris game config, if its exe is Grimoire.exe.
/// Reads the `exe:` and `prefix:` keys (a plain YAML subset: one value a line,
/// maybe quoted); a relative exe is taken from the prefix.
pub fn lutris_game(text: &str) -> Option<(PathBuf, Option<PathBuf>)> {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let rest = l.trim().strip_prefix(key)?.strip_prefix(':')?.trim();
            let rest = rest
                .strip_prefix('"')
                .and_then(|r| r.strip_suffix('"'))
                .or_else(|| rest.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')))
                .unwrap_or(rest);
            (!rest.is_empty()).then(|| rest.to_string())
        })
    };
    let exe = value("exe")?;
    let name = exe.rsplit(['/', '\\']).next()?;
    if !name.eq_ignore_ascii_case(crate::paths::GAME_EXE) {
        return None;
    }
    let prefix = value("prefix").map(PathBuf::from);
    let exe = PathBuf::from(&exe);
    let exe = match (&prefix, exe.is_absolute()) {
        (Some(p), false) => p.join(exe),
        _ => exe,
    };
    Some((exe, prefix))
}

/// Wine prefixes to look through for a GOG folder: the Steam search's, the
/// folders under `~/Games` (Lutris' default prefixes) and Heroic's prefixes.
fn prefixes(home: &Path) -> Vec<PathBuf> {
    let mut out = crate::paths::wine_prefixes(home);
    let mut add_children = |parent: &Path| {
        if let Ok(rd) = std::fs::read_dir(parent) {
            for e in rd.flatten() {
                let p = e.path();
                if p.join("drive_c").is_dir() {
                    out.push(p);
                } else if p.join("pfx/drive_c").is_dir() {
                    out.push(p.join("pfx"));
                }
            }
        }
    };
    add_children(&home.join("Games"));
    add_children(&home.join("Games/Heroic/Prefixes/default"));
    add_children(&home.join("Games/Heroic/Prefixes"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::GAME_EXE;

    fn fake_game(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(GAME_EXE), b"MZ").unwrap();
        std::fs::write(dir.join(format!("goggame-{GOG_ID}.info")), b"{}").unwrap();
    }

    fn fake_prefix(p: &Path) {
        std::fs::create_dir_all(p.join("drive_c/windows")).unwrap();
    }

    #[test]
    fn heroic_files() {
        let installed = r#"{"installed":[
            {"appName":"1","install_path":"/x/Other","platform":"windows"},
            {"appName":"1569130440","install_path":"/h/Games/Heroic/Grimoire","platform":"windows"}]}"#;
        assert_eq!(
            heroic_install_paths(installed),
            vec![PathBuf::from("/h/Games/Heroic/Grimoire")]
        );
        assert!(heroic_install_paths("not json").is_empty());
        let cfg = r#"{"1569130440":{"winePrefix":"/h/Games/Heroic/Prefixes/default/Grimoire","wineVersion":{"type":"wine"}}}"#;
        assert_eq!(
            heroic_prefix(cfg),
            Some(PathBuf::from("/h/Games/Heroic/Prefixes/default/Grimoire"))
        );
        let proton = r#"{"1569130440":{"winePrefix":"/p","wineVersion":{"type":"proton"}}}"#;
        assert_eq!(heroic_prefix(proton), Some(PathBuf::from("/p/pfx")));
    }

    #[test]
    fn lutris_files() {
        let yml = "game:\n  exe: '/h/u/Games/gog/grimoire/drive_c/GOG Games/Grimoire/Grimoire.exe'\n  prefix: /h/u/Games/gog/grimoire\nsystem: {}\nwine:\n  version: lutris-GE\n";
        let (exe, prefix) = lutris_game(yml).unwrap();
        assert!(exe.ends_with("GOG Games/Grimoire/Grimoire.exe"));
        assert_eq!(prefix, Some(PathBuf::from("/h/u/Games/gog/grimoire")));
        let rel = "game:\n  exe: \"drive_c/GOG Games/Grimoire/GRIMOIRE.EXE\"\n  prefix: /p\n";
        assert_eq!(
            lutris_game(rel).unwrap().0,
            PathBuf::from("/p/drive_c/GOG Games/Grimoire/GRIMOIRE.EXE")
        );
        assert!(lutris_game("game:\n  exe: /x/Other.exe\n").is_none());
    }

    #[test]
    fn finds_heroic_lutris_and_prefix_installs() {
        if cfg!(windows) {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();

        // Heroic (Flatpak): the game outside its Proton prefix.
        let heroic_game = home.join("Games/Heroic/Grimoire");
        fake_game(&heroic_game);
        let heroic_pfx = home.join("Games/Heroic/Prefixes/default/Grimoire");
        fake_prefix(&heroic_pfx.join("pfx"));
        let cfg =
            crate::paths::flatpak_data(home, "com.heroicgameslauncher.hgl").join("config/heroic");
        std::fs::create_dir_all(cfg.join("gog_store")).unwrap();
        std::fs::create_dir_all(cfg.join("GamesConfig")).unwrap();
        std::fs::write(
            cfg.join("gog_store/installed.json"),
            format!(
                r#"{{"installed":[{{"appName":"{GOG_ID}","install_path":"{}"}}]}}"#,
                heroic_game.display()
            ),
        )
        .unwrap();
        std::fs::write(
            cfg.join(format!("GamesConfig/{GOG_ID}.json")),
            format!(
                r#"{{"{GOG_ID}":{{"winePrefix":"{}","wineVersion":{{"type":"proton"}}}}}}"#,
                heroic_pfx.display()
            ),
        )
        .unwrap();

        // Lutris: inside its prefix, found through the yml.
        let lutris_pfx = home.join("Games/gog/grimoire");
        fake_prefix(&lutris_pfx);
        let lutris_game = lutris_pfx.join("drive_c/GOG Games/Grimoire");
        fake_game(&lutris_game);
        std::fs::create_dir_all(home.join(".config/lutris/games")).unwrap();
        std::fs::write(
            home.join(".config/lutris/games/grimoire-123.yml"),
            format!(
                "game:\n  exe: {}/Grimoire.exe\n  prefix: {}\n",
                lutris_game.display(),
                lutris_pfx.display()
            ),
        )
        .unwrap();

        // A plain Wine prefix with GOG Galaxy.
        let wine_game = home.join(".wine/drive_c/Program Files (x86)/GOG Galaxy/Games/Grimoire");
        fake_prefix(&home.join(".wine"));
        fake_game(&wine_game);

        let found = find_in(Some(home));
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap();
        let by = |dir: &Path| found.iter().find(|g| g.dir == canon(dir)).unwrap();
        assert_eq!(found.len(), 3, "{found:?}");
        let h = by(&heroic_game);
        assert_eq!(h.source, "GOG (Heroic)");
        assert_eq!(h.prefix.as_deref(), Some(heroic_pfx.join("pfx").as_path()));
        let l = by(&lutris_game);
        assert_eq!(l.source, "GOG (Lutris)");
        assert_eq!(l.prefix.as_deref(), Some(lutris_pfx.as_path()));
        let w = by(&wine_game);
        assert_eq!(w.source, "GOG (Wine)");
        assert!(w.steam_root.is_none());

        // The launchers that own each copy (the manager's Play button).
        assert!(heroic_owns(home, &heroic_game));
        assert!(!heroic_owns(home, &lutris_game));
        assert_eq!(
            lutris_slug_for(home, &lutris_game).as_deref(),
            Some("grimoire")
        );
        assert_eq!(lutris_slug_for(home, &heroic_game), None);
    }

    #[test]
    fn lutris_slugs() {
        let slug = |f: &str| lutris_slug(Path::new(f));
        assert_eq!(
            slug("/g/grimoire-1700000000.yml").as_deref(),
            Some("grimoire")
        );
        assert_eq!(
            slug("/g/grimoire-heralds-2-1700000000.yml").as_deref(),
            Some("grimoire-heralds-2")
        );
        assert_eq!(slug("/g/grimoire.yml").as_deref(), Some("grimoire"));
        assert_eq!(slug("/g/grimoire-x.yml").as_deref(), Some("grimoire-x"));
    }
}
