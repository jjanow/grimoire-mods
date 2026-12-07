//! The built-in mods. `build.rs` copies their definitions (id, description,
//! default on/off, default settings) from the sources of the mods the loader
//! lists, so the manager knows them without the game or the DLL.

use toml::{Table, Value};

use grim_runtime::{ModCtx, ModDef};

/// Stands in for a mod's `init`: the manager never runs mods.
fn no_init(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}

include!(concat!(env!("OUT_DIR"), "/builtin_mods.rs"));

#[derive(Debug, Clone, PartialEq)]
pub enum SettingKind {
    Bool,
    Int,
    Float,
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingInfo {
    pub key: String,
    pub kind: SettingKind,
    pub default: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModInfo {
    pub id: String,
    /// The one-line description (the settings file's comment).
    pub about: String,
    pub enabled_default: bool,
    pub settings: Vec<SettingInfo>,
}

impl ModInfo {
    pub fn setting(&self, key: &str) -> Option<&SettingInfo> {
        self.settings.iter().find(|s| s.key == key)
    }
}

fn kind_of(v: &Value) -> SettingKind {
    match v {
        Value::Boolean(_) => SettingKind::Bool,
        Value::Integer(_) => SettingKind::Int,
        Value::Float(_) => SettingKind::Float,
        _ => SettingKind::Text,
    }
}

/// A mod's info from its definition. Settings keep the order of its
/// defaults.
pub fn from_def(d: &ModDef) -> ModInfo {
    let defaults: Table = d.defaults.parse().unwrap_or_default();
    let mut settings: Vec<SettingInfo> = defaults
        .iter()
        .map(|(k, v)| SettingInfo {
            key: k.clone(),
            kind: kind_of(v),
            default: v.clone(),
        })
        .collect();
    let order = |k: &str| {
        d.defaults
            .find(&format!("{k} "))
            .or_else(|| d.defaults.find(&format!("{k}=")))
    };
    settings.sort_by_key(|s| order(&s.key).unwrap_or(usize::MAX));
    ModInfo {
        id: d.id.to_string(),
        about: d.about.to_string(),
        enabled_default: d.enabled,
        settings,
    }
}

/// All built-in mods, in load order.
pub fn builtin() -> Vec<ModInfo> {
    MODS.iter().map(|d| from_def(d)).collect()
}

pub fn find<'a>(mods: &'a [ModInfo], id: &str) -> Option<&'a ModInfo> {
    mods.iter()
        .find(|m| m.id == id || m.id.eq_ignore_ascii_case(id))
}

/// The settings file as the loader writes it when there is none.
pub fn default_settings_text() -> String {
    grim_runtime::config::default_text(MODS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_defaults_parse() {
        let mods = builtin();
        assert_eq!(mods.len(), MODS.len());
        for (m, d) in mods.iter().zip(MODS) {
            let t: Table = d.defaults.parse().expect("defaults are TOML");
            assert_eq!(m.settings.len(), t.len(), "{}", m.id);
        }
        let st = find(&mods, "SELFTEST").unwrap();
        assert!(!st.enabled_default);
        assert_eq!(st.setting("report_secs").unwrap().kind, SettingKind::Int);
        assert_eq!(st.settings[0].key, "skip_music_restart");
    }

    #[test]
    fn default_text_is_the_loaders() {
        let t: Table = default_settings_text().parse().unwrap();
        assert!(t.contains_key("selftest"));
    }
}
