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
