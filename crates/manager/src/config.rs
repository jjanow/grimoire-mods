//! Editing `mods/grimoire-mods.toml`, the settings file the loader reads:
//!
//! ```toml
//! [selftest]
//! enabled = false
//! report_secs = 120
//! ```
//!
//! Edits keep everything else in the file (comments, unknown keys, other
//! mods' tables, formatting): only the touched value changes. A missing file
//! starts as the loader's default file, comments included.

use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, Table, Value};

use crate::mods::{ModInfo, SettingInfo, SettingKind};
use crate::tr;

pub const FILE: &str = grim_runtime::config::FILE_NAME;

pub fn path(game_dir: &Path) -> PathBuf {
    game_dir.join(crate::install::DATA_DIR).join(FILE)
}

/// Settings replaced by a newer one: (mod, new key, old keys). Setting the new key removes the old ones.
const RETIRED: &[(&str, &str, &[&str])] = &[(
    "fast-combat",
    "speed",
    &["instant", "speed_percent", "message_pause_ms"],
)];

pub struct ConfigFile {
    pub path: PathBuf,
    doc: DocumentMut,
}

impl ConfigFile {
    /// Reads the file; a missing file is the loader's default file.
    pub fn load(path: &Path) -> Result<ConfigFile, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                crate::mods::default_settings_text()
            }
            Err(e) => return Err(tr!("err_read", path.display(), e)),
        };
        Self::parse(path, &text)
    }

    pub fn parse(path: &Path, text: &str) -> Result<ConfigFile, String> {
        let doc: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| tr!("err_config_parse", path.display(), e))?;
        Ok(ConfigFile {
            path: path.to_path_buf(),
            doc,
        })
    }

    pub fn text(&self) -> String {
        self.doc.to_string()
    }

    fn mod_table(&self, id: &str) -> Option<&Table> {
        self.doc.get(id)?.as_table()
    }

    fn mod_table_mut(&mut self, id: &str) -> Result<&mut Table, String> {
        self.doc
            .entry(id)
            .or_insert_with(|| Item::Table(Table::new()))
            .as_table_mut()
            .ok_or_else(|| tr!("err_config_shape", id))
    }

    /// The user's `enabled` value, if set.
    pub fn enabled(&self, id: &str) -> Option<bool> {
        self.mod_table(id)?.get("enabled")?.as_bool()
    }

    /// Whether the mod is on: the user's value, else the mod's default.
    pub fn is_enabled(&self, m: &ModInfo) -> bool {
        self.enabled(&m.id).unwrap_or(m.enabled_default)
    }

    pub fn set_enabled(&mut self, id: &str, on: bool) -> Result<(), String> {
        self.set(id, "enabled", on.into())
    }

    /// The user's value for a setting, if set.
    pub fn get(&self, id: &str, key: &str) -> Option<&Value> {
        self.mod_table(id)?.get(key)?.as_value()
    }

    pub fn set(&mut self, id: &str, key: &str, v: Value) -> Result<(), String> {
        let t = self.mod_table_mut(id)?;
        // A setting that replaced older ones: those go, so they can't be read again as the user's choice.
        for (m, k, gone) in RETIRED {
            if *m == id && *k == key {
                for g in *gone {
                    t.remove(g);
                }
            }
        }
        // Keep the decor (comments) of an existing value.
        match t.get_mut(key).and_then(Item::as_value_mut) {
            Some(old) => {
                let decor = old.decor().clone();
                *old = v;
                *old.decor_mut() = decor;
            }
            None => t[key] = Item::Value(v),
        }
        Ok(())
    }

    /// Removes a user value so the mod's default applies again.
    pub fn reset(&mut self, id: &str, key: &str) {
        if let Some(t) = self.doc.get_mut(id).and_then(Item::as_table_mut) {
            t.remove(key);
        }
    }

    /// Writes the file atomically (temporary file, then rename), creating
    /// `mods/` if needed.
    pub fn save(&self) -> Result<(), String> {
        crate::install::write_atomic(&self.path, self.doc.to_string().as_bytes())
    }
}

/// Turns command-line text into a value of the setting's type.
pub fn coerce(s: &SettingInfo, raw: &str) -> Result<Value, String> {
    let bad = || tr!("err_bad_value", raw, s.key, kind_name(&s.kind));
    match &s.kind {
        SettingKind::Bool => match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "yes" | "1" => Ok(true.into()),
            "false" | "off" | "no" | "0" => Ok(false.into()),
            _ => Err(bad()),
        },
        SettingKind::Int => raw
            .trim()
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| bad()),
        SettingKind::Float => match raw.trim().parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(f.into()),
            _ => Err(bad()),
        },
        SettingKind::Text => Ok(raw.into()),
    }
}

pub fn kind_name(k: &SettingKind) -> String {
    match k {
        SettingKind::Bool => "true/false".into(),
        SettingKind::Int => tr!("kind_int"),
        SettingKind::Float => tr!("kind_float"),
        SettingKind::Text => tr!("kind_text"),
    }
}

/// A TOML value as shown to the user (`"text"` without quotes).
pub fn show_value(v: &Value) -> String {
    match v {
        Value::String(s) => s.value().clone(),
        other => other.to_string().trim().to_string(),
    }
}

/// Same for a `toml` (default) value.
pub fn show_toml(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = r#"# my settings
[selftest]
enabled = false # user choice
unknown_key = [1, 2]

[other-mod]
x = 1
"#;

    #[test]
    fn edits_preserve_unknown_keys_and_comments() {
        let mut c = ConfigFile::parse(Path::new("c.toml"), ORIGINAL).unwrap();
        assert_eq!(c.enabled("selftest"), Some(false));
        c.set_enabled("selftest", true).unwrap();
        c.set("selftest", "report_secs", 30.into()).unwrap();
        c.set_enabled("new-mod", false).unwrap();
        let out = c.text();
        assert!(out.contains("# my settings"));
        assert!(out.contains("unknown_key = [1, 2]"));
        assert!(out.contains("enabled = true # user choice"));
        assert!(out.contains("[other-mod]\nx = 1"));
        assert!(out.contains("[new-mod]\nenabled = false"));
        let mut again = ConfigFile::parse(Path::new("c"), &out).unwrap();
        assert_eq!(again.enabled("selftest"), Some(true));
        assert_eq!(
            again
                .get("selftest", "report_secs")
                .and_then(Value::as_integer),
            Some(30)
        );
        again.reset("selftest", "report_secs");
        assert!(again.get("selftest", "report_secs").is_none());
    }

    #[test]
    fn a_new_setting_removes_the_ones_it_replaced() {
        let text = "[fast-combat]\ninstant = false\nspeed_percent = 200\nmessage_pause_ms = 0\nfast_rewards = true\n";
        let mut c = ConfigFile::parse(Path::new("c"), text).unwrap();
        c.set("fast-combat", "fast_rewards", false.into()).unwrap();
        assert!(c.get("fast-combat", "speed_percent").is_some());
        c.set("fast-combat", "speed", "fast".into()).unwrap();
        let out = c.text();
        assert!(!out.contains("instant ="), "{out}");
        assert!(!out.contains("speed_percent"), "{out}");
        assert!(!out.contains("message_pause_ms"), "{out}");
        assert!(out.contains("speed = \"fast\""), "{out}");
        assert!(out.contains("fast_rewards = false"), "{out}");
    }

    #[test]
    fn missing_file_starts_from_the_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let p = path(tmp.path());
        let mut c = ConfigFile::load(&p).unwrap();
        assert_eq!(c.enabled("selftest"), Some(false));
        c.set_enabled("selftest", true).unwrap();
        c.save().unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.starts_with("# grimoire-mods settings"));
        assert_eq!(
            ConfigFile::load(&p).unwrap().enabled("selftest"),
            Some(true)
        );
    }

    /// What the manager writes is what the loader reads.
    #[test]
    fn loader_reads_what_the_manager_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let p = path(tmp.path());
        let mut c = ConfigFile::load(&p).unwrap();
        let m = crate::mods::find(&crate::mods::builtin(), "selftest")
            .unwrap()
            .clone();
        c.set_enabled(&m.id, true).unwrap();
        c.set(
            &m.id,
            "report_secs",
            coerce(m.setting("report_secs").unwrap(), "45").unwrap(),
        )
        .unwrap();
        c.save().unwrap();
        let user: toml::Table = std::fs::read_to_string(&p).unwrap().parse().unwrap();
        let (on, t) = grim_runtime::config::effective(
            crate::mods::MODS
                .iter()
                .find(|d| d.id == "selftest")
                .unwrap(),
            &user,
        )
        .unwrap();
        assert!(on);
        assert_eq!(t["report_secs"].as_integer(), Some(45));
        assert_eq!(t["skip_music_restart"].as_bool(), Some(false));
    }

    #[test]
    fn coerces_by_setting_type() {
        let s = |kind| SettingInfo {
            key: "k".into(),
            kind,
            default: toml::Value::Boolean(false),
            ..Default::default()
        };
        assert_eq!(
            coerce(&s(SettingKind::Bool), "on").unwrap().as_bool(),
            Some(true)
        );
        assert!(coerce(&s(SettingKind::Bool), "maybe").is_err());
        assert_eq!(
            coerce(&s(SettingKind::Int), "3").unwrap().as_integer(),
            Some(3)
        );
        assert!(coerce(&s(SettingKind::Int), "x").is_err());
        assert_eq!(
            coerce(&s(SettingKind::Float), "1.5").unwrap().as_float(),
            Some(1.5)
        );
        // A text setting stays text, even when it looks like a number.
        let v = coerce(&s(SettingKind::Text), "100").unwrap();
        assert_eq!(v.as_str(), Some("100"));
        assert_eq!(show_value(&v), "100");
    }
}
