//! The desktop app (egui). A sidebar lists Setup (pick the game, install or
//! uninstall, the Linux launch option, bug reports) and every mod with its
//! on/off switch; each mod has a page with its settings, explained by the
//! comments in the mod's defaults.
//!
//! Opening the app only reads. Files change only from a button press or a
//! setting changed, and never while the game runs.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, ThemePreference,
    UiBuilder, Vec2,
};

use crate::bottle::{self, OverrideState, WineSetup};
use crate::config::{self, ConfigFile};
use crate::install::{self, DllState, InstallOpts, UninstallOpts};
use crate::launch::{self, LaunchState};
use crate::mods::{SettingInfo, SettingKind};
use crate::music;
use crate::paths::{self, GameInstall};
use crate::play::{self, Route};
use crate::status::{self, Build, ModStatus, Status};
use crate::update::{self, Release};
use crate::{process, report, tr};

const ACCENT: Color32 = Color32::from_rgb(0xE2, 0x8A, 0x3B); // ember
const ACCENT_DARK: Color32 = Color32::from_rgb(0xB8, 0x62, 0x1B);
const OK_GREEN: Color32 = Color32::from_rgb(0x43, 0xA0, 0x47);
const BAD_RED: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
const WARN_AMBER: Color32 = Color32::from_rgb(0xC8, 0x8E, 0x22);

/// Width of the settings' control column.
const CONTROL_W: f32 = 250.0;
/// Help texts longer than this show their start and a "More" link.
const HELP_CLAMP: usize = 240;
/// The pages' content is no wider than this.
const PAGE_MAX_W: f32 = 820.0;

pub fn run(game: Option<PathBuf>) -> ExitCode {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tr!("app_title"))
            .with_app_id("grimoire-mods")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };
    let res = eframe::run_native(
        "grimoire-mods",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, game)))),
    );
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("grimoire-mods: {e}");
            ExitCode::FAILURE
        }
    }
}

// --- small persistent preferences (theme, game, page) -------------------

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("grimoire-mods").join("settings.txt"))
}

fn load_setting(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(settings_path()?).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")).map(str::to_string))
}

fn store_setting(key: &str, value: &str) {
    let Some(p) = settings_path() else { return };
    let mut lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with(&format!("{key}=")))
        .map(String::from)
        .collect();
    lines.push(format!("{key}={value}"));
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(p, lines.join("\n") + "\n");
}

fn open_in_file_manager(p: &std::path::Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(not(windows))]
    let cmd = "xdg-open";
    let _ = crate::play::background(std::process::Command::new(cmd).arg(p)).spawn();
}

// --- look -----------------------------------------------------------------

fn setup_style(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles = [
                (TextStyle::Small, FontId::proportional(12.5)),
                (TextStyle::Body, FontId::proportional(14.5)),
                (TextStyle::Button, FontId::proportional(14.5)),
                (TextStyle::Monospace, FontId::monospace(13.5)),
                (TextStyle::Heading, FontId::proportional(22.0)),
            ]
            .into();
            style.spacing.item_spacing = Vec2::new(8.0, 6.0);
            style.spacing.button_padding = Vec2::new(12.0, 5.0);
            style.spacing.interact_size.y = 28.0;
            style.spacing.combo_height = 320.0;
            let v = &mut style.visuals;
            let r = CornerRadius::same(6);
            v.widgets.noninteractive.corner_radius = r;
            v.widgets.inactive.corner_radius = r;
            v.widgets.hovered.corner_radius = r;
            v.widgets.active.corner_radius = r;
            v.widgets.open.corner_radius = r;
            v.window_corner_radius = CornerRadius::same(10);
            v.menu_corner_radius = CornerRadius::same(8);
            let dark = theme == egui::Theme::Dark;
            v.selection.bg_fill = if dark { ACCENT_DARK } else { ACCENT };
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.hyperlink_color = ACCENT;
            v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
            if dark {
                v.panel_fill = Color32::from_rgb(0x17, 0x18, 0x1C);
                v.window_fill = Color32::from_rgb(0x22, 0x24, 0x2A);
                v.extreme_bg_color = Color32::from_rgb(0x12, 0x13, 0x16);
                v.faint_bg_color = Color32::from_rgb(0x22, 0x24, 0x2A);
                v.widgets.inactive.bg_fill = Color32::from_rgb(0x2C, 0x2F, 0x36);
                v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x2C, 0x2F, 0x36);
                v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x36, 0x3A, 0x42);
            } else {
                v.panel_fill = Color32::from_rgb(0xF4, 0xF2, 0xEF);
                v.window_fill = Color32::from_rgb(0xFB, 0xFA, 0xF8);
                v.faint_bg_color = Color32::from_rgb(0xEC, 0xE9, 0xE4);
                v.extreme_bg_color = Color32::from_rgb(0xFF, 0xFF, 0xFF);
                v.widgets.inactive.bg_fill = Color32::from_rgb(0xE6, 0xE2, 0xDC);
                v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xE6, 0xE2, 0xDC);
                v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xDC, 0xD7, 0xD0);
            }
        });
    }
}

fn card_fill(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0x1F, 0x21, 0x26)
    } else {
        Color32::WHITE
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(card_fill(ui))
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

/// A tinted box for a note (warning, error, info).
fn note(ui: &mut egui::Ui, color: Color32, text: impl Into<String>) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.14))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(color));
        });
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).strong().size(16.0));
    ui.add_space(4.0);
}

fn status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
}

/// An on/off switch of the given height.
fn toggle_sized(ui: &mut egui::Ui, on: &mut bool, height: f32) -> egui::Response {
    let size = Vec2::new(height * 1.8, height);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(resp.id, *on);
        let vis = ui.style().interact_selectable(&resp, *on);
        let off_fill = if ui.visuals().dark_mode {
            Color32::from_rgb(0x3A, 0x3D, 0x45)
        } else {
            Color32::from_rgb(0xC9, 0xC4, 0xBC)
        };
        let fill = if *on { ACCENT } else { off_fill };
        let fill = if ui.is_enabled() {
            fill
        } else {
            fill.gamma_multiply(0.5)
        };
        let radius = rect.height() / 2.0;
        ui.painter()
            .rect(rect, radius, fill, Stroke::NONE, egui::StrokeKind::Inside);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle(
            egui::pos2(x, rect.center().y),
            0.78 * radius,
            Color32::WHITE,
            Stroke::new(if resp.hovered() { 1.5 } else { 0.0 }, vis.fg_stroke.color),
        );
    }
    resp
}

fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    toggle_sized(ui, on, 22.0)
}

/// "fit-screen" → "Fit screen", "window_zoom" → "Window zoom".
fn pretty(id: &str) -> String {
    let words = id.replace(['-', '_'], " ");
    let lower = if id.chars().all(|c| !c.is_ascii_lowercase()) {
        words.to_lowercase()
    } else {
        words
    };
    let lower = lower
        .split(' ')
        .map(|w| match w {
            "cpu" | "fps" | "npc" | "npcs" | "hp" | "iq" | "dll" => w.to_uppercase(),
            _ => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut c = lower.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The start of a long text, cut at a word, with an ellipsis.
fn clamp_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut cut = max;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let cut = text[..cut].rfind(' ').unwrap_or(cut);
    format!("{}…", text[..cut].trim_end_matches([',', ';', ':', '.']))
}

// --- update state shared with the background thread --------------------

#[derive(Clone)]
struct UpdatePlan {
    rel: Release,
    self_newer: bool,
    runtime_newer: bool,
}

#[derive(Clone)]
enum UpdateState {
    Idle,
    Checking {
        manual: bool,
    },
    NoRelease {
        manual: bool,
    },
    UpToDate {
        manual: bool,
    },
    Available(UpdatePlan),
    Working,
    /// Done; with the path to restart if the manager itself was updated.
    Done(String, Option<PathBuf>),
    Failed(String),
}

struct Msg {
    text: String,
    error: bool,
    at: Instant,
}

#[derive(Clone, PartialEq)]
enum Page {
    Setup,
    Mod(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Health {
    Ok,
    Warn,
    Bad,
}

impl Health {
    fn color(self) -> Color32 {
        match self {
            Health::Ok => OK_GREEN,
            Health::Warn => WARN_AMBER,
            Health::Bad => BAD_RED,
        }
    }
}

/// What a setting's widget asks for.
enum SettingChange {
    Set(toml_edit::Value),
    Reset,
    Invalid(String),
}

pub struct App {
    installs: Vec<GameInstall>,
    game: Option<GameInstall>,
    status: Option<Status>,
    dll_override: Option<PathBuf>,
    theme: ThemePreference,
    msg: Option<Msg>,
    game_running: bool,
    steam_running: bool,
    last_proc_check: Instant,
    confirm_uninstall: bool,
    purge: bool,
    /// Replace a version.dll grimoire-mods didn't install.
    force: bool,
    update: Arc<Mutex<UpdateState>>,
    update_dismissed: bool,
    page: Page,
    search: String,
    /// Text being typed into text settings, by (mod id, key).
    edits: HashMap<(String, String), String>,
    /// Numbers being dragged or typed, saved when the drag or typing ends.
    num_edits: HashMap<(String, String), f64>,
    /// Long help texts shown whole, by (mod id, group).
    expanded: HashSet<(String, usize)>,
    /// How Play starts the chosen copy (worked out when the copy is chosen).
    play_route: Route,
    /// A start in progress: when, how long to wait for the game, the launcher's failure.
    starting: Option<(Instant, Duration, std::sync::mpsc::Receiver<String>)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, game: Option<PathBuf>) -> App {
        setup_style(&cc.egui_ctx);
        let theme = match load_setting("theme").as_deref() {
            Some("dark") => ThemePreference::Dark,
            Some("light") => ThemePreference::Light,
            _ => ThemePreference::System,
        };
        cc.egui_ctx.set_theme(theme);
        let installs = paths::find_installs();
        let game = match game {
            Some(p) if paths::is_game_dir(&p) => Some(paths::describe(&p)),
            _ => load_setting("game")
                .map(PathBuf::from)
                .filter(|p| paths::is_game_dir(p))
                .map(|p| paths::describe(&p))
                .or_else(|| installs.first().cloned()),
        };
        let page = match load_setting("page") {
            Some(id) if !id.is_empty() => Page::Mod(id),
            _ => Page::Setup,
        };
        let mut app = App {
            installs,
            game,
            status: None,
            dll_override: None,
            theme,
            msg: None,
            game_running: false,
            steam_running: false,
            last_proc_check: Instant::now() - Duration::from_secs(60),
            confirm_uninstall: false,
            purge: false,
            force: false,
            update: Arc::new(Mutex::new(UpdateState::Idle)),
            update_dismissed: false,
            page,
            search: String::new(),
            edits: HashMap::new(),
            num_edits: HashMap::new(),
            expanded: HashSet::new(),
            play_route: Route::Unsupported,
            starting: None,
        };
        app.refresh();
        // Something that keeps the mods from loading comes first.
        if app.health() == Health::Bad {
            app.page = Page::Setup;
        }
        app.start_update_check(&cc.egui_ctx, false);
        app
    }

    fn refresh(&mut self) {
        self.status = self.game.as_ref().map(status::gather);
        self.play_route = self.game.as_ref().map_or(Route::Unsupported, play::route);
        if let (Page::Mod(id), Some(st)) = (&self.page, &self.status)
            && !st.mods.iter().any(|m| &m.info.id == id)
        {
            self.page = Page::Setup;
        }
    }

    fn set_page(&mut self, page: Page) {
        store_setting(
            "page",
            match &page {
                Page::Setup => "",
                Page::Mod(id) => id,
            },
        );
        self.page = page;
    }

    fn set_msg(&mut self, text: impl Into<String>, error: bool) {
        self.msg = Some(Msg {
            text: text.into(),
            error,
            at: Instant::now(),
        });
    }

    fn check_processes(&mut self) {
        if self.last_proc_check.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_proc_check = Instant::now();
        let procs = process::processes();
        self.game_running = procs.iter().any(process::is_game);
        self.steam_running = procs.iter().any(process::is_steam);
        if self.game_running {
            self.starting = None;
        }
    }

    /// The Play button: starts the game through its owner ([`play`]), says when it will come
    /// without the mods, and stays off until the game shows up or the launcher gives up.
    fn do_play(&mut self) {
        let Some(g) = &self.game else { return };
        if process::game_running() {
            self.set_msg(tr!("err_play_running"), true);
            return;
        }
        let dir = g.dir.clone();
        self.refresh();
        let warning = self.status.as_ref().and_then(play::mods_warning);
        match play::start(&self.play_route, &dir) {
            Ok(started) => {
                self.starting = Some((Instant::now(), self.play_route.patience(), started.failed));
                match warning {
                    Some(w) => self.set_msg(format!("{} {w}", tr!("play_starting")), true),
                    None => self.set_msg(tr!("play_starting"), false),
                }
            }
            Err(e) => self.set_msg(e, true),
        }
    }

    /// Ends the start in progress when the launcher failed or the wait is over.
    fn check_starting(&mut self) {
        let Some((at, patience, rx)) = &self.starting else {
            return;
        };
        if let Ok(e) = rx.try_recv() {
            self.starting = None;
            self.set_msg(e, true);
        } else if at.elapsed() > *patience {
            self.starting = None;
            // A warning about the mods stays: it says why they would be missing.
            if !self.msg.as_ref().is_some_and(|m| m.error) {
                self.set_msg(tr!("play_slow"), false);
            }
        }
    }

    fn select_game(&mut self, g: GameInstall) {
        store_setting("game", &g.dir.to_string_lossy());
        self.game = Some(g);
        self.edits.clear();
        self.num_edits.clear();
        self.refresh();
    }

    /// How the setup looks: red when no mod can load, amber when something
    /// is worth a look.
    fn health(&self) -> Health {
        let Some(st) = &self.status else {
            return Health::Bad;
        };
        if st.config.is_err() {
            return Health::Bad;
        }
        match (&st.build, &st.dll) {
            (Ok(Build::Other(_)), _) | (_, DllState::Missing | DllState::Foreign) => {
                return Health::Bad;
            }
            (Err(_), _) | (_, DllState::Modified) => return Health::Warn,
            _ => {}
        }
        let launch_bad = st
            .launch
            .iter()
            // An account that never had the game needs nothing.
            .any(|a| !matches!(a.state, LaunchState::Set | LaunchState::NoApp));
        let override_bad = st
            .wine_override
            .as_ref()
            .is_some_and(|o| *o != OverrideState::Set);
        let music_bad = launch::needed()
            && self
                .game
                .as_ref()
                .is_some_and(|g| music::state(&g.dir) == music::State::Missing);
        if launch_bad || override_bad || music_bad {
            Health::Warn
        } else {
            Health::Ok
        }
    }

    // --- updates ---

    fn update_state(&self) -> UpdateState {
        self.update
            .lock()
            .map(|s| s.clone())
            .unwrap_or(UpdateState::Idle)
    }

    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        if matches!(
            self.update_state(),
            UpdateState::Checking { .. } | UpdateState::Working
        ) {
            return;
        }
        *self.update.lock().unwrap() = UpdateState::Checking { manual };
        self.update_dismissed = false;
        let shared = self.update.clone();
        let ctx = ctx.clone();
        let game = self.game.clone();
        std::thread::spawn(move || {
            let st = match plan_update(game.as_ref()) {
                Ok(None) => UpdateState::NoRelease { manual },
                Ok(Some(p)) if !p.self_newer && !p.runtime_newer => {
                    UpdateState::UpToDate { manual }
                }
                Ok(Some(p)) => UpdateState::Available(p),
                // A failed automatic check stays quiet.
                Err(e) if manual => UpdateState::Failed(e),
                Err(_) => UpdateState::Idle,
            };
            *shared.lock().unwrap() = st;
            ctx.request_repaint();
        });
    }

    fn start_update_install(&mut self, ctx: &egui::Context, plan: UpdatePlan) {
        *self.update.lock().unwrap() = UpdateState::Working;
        let shared = self.update.clone();
        let ctx = ctx.clone();
        let game = self.game.clone();
        std::thread::spawn(move || {
            let st = match apply_update(game.as_ref(), &plan) {
                Ok((msg, restart)) => UpdateState::Done(msg, restart),
                Err(e) => UpdateState::Failed(e),
            };
            *shared.lock().unwrap() = st;
            ctx.request_repaint();
        });
    }

    // --- actions ---

    fn do_install(&mut self) {
        let Some(g) = self.game.clone() else { return };
        if process::game_running() {
            self.set_msg(tr!("err_game_running"), true);
            return;
        }
        let src = match &self.dll_override {
            Some(p) => std::fs::read(p)
                .map(|b| {
                    let v = install::dll_version(&b).unwrap_or_else(|| "unknown".into());
                    (b, v)
                })
                .map_err(|e| tr!("err_read", p.display(), e)),
            None => match install::bundled_dll() {
                Some(p) => std::fs::read(&p)
                    .map(|b| {
                        let v = install::dll_version(&b).unwrap_or_else(update::current_version);
                        (b, v)
                    })
                    .map_err(|e| tr!("err_read", p.display(), e)),
                None => update::latest().and_then(|r| {
                    let rel = r.ok_or_else(|| tr!("err_no_dll_no_release"))?;
                    Ok((update::fetch_runtime(&rel)?, rel.version))
                }),
            },
        };
        let res = src.and_then(|(dll, version)| {
            install::install(
                &g.dir,
                &InstallOpts {
                    dll: &dll,
                    runtime_version: version,
                    force: self.force,
                },
            )
        });
        match res {
            Ok(o) => {
                let mut text = if o.updated {
                    tr!("done_updated", g.dir.display())
                } else {
                    tr!("done_installed", g.dir.display())
                };
                if launch::needed()
                    && let Some(m) = music::outcome_text(&music::ensure(&g.dir))
                {
                    text = format!("{text} {m}");
                }
                self.set_msg(text, false);
            }
            Err(e) => self.set_msg(e, true),
        }
        self.refresh();
    }

    /// Moves the page items of these saves into their free slots (`grimoire-mods pages-back`).
    fn pages_back(&mut self, saves: &[(PathBuf, usize)]) {
        if process::game_running() {
            self.set_msg(tr!("err_game_running"), true);
            return;
        }
        let (mut moved, mut left) = (0, 0);
        for (p, _) in saves {
            let Ok(mut b) = std::fs::read(p) else {
                continue;
            };
            if let Some((m, l)) = crate::pages::bring_back(&mut b) {
                if m > 0 && std::fs::write(p, &b).is_err() {
                    left += m + l;
                    continue;
                }
                moved += m;
                left += l;
            }
        }
        self.set_msg(tr!("gui_pages_done", moved, left), left > 0);
    }

    fn do_uninstall(&mut self) {
        let Some(g) = self.game.clone() else { return };
        if process::game_running() {
            self.set_msg(tr!("err_game_running"), true);
            return;
        }
        match install::uninstall(
            &g.dir,
            &UninstallOpts {
                force: self.force,
                purge: self.purge,
            },
        ) {
            Ok(o) => {
                let mut text = tr!("done_uninstalled");
                if o.config_kept {
                    text.push(' ');
                    text.push_str(&tr!("kept_config"));
                }
                self.set_msg(text, false);
            }
            Err(e) => self.set_msg(e, true),
        }
        self.refresh();
    }

    fn save_config(&mut self, c: &ConfigFile) {
        if process::game_running() {
            self.set_msg(tr!("err_game_running"), true);
            self.refresh();
            return;
        }
        if let Err(e) = c.save() {
            self.set_msg(e, true);
        }
        self.refresh();
    }

    fn save_report(&mut self) {
        let Some(st) = &self.status else { return };
        let text = report::build_report(st);
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr!("gui_report_title"))
            .set_file_name("grimoire-mods-report.txt")
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, text) {
            Ok(()) => self.set_msg(tr!("done_report", path.display()), false),
            Err(e) => self.set_msg(tr!("err_write", path.display(), e), true),
        }
    }

    /// Writes the game's text for translators (2.106) and opens the folder.
    fn export_text(&mut self) {
        let Some(g) = &self.game else { return };
        match crate::gametext::export(&g.dir, None) {
            Ok(sum) => {
                open_in_file_manager(&sum.dir);
                self.set_msg(
                    tr!(
                        "done_text_export",
                        sum.strings,
                        sum.files,
                        sum.dir.display()
                    ),
                    false,
                );
            }
            Err(e) => self.set_msg(e, true),
        }
    }

    // --- top and bottom bars ---

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("app_title")).strong().size(20.0));
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let before = self.theme;
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(match self.theme {
                        ThemePreference::Dark => tr!("gui_theme_dark"),
                        ThemePreference::Light => tr!("gui_theme_light"),
                        ThemePreference::System => tr!("gui_theme_system"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.theme,
                            ThemePreference::System,
                            tr!("gui_theme_system"),
                        );
                        ui.selectable_value(
                            &mut self.theme,
                            ThemePreference::Dark,
                            tr!("gui_theme_dark"),
                        );
                        ui.selectable_value(
                            &mut self.theme,
                            ThemePreference::Light,
                            tr!("gui_theme_light"),
                        );
                    })
                    .response
                    .on_hover_text(tr!("gui_theme"));
                if before != self.theme {
                    ui.ctx().set_theme(self.theme);
                    store_setting(
                        "theme",
                        match self.theme {
                            ThemePreference::Dark => "dark",
                            ThemePreference::Light => "light",
                            ThemePreference::System => "system",
                        },
                    );
                }
                let busy = matches!(
                    self.update_state(),
                    UpdateState::Checking { .. } | UpdateState::Working
                );
                if ui
                    .add_enabled(!busy, egui::Button::new(tr!("gui_check_updates")))
                    .clicked()
                {
                    self.start_update_check(ui.ctx(), true);
                }
                if self.game.is_some() {
                    let working = matches!(self.update_state(), UpdateState::Working);
                    let why_not = if self.play_route == Route::Unsupported {
                        Some(self.play_route.describe())
                    } else if self.game_running {
                        Some(tr!("err_play_running"))
                    } else if self.starting.is_some() {
                        Some(tr!("play_starting"))
                    } else if working {
                        Some(tr!("gui_updating"))
                    } else {
                        None
                    };
                    let resp = ui.add_enabled(
                        why_not.is_none(),
                        egui::Button::new(
                            RichText::new(tr!("gui_play"))
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT_DARK),
                    );
                    let resp = match why_not {
                        Some(w) => resp.on_disabled_hover_text(w),
                        None => resp.on_hover_text(self.play_route.describe()),
                    };
                    if resp.clicked() {
                        self.do_play();
                    }
                }
            });
        });
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let state = self.update_state();
        ui.horizontal_wrapped(|ui| match state {
            UpdateState::Available(plan) => {
                let mut parts = Vec::new();
                if plan.self_newer {
                    parts.push(tr!("gui_update_part_self"));
                }
                if plan.runtime_newer {
                    parts.push(tr!("gui_update_part_runtime"));
                }
                ui.label(
                    RichText::new(tr!(
                        "gui_update_available",
                        plan.rel.version,
                        parts.join(", ")
                    ))
                    .strong(),
                );
                ui.hyperlink_to(tr!("gui_release_notes"), &plan.rel.page_url);
                let blocked = plan.runtime_newer && self.game_running;
                if ui
                    .add_enabled(
                        !blocked,
                        egui::Button::new(RichText::new(tr!("gui_update_now")).strong())
                            .fill(ACCENT_DARK),
                    )
                    .on_disabled_hover_text(tr!("err_game_running"))
                    .clicked()
                {
                    self.start_update_install(ui.ctx(), plan);
                }
                if ui.button(tr!("gui_later")).clicked() {
                    self.update_dismissed = true;
                }
            }
            UpdateState::Checking { .. } => {
                ui.spinner();
                ui.label(tr!("update_checking"));
            }
            UpdateState::Working => {
                ui.spinner();
                ui.label(tr!("gui_updating"));
            }
            UpdateState::Done(text, restart) => {
                ui.label(RichText::new(text).color(OK_GREEN));
                if let Some(path) = restart
                    && ui.button(tr!("gui_restart")).clicked()
                {
                    match update::relaunch(&path) {
                        Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                        Err(e) => self.set_msg(e, true),
                    }
                }
                if ui.button(tr!("gui_ok")).clicked() {
                    *self.update.lock().unwrap() = UpdateState::Idle;
                    self.refresh();
                }
            }
            UpdateState::Failed(e) => {
                ui.label(RichText::new(e).color(BAD_RED));
                if ui.button(tr!("gui_ok")).clicked() {
                    *self.update.lock().unwrap() = UpdateState::Idle;
                }
            }
            UpdateState::NoRelease { .. } => {
                ui.label(tr!("update_none_published"));
                if ui.button(tr!("gui_ok")).clicked() {
                    *self.update.lock().unwrap() = UpdateState::Idle;
                }
            }
            UpdateState::UpToDate { .. } => {
                ui.label(RichText::new(tr!("update_up_to_date")).color(OK_GREEN));
                if ui.button(tr!("gui_ok")).clicked() {
                    *self.update.lock().unwrap() = UpdateState::Idle;
                }
            }
            UpdateState::Idle => {}
        });
    }

    fn update_banner_visible(&self) -> bool {
        match self.update_state() {
            UpdateState::Idle => false,
            UpdateState::Available(_) => !self.update_dismissed,
            UpdateState::Checking { manual }
            | UpdateState::NoRelease { manual }
            | UpdateState::UpToDate { manual } => manual,
            UpdateState::Working | UpdateState::Done(..) | UpdateState::Failed(_) => true,
        }
    }

    // --- sidebar ---

    /// Does a mod match the search (name, description, settings)?
    fn matches(&self, m: &ModStatus) -> bool {
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let hay = |s: &str| s.to_lowercase().contains(&q);
        hay(&m.info.id)
            || hay(&pretty(&m.info.id))
            || hay(&m.info.about)
            || m.info
                .settings
                .iter()
                .any(|s| hay(&s.key) || hay(&pretty(&s.key)) || hay(&s.help))
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let health = self.health();
        if nav_row(ui, self.page == Page::Setup, |ui, _| {
            status_dot(ui, health.color());
            ui.label(RichText::new(tr!("gui_page_setup")).strong());
        })
        .clicked()
        {
            self.set_page(Page::Setup);
        }
        let Some(st) = &self.status else { return };
        let Ok(cfg) = &st.config else { return };
        ui.add_space(12.0);
        let on = st.mods.iter().filter(|m| m.enabled).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("label_mods")).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(tr!("gui_mods_count", on, st.mods.len()))
                        .weak()
                        .small(),
                );
            });
        });
        ui.horizontal(|ui| {
            let clear = !self.search.is_empty();
            let w = ui.available_width() - if clear { 32.0 } else { 0.0 };
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(tr!("gui_search"))
                    .desired_width(w),
            );
            if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.search.clear();
            }
            if clear
                && ui
                    .small_button("×")
                    .on_hover_text(tr!("gui_clear_search"))
                    .clicked()
            {
                self.search.clear();
            }
        });
        ui.add_space(4.0);
        let locked = self.game_running;
        let mut pick = None;
        let mut changed: Option<ConfigFile> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown = 0;
                for m in &st.mods {
                    if !self.matches(m) {
                        continue;
                    }
                    shown += 1;
                    let selected = self.page == Page::Mod(m.info.id.clone());
                    let resp = nav_row(ui, selected, |ui, rect| {
                        let name = RichText::new(pretty(&m.info.id));
                        ui.label(if m.enabled {
                            name
                        } else {
                            name.color(ui.visuals().weak_text_color())
                        });
                        // The switch, at the row's right end.
                        let size = Vec2::new(30.0, 16.0);
                        let r = egui::Rect::from_center_size(
                            egui::pos2(rect.right() - 10.0 - size.x / 2.0, rect.center().y),
                            size,
                        );
                        let mut enabled = m.enabled;
                        let mut child = ui.new_child(UiBuilder::new().max_rect(r));
                        child.add_enabled_ui(!locked, |ui| {
                            if toggle_sized(ui, &mut enabled, 16.0)
                                .on_hover_text(if enabled {
                                    tr!("gui_turn_off")
                                } else {
                                    tr!("gui_turn_on")
                                })
                                .changed()
                            {
                                let mut c = clone_config(cfg);
                                if c.set_enabled(&m.info.id, enabled).is_ok() {
                                    changed = Some(c);
                                }
                            }
                        });
                    });
                    if resp.clicked() {
                        pick = Some(m.info.id.clone());
                    }
                }
                if shown == 0 {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr!("gui_no_match")).weak());
                }
            });
        if let Some(id) = pick {
            self.set_page(Page::Mod(id));
        }
        if let Some(c) = changed {
            self.save_config(&c);
        }
    }

    // --- Setup page ---

    fn setup_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new(tr!("gui_page_setup")).strong());
        ui.add_space(2.0);
        match (self.status.is_some(), self.health()) {
            (false, _) => {
                ui.label(RichText::new(tr!("gui_welcome")).strong().color(WARN_AMBER));
                ui.label(tr!("gui_welcome_help"));
            }
            (true, Health::Ok) => {
                ui.label(RichText::new(tr!("gui_setup_ok")).color(OK_GREEN));
            }
            (true, h) => {
                ui.label(RichText::new(tr!("gui_setup_attention")).color(h.color()));
            }
        }
        ui.add_space(12.0);
        if let Some(Err(e)) = self.status.as_ref().map(|st| &st.config) {
            note(ui, BAD_RED, tr!("gui_config_error", e));
            ui.add_space(10.0);
        }
        card(ui, |ui| self.game_card(ui));
        if self.status.is_some() {
            ui.add_space(10.0);
            card(ui, |ui| self.loader_card(ui));
        }
        if launch::needed() && self.game.is_some() {
            ui.add_space(10.0);
            card(ui, |ui| self.launch_card(ui));
        }
        if self.status.is_some() {
            ui.add_space(10.0);
            card(ui, |ui| {
                section_title(ui, &tr!("gui_help_title"));
                ui.label(RichText::new(tr!("gui_report_help")).weak());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("gui_save_report")).clicked() {
                        self.save_report();
                    }
                    if ui.button(tr!("gui_copy_report")).clicked()
                        && let Some(st) = &self.status
                    {
                        let text = report::build_report(st);
                        let n = text.lines().count();
                        ui.ctx().copy_text(text);
                        self.set_msg(tr!("done_copy_report", n), false);
                    }
                });
            });
            ui.add_space(10.0);
            card(ui, |ui| {
                section_title(ui, &tr!("gui_text_title"));
                ui.label(RichText::new(tr!("gui_text_help")).weak());
                ui.add_space(4.0);
                if ui.button(tr!("gui_text_export")).clicked() {
                    self.export_text();
                }
            });
        }
    }

    fn game_card(&mut self, ui: &mut egui::Ui) {
        section_title(ui, &tr!("label_game"));
        let selected = self
            .game
            .as_ref()
            .map_or_else(|| tr!("gui_no_game"), |g| g.dir.display().to_string());
        let mut pick: Option<GameInstall> = None;
        egui::ComboBox::from_id_salt("game")
            .width(ui.available_width())
            .truncate()
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for g in &self.installs {
                    let label = format!("{}  ({})", g.dir.display(), g.source);
                    if ui
                        .selectable_label(self.game.as_ref().is_some_and(|s| s.dir == g.dir), label)
                        .clicked()
                    {
                        pick = Some(g.clone());
                    }
                }
                if self.installs.is_empty() {
                    ui.label(RichText::new(tr!("gui_none_found")).weak());
                }
            });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if ui.button(tr!("gui_browse")).clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .set_title(tr!("gui_pick_game"))
                    .pick_folder()
            {
                if paths::is_game_dir(&p) {
                    pick = Some(paths::describe(&p));
                } else {
                    self.set_msg(tr!("err_not_game_dir", p.display()), true);
                }
            }
            if ui.button(tr!("gui_rescan")).clicked() {
                self.installs = paths::find_installs();
                self.refresh();
            }
            if let Some(g) = &self.game
                && ui.button(tr!("gui_open_folder")).clicked()
            {
                open_in_file_manager(&g.dir);
            }
        });
        if let Some(g) = pick {
            self.select_game(g);
        }
        let Some(st) = &self.status else { return };
        ui.add_space(8.0);
        egui::Grid::new("gameinfo")
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("label_source")).weak());
                ui.label(&st.install.source);
                ui.end_row();
                ui.label(RichText::new(tr!("label_version")).weak());
                match &st.build {
                    Ok(Build::Supported) => {
                        ui.label(RichText::new(tr!("build_supported")).color(OK_GREEN))
                    }
                    Ok(Build::Other(h)) => {
                        ui.label(RichText::new(tr!("build_other", &h[..16])).color(BAD_RED))
                    }
                    Err(e) => ui.label(RichText::new(tr!("build_unknown", e)).color(WARN_AMBER)),
                };
                ui.end_row();
            });
    }

    fn loader_card(&mut self, ui: &mut egui::Ui) {
        let Some(st) = &self.status else { return };
        section_title(ui, &tr!("gui_loader_title"));
        let (text, color) = match (&st.dll, &st.manifest) {
            (DllState::Missing, _) => (tr!("dll_missing"), BAD_RED),
            (DllState::Ours, Ok(Some(m))) => (tr!("dll_ours", m.runtime_version), OK_GREEN),
            (DllState::Modified, _) => (tr!("dll_modified"), WARN_AMBER),
            _ => (tr!("dll_foreign"), WARN_AMBER),
        };
        ui.horizontal(|ui| {
            status_dot(ui, color);
            ui.label(RichText::new(text).color(color));
        });
        if let Some(l) = &st.log {
            if let Some(line) = &l.loaded {
                ui.label(
                    RichText::new(format!("{}: {line}", tr!("label_last_run")))
                        .small()
                        .weak(),
                );
            }
            if l.other_build {
                ui.label(
                    RichText::new(tr!("note_log_other_build"))
                        .small()
                        .color(WARN_AMBER),
                );
            }
        }
        ui.add_space(8.0);
        let installed = matches!(st.dll, DllState::Ours | DllState::Modified);
        let show_force = matches!(st.dll, DllState::Foreign | DllState::Modified);
        let running = self.game_running;
        ui.horizontal(|ui| {
            let label = if installed {
                tr!("gui_reinstall")
            } else {
                tr!("gui_install")
            };
            if ui
                .add_enabled(
                    !running,
                    egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
                        .fill(ACCENT_DARK),
                )
                .on_disabled_hover_text(tr!("err_game_running"))
                .clicked()
            {
                self.do_install();
            }
            if ui
                .add_enabled(
                    installed && !running,
                    egui::Button::new(tr!("gui_uninstall")),
                )
                .on_disabled_hover_text(tr!("gui_uninstall_disabled"))
                .clicked()
            {
                self.purge = false;
                self.confirm_uninstall = true;
            }
            if ui
                .button(tr!("gui_choose_dll"))
                .on_hover_text(tr!("gui_choose_dll_help"))
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .set_title(tr!("gui_choose_dll"))
                    .add_filter("version.dll", &["dll"])
                    .pick_file()
            {
                self.dll_override = Some(p);
            }
        });
        let dll_note = match &self.dll_override {
            Some(p) => tr!("gui_dll_file", p.display()),
            None => match install::bundled_dll() {
                Some(_) => tr!("gui_dll_bundled"),
                None => tr!("gui_dll_download"),
            },
        };
        ui.label(RichText::new(dll_note).small().weak());
        if show_force {
            ui.checkbox(&mut self.force, tr!("gui_force"));
        }
    }

    fn launch_card(&mut self, ui: &mut egui::Ui) {
        let wine = match (&self.status, &self.game) {
            (Some(st), _) => st.wine.clone(),
            (None, Some(g)) => bottle::setup_for_install(g),
            (None, None) => return,
        };
        match wine {
            WineSetup::Bottle(prefix) => {
                self.override_card(ui, &prefix);
                self.music_row(ui);
                return;
            }
            WineSetup::ByHand => {
                section_title(ui, &tr!("label_override"));
                ui.label(RichText::new(tr!("override_by_hand")).color(WARN_AMBER));
                self.music_row(ui);
                return;
            }
            WineSetup::SteamLaunchOption | WineSetup::None => {}
        }
        section_title(ui, &tr!("label_launch"));
        ui.label(RichText::new(tr!("gui_launch_help")).weak());
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            egui::Frame::new()
                .fill(
                    ui.visuals()
                        .widgets
                        .inactive
                        .weak_bg_fill
                        .gamma_multiply(0.6),
                )
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(launch::LAUNCH_OPTION).monospace());
                });
            if ui.button(tr!("gui_copy")).clicked() {
                ui.ctx().copy_text(launch::LAUNCH_OPTION.to_string());
                self.set_msg(tr!("gui_copied"), false);
            }
        });
        ui.add_space(4.0);
        if let Some(st) = &self.status {
            if st.launch.is_empty() {
                ui.label(RichText::new(tr!("launch_unknown")).color(WARN_AMBER));
            } else {
                let mut settable = Vec::new();
                for acc in &st.launch {
                    let who = launch::short_account(&acc.account);
                    let (text, color) = match &acc.state {
                        LaunchState::Set => (tr!("launch_state_set"), OK_GREEN),
                        LaunchState::Empty => (tr!("launch_state_empty"), WARN_AMBER),
                        LaunchState::Other(v) if launch::can_set(&acc.state) => {
                            (tr!("launch_state_other_merge", v), WARN_AMBER)
                        }
                        LaunchState::Other(v) => (tr!("launch_state_other", v), WARN_AMBER),
                        LaunchState::NoApp => (tr!("launch_state_noapp"), WARN_AMBER),
                        LaunchState::Unreadable(e) => (tr!("launch_state_unreadable", e), BAD_RED),
                    };
                    ui.horizontal(|ui| {
                        status_dot(ui, color);
                        ui.label(
                            RichText::new(format!("{} {who}: {text}", tr!("gui_account")))
                                .color(color),
                        );
                    });
                    if launch::can_set(&acc.state) {
                        settable.push(acc.config.clone());
                    }
                }
                if !settable.is_empty() {
                    let ok = !self.steam_running && !self.game_running;
                    if ui
                        .add_enabled(ok, egui::Button::new(tr!("gui_set_launch")))
                        .on_disabled_hover_text(tr!("launch_steam_running"))
                        .clicked()
                    {
                        let mut errors = Vec::new();
                        for cfg in settable {
                            if let Err(e) = launch::set(&cfg) {
                                errors.push(e);
                            }
                        }
                        if errors.is_empty() {
                            self.set_msg(tr!("gui_launch_set_done"), false);
                        } else {
                            self.set_msg(errors.join("; "), true);
                        }
                        self.refresh();
                    }
                    if self.steam_running {
                        ui.label(RichText::new(tr!("launch_steam_running")).small().weak());
                    }
                }
            }
        }
        self.music_row(ui);
    }

    /// A game in a Wine bottle: the bottle's DLL override (`bottle.rs`), and a button to set it.
    fn override_card(&mut self, ui: &mut egui::Ui, prefix: &std::path::Path) {
        section_title(ui, &tr!("label_override"));
        let state = self
            .status
            .as_ref()
            .and_then(|st| st.wine_override.clone())
            .unwrap_or_else(|| bottle::state(prefix));
        let (text, color) = match &state {
            OverrideState::Set => (tr!("override_state_set"), OK_GREEN),
            OverrideState::Missing => (tr!("override_state_missing"), WARN_AMBER),
            OverrideState::Other(v) => (tr!("override_state_other", v), WARN_AMBER),
            OverrideState::Unreadable(e) => (tr!("override_state_unreadable", e), BAD_RED),
        };
        ui.horizontal(|ui| {
            status_dot(ui, color);
            ui.label(RichText::new(text).color(color));
        });
        if state == OverrideState::Set {
            return;
        }
        ui.label(RichText::new(tr!("override_help", bottle::wrapper_name(prefix))).weak());
        if state == OverrideState::Missing
            && ui
                .add_enabled(
                    !self.game_running,
                    egui::Button::new(tr!("gui_set_override")),
                )
                .clicked()
        {
            match bottle::set(prefix) {
                Ok(_) => self.set_msg(tr!("gui_override_set_done"), false),
                Err(e) => self.set_msg(e, true),
            }
            self.refresh();
        }
    }

    /// The music instruments in the game's Wine prefix (`music.rs`): state, and a button while they are missing.
    fn music_row(&mut self, ui: &mut egui::Ui) {
        let Some(g) = self.game.clone() else { return };
        let state = music::state(&g.dir);
        let (text, color) = match state {
            music::State::Present => (tr!("music_state_present"), OK_GREEN),
            music::State::Missing => (tr!("music_state_missing"), WARN_AMBER),
            music::State::NoPrefix => (tr!("music_state_noprefix"), WARN_AMBER),
        };
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            status_dot(ui, color);
            ui.label(RichText::new(format!("{}: {text}", tr!("label_music"))).color(color));
        });
        if state == music::State::Missing
            && ui
                .add_enabled(!self.game_running, egui::Button::new(tr!("btn_music")))
                .clicked()
        {
            let r = music::ensure(&g.dir);
            let err = r.is_err();
            if let Some(m) = music::outcome_text(&r) {
                self.set_msg(m, err);
            }
        }
    }

    // --- a mod's page ---

    fn mod_page(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(st) = &self.status else { return };
        let Some(m) = st.mods.iter().find(|m| m.info.id == id) else {
            return;
        };
        let cfg = match &st.config {
            Ok(c) => c,
            Err(e) => {
                note(ui, BAD_RED, e.clone());
                return;
            }
        };
        let locked = self.game_running;
        let mut changed: Option<ConfigFile> = None;
        let mut error: Option<String> = None;

        // Header: name and switch.
        ui.horizontal(|ui| {
            ui.heading(RichText::new(pretty(&m.info.id)).strong());
            ui.label(RichText::new(&m.info.id).monospace().weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = m.enabled;
                ui.add_enabled_ui(!locked, |ui| {
                    if toggle(ui, &mut on).changed() {
                        let mut c = clone_config(cfg);
                        if c.set_enabled(&m.info.id, on).is_ok() {
                            changed = Some(c);
                        }
                    }
                });
                ui.label(if m.enabled {
                    RichText::new(tr!("gui_on")).strong().color(ACCENT)
                } else {
                    RichText::new(tr!("gui_off")).weak()
                });
            });
        });
        if !m.info.about.is_empty() {
            ui.add_space(2.0);
            let key = (m.info.id.clone(), usize::MAX);
            let open = self.expanded.contains(&key);
            let long = m.info.about.len() > 2 * HELP_CLAMP;
            ui.label(if long && !open {
                clamp_text(&m.info.about, 2 * HELP_CLAMP)
            } else {
                m.info.about.clone()
            });
            if long {
                let link = if open {
                    tr!("gui_less")
                } else {
                    tr!("gui_more")
                };
                if ui
                    .add(
                        egui::Label::new(RichText::new(link).small().color(ACCENT))
                            .sense(Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    if open {
                        self.expanded.remove(&key);
                    } else {
                        self.expanded.insert(key);
                    }
                }
            }
        }
        if let Some(l) = &m.last_log {
            let line = l.strip_prefix(&format!("{}: ", m.info.id)).unwrap_or(l);
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!("{}: {line}", tr!("label_last_run")))
                    .small()
                    .weak(),
            )
            .on_hover_text(tr!("gui_last_run_help"));
        }
        ui.add_space(10.0);
        if locked {
            note(ui, WARN_AMBER, tr!("gui_locked"));
            ui.add_space(8.0);
        } else if !m.enabled {
            note(ui, ui.visuals().weak_text_color(), tr!("gui_mod_off_note"));
            ui.add_space(8.0);
        }

        if m.info.settings.is_empty() {
            ui.label(RichText::new(tr!("gui_no_settings")).weak());
        } else {
            // Groups: settings that share one comment.
            let mut groups: Vec<Vec<&SettingInfo>> = Vec::new();
            for s in &m.info.settings {
                match groups.last_mut() {
                    Some(g) if g[0].group == s.group => g.push(s),
                    _ => groups.push(vec![s]),
                }
            }
            // A search that names settings of this mod shows only those.
            let q = self.search.trim().to_lowercase();
            let hit = |s: &SettingInfo| {
                q.is_empty()
                    || s.key.to_lowercase().contains(&q)
                    || pretty(&s.key).to_lowercase().contains(&q)
                    || s.help.to_lowercase().contains(&q)
            };
            let total = m.info.settings.len();
            let filtered = !q.is_empty() && groups.iter().any(|g| g.iter().any(|s| hit(s)));
            if filtered {
                groups.retain(|g| g.iter().any(|s| hit(s)));
                let shown: usize = groups.iter().map(Vec::len).sum();
                ui.label(
                    RichText::new(tr!("gui_filtered", shown, total, self.search.trim())).weak(),
                );
                ui.add_space(4.0);
            }
            for (k, other) in cfg.clashes(&m.info) {
                ui.label(
                    RichText::new(tr!("gui_clash", pretty(k), pretty(other), pretty(k)))
                        .color(WARN_AMBER),
                );
                ui.add_space(4.0);
            }
            card(ui, |ui| {
                for (gi, g) in groups.iter().enumerate() {
                    if gi > 0 {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);
                    }
                    let gkey = (m.info.id.clone(), g[0].group);
                    if g.len() == 1 {
                        let s = g[0];
                        let r = setting_row(
                            ui,
                            cfg,
                            &m.info.id,
                            s,
                            Some(&s.help),
                            &mut self.expanded,
                            &gkey,
                            &mut self.edits,
                            &mut self.num_edits,
                            locked,
                        );
                        apply_change(r, cfg, &m.info.id, s, &mut changed, &mut error);
                    } else {
                        help_text(ui, &g[0].help, None, &mut self.expanded, &gkey);
                        ui.add_space(6.0);
                        for s in g {
                            let r = setting_row(
                                ui,
                                cfg,
                                &m.info.id,
                                s,
                                None,
                                &mut self.expanded,
                                &gkey,
                                &mut self.edits,
                                &mut self.num_edits,
                                locked,
                            );
                            apply_change(r, cfg, &m.info.id, s, &mut changed, &mut error);
                            ui.add_space(2.0);
                        }
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr!("gui_settings_apply")).small().weak());
                let any_set = m
                    .info
                    .settings
                    .iter()
                    .any(|s| cfg.get(&m.info.id, &s.key).is_some());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if any_set
                        && ui
                            .add_enabled(!locked, egui::Button::new(tr!("gui_reset_all")))
                            .clicked()
                    {
                        let mut c = clone_config(cfg);
                        for s in &m.info.settings {
                            c.reset(&m.info.id, &s.key);
                        }
                        changed = Some(c);
                    }
                });
            });
        }

        if changed.is_some() {
            let id = m.info.id.clone();
            self.edits.retain(|k, _| k.0 != id);
            self.num_edits.retain(|k, _| k.0 != id);
        }
        if let Some(e) = error {
            self.set_msg(e, true);
        }
        if let Some(c) = changed {
            self.save_config(&c);
        }
    }

    fn central(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Room for the scroll bar on the right.
                let w = (ui.available_width() - 14.0).min(PAGE_MAX_W);
                ui.set_width(w);
                ui.add_space(4.0);
                match self.page.clone() {
                    Page::Setup => self.setup_page(ui),
                    Page::Mod(id) => self.mod_page(ui, &id),
                }
                ui.add_space(16.0);
            });
    }

    fn uninstall_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_uninstall {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("uninstall")).show(ctx, |ui| {
            ui.set_max_width(480.0);
            ui.heading(tr!("gui_uninstall_title"));
            ui.add_space(6.0);
            ui.label(tr!("gui_uninstall_keeps"));
            ui.add_space(4.0);
            // The character mod's inventory pages (2.94): their items stay in the saves, unseen without the mod.
            let paged = self
                .game
                .as_ref()
                .map(|g| crate::pages::saves_with_pages(&g.dir))
                .unwrap_or_default();
            if !paged.is_empty() {
                let n: usize = paged.iter().map(|(_, c)| c).sum();
                ui.label(RichText::new(tr!("gui_pages_warn", n, paged.len())).color(BAD_RED));
                if ui.button(tr!("gui_pages_back")).clicked() {
                    self.pages_back(&paged);
                }
                ui.add_space(4.0);
            }
            ui.checkbox(&mut self.purge, tr!("gui_purge"));
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(RichText::new(tr!("gui_uninstall")).strong().color(BAD_RED))
                    .clicked()
                {
                    self.confirm_uninstall = false;
                    self.do_uninstall();
                }
                if ui.button(tr!("gui_cancel")).clicked() {
                    self.confirm_uninstall = false;
                }
            });
        });
        if modal.should_close() {
            self.confirm_uninstall = false;
        }
    }
}

/// A clickable sidebar row; `add` draws its contents (it gets the row's rect).
fn nav_row(
    ui: &mut egui::Ui,
    selected: bool,
    add: impl FnOnce(&mut egui::Ui, egui::Rect),
) -> egui::Response {
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let hovered = resp.hovered();
    if selected || hovered {
        let fill = if selected {
            ACCENT.gamma_multiply(if ui.visuals().dark_mode { 0.22 } else { 0.25 })
        } else {
            ui.visuals()
                .widgets
                .hovered
                .weak_bg_fill
                .gamma_multiply(0.7)
        };
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    if selected {
        let bar = egui::Rect::from_min_size(
            rect.left_top() + Vec2::new(0.0, 6.0),
            Vec2::new(3.0, h - 12.0),
        );
        ui.painter().rect_filled(bar, 2.0, ACCENT);
    }
    let inner = rect.shrink2(Vec2::new(12.0, 0.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // Labels that select text would take the row's clicks.
    child.style_mut().interaction.selectable_labels = false;
    add(&mut child, rect);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The part of a help text before it lists the values in quotes (the
/// dropdown explains those), or None when that is all of it.
fn help_intro(s: &SettingInfo) -> Option<String> {
    if s.choices.is_empty() {
        return None;
    }
    let first = s.help.find('"')?;
    let intro = s.help[..first]
        .trim_end()
        .trim_end_matches([':', ',', ';', '(', '.'])
        .trim_end();
    (!intro.is_empty()).then(|| format!("{intro}."))
}

/// A help text, shortened with a More/Less link when long (or to `short`).
fn help_text(
    ui: &mut egui::Ui,
    help: &str,
    short: Option<String>,
    expanded: &mut HashSet<(String, usize)>,
    key: &(String, usize),
) {
    if help.is_empty() {
        return;
    }
    let open = expanded.contains(key);
    let short = short.or_else(|| (help.len() > HELP_CLAMP).then(|| clamp_text(help, HELP_CLAMP)));
    let long = short.is_some();
    let text = match short {
        Some(t) if !open => t,
        _ => help.to_string(),
    };
    let color = ui.visuals().weak_text_color();
    ui.label(RichText::new(text).color(color));
    if long {
        let link = if open {
            tr!("gui_less")
        } else {
            tr!("gui_more")
        };
        if ui
            .add(egui::Label::new(RichText::new(link).small().color(ACCENT)).sense(Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            if open {
                expanded.remove(key);
            } else {
                expanded.insert(key.clone());
            }
        }
    }
}

/// One setting: its name (and help, when it has its own comment) on the left,
/// the control on the right.
#[allow(clippy::too_many_arguments)]
fn setting_row(
    ui: &mut egui::Ui,
    cfg: &ConfigFile,
    id: &str,
    s: &SettingInfo,
    help: Option<&str>,
    expanded: &mut HashSet<(String, usize)>,
    gkey: &(String, usize),
    edits: &mut HashMap<(String, String), String>,
    num_edits: &mut HashMap<(String, String), f64>,
    locked: bool,
) -> Option<SettingChange> {
    let mut out = None;
    let full = ui.available_width();
    let gap = 24.0;
    let ctrl_w = CONTROL_W.min(full * 0.42);
    let left_w = full - ctrl_w - gap;
    let user_set = cfg.get(id, &s.key).is_some();
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(left_w);
            ui.horizontal(|ui| {
                ui.label(RichText::new(pretty(&s.key)).strong())
                    .on_hover_text(tr!("gui_key_tip", s.key));
                if user_set {
                    status_dot(ui, ACCENT);
                    ui.label(RichText::new(tr!("gui_changed")).small().color(ACCENT))
                        .on_hover_text(tr!("gui_changed_tip"));
                }
            });
            if let Some(h) = help {
                help_text(ui, h, help_intro(s), expanded, gkey);
            }
        });
        ui.add_space(gap);
        ui.allocate_ui_with_layout(Vec2::new(ctrl_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(ctrl_w);
            // While the game runs only the controls are locked; the help stays readable.
            if locked {
                ui.disable();
            }
            out = setting_widget(ui, cfg, id, s, ctrl_w, edits, num_edits);
            if user_set {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let default = config::show_toml(&s.default);
                    let default = if default.is_empty() {
                        tr!("gui_empty")
                    } else {
                        default
                    };
                    if ui
                        .add(
                            egui::Label::new(RichText::new(tr!("gui_reset")).small().color(ACCENT))
                                .sense(Sense::click()),
                        )
                        .on_hover_text(tr!("gui_reset_to", default))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        out = Some(SettingChange::Reset);
                    }
                });
            }
        });
    });
    out
}

fn apply_change(
    r: Option<SettingChange>,
    cfg: &ConfigFile,
    id: &str,
    s: &SettingInfo,
    changed: &mut Option<ConfigFile>,
    error: &mut Option<String>,
) {
    match r {
        Some(SettingChange::Set(v)) => {
            let mut c = clone_config(cfg);
            match c.set(id, &s.key, v) {
                Ok(()) => *changed = Some(c),
                Err(e) => *error = Some(e),
            }
        }
        Some(SettingChange::Reset) => {
            let mut c = clone_config(cfg);
            c.reset(id, &s.key);
            *changed = Some(c);
        }
        Some(SettingChange::Invalid(e)) => *error = Some(e),
        None => {}
    }
}

fn clone_config(c: &ConfigFile) -> ConfigFile {
    ConfigFile::parse(&c.path, &c.text()).expect("re-parse of a parsed config")
}

/// Draws the control for one setting; returns what changed.
fn setting_widget(
    ui: &mut egui::Ui,
    cfg: &ConfigFile,
    id: &str,
    s: &SettingInfo,
    width: f32,
    edits: &mut HashMap<(String, String), String>,
    num_edits: &mut HashMap<(String, String), f64>,
) -> Option<SettingChange> {
    let user = cfg.get(id, &s.key);
    let key = (id.to_string(), s.key.clone());
    match &s.kind {
        SettingKind::Bool => {
            let mut v = user
                .and_then(toml_edit::Value::as_bool)
                .or_else(|| s.default.as_bool())
                .unwrap_or(false);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                toggle(ui, &mut v)
                    .changed()
                    .then(|| SettingChange::Set(v.into()))
            })
            .inner
        }
        SettingKind::Int | SettingKind::Float => {
            let stored = match s.kind {
                SettingKind::Int => user
                    .and_then(toml_edit::Value::as_integer)
                    .or_else(|| s.default.as_integer())
                    .unwrap_or(0) as f64,
                _ => user
                    .and_then(toml_edit::Value::as_float)
                    .or_else(|| s.default.as_float())
                    .unwrap_or(0.0),
            };
            let mut v = num_edits.get(&key).copied().unwrap_or(stored);
            let resp = ui
                .with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let mut dv = egui::DragValue::new(&mut v);
                    dv = match s.kind {
                        SettingKind::Int => dv.speed(0.1).fixed_decimals(0),
                        _ => dv.speed(0.05).max_decimals(3),
                    };
                    if let Some((lo, hi)) = s.range {
                        dv = dv.range(lo as f64..=hi as f64);
                    }
                    ui.add_sized([110.0, ui.spacing().interact_size.y], dv)
                })
                .inner;
            if resp.changed() {
                num_edits.insert(key.clone(), v);
            }
            if let Some(range) = s.range {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.label(
                        RichText::new(tr!("gui_range", range.0, range.1))
                            .small()
                            .weak(),
                    );
                });
            }
            let busy = resp.dragged() || resp.has_focus();
            match num_edits.get(&key).copied() {
                Some(nv) if !busy => {
                    num_edits.remove(&key);
                    let nv = match s.kind {
                        SettingKind::Int => nv.round(),
                        _ => nv,
                    };
                    if nv == stored {
                        return None;
                    }
                    Some(SettingChange::Set(match s.kind {
                        SettingKind::Int => (nv.round() as i64).into(),
                        _ => nv.into(),
                    }))
                }
                _ => None,
            }
        }
        SettingKind::Text if !s.choices.is_empty() => {
            let cur = user
                .map(config::show_value)
                .unwrap_or_else(|| config::show_toml(&s.default));
            let default = config::show_toml(&s.default);
            let mut pick: Option<String> = None;
            egui::ComboBox::from_id_salt(("choice", id, &s.key))
                .width(width)
                .selected_text(RichText::new(&cur).strong())
                .show_ui(ui, |ui| {
                    ui.set_min_width(width.max(380.0));
                    let mut items: Vec<(String, String)> = s
                        .choices
                        .iter()
                        .map(|c| (c.value.clone(), c.hint.clone()))
                        .collect();
                    // A value typed into the file by hand stays pickable.
                    if !items.iter().any(|(v, _)| *v == cur) {
                        items.push((cur.clone(), String::new()));
                    }
                    for (value, hint) in items {
                        let selected = value == cur;
                        let mut job = egui::text::LayoutJob::default();
                        let body = egui::TextStyle::Body.resolve(ui.style());
                        let small = egui::TextStyle::Small.resolve(ui.style());
                        let (strong, weak) = if selected {
                            let c = ui.visuals().selection.stroke.color;
                            (c, c.gamma_multiply(0.8))
                        } else {
                            (
                                ui.visuals().strong_text_color(),
                                ui.visuals().weak_text_color(),
                            )
                        };
                        let tag = if selected { strong } else { ACCENT };
                        job.append(&value, 0.0, egui::TextFormat::simple(body.clone(), strong));
                        if value == default {
                            job.append(
                                &format!("  ({})", tr!("gui_default_tag")),
                                0.0,
                                egui::TextFormat::simple(small.clone(), tag),
                            );
                        }
                        if !hint.is_empty() {
                            job.append("\n", 0.0, egui::TextFormat::simple(small.clone(), weak));
                            job.append(&hint, 0.0, egui::TextFormat::simple(small, weak));
                        }
                        job.wrap.max_width = ui.available_width();
                        if ui
                            .add(
                                egui::Button::selectable(selected, job)
                                    .min_size(Vec2::new(ui.available_width(), 0.0)),
                            )
                            .clicked()
                            && !selected
                        {
                            pick = Some(value);
                        }
                    }
                });
            // What the current value does, under the box.
            if let Some(c) = s.choices.iter().find(|c| c.value == cur)
                && !c.hint.is_empty()
            {
                ui.label(RichText::new(&c.hint).small().weak());
            }
            pick.map(|v| SettingChange::Set(v.into()))
        }
        SettingKind::Text if panel_list(id, &s.key).is_some() => {
            panel_picker(ui, cfg, id, s, width)
        }
        SettingKind::Text if id == "translation" && s.key == "language" => {
            let cur = user.map(config::show_value).unwrap_or_default();
            let mut items = vec![String::new()];
            items.extend(translation_languages(&cfg.path));
            if !items.contains(&cur) {
                items.push(cur.clone());
            }
            let show = |v: &str| {
                if v.is_empty() {
                    tr!("gui_lang_english")
                } else {
                    v.to_string()
                }
            };
            let mut pick: Option<String> = None;
            egui::ComboBox::from_id_salt(("lang", id, &s.key))
                .width(width)
                .selected_text(RichText::new(show(&cur)).strong())
                .show_ui(ui, |ui| {
                    for v in items {
                        if ui.selectable_label(v == cur, show(&v)).clicked() && v != cur {
                            pick = Some(v);
                        }
                    }
                });
            ui.label(RichText::new(tr!("gui_lang_hint")).small().weak());
            pick.map(|v| SettingChange::Set(v.into()))
        }
        SettingKind::Text => {
            let cur = user
                .map(config::show_value)
                .unwrap_or_else(|| config::show_toml(&s.default));
            let buf = edits.entry(key.clone()).or_insert_with(|| cur.clone());
            let resp = ui.add(
                egui::TextEdit::singleline(buf)
                    .hint_text(RichText::new(tr!("gui_empty")).italics())
                    .desired_width(width),
            );
            if resp.has_focus() {
                return None;
            }
            // Escape puts the stored text back.
            if *buf == cur || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)))
            {
                edits.remove(&key);
                return None;
            }
            // Enter, a click elsewhere, or a page left while typing: save.
            let v = buf.clone();
            edits.remove(&key);
            Some(match config::coerce(s, &v) {
                Ok(v) => SettingChange::Set(v),
                Err(e) => SettingChange::Invalid(e),
            })
        }
    }
}

/// The settings that hold a list of side panels, and the other bar's key (a panel shows in one bar at most).
fn panel_list(id: &str, key: &str) -> Option<&'static str> {
    match (id, key) {
        ("side-panels", "left") => Some("right"),
        ("side-panels", "right") => Some("left"),
        _ => None,
    }
}

/// The side panels' names, in the order the picker offers them.
const PANELS: [&str; 5] = ["party", "map", "log", "info", "guide"];

/// The panel names in a stored list (a comma string or an array; unknown names are dropped).
fn panel_names(v: &str) -> Vec<String> {
    v.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|w| PANELS.contains(&w.as_str()))
        .collect()
}

/// A bar's panels, top to bottom: each with up, down and remove buttons, then a box to add one.
/// The language folders in `mods\\translation` beside the settings file (not the export, not hidden ones), sorted.
fn translation_languages(settings: &std::path::Path) -> Vec<String> {
    let Some(dir) = settings.parent().map(|d| d.join("translation")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n != "export" && !n.starts_with('.'))
        .collect();
    out.sort();
    out
}

fn panel_picker(
    ui: &mut egui::Ui,
    cfg: &ConfigFile,
    id: &str,
    s: &SettingInfo,
    width: f32,
) -> Option<SettingChange> {
    let stored = |key: &str, default: &str| {
        cfg.get(id, key)
            .map(config::show_value)
            .unwrap_or_else(|| default.to_string())
    };
    let mut list = panel_names(&stored(&s.key, &config::show_toml(&s.default)));
    let other_key = panel_list(id, &s.key).unwrap_or_default();
    let other_default = crate::mods::find(&crate::mods::builtin(), id)
        .and_then(|m| m.setting(other_key))
        .map(|o| config::show_toml(&o.default))
        .unwrap_or_default();
    let other = panel_names(&stored(other_key, &other_default));
    let mut new: Option<Vec<String>> = None;
    let n = list.len();
    for i in 0..n {
        ui.horizontal(|ui| {
            ui.set_width(width);
            ui.label(RichText::new(pretty(&list[i])).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button(tr!("gui_panel_remove_btn"))
                    .on_hover_text(tr!("gui_panel_remove"))
                    .clicked()
                {
                    let mut l = list.clone();
                    l.remove(i);
                    new = Some(l);
                }
                if ui
                    .add_enabled(
                        i + 1 < n,
                        egui::Button::new(tr!("gui_panel_down_btn")).small(),
                    )
                    .on_hover_text(tr!("gui_panel_down"))
                    .clicked()
                {
                    let mut l = list.clone();
                    l.swap(i, i + 1);
                    new = Some(l);
                }
                if ui
                    .add_enabled(i > 0, egui::Button::new(tr!("gui_panel_up_btn")).small())
                    .on_hover_text(tr!("gui_panel_up"))
                    .clicked()
                {
                    let mut l = list.clone();
                    l.swap(i, i - 1);
                    new = Some(l);
                }
            });
        });
    }
    if n == 0 {
        ui.label(RichText::new(tr!("gui_panel_none")).small().weak());
    }
    let free: Vec<&str> = PANELS
        .iter()
        .copied()
        .filter(|p| !list.iter().any(|l| l == p) && !other.iter().any(|o| o == p))
        .collect();
    if !free.is_empty() {
        egui::ComboBox::from_id_salt(("panel-add", id, &s.key))
            .width(width)
            .selected_text(RichText::new(tr!("gui_panel_add")).weak())
            .show_ui(ui, |ui| {
                for p in free {
                    if ui.selectable_label(false, pretty(p)).clicked() {
                        list.push(p.to_string());
                        new = Some(list.clone());
                    }
                }
            });
    }
    new.map(|l| SettingChange::Set(l.join(", ").into()))
}

/// Checks the latest release against the manager and the installed loader.
/// Only reads.
fn plan_update(game: Option<&GameInstall>) -> Result<Option<UpdatePlan>, String> {
    let Some(rel) = update::latest()? else {
        return Ok(None);
    };
    let manifest = game.and_then(|g| install::InstallManifest::read(&g.dir).ok().flatten());
    let runtime_newer = game.is_some_and(|g| {
        let state = install::dll_state(&g.dir, manifest.as_ref());
        update::offer_runtime(&rel.version, manifest.as_ref(), &state)
    });
    Ok(Some(UpdatePlan {
        self_newer: update::is_newer(&rel.version, &update::current_version())
            && update::has_manager(&rel),
        runtime_newer,
        rel,
    }))
}

fn apply_update(
    game: Option<&GameInstall>,
    plan: &UpdatePlan,
) -> Result<(String, Option<PathBuf>), String> {
    let mut done = Vec::new();
    if let Some(g) = game
        && plan.runtime_newer
    {
        if process::game_running() {
            return Err(tr!("err_game_running"));
        }
        let dll = update::fetch_runtime(&plan.rel)?;
        install::install(
            &g.dir,
            &InstallOpts {
                dll: &dll,
                runtime_version: plan.rel.version.clone(),
                force: false,
            },
        )?;
        done.push(tr!("done_runtime_updated", plan.rel.version));
        if launch::needed()
            && let Some(m) = music::outcome_text(&music::ensure(&g.dir))
        {
            done.push(m);
        }
    }
    let mut restart = None;
    if plan.self_newer {
        restart = Some(update::update_self(&plan.rel)?);
        done.push(tr!("done_self_updated", plan.rel.version));
    }
    Ok((done.join(" "), restart))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.check_processes();
        self.check_starting();
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if let Some(m) = &self.msg
            && !m.error
            && m.at.elapsed() > Duration::from_secs(8)
        {
            self.msg = None;
        }

        egui::Panel::top("top")
            .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(16, 10)))
            .show(ui, |ui| self.top_bar(ui));
        if self.update_banner_visible() {
            egui::Panel::top("update")
                .frame(
                    egui::Frame::side_top_panel(ui.style())
                        .fill(ACCENT.gamma_multiply(0.16))
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ui, |ui| self.update_banner(ui));
        }
        if self.game_running {
            egui::Panel::top("running")
                .frame(
                    egui::Frame::side_top_panel(ui.style())
                        .fill(BAD_RED.gamma_multiply(0.18))
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(tr!("gui_game_running"))
                            .strong()
                            .color(BAD_RED),
                    );
                });
        }
        if let Some(m) = &self.msg {
            let color = if m.error { BAD_RED } else { OK_GREEN };
            let text = m.text.clone();
            let mut close = false;
            egui::Panel::bottom("msg")
                .frame(
                    egui::Frame::side_top_panel(ui.style())
                        .fill(color.gamma_multiply(0.16))
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                close = true;
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
                            });
                        });
                    });
                });
            if close {
                self.msg = None;
            }
        }
        egui::Panel::left("side")
            .resizable(false)
            .exact_size(250.0)
            .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(24, 18)))
            .show(ui, |ui| self.central(ui));
        self.uninstall_dialog(ui.ctx());
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn panel_names_read_strings_and_arrays() {
        assert_eq!(panel_names("party, map"), ["party", "map"]);
        assert_eq!(panel_names("[\"Log\", \"info\"]"), ["log", "info"]);
        assert_eq!(panel_names("party nonsense"), ["party"]);
        assert!(panel_names("").is_empty());
        assert_eq!(panel_list("side-panels", "left"), Some("right"));
        assert_eq!(panel_list("key-map", "left"), None);
    }
}
