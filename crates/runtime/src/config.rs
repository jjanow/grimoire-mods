//! Settings: `mods\grimoire-mods.toml` next to the exe, one table per mod.
//!
//! ```toml
//! [music-fix]
//! enabled = true
//! # every other key is a setting of that mod
//! ```
//!
//! A missing file is written with every mod's defaults, so players have something to edit. A file that doesn't
//! parse loads no mod at all (never silently falls back to defaults) and is left as it is.

use toml::{Table, Value};

use crate::ModDef;

pub const FILE_NAME: &str = "grimoire-mods.toml";

/// The defaults of every mod as a commented TOML file.
pub fn default_text(mods: &[&ModDef]) -> String {
    let mut s = String::from(
        "# grimoire-mods settings. One table per mod: `enabled` switches it on or off, the other keys are its\n\
         # settings. Delete this file to get the defaults back.\n",
    );
    for m in mods {
        s.push_str(&format!(
            "\n# {}\n[{}]\nenabled = {}\n",
            m.about, m.id, m.enabled
        ));
        let d = m.defaults.trim();
        if !d.is_empty() {
            s.push_str(d);
            s.push('\n');
        }
    }
    s
}

/// One mod's effective settings: its defaults with the user's values on top. Returns (enabled, settings).
pub fn effective(m: &ModDef, user: &Table) -> Result<(bool, Table), String> {
    let mut t: Table = m
        .defaults
        .parse()
        .map_err(|e| format!("built-in defaults of {}: {e}", m.id))?;
    let mut enabled = m.enabled;
    if let Some(v) = user.get(m.id) {
        let Value::Table(u) = v else {
            return Err(format!("[{}] must be a table", m.id));
        };
        for (k, v) in u {
            if k == "enabled" {
                enabled = v
                    .as_bool()
                    .ok_or_else(|| format!("{}.enabled must be true or false", m.id))?;
            } else {
                t.insert(k.clone(), v.clone());
            }
        }
    }
    Ok((enabled, t))
}

/// Sets `key = value` (a TOML literal, e.g. `"fast"`) in table `[id]` of the settings text, keeping every other
/// line as it is: the key's line is replaced, or the key is added right after the table's header line, or the
/// table is added at the end. Returns the new text.
pub fn set_line(text: &str, id: &str, key: &str, value: &str) -> String {
    let header = format!("[{id}]");
    let line = format!("{key} = {value}");
    let mut out: Vec<String> = Vec::new();
    let mut in_table = false;
    let mut done = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            in_table = t == header;
            out.push(l.to_string());
            if in_table && !done {
                // Placeholder spot for an insert; replaced below if the key turns up in the table.
                out.push(String::from("\u{0}"));
            }
            continue;
        }
        if in_table
            && !done
            && let Some((k, _)) = t.split_once('=')
            && k.trim() == key
        {
            out.push(line.clone());
            done = true;
            continue;
        }
        out.push(l.to_string());
    }
    let mut res: Vec<String> = Vec::new();
    let mut inserted = done;
    for l in out {
        if l == "\u{0}" {
            if !inserted {
                res.push(line.clone());
                inserted = true;
            }
            continue;
        }
        res.push(l);
    }
    if !inserted {
        if res.last().is_some_and(|l| !l.trim().is_empty()) {
            res.push(String::new());
        }
        res.push(header);
        res.push(line);
    }
    let mut s = res.join("\n");
    s.push('\n');
    s
}

/// Removes `key` from table `[id]` of the settings text (its line; other tables keep theirs). Returns the new text.
pub fn remove_line(text: &str, id: &str, key: &str) -> String {
    let header = format!("[{id}]");
    let mut in_table = false;
    let mut out: Vec<&str> = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            in_table = t == header;
        } else if in_table
            && let Some((k, _)) = t.split_once('=')
            && !t.starts_with('#')
            && k.trim() == key
        {
            continue;
        }
        out.push(l);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Writes `key = value` into `[id]` of `mods\grimoire-mods.toml` (see [`set_line`]) and removes the keys in
/// `remove` from that table: through a temporary file and a rename, so a crash never leaves half a file. A file
/// that can't be read (other than missing) or wouldn't parse afterwards is left alone.
pub fn write_setting(id: &str, key: &str, value: &str, remove: &[&str]) -> Result<(), String> {
    let dir = crate::mods_dir().ok_or("no mods folder")?;
    let path = dir.join(FILE_NAME);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut new = set_line(&text, id, key, value);
    for k in remove {
        new = remove_line(&new, id, k);
    }
    new.parse::<Table>()
        .map_err(|e| format!("{FILE_NAME} would not parse: {e}"))?;
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    std::fs::write(&tmp, new.as_bytes()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nop(_: &mut crate::ModCtx) -> Result<(), String> {
        Ok(())
    }

    static A: ModDef = ModDef {
        id: "a-mod",
        about: "Test mod.",
        enabled: false,
        defaults: "level = 2\nname = \"x\"",
        init: nop,
    };

    #[test]
    fn remove_line_only_in_its_table() {
        let text = "[a]\nx = 1\n# x = 2\ny = 3\n[b]\nx = 4\n";
        assert_eq!(
            remove_line(text, "a", "x"),
            "[a]\n# x = 2\ny = 3\n[b]\nx = 4\n"
        );
        assert_eq!(remove_line(text, "c", "x"), text);
    }

    #[test]
    fn set_line_replaces_inserts_and_appends() {
        let text = "# c\n[a]\nenabled = true\nspeed = \"x\" # keep?\n\n[b]\nspeed = 1\n";
        assert_eq!(
            set_line(text, "a", "speed", "\"fast\""),
            "# c\n[a]\nenabled = true\nspeed = \"fast\"\n\n[b]\nspeed = 1\n"
        );
        let text = "[a]\nenabled = true\n[b]\nx = 1\n";
        assert_eq!(
            set_line(text, "b", "speed", "2"),
            "[a]\nenabled = true\n[b]\nspeed = 2\nx = 1\n"
        );
        assert_eq!(
            set_line("[a]\nx = 1\n", "c", "speed", "2"),
            "[a]\nx = 1\n\n[c]\nspeed = 2\n"
        );
        assert_eq!(set_line("", "c", "k", "true"), "[c]\nk = true\n");
        // A key of the same name in another table is left alone.
        assert_eq!(
            set_line("[b]\nk = 1\n[c]\nj = 2\n", "c", "k", "3"),
            "[b]\nk = 1\n[c]\nk = 3\nj = 2\n"
        );
    }

    #[test]
    fn defaults_round_trip_and_override() {
        let text = default_text(&[&A]);
        let user: Table = text.parse().unwrap();
        assert_eq!(
            effective(&A, &user).unwrap(),
            (false, "level = 2\nname = \"x\"".parse().unwrap())
        );
        let user: Table = "[a-mod]\nenabled = true\nlevel = 5\n".parse().unwrap();
        let (on, t) = effective(&A, &user).unwrap();
        assert!(on);
        assert_eq!(t["level"].as_integer(), Some(5));
        assert_eq!(t["name"].as_str(), Some("x"));
        assert!(effective(&A, &"[a-mod]\nenabled = 1\n".parse().unwrap()).is_err());
        assert!(effective(&A, &"a-mod = 1\n".parse().unwrap()).is_err());
        assert!(!effective(&A, &Table::new()).unwrap().0);
    }
}
