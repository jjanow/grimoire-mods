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

/// One allowed value of a text setting, from its comment (`"sharp" (crisp, ...)`).
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    /// What it does: the comment's words after the value, or empty.
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingInfo {
    pub key: String,
    pub kind: SettingKind,
    pub default: Value,
    /// The comment above this setting in the defaults. A comment covers every
    /// setting up to the next comment: those settings share one `group` and
    /// one `help`.
    pub help: String,
    pub group: usize,
    /// For a text setting whose comment names its values: those values.
    pub choices: Vec<Choice>,
    /// For a whole-number setting whose comment gives "(N to M)".
    pub range: Option<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModInfo {
    pub id: String,
    /// The one-line description (the settings file's comment).
    pub about: String,
    pub enabled_default: bool,
    pub settings: Vec<SettingInfo>,
}

impl Default for SettingInfo {
    fn default() -> Self {
        SettingInfo {
            key: String::new(),
            kind: SettingKind::Text,
            default: Value::String(String::new()),
            help: String::new(),
            group: 0,
            choices: Vec::new(),
            range: None,
        }
    }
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

/// The comment blocks of a defaults text: for each key, its group number and
/// the comment that opens the group (lines joined with spaces).
fn comment_groups(defaults: &str) -> Vec<(String, usize, String)> {
    let mut out = Vec::new();
    let mut pending: Vec<&str> = Vec::new();
    let mut group = 0;
    let mut help = String::new();
    let mut seen_key = false;
    for line in defaults.lines() {
        let line = line.trim();
        if let Some(c) = line.strip_prefix('#') {
            pending.push(c.trim());
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        if !pending.is_empty() {
            if seen_key {
                group += 1;
            }
            help = pending.join(" ");
            pending.clear();
        }
        seen_key = true;
        out.push((key.trim().to_string(), group, help.clone()));
    }
    out
}

/// The values a comment names in quotes (`"fit" (...)`, `"game" = ...`), each
/// with the words that explain it. Only when there are two or more and the
/// default is one of them; otherwise none (key lists quote `""`, and other
/// quotes are game text).
fn parse_choices(help: &str, default: &Value) -> Vec<Choice> {
    let Some(default) = default.as_str() else {
        return Vec::new();
    };
    let mut out: Vec<Choice> = Vec::new();
    let mut rest = help;
    while let Some(open) = rest.find('"') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('"') else { break };
        let token = &after[..close];
        let tail = &after[close + 1..];
        rest = tail;
        let word = !token.is_empty()
            && token
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
        if !word || out.iter().any(|c| c.value == token) {
            continue;
        }
        let t = tail.trim_start();
        let hint = if let Some(inner) = t.strip_prefix('(') {
            let mut depth = 1;
            let end = inner
                .char_indices()
                .find(|&(_, c)| {
                    match c {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                })
                .map_or(inner.len(), |(i, _)| i);
            inner[..end].trim().to_string()
        } else if let Some(t) = t.strip_prefix('=') {
            let end = [t.find(';'), t.find(". "), t.find('"')]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(t.len());
            t[..end].trim().trim_end_matches('.').to_string()
        } else {
            String::new()
        };
        out.push(Choice {
            value: token.to_string(),
            hint,
        });
    }
    if out.len() >= 2 && out.iter().any(|c| c.value == default) {
        out
    } else {
        Vec::new()
    }
}

/// "(N to M)" in a comment.
fn parse_range(help: &str) -> Option<(i64, i64)> {
    let mut found = None;
    for (i, _) in help.match_indices('(') {
        let inner = &help[i + 1..];
        let Some(end) = inner.find(')') else { continue };
        let mut parts = inner[..end].split(" to ");
        if let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next())
            && let (Ok(a), Ok(b)) = (a.trim().parse::<i64>(), b.trim().parse::<i64>())
            && a < b
        {
            if found.is_some() {
                return None;
            }
            found = Some((a, b));
        }
    }
    found
}

/// A mod's info from its definition. Settings keep the order of its
/// defaults.
pub fn from_def(d: &ModDef) -> ModInfo {
    let defaults: Table = d.defaults.parse().unwrap_or_default();
    let groups = comment_groups(d.defaults);
    let mut settings: Vec<SettingInfo> = defaults
        .iter()
        .map(|(k, v)| {
            let (group, help) = groups
                .iter()
                .find(|(key, _, _)| key == k)
                .map_or((usize::MAX, String::new()), |(_, g, h)| (*g, h.clone()));
            let kind = kind_of(v);
            let alone = groups.iter().filter(|(_, g, _)| *g == group).count() == 1;
            SettingInfo {
                key: k.clone(),
                choices: if kind == SettingKind::Text {
                    parse_choices(&help, v)
                } else {
                    Vec::new()
                },
                range: if kind == SettingKind::Int && alone {
                    parse_range(&help)
                        .filter(|(a, b)| v.as_integer().is_some_and(|d| (*a..=*b).contains(&d)))
                } else {
                    None
                },
                kind,
                default: v.clone(),
                help,
                group,
            }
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

    /// Prints every setting's group, help, choices and range:
    /// `cargo test -p grim-manager dump_settings -- --nocapture --ignored`.
    #[test]
    #[ignore]
    fn dump_settings() {
        for m in builtin() {
            for s in &m.settings {
                println!(
                    "{}.{} [g{}] {:?} {:?}\n    {}",
                    m.id,
                    s.key,
                    s.group,
                    s.choices
                        .iter()
                        .map(|c| (&c.value, &c.hint))
                        .collect::<Vec<_>>(),
                    s.range,
                    s.help
                );
            }
        }
    }

    #[test]
    fn comments_become_help_choices_and_ranges() {
        let mods = builtin();
        let get = |m: &str, k: &str| find(&mods, m).unwrap().setting(k).unwrap().clone();
        let values = |s: &SettingInfo| {
            s.choices
                .iter()
                .map(|c| c.value.clone())
                .collect::<Vec<_>>()
        };

        let filter = get("fit-screen", "filter");
        assert_eq!(values(&filter), ["sharp", "nearest", "smooth", "xbr"]);
        assert_eq!(filter.choices[0].hint, "crisp, only pixel edges blended");
        assert!(filter.help.starts_with("Pixels when the scale"));
        assert_eq!(
            values(&get("fit-screen", "scale")),
            ["fit", "integer", "stretch", "off"]
        );
        assert_eq!(get("fit-screen", "window_zoom").range, Some((1, 4)));

        let ts = get("game-fixes", "time_stop");
        assert_eq!(values(&ts), ["rounds", "game"]);
        assert_eq!(ts.choices[1].hint, "as the game has it");
        let sp = get("fast-combat", "speed");
        assert_eq!(
            values(&sp),
            ["normal", "fast", "faster", "fastest", "instant"]
        );
        assert_eq!(
            sp.choices[0].hint,
            "the game's own pace, about 38 s a round"
        );
        assert_eq!(
            values(&get("fast-combat", "hold_key")),
            ["shift", "ctrl", ""]
                .iter()
                .filter(|v| !v.is_empty())
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
        );
        assert_eq!(get("fast-combat", "danger_hp_percent").range, Some((0, 90)));
        let pt = get("side-panels", "party_text");
        assert_eq!(values(&pt)[..3], ["game", "white", "black"]);

        // Key lists and panel lists stay free text.
        for (m, k) in [
            ("key-map", "forward"),
            ("key-map", "action_assay"),
            ("notebook", "key"),
            ("party-orders", "key"),
            ("side-panels", "left"),
            ("side-panels", "right"),
        ] {
            assert!(get(m, k).choices.is_empty(), "{m}.{k}");
        }

        // A comment covers the settings after it, up to the next comment.
        let fwd = get("key-map", "forward");
        let back = get("key-map", "back");
        assert_eq!(fwd.group, back.group);
        assert!(fwd.help.starts_with("The keys for each action"));
        assert_ne!(get("key-map", "activate").group, fwd.group);
        let (lo, hi) = (
            get("audio", "idle_gap_min_secs"),
            get("audio", "idle_gap_max_secs"),
        );
        assert_eq!(lo.group, hi.group);
        assert_eq!(lo.range, None);
        // Every setting of a player-facing mod has help text (SELFTEST is for developers).
        for m in mods
            .iter()
            .filter(|m| !m.id.eq_ignore_ascii_case("selftest"))
        {
            for s in &m.settings {
                assert!(!s.help.is_empty(), "{}.{} has no comment", m.id, s.key);
            }
        }
    }

    #[test]
    fn default_text_is_the_loaders() {
        let t: Table = default_settings_text().parse().unwrap();
        assert!(t.contains_key("selftest"));
    }
}
