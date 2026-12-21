//! `grimoire-mods report`: one plain-text file with everything a bug report
//! needs (versions, game build, install record, settings, the loader log). Plain text so the player can read what they're about to
//! share and GitHub takes it as an attachment.
//!
//! It goes into a public issue, so the home folder is replaced by `~` and
//! Steam account ids and Steam's own config files are left out.

use std::fmt::Write as _;
use std::path::Path;

use crate::bottle::OverrideState;
use crate::install::{self, DllState};
use crate::launch::LaunchState;
use crate::status::{Build, Status};

/// Replaces the home folder in `text` with `~`, and the user name in removable-drive paths
/// (`/media/NAME`, `/run/media/NAME`, also as Wine shows them) with `USER`.
pub fn redact(text: &str, home: Option<&Path>) -> String {
    let Some(home) = home.map(|h| h.to_string_lossy().into_owned()) else {
        return text.to_string();
    };
    if home.len() < 2 {
        return text.to_string();
    }
    let mut out = text.replace(&home, "~");
    // Wine shows the same folder as Z:\home\user.
    let wine = format!("Z:{}", home.replace('/', "\\"));
    out = out.replace(&wine, "Z:~");
    if let Some(user) = Path::new(&home)
        .file_name()
        .map(|u| u.to_string_lossy().into_owned())
        && !user.is_empty()
    {
        for sep in ["/", "\\"] {
            let media = format!("{sep}media{sep}");
            out = out.replace(&format!("{media}{user}{sep}"), &format!("{media}USER{sep}"));
        }
    }
    out
}

fn os_info() -> String {
    let mut s = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    #[cfg(target_os = "linux")]
    if let Ok(t) = std::fs::read_to_string("/etc/os-release")
        && let Some(name) = t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))
    {
        let _ = write!(s, " ({})", name.trim_matches('"'));
    }
    #[cfg(not(target_os = "linux"))]
    if let Ok(v) = sysinfo::System::long_os_version() {
        let _ = write!(s, " ({})", v.trim());
    }
    if std::env::var_os("SteamDeck").is_some() {
        s.push_str(", Steam Deck");
    }
    s
}

/// DLLs next to the exe other than ours (the game ships none): a ReShade
/// `d3d9.dll`, another loader... sorted. They can explain a crash or a mod
/// that misbehaves.
fn other_loaders(game: &Path) -> Vec<String> {
    const SHIPPED: [&str; 1] = [install::DLL];
    const FOLDERS: [&str; 0] = [];
    let Ok(dir) = std::fs::read_dir(game) else {
        return Vec::new();
    };
    let mut out: Vec<String> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            let dll = !is_dir && lower.ends_with(".dll") && !SHIPPED.contains(&lower.as_str());
            let loader_dir = is_dir && FOLDERS.contains(&lower.as_str());
            (dll || loader_dir).then(|| if is_dir { format!("{name}/") } else { name })
        })
        .collect();
    out.sort();
    out
}

/// CPU, cores and memory: what a slow or crashing machine needs to be told apart.
fn hardware() -> String {
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    #[cfg(target_os = "linux")]
    {
        let cpu = std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|t| {
                t.lines().find_map(|l| {
                    l.strip_prefix("model name")
                        .map(|r| r.trim_start_matches([' ', '\t', ':']).to_string())
                })
            })
            .unwrap_or_else(|| "unknown CPU".into());
        let mem = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| {
                t.lines().find_map(|l| {
                    l.strip_prefix("MemTotal:")
                        .and_then(|r| r.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
                })
            })
            .map_or("?".to_string(), |kb| {
                format!("{:.1} GB", kb as f64 / 1048576.0)
            });
        format!("{cpu}, {cores} threads, {mem} memory")
    }
    #[cfg(not(target_os = "linux"))]
    {
        let Ok(mut sys) = sysinfo::System::new() else {
            return format!("{cores} threads");
        };
        sys.refresh_memory();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let cpu = sys
            .cpus()
            .first()
            .map_or("unknown CPU".to_string(), |c| c.brand().trim().to_string());
        format!(
            "{cpu}, {cores} threads, {:.1} GB memory",
            sys.total_memory() as f64 / 1_073_741_824.0
        )
    }
}

/// The Wine or Proton build that last ran the game's prefix (Steam's `compatdata/650670/version`, next to the
/// library's `common` folder), when there is one.
fn proton_version(game: &Path) -> Option<String> {
    let lib = game.parent()?.parent()?;
    let t = std::fs::read_to_string(lib.join("compatdata/650670/version")).ok()?;
    Some(t.trim().to_string()).filter(|v| !v.is_empty())
}

/// game.cfg fields as far as the notes decode them (field = dword index; docs/re: display, difficulty,
/// keywords, audio, panel-art, critical-items, starting-locations, combat-timing). Others are listed by number.
const CFG_FIELDS: &[(usize, &str)] = &[
    (0, "screen mode"),
    (1, "fullscreen"),
    (2, "scale to fit"),
    (3, "difficulty (0 novice .. 4 superhero)"),
    (4, "wandering monsters"),
    (6, "music volume"),
    (7, "effects volume"),
    (8, "interface art set (GUIWAD n+1)"),
    (9, "critical item lock (0 always, 1 none, 2 adaptive)"),
    (0xB, "highlight keywords (0 underline, 1 none)"),
    (0xF, "game start place"),
    (0x10, "combat speed (fast-combat)"),
    (0x13, "menu screen"),
];

/// The game's own settings (`game.cfg`, 32 dwords), decoded where known.
fn game_cfg(game: &Path) -> String {
    let Ok(b) = std::fs::read(game.join("game.cfg")) else {
        return "(no game.cfg: the game has not saved its settings yet)\n".into();
    };
    let mut r = String::new();
    let dw: Vec<i32> = b
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| i32::from_le_bytes(*c))
        .collect();
    let _ = writeln!(r, "({} bytes)", b.len());
    // From +0x50 on the file holds text: the last file saved (autoload's pick, such as "001.SVG"); a name
    // with a folder is cut to the name.
    for (i, v) in dw.iter().enumerate().take(20) {
        match CFG_FIELDS.iter().find(|(f, _)| *f == i) {
            Some((_, name)) => {
                let _ = writeln!(r, "{i:2} +{:#04x} {name}: {v}", i * 4);
            }
            None if *v != 0 => {
                let _ = writeln!(r, "{i:2} +{:#04x} ?: {v} ({:#010x})", i * 4, *v as u32);
            }
            None => {}
        }
    }
    if let Some(tail) = b.get(0x50..) {
        let texts: Vec<String> = tail
            .split(|&c| c == 0)
            .filter(|t| !t.is_empty())
            .map(|t| {
                let name = t.rsplit(|&c| c == b'\\' || c == b'/').next().unwrap_or(t);
                name.iter()
                    .map(|&c| {
                        if (0x20..0x7F).contains(&c) {
                            c as char
                        } else {
                            '.'
                        }
                    })
                    .collect()
            })
            .collect();
        if !texts.is_empty() {
            let _ = writeln!(r, "text from +0x50: {texts:?}");
        }
    }
    r
}

/// What the game's `mods` folder holds: names and sizes at the top, file counts in folders (custom portraits
/// keep their own names out of the report).
fn mods_folder(game: &Path) -> String {
    let Ok(dir) = std::fs::read_dir(game.join(install::DATA_DIR)) else {
        return "(no mods folder)\n".into();
    };
    let mut rows: Vec<String> = dir
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            match e.metadata() {
                Ok(m) if m.is_dir() => {
                    let n = std::fs::read_dir(e.path()).map_or(0, |d| d.count());
                    format!("{name}/ ({n} entries)")
                }
                Ok(m) => format!("{name} ({} bytes)", m.len()),
                Err(_) => name,
            }
        })
        .collect();
    rows.sort();
    rows.join("\n") + "\n"
}

/// An earlier run's log, short: its first line, every crash or panic block, and its last lines.
/// The last run's log is cut down past this many lines.
const LAST_RUN_LINES: usize = 2000;
/// Of which the run's first lines (start-up: every mod's state).
const LAST_RUN_HEAD: usize = 300;

fn earlier_log(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    condense(&lines, 1, 40)
}

/// The first `head` lines, every crash or panic block and the last `tail`
/// lines, with `(...)` where lines were left out.
fn condense(lines: &[&str], head: usize, tail: usize) -> String {
    let mut keep = vec![false; lines.len()];
    for k in keep.iter_mut().take(head) {
        *k = true;
    }
    for (i, l) in lines.iter().enumerate() {
        if l.contains("] CRASH: ") || l.contains("] PANIC ") || l.contains("panicked: ") {
            // A crash block's lines are indented under it.
            let mut j = i;
            while j < lines.len() && (j == i || lines[j].contains("]   ")) {
                keep[j] = true;
                j += 1;
            }
        }
    }
    let tail = lines.len().saturating_sub(tail);
    for k in keep.iter_mut().skip(tail) {
        *k = true;
    }
    let mut r = String::new();
    let mut gap = false;
    for (l, k) in lines.iter().zip(&keep) {
        if *k {
            if gap {
                r.push_str("(...)\n");
            }
            r.push_str(l);
            r.push('\n');
            gap = false;
        } else {
            gap = true;
        }
    }
    r
}

/// Crash and panic lines in one log's text.
fn crash_count(text: &str) -> usize {
    text.lines()
        .filter(|l| l.contains("] CRASH: ") || l.contains("] PANIC "))
        .count()
}

pub fn build_report(st: &Status) -> String {
    let mut r = String::new();
    let _ = writeln!(r, "grimoire-mods report");
    let _ = writeln!(r, "====================");
    let _ = writeln!(r, "manager: grimoire-mods {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(r, "system:  {}", os_info());
    let _ = writeln!(r, "machine: {}", hardware());
    if let Some(v) = proton_version(&st.install.dir) {
        let _ = writeln!(r, "Proton/Wine (last run of the game's prefix): {v}");
    }
    let logs: Vec<Option<String>> = install::RUNTIME_FILES
        .iter()
        .map(|f| std::fs::read_to_string(st.install.dir.join(f)).ok())
        .collect();
    let crashes: Vec<String> = logs
        .iter()
        .zip(["last run", "the run before", "two runs back"])
        .filter_map(|(t, name)| t.as_deref().map(|t| format!("{name} {}", crash_count(t))))
        .collect();
    let _ = writeln!(
        r,
        "crashes logged: {}",
        if crashes.is_empty() {
            "no logs".to_string()
        } else {
            crashes.join(", ")
        }
    );
    let _ = writeln!(
        r,
        "game:    {} [{}]",
        st.install.dir.display(),
        st.install.source
    );
    match &st.build {
        Ok(Build::Supported) => {
            let _ = writeln!(
                r,
                "build:   supported (exe sha256 {})",
                grim_runtime::build::KNOWN_SHA256
            );
        }
        Ok(Build::Other(h)) => {
            let _ = writeln!(r, "build:   NOT the supported build (exe sha256 {h})");
        }
        Err(e) => {
            let _ = writeln!(r, "build:   unknown ({e})");
        }
    }
    let dll = match st.dll {
        DllState::Missing => "not installed",
        DllState::Ours => "installed by grimoire-mods",
        DllState::Modified => "changed since install",
        DllState::Foreign => "present, not installed by grimoire-mods",
    };
    let _ = writeln!(r, "version.dll: {dll}");
    if let Ok(h) = install::sha256_file(&st.install.dir.join(install::DLL)) {
        let _ = writeln!(r, "version.dll sha256: {h}");
    }
    let others = other_loaders(&st.install.dir);
    let _ = writeln!(
        r,
        "other mod loaders or DLLs in the game folder: {}",
        if others.is_empty() {
            "none".to_string()
        } else {
            others.join(", ")
        }
    );
    for a in &st.launch {
        let state = match &a.state {
            LaunchState::Set => "set".to_string(),
            LaunchState::Empty => "not set".to_string(),
            LaunchState::Other(v) => format!("not set (other options: {v})"),
            LaunchState::NoApp => "no entry for the game".to_string(),
            LaunchState::Unreadable(e) => format!("unreadable ({e})"),
        };
        let _ = writeln!(r, "launch option (a Steam account): {state}");
    }
    if let crate::bottle::WineSetup::Bottle(prefix) = &st.wine {
        let state = match &st.wine_override {
            Some(OverrideState::Set) => "set".to_string(),
            Some(OverrideState::Missing) | None => "not set".to_string(),
            Some(OverrideState::Other(v)) => format!("other ({v})"),
            Some(OverrideState::Unreadable(e)) => format!("unreadable ({e})"),
        };
        let _ = writeln!(
            r,
            "Wine bottle ({}): DLL override {state}",
            crate::bottle::wrapper_name(prefix)
        );
    } else if st.wine == crate::bottle::WineSetup::ByHand {
        let _ = writeln!(r, "Wine bottle: not found around the game folder");
    }

    let _ = writeln!(r, "\n--- mods ---");
    for m in &st.mods {
        let _ = writeln!(
            r,
            "{}: {}{}",
            m.info.id,
            if m.enabled { "on" } else { "off" },
            m.last_log
                .as_deref()
                .map(|l| format!(" (log: {l})"))
                .unwrap_or_default()
        );
    }

    let _ = writeln!(r, "\n--- {} ---", install::MANIFEST);
    match &st.manifest {
        Ok(Some(_)) => {
            let text =
                std::fs::read_to_string(st.install.dir.join(install::MANIFEST)).unwrap_or_default();
            r.push_str(&text);
        }
        Ok(None) => r.push_str("(none)\n"),
        Err(e) => {
            let _ = writeln!(r, "({e})");
        }
    }

    let _ = writeln!(r, "\n--- mods/{} ---", crate::config::FILE);
    match &st.config {
        Ok(c) if c.path.is_file() => r.push_str(&c.text()),
        Ok(_) => r.push_str("(none)\n"),
        Err(e) => {
            let _ = writeln!(r, "({e})");
        }
    }

    let _ = writeln!(r, "\n--- {} (last start) ---", install::RUNTIME_FILES[0]);
    match &st.log {
        Some(l) => {
            if l.other_build {
                let _ = writeln!(r, "(the loader refused the game build)");
            }
            // Keep reports a reasonable size: a long run keeps its start (the
            // mods' state), its crash and panic blocks and its last lines.
            if l.lines.len() > LAST_RUN_LINES {
                let lines: Vec<&str> = l.lines.iter().map(String::as_str).collect();
                let _ = writeln!(
                    r,
                    "({} lines; the start, crashes and the last lines are kept)",
                    lines.len()
                );
                r.push_str(&condense(
                    &lines,
                    LAST_RUN_HEAD,
                    LAST_RUN_LINES - LAST_RUN_HEAD,
                ));
            } else {
                for line in &l.lines {
                    r.push_str(line);
                    r.push('\n');
                }
            }
        }
        None => r.push_str("(none)\n"),
    }
    for (i, name) in [(1, "the run before"), (2, "two runs back")] {
        if let Some(Some(text)) = logs.get(i) {
            let _ = writeln!(
                r,
                "\n--- {} ({name}: start, crashes, last lines) ---",
                install::RUNTIME_FILES[i]
            );
            r.push_str(&earlier_log(text));
        }
    }

    let _ = writeln!(r, "\n--- game.cfg (the game's own settings) ---");
    r.push_str(&game_cfg(&st.install.dir));

    let _ = writeln!(r, "\n--- {} folder ---", install::DATA_DIR);
    r.push_str(&mods_folder(&st.install.dir));
    redact(&r, dirs::home_dir().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_home() {
        // Built at run time so the source holds no home path.
        let home = ["", "home", "someone"].join("/");
        let other = ["", "home", "other"].join("/");
        let wine = home.replace('/', "\\");
        let t = format!(
            "game: {home}/.steam/x\nZ:{wine}\\x\\Grimoire.exe\n{other}\n/run/media/someone/disk/g\nZ:\\media\\someone\\d"
        );
        let r = redact(&t, Some(Path::new(&home)));
        assert_eq!(
            r,
            format!(
                "game: ~/.steam/x\nZ:~\\x\\Grimoire.exe\n{other}\n/run/media/USER/disk/g\nZ:\\media\\USER\\d"
            )
        );
    }

    #[test]
    fn report_for_fake_install() {
        let game = crate::install::tests::fake_game();
        let g = game.path();
        crate::install::install(
            g,
            &crate::install::InstallOpts {
                dll: &crate::install::tests::fake_dll(1),
                runtime_version: "0.1.0".into(),
                force: false,
            },
        )
        .unwrap();
        std::fs::write(
            g.join("mods/loader.log"),
            "[   0.000] grimoire-mods 0.1.0: starting in process 1\n",
        )
        .unwrap();
        let st = crate::status::gather(&crate::paths::GameInstall {
            dir: g.to_path_buf(),
            steam_root: None,
            prefix: None,
            source: "test".into(),
        });
        let r = build_report(&st);
        assert!(r.contains("version.dll: installed by grimoire-mods"));
        assert!(r.contains("[files]"));
        assert!(r.contains("starting in process 1"));
        assert!(r.contains("NOT the supported build"));
        assert!(r.contains("other mod loaders or DLLs in the game folder: none"));
    }

    #[test]
    fn condense_keeps_head_crash_and_tail() {
        let mut v: Vec<String> = (0..5000).map(|i| format!("[  {i}.000] line {i}")).collect();
        v[2500] = "[ 2500.000] PANIC in thread 3 (main): boom at x.rs:1, in mod info".into();
        let lines: Vec<&str> = v.iter().map(String::as_str).collect();
        let c = condense(&lines, LAST_RUN_HEAD, LAST_RUN_LINES - LAST_RUN_HEAD);
        assert!(c.contains("] line 299\n") && !c.contains("] line 300\n"));
        assert!(c.contains("PANIC in thread 3"));
        assert!(c.contains("] line 3300\n") && !c.contains("] line 3299\n"));
        assert_eq!(c.matches("(...)").count(), 2);
    }

    #[test]
    fn earlier_log_keeps_crash_blocks() {
        let mut t = String::from("[   0.000] grimoire-mods 9: starting\n");
        for i in 0..100 {
            t += &format!("[  {i}.000] line {i}\n");
        }
        t += "[  50.000] CRASH: access violation (0xc0000005) in thread 7\n[  50.000]   at Grimoire.exe+0x1\n";
        for i in 0..100 {
            t += &format!("[ 6{i}.000] after {i}\n");
        }
        let r = earlier_log(&t);
        assert!(r.starts_with("[   0.000] grimoire-mods 9: starting\n(...)\n"));
        assert!(r.contains("CRASH: access violation"));
        assert!(r.contains("  at Grimoire.exe+0x1"));
        assert!(!r.contains("line 50\n"));
        assert!(r.contains("after 99"));
        assert_eq!(crash_count(&t), 1);
    }

    #[test]
    fn game_cfg_decoded() {
        let game = crate::install::tests::fake_game();
        let mut b = vec![0u8; 128];
        b[12] = 3;
        b[0x2C] = 1;
        b[0x14] = 9;
        b[0x50..0x57].copy_from_slice(b"001.SVG");
        b[0x60..0x6E].copy_from_slice(b"C:\\x\\y\\002.SVG");
        std::fs::write(game.path().join("game.cfg"), &b).unwrap();
        let r = game_cfg(game.path());
        assert!(r.contains("difficulty (0 novice .. 4 superhero): 3"));
        assert!(r.contains("highlight keywords (0 underline, 1 none): 1"));
        assert!(r.contains(" 5 +0x14 ?: 9"));
        assert!(r.contains("screen mode: 0"));
        assert!(
            r.contains(r#"text from +0x50: ["001.SVG", "002.SVG"]"#),
            "{r}"
        );
    }

    #[test]
    fn lists_other_loaders() {
        let game = crate::install::tests::fake_game();
        let g = game.path();
        for f in ["version.dll", "d3d9.DLL", "dinput8.dll", "notes.txt"] {
            std::fs::write(g.join(f), b"x").unwrap();
        }
        std::fs::create_dir(g.join("mods")).unwrap();
        assert_eq!(other_loaders(g), ["d3d9.DLL", "dinput8.dll"]);
    }
}
