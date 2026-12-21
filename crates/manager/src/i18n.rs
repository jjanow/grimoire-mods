//! Translatable text. Every message the player sees goes through
//! [`tr!`](crate::tr) with a key from the catalog below; `{}` marks are
//! filled in order. English is the only language so far: to add one, copy
//! `EN`, translate the right-hand sides (keeping every `{}`), and list it in
//! `LANGS`. Missing keys fall back to English.
//!
//! The language comes from `GRIM_MODS_LANG`, else `LC_ALL` / `LC_MESSAGES` /
//! `LANG` (`de_DE.UTF-8` → `de`). Bug reports (`grimoire-mods report`) stay in
//! English on purpose: they're read by the maintainers.

use std::fmt::Display;
use std::sync::OnceLock;

pub struct Lang {
    pub code: &'static str,
    pub strings: &'static [(&'static str, &'static str)],
}

pub static LANGS: &[Lang] = &[Lang {
    code: "en",
    strings: EN,
}];

fn lang_code() -> String {
    ["GRIM_MODS_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .map(|s| {
            s.split(['_', '.', '-'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        })
        .unwrap_or_default()
}

fn current() -> &'static Lang {
    static CUR: OnceLock<&'static Lang> = OnceLock::new();
    CUR.get_or_init(|| {
        let code = lang_code();
        LANGS.iter().find(|l| l.code == code).unwrap_or(&LANGS[0])
    })
}

fn lookup(lang: &Lang, key: &str) -> Option<&'static str> {
    lang.strings
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
}

/// The text for `key`, or the key itself if no language has it.
pub fn t(key: &'static str) -> &'static str {
    lookup(current(), key)
        .or_else(|| lookup(&LANGS[0], key))
        .unwrap_or(key)
}

/// Fills the `{}` marks of `key`'s text with `args`, in order.
pub fn fmt(key: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut parts = t(key).split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (i, part) in parts.enumerate() {
        match args.get(i) {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        out.push_str(part);
    }
    out
}

#[macro_export]
macro_rules! tr {
    ($key:expr) => {
        $crate::i18n::t($key).to_string()
    };
    ($key:expr, $($arg:expr),+ $(,)?) => {
        $crate::i18n::fmt($key, &[$(&$arg as &dyn ::std::fmt::Display),+])
    };
}

static EN: &[(&str, &str)] = &[
    // --- command line ---
    (
        "usage",
        "grimoire-mods {} - installs, configures and updates the Grimoire mod loader

Usage: grimoire-mods [command] [options]

Commands:
  gui [--game PATH]           open the manager window (what a double-click does)
  detect                      find Grimoire installs and show their game build
  install [--game PATH] [--dll PATH] [--force] [--set-launch-option] [--no-music]
                              install the mod loader (version.dll) into the game;
                              on Linux and macOS also the music instruments (see music)
  music [--game PATH]         Linux/Proton, Wine bottles: put Microsoft's General MIDI
                              instruments (gm.dls) into the game's Wine prefix,
                              so the music plays (downloads the DirectX 2006
                              redistributable once, 54 MB)
  play [--game PATH]          start the game the way its owner does: through Steam
                              for a Steam copy, Heroic or Lutris for theirs,
                              Grimoire.exe for a GOG copy on Windows
  status [--game PATH]        game build, install, launch option (or Wine DLL
                              override) and mods
  enable <mod>                turn a mod on
  disable <mod>               turn a mod off
  config <mod> [<key> [<value>]] [--reset]
                              list a mod's settings, show one, or change one
  uninstall [--yes] [--force] [--purge]
                              remove what install added (asks first)
  pages-back [SAVE...]        the character mod's inventory pages: move the items
                              kept on pages into the save's free slots (all saves
                              without names), as far as 100 slots allow
  report [--output FILE | --stdout]
                              write a text report to attach to a bug report
  update [--yes] [--check]    update grimoire-mods and the loader from GitHub
                              releases (asks first)
  export-text [--output DIR]  write the game's text into UTF-8 .po files for
                              translators (default: <game>/mods/translation/export;
                              read from your own copy, overwrites only that folder)
  check-text DIR              check a translation folder (.po files) against your
                              game: what it changes, what is left, broken [codes]
  default-config              print the default settings file
  gui                         open the app

Options:
  --game PATH          the game folder (the one with Grimoire.exe); default:
                       the first install found
  --dll PATH           install this version.dll; default: the one next to
                       grimoire-mods, else the latest release's
  --force              install over a version.dll grimoire-mods didn't install (it's
                       kept and put back on uninstall); uninstall files that
                       changed since install
  --set-launch-option  Linux/Proton: also set the Steam launch option, if Steam
                       isn't running and the game has no other launch options.
                       Game in a Wine bottle (CrossOver, Whisky, Wineskin, a
                       Windows Steam in Wine): set the bottle's DLL override
                       instead, if no Wine program is running
  --purge              uninstall: also remove the settings file
  --reset              config: go back to the mod's default for <key>
  -y, --yes            don't ask for confirmation
  --check              update: only show what's available
  -h, --help           this help
  -V, --version        the version

Started without a command, grimoire-mods opens the app (on Linux, only when there is a
screen to show it on; otherwise it shows this help). Files are never changed while the game runs.

On Linux / Steam Deck (Proton) the game needs this launch option in Steam
(Properties > Launch Options):
  {}
In a Wine bottle (macOS: CrossOver, Whisky, Wineskin) it needs a DLL override
instead: in the bottle's Wine configuration, Libraries tab, \"version\" set to
Native then Builtin (`install --set-launch-option` adds it for the game).
",
    ),
    ("err_opt_value", "{} needs a value"),
    ("err_opt_unknown", "unknown option {}"),
    ("err_opt_not_for", "{} doesn't apply to `{}`"),
    ("err_unknown_command", "grimoire-mods: unknown command `{}`"),
    ("err_usage_enable", "usage: grimoire-mods {} <mod>"),
    (
        "err_usage_config",
        "usage: grimoire-mods config <mod> [<key> [<value>]]",
    ),
    (
        "err_not_confirmed",
        "cancelled; nothing was changed (use --yes to skip the question)",
    ),
    (
        "note_several_installs",
        "Several Grimoire installs found; using {}. Pick another with --game.",
    ),
    ("label_source", "source"),
    ("label_build", "build"),
    ("label_game", "Game"),
    ("label_version", "game build"),
    ("label_launch", "Launch option"),
    ("label_last_run", "last run"),
    ("label_log", "log"),
    (
        "build_supported",
        "the supported build (Grimoire.exe 3.0.0.0-R, Steam)",
    ),
    (
        "build_other",
        "NOT the supported build (exe sha256 {}…): the loader loads no mods on it",
    ),
    ("build_unknown", "unknown ({})"),
    ("dll_missing", "not installed"),
    ("dll_ours", "installed (loader {})"),
    ("dll_modified", "installed, but version.dll changed since"),
    (
        "dll_foreign",
        "a version.dll is there that grimoire-mods didn't install",
    ),
    ("note_using_dll", "Using {}"),
    (
        "note_downloading_dll",
        "No version.dll next to grimoire-mods; downloading it from the latest release…",
    ),
    (
        "err_no_dll_no_release",
        "no version.dll next to grimoire-mods and no release to download it from; pass --dll PATH",
    ),
    (
        "note_backed_up",
        "The version.dll that was there is kept in {} and put back on uninstall.",
    ),
    ("done_installed", "Installed into {}."),
    ("done_updated", "Updated the loader in {}."),
    ("launch_already_set", "The Steam launch option is set."),
    (
        "launch_no_accounts",
        "No Steam account config found for this install.",
    ),
    (
        "launch_steam_running",
        "Steam is running, so its settings can't be changed now (Steam would overwrite them). Close Steam completely and try again, or paste the launch option yourself.",
    ),
    (
        "launch_set_done",
        "Launch option set for Steam account {} (backup: {}).",
    ),
    (
        "launch_set_failed",
        "Couldn't set the launch option for account {}: {}",
    ),
    (
        "launch_other",
        "Account {} has launch options that already set version ({}); change them by hand to load the mods.",
    ),
    (
        "launch_no_app",
        "Account {} has no Steam entry for Grimoire yet; start the game once from Steam, then try again.",
    ),
    (
        "launch_paste",
        "In Steam: Grimoire > Properties > Launch Options, paste:\n  {}",
    ),
    (
        "launch_hint_set",
        "(or close Steam and run `grimoire-mods install --set-launch-option`)",
    ),
    ("launch_state_set", "set"),
    ("label_override", "Wine DLL override"),
    ("override_state_set", "set (version: native, then built-in)"),
    (
        "override_state_missing",
        "not set: Wine uses its own version.dll and no mod loads",
    ),
    (
        "override_state_other",
        "not set (version is \"{}\" for the game)",
    ),
    (
        "override_state_unreadable",
        "can't read the bottle's registry ({})",
    ),
    (
        "override_help",
        "The game is in a Wine bottle ({}). Wine must load the game's version.dll: in the bottle's Wine configuration (winecfg), Libraries tab, add \"version\" and set it to Native then Builtin; or let grimoire-mods add it for the game alone.",
    ),
    (
        "override_by_hand",
        "Wine must load the game folder's version.dll first. In Heroic or Lutris: in the game's settings add the environment variable WINEDLLOVERRIDES with the value version=n,b. In a Wine wrapper (CrossOver, Whisky, Wineskin): open the bottle's Wine configuration (winecfg), Libraries tab, add \"version\" and set it to Native then Builtin. Without it no mod loads. (grimoire-mods found no Wine prefix for this game folder to set it itself.)",
    ),
    (
        "override_wine_running",
        "A Wine program is running (the bottle's Steam, the game or another one), so the bottle's registry can't be changed now (Wine would write over it when it quits). Quit them all, then try again, or set the override in the bottle's Wine configuration.",
    ),
    ("override_already_set", "The Wine DLL override is set."),
    (
        "override_set_done",
        "Wine DLL override set for the game in the bottle (registry backed up to {}).",
    ),
    (
        "override_set_failed",
        "Couldn't set the Wine DLL override: {}",
    ),
    (
        "override_hint_set",
        "(or quit every Wine program and run `grimoire-mods install --set-launch-option`)",
    ),
    (
        "override_after_uninstall",
        "The Wine DLL override can stay in the bottle (it does nothing without the loader), or remove it in the bottle's Wine configuration.",
    ),
    ("gui_set_override", "Set it in the bottle for me"),
    (
        "gui_override_set_done",
        "DLL override set (the bottle's registry was backed up first).",
    ),
    ("launch_state_empty", "not set"),
    ("launch_state_other", "not set (other options: {})"),
    (
        "launch_state_other_merge",
        "not set (other options: {}; setting it keeps them)",
    ),
    ("launch_state_noapp", "no Steam entry for the game yet"),
    ("launch_state_unreadable", "can't read Steam's config ({})"),
    ("launch_unknown", "can't check (Steam install not found)"),
    (
        "launch_after_uninstall",
        "The launch option can stay in Steam (it does nothing without the loader), or remove it under Properties > Launch Options.",
    ),
    ("label_mods", "Mods"),
    ("no_mods", "No mods are built into this version yet."),
    ("on", "on"),
    ("off", "off"),
    (
        "note_game_running",
        "Grimoire is running: nothing can be changed until it's closed.",
    ),
    (
        "note_log_other_build",
        "The log is from a different game build (the game was updated since).",
    ),
    (
        "err_no_mods_built_in",
        "no mods are built into this version yet",
    ),
    ("err_unknown_mod", "unknown mod `{}` (mods: {})"),
    (
        "err_unknown_setting",
        "`{}` isn't a setting of {} (settings: {})",
    ),
    ("no_settings", "  (no settings)"),
    ("default", "default"),
    (
        "done_enabled",
        "{} is on; it takes effect the next time the game starts.",
    ),
    (
        "done_disabled",
        "{} is off; it takes effect the next time the game starts.",
    ),
    ("done_set", "{}: {} = {}"),
    ("done_reset", "{}: {} is back to its default"),
    ("confirm_uninstall", "Remove grimoire-mods from {}?"),
    ("removed", "removed {}"),
    (
        "kept_modified",
        "kept {} (changed since install; --force removes it)",
    ),
    (
        "restored_backup",
        "Put back the version.dll that was there before.",
    ),
    (
        "kept_config",
        "Your settings (mods/grimoire-mods.toml) are kept for a reinstall.",
    ),
    ("done_uninstalled", "grimoire-mods is uninstalled."),
    (
        "warn_pages",
        "{} items on the character mod's inventory pages in {} saves stay in those saves, unseen by the game without the mod (reinstalling brings them back). To have them in the game's own 100 slots, run `grimoire-mods pages-back` first.",
    ),
    (
        "gui_pages_warn",
        "{} items on the character mod's inventory pages in {} saves stay in those saves, unseen by the game without the mod; reinstalling brings them back.",
    ),
    (
        "gui_pages_back",
        "Move page items into the saves' free slots",
    ),
    (
        "gui_pages_done",
        "Page items moved into free slots: {}; left on the pages (no room): {}.",
    ),
    ("pages_none", "No save holds items on inventory pages."),
    (
        "pages_not_save",
        "{}: not a save of this game build, left alone.",
    ),
    ("pages_empty", "{}: no items on pages."),
    (
        "pages_moved",
        "{}: {} moved into free slots, {} left on the pages (no room).",
    ),
    (
        "done_text_export",
        "{} strings in {} files written to {} (see README.txt there).",
    ),
    (
        "done_report",
        "Report written to {}. Attach it to your issue on GitHub.",
    ),
    ("update_checking", "Checking for updates…"),
    (
        "update_none_published",
        "No release has been published yet.",
    ),
    ("update_latest", "Latest release: {} ({})"),
    ("update_offer_self", "grimoire-mods {} → {}"),
    ("update_offer_runtime", "loader and mods {} → {}"),
    ("update_up_to_date", "Everything is up to date."),
    ("confirm_update", "Install these updates?"),
    ("done_runtime_updated", "Loader and mods updated to {}."),
    (
        "note_music_downloading",
        "Downloading Microsoft's DirectX redistributable (April 2006, 54 MB) for its music instruments...",
    ),
    (
        "music_installed",
        "Music instruments (gm.dls) put into the game's Wine prefix: the music plays now.",
    ),
    (
        "music_no_prefix",
        "No Wine prefix for the game yet (Proton makes it the first time the game runs): start the game once, then run `grimoire-mods music` for the music.",
    ),
    ("music_failed", "Music instruments not installed: {}"),
    (
        "err_music_extract",
        "can't unpack the music instruments: {}",
    ),
    ("label_music", "Music instruments (Wine)"),
    ("music_state_present", "installed (gm.dls)"),
    (
        "music_state_missing",
        "missing: the music is silent; run `grimoire-mods music`",
    ),
    (
        "music_state_noprefix",
        "no Wine prefix found (under Proton: start the game once)",
    ),
    ("btn_music", "Install music instruments"),
    (
        "done_self_updated",
        "grimoire-mods updated to {}; start it again to use the new version.",
    ),
    // --- errors from the library parts ---
    ("err_read", "can't read {}: {}"),
    ("err_write", "can't write {}: {}"),
    (
        "err_text_dir_foreign",
        "{} holds other files and isn't an earlier text export; pick an empty or new folder",
    ),
    (
        "err_text_translated",
        "{} holds translations; a new export would overwrite them. Move your files out of the export folder (or export to a new one with --output) and try again",
    ),
    (
        "err_text_build",
        "the game build isn't the supported one (exe {}…); the text export reads only that build",
    ),
    ("err_remove", "can't remove {}: {}"),
    ("err_config_parse", "{} isn't valid TOML: {}"),
    ("err_config_shape", "`{}` in config.toml isn't a table"),
    (
        "err_bad_value",
        "`{}` isn't a valid value for {} (expected {})",
    ),
    ("kind_int", "whole number"),
    ("kind_float", "number"),
    ("kind_text", "text"),
    ("err_manifest_parse", "{} is damaged: {}"),
    (
        "manifest_header",
        "# Written by grimoire-mods: what it installed into this game folder, so that\n# `grimoire-mods uninstall` removes exactly these files. Don't edit.",
    ),
    (
        "err_not_game_dir",
        "{} isn't a Grimoire folder (no Grimoire.exe in it)",
    ),
    ("err_not_dll", "that file isn't a 64-bit Windows DLL"),
    (
        "err_foreign_dll",
        "the game folder has a version.dll that grimoire-mods didn't install or that changed since (another mod, or a copy made by hand). To replace it, tick \"Replace the version.dll that's there\" on Setup (or pass --force); a DLL from elsewhere is kept and put back on uninstall.",
    ),
    ("err_not_installed", "grimoire-mods isn't installed there"),
    (
        "err_no_record",
        "there's a version.dll but no mods/install.toml, so grimoire-mods can't tell whether it's its own; use --force to remove it anyway",
    ),
    (
        "err_dll_changed",
        "version.dll changed since grimoire-mods installed it (another mod or a manual copy?); use --force to remove it anyway",
    ),
    (
        "err_no_install",
        "no Grimoire install found; pass the game folder with --game PATH",
    ),
    (
        "err_game_running",
        "Grimoire is running. Quit the game first: files can't be changed while it runs.",
    ),
    ("err_play_running", "Grimoire is already running."),
    ("err_play_spawn", "couldn't start {}: {}"),
    ("err_play_failed", "{} couldn't start the game ({})"),
    (
        "play_how_steam",
        "Starts Grimoire through Steam, with your launch options.",
    ),
    ("play_how_exe", "Starts Grimoire.exe in the game folder."),
    ("play_how_heroic", "Starts Grimoire through Heroic."),
    ("play_how_lutris", "Starts Grimoire through Lutris."),
    (
        "play_unsupported",
        "This copy can't be started from here: start Grimoire from the launcher or bottle it runs in.",
    ),
    ("play_starting", "Starting Grimoire…"),
    (
        "play_slow",
        "Grimoire hasn't shown up yet. If nothing happens, look in Steam or the launcher for a message.",
    ),
    (
        "play_warn_build",
        "This game build isn't the supported one, so the game starts without the mods.",
    ),
    (
        "play_warn_loader",
        "The mod loader isn't installed in this game folder, so the game starts without the mods (see Setup).",
    ),
    (
        "play_warn_launch",
        "Steam's launch option for the mods isn't set, so the game starts without the mods (see Setup).",
    ),
    (
        "play_warn_override",
        "The bottle's DLL override for the mods isn't set, so the game starts without the mods (see Setup).",
    ),
    ("err_vdf", "can't read Steam's config: {}"),
    (
        "err_launch_no_app",
        "Steam has no entry for Grimoire in this account yet",
    ),
    (
        "err_override_other",
        "the bottle already sets version to \"{}\" for the game; change it in its Wine configuration",
    ),
    (
        "err_launch_other",
        "the game's launch options already set version another way; change them by hand",
    ),
    ("err_update_reach", "couldn't reach GitHub: {}"),
    ("err_update_status", "GitHub answered with status {}"),
    ("err_update_reply", "unexpected reply from GitHub"),
    (
        "err_update_reply_detail",
        "unexpected reply from GitHub: {}",
    ),
    (
        "err_update_sum_mismatch",
        "the checksums published for {} disagree; not using it",
    ),
    (
        "err_update_no_sum",
        "{} has no SHA-256 checksum in the release, so it can't be verified",
    ),
    ("err_update_no_asset", "release {} has no {}"),
    (
        "err_update_corrupt",
        "the download is corrupt (expected SHA-256 {}, got {}); nothing was changed",
    ),
    ("err_update_no_dll", "{} has no version.dll in it"),
    (
        "err_update_platform",
        "automatic updates of grimoire-mods aren't available for this system; download it from the Releases page",
    ),
    ("err_update_self", "can't find the running program: {}"),
    ("err_update_unpack", "couldn't unpack the update: {}"),
    (
        "err_update_restart",
        "updated, but couldn't restart: {}; start grimoire-mods again",
    ),
    ("err_download", "download failed: {}"),
    // --- app ---
    ("app_title", "grimoire-mods"),
    ("gui_theme_dark", "Dark"),
    ("gui_theme_light", "Light"),
    ("gui_theme_system", "Match system"),
    ("gui_check_updates", "Check for updates"),
    ("gui_play", "Play"),
    ("gui_update_available", "Update {} available: {}."),
    ("gui_update_part_self", "this app"),
    ("gui_update_part_runtime", "loader and mods"),
    ("gui_release_notes", "What's new"),
    ("gui_update_now", "Update now"),
    ("gui_later", "Later"),
    ("gui_updating", "Updating…"),
    ("gui_restart", "Restart the app"),
    ("gui_ok", "OK"),
    (
        "gui_game_running",
        "Grimoire is running. Quit the game to install, uninstall or change settings.",
    ),
    ("gui_no_game", "No game folder"),
    ("gui_browse", "Browse…"),
    ("gui_pick_game", "Grimoire game folder"),
    ("gui_rescan", "Search again"),
    ("gui_open_folder", "Open folder"),
    (
        "gui_dll_bundled",
        "Installs the version.dll next to this app.",
    ),
    (
        "gui_dll_download",
        "Downloads version.dll from the latest release.",
    ),
    ("gui_dll_file", "Installs {}"),
    ("gui_install", "Install"),
    ("gui_reinstall", "Reinstall"),
    ("gui_uninstall", "Uninstall"),
    (
        "gui_uninstall_disabled",
        "Not installed, or the game is running",
    ),
    (
        "gui_force",
        "Replace the version.dll that's there (it's kept and put back on uninstall)",
    ),
    ("gui_choose_dll", "Other version.dll…"),
    (
        "gui_launch_help",
        "Proton needs this in Steam: Grimoire > Properties > Launch Options.",
    ),
    ("gui_copy", "Copy"),
    (
        "gui_copied",
        "Copied. Paste it into Steam: Grimoire > Properties > Launch Options.",
    ),
    ("gui_account", "Steam account"),
    ("gui_set_launch", "Set it in Steam for me"),
    (
        "gui_launch_set_done",
        "Launch option set (Steam's config was backed up first).",
    ),
    ("gui_help_title", "Problems?"),
    (
        "gui_report_help",
        "After a crash or a problem, save a report or copy it and send it along with your bug report: it holds \
         your mods and their settings, the game's own settings, your system and the logs of the last three runs \
         (crashes included). Your home folder name is left out.",
    ),
    ("gui_save_report", "Save bug report…"),
    ("gui_copy_report", "Copy bug report"),
    (
        "done_copy_report",
        "Report copied ({} lines). Paste it into your bug report, or into a file if it is too long for a chat.",
    ),
    ("gui_text_title", "Translate"),
    (
        "gui_text_help",
        "Write the game's text into UTF-8 .po files for translating (mods/translation/export in the game folder).",
    ),
    ("gui_text_export", "Export game text"),
    ("gui_report_title", "Save the bug report"),
    ("gui_welcome", "Grimoire not found"),
    (
        "gui_welcome_help",
        "Pick the game folder (the one with Grimoire.exe) with Browse… below.",
    ),
    ("gui_locked", "Settings are locked while the game runs."),
    ("gui_reset", "Reset to default"),
    ("gui_reset_to", "Back to the default: {}"),
    ("gui_reset_all", "Reset all to defaults"),
    ("gui_theme", "Colour theme"),
    ("gui_page_setup", "Setup"),
    ("gui_mods_count", "{} of {} on"),
    ("gui_search", "Search mods and settings"),
    ("gui_clear_search", "Clear the search"),
    ("gui_turn_on", "Turn on"),
    ("gui_turn_off", "Turn off"),
    ("gui_no_match", "No mod or setting matches the search."),
    (
        "gui_setup_ok",
        "Everything is in place: the mods load the next time the game starts.",
    ),
    ("gui_setup_attention", "Something below needs a look."),
    ("gui_none_found", "No install found; use Browse…"),
    ("gui_loader_title", "Mod loader"),
    (
        "gui_config_error",
        "The settings file can't be read, so mods can't be switched or set here. Fix it, or delete mods/grimoire-mods.toml to start again from the defaults.\n\n{}",
    ),
    (
        "gui_choose_dll_help",
        "Install a version.dll from a file instead (a test build, say).",
    ),
    ("gui_on", "On"),
    ("gui_off", "Off"),
    (
        "gui_last_run_help",
        "What the mod wrote to mods/loader.log the last time the game ran.",
    ),
    (
        "gui_mod_off_note",
        "This mod is off. Its settings are kept and apply once it is on.",
    ),
    ("gui_no_settings", "This mod has no settings."),
    (
        "gui_filtered",
        "{} of {} settings match \u{201c}{}\u{201d}.",
    ),
    (
        "gui_clash",
        "{} and {} are both on, which can't be: the game ignores {}. Turn one of them off.",
    ),
    ("done_turned_off", "{} turned off: it can't be on with {}."),
    (
        "gui_settings_apply",
        "Changes are saved at once and apply the next time the game starts.",
    ),
    ("gui_more", "More"),
    ("gui_less", "Less"),
    ("gui_key_tip", "{} in mods/grimoire-mods.toml"),
    ("gui_changed", "changed"),
    (
        "gui_changed_tip",
        "Set in mods/grimoire-mods.toml; the mod's default is not used",
    ),
    ("gui_empty", "empty"),
    (
        "err_check_text_dir",
        "check-text: name the translation folder (check-text DIR)",
    ),
    ("gui_lang_english", "English (the game's own text)"),
    (
        "gui_lang_hint",
        "Folders in mods\\translation holding a translation's .po files. Make one from a text export (Export game text, or the export-text command), translate it, and put it there in a folder named for the language.",
    ),
    ("gui_panel_add", "Add a panel…"),
    ("gui_panel_remove", "Take this panel out of the bar"),
    ("gui_panel_up", "Move up"),
    ("gui_panel_up_btn", "up"),
    ("gui_panel_remove_btn", "remove"),
    ("gui_panel_down_btn", "down"),
    ("gui_panel_down", "Move down"),
    ("gui_panel_none", "No panels: this bar stays black"),
    ("gui_range", "{} to {}"),
    ("gui_default_tag", "default"),
    ("gui_uninstall_title", "Uninstall grimoire-mods?"),
    (
        "gui_uninstall_keeps",
        "Your saves are not touched, and your settings file is kept for a reinstall.",
    ),
    ("gui_purge", "Also remove my settings and logs"),
    ("gui_cancel", "Cancel"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders() {
        assert_eq!(fmt("done_set", &[&"m", &"k", &3]), "m: k = 3");
        assert_eq!(t("no such key"), "no such key");
        assert_eq!(crate::tr!("on"), "on");
    }

    #[test]
    fn keys_are_unique_and_placeholders_match_english() {
        for lang in LANGS {
            for (i, (k, v)) in lang.strings.iter().enumerate() {
                assert!(
                    !lang.strings[..i].iter().any(|(k2, _)| k2 == k),
                    "duplicate key {k}"
                );
                if let Some(en) = lookup(&LANGS[0], k) {
                    assert_eq!(
                        v.matches("{}").count(),
                        en.matches("{}").count(),
                        "{} {k}",
                        lang.code
                    );
                }
            }
        }
    }

    /// Every `tr!("key", …)` in the sources has an English text, with as many
    /// `{}` as arguments.
    #[test]
    fn every_used_key_exists() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut checked = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.file_name() == "i18n.rs" {
                continue;
            }
            let src = std::fs::read_to_string(e.path()).unwrap();
            for (pos, _) in src.match_indices("tr!(") {
                let rest = src[pos + 4..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let key = &rest[..rest.find('"').unwrap()];
                let en = lookup(&LANGS[0], key).unwrap_or_else(|| panic!("missing key {key}"));
                // Count arguments up to the matching parenthesis.
                let after = &rest[key.len() + 1..];
                let mut depth = 1;
                let mut args = 0;
                let mut in_str = false;
                let mut prev = ' ';
                for c in after.chars() {
                    if in_str {
                        if c == '"' && prev != '\\' {
                            in_str = false;
                        }
                    } else {
                        match c {
                            '"' => in_str = true,
                            '(' | '[' | '{' => depth += 1,
                            ')' | ']' | '}' => depth -= 1,
                            ',' if depth == 1 => args += 1,
                            _ => {}
                        }
                    }
                    if depth == 0 {
                        break;
                    }
                    prev = c;
                }
                assert_eq!(en.matches("{}").count(), args, "placeholders of {key}");
                checked += 1;
            }
        }
        assert!(checked > 100);
    }
}
