#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod audio;
mod config;
mod engine;
mod modes;
mod stats;
mod ui;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Key};
use iced::mouse;
use iced::widget::image::Handle;
use iced::widget::{button, container, row, text, Space};
use iced::{window, Alignment, Element, Event, Length, Subscription, Task, Theme};
use rand::seq::SliceRandom;

const EMBEDDED_APP_ICON_PNG: &[u8] = include_bytes!("../res/misc/brain/app-icon.png");

use crate::audio::{AudioEngine, ClickTone, StereoPan};
use crate::config::{
    arithmetic_char_from_key, config_path_for_user, key_code_label, list_users, resolve_data_dir,
    resolve_key_code, resolve_res_dir, AppConfig, ConfigValue, FeedbackStyle, ResourcePaths,
    SquareMaterial, ThemePreset, APP_VERSION,
};
use crate::engine::{GameSession, PeripheralFeedback, SaccadicSession};
use crate::modes::{Modality, ModeRegistry};
use crate::stats::{jsonl_path_for_user, StatsStore};
use crate::ui::dashboard::{
    self, DashboardMsg, DashboardViewData, ModalityChip, ModalityTint, SessionBanner,
};
use crate::ui::game_canvas::{view_game_field, view_saccadic, DrawableStimulus, GameFieldData};
use crate::ui::graph::{self, GraphMsg, GraphState, GraphThresholds};
use crate::ui::scoring_guide::{self, ScoringGuideData, ScoringGuideMsg};
use crate::ui::settings::{self, SettingsMsg, SettingsScreenState};
use crate::ui::setup::{self, SetupDialogState, SetupMsg, SetupTab};
use crate::ui::theme::{self, rgba_u8};
use crate::ui::user::{self, UserDialogState, UserMsg};
use crate::ui::SpriteCache;

struct CliArgs {
    datadir: Option<String>,
    resdir: Option<String>,
    profile: Option<String>,
    nosound: bool,
}

fn parse_cli() -> CliArgs {
    let args: Vec<String> = std::env::args().collect();
    let mut cli = CliArgs {
        datadir: None,
        resdir: None,
        profile: None,
        nosound: false,
    };
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--datadir" if i + 1 < args.len() => {
                cli.datadir = Some(args[i + 1].clone());
                i += 2;
            }
            "--resdir" if i + 1 < args.len() => {
                cli.resdir = Some(args[i + 1].clone());
                i += 2;
            }
            "--profile" | "--user" if i + 1 < args.len() => {
                cli.profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--nosound" => {
                cli.nosound = true;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    cli
}

fn load_window_icon(res: &ResourcePaths) -> Option<iced::window::Icon> {
    if let Ok(img) = image::load_from_memory(EMBEDDED_APP_ICON_PNG) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if let Ok(icon) = iced::window::icon::from_rgba(rgba.into_raw(), w, h) {
            return Some(icon);
        }
    }
    let p = res.brain_icon.as_ref()?;
    let img = image::open(p).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    iced::window::icon::from_rgba(img.into_raw(), w, h).ok()
}

/// Guard against spurious OS click events delivered immediately after dragging or resizing the window.
fn is_window_transform_guard_active(last_transform: Option<Instant>, now: Instant) -> bool {
    last_transform
        .map(|t| now.saturating_duration_since(t) < Duration::from_millis(280))
        .unwrap_or(false)
}

/// Dashboard single-letter shortcuts must ignore OS / modifier combinations (Ctrl/Alt/Super).
fn dashboard_shortcut_allowed(modifiers: keyboard::Modifiers) -> bool {
    !modifiers.control() && !modifiers.alt() && !modifiers.logo()
}

/// Top HUD zone height (px) where mouse clicks operate HUD buttons instead of firing Dual N-Back mouse inputs.
const GAME_TOP_HUD_GUARD_Y: f32 = 56.0;

fn is_game_board_mouse_click(cursor_y: f32) -> bool {
    cursor_y > GAME_TOP_HUD_GUARD_Y
}

fn is_exit_key(key: &Key, phys: Physical) -> bool {
    matches!(key.as_ref(), Key::Named(Named::Escape))
        || matches!(phys, Physical::Code(Code::Escape))
        || matches!(key.as_ref(), Key::Character(s) if s.eq_ignore_ascii_case("x"))
        || matches!(phys, Physical::Code(Code::KeyX))
}

pub fn main() -> iced::Result {
    let cli = parse_cli();
    let data_dir = resolve_data_dir(cli.datadir.as_deref());
    let res_dir = resolve_res_dir(cli.resdir.as_deref());
    let user = cli.profile.unwrap_or_else(|| "default".to_string());
    let cfg_path = config_path_for_user(&data_dir, &user);
    let cfg = AppConfig::load(&cfg_path, &user);
    let res = ResourcePaths::scan(&res_dir);

    // Keep initial logical window comfortably inside typical 1080p @ 125%/150% DPI screens
    // (users can still freely resize or maximize, and WINDOW_WIDTH/HEIGHT remain honored up to cap).
    let win_w = cfg.get_int("WINDOW_WIDTH").clamp(800, 1120) as f32;
    let win_h = cfg.get_int("WINDOW_HEIGHT").clamp(600, 720) as f32;
    let fullscreen = cfg.jaeggi_ui_force_extra() || cfg.get_bool("WINDOW_FULLSCREEN");
    let icon = load_window_icon(&res);

    let win_settings = iced::window::Settings {
        size: iced::Size::new(win_w, win_h),
        min_size: Some(iced::Size::new(800.0, 600.0)),
        position: iced::window::Position::Centered,
        icon,
        ..Default::default()
    };

    let init_data = InitBundle {
        data_dir,
        res,
        user,
        cfg,
        nosound: cli.nosound,
        fullscreen,
        initial_width: win_w,
        initial_height: win_h,
    };

    iced::application(BrainWorkshopApp::title, BrainWorkshopApp::update, BrainWorkshopApp::view)
        .theme(BrainWorkshopApp::theme)
        .subscription(BrainWorkshopApp::subscription)
        .window(win_settings)
        .run_with(move || BrainWorkshopApp::new(init_data))
}

struct InitBundle {
    data_dir: PathBuf,
    res: ResourcePaths,
    user: String,
    cfg: AppConfig,
    nosound: bool,
    fullscreen: bool,
    initial_width: f32,
    initial_height: f32,
}

enum Screen {
    Dashboard,
    Playing(GameSession),
    Saccadic(SaccadicSession),
    Setup(SetupDialogState),
    Settings(SettingsScreenState),
    Graph(GraphState),
    ScoringGuide,
    User(UserDialogState),
}

struct BrainWorkshopApp {
    data_dir: PathBuf,
    res: ResourcePaths,
    modes: ModeRegistry,
    audio: AudioEngine,
    sprites: SpriteCache,

    user: String,
    cfg: AppConfig,
    stats: StatsStore,

    // Active training parameters
    mode_id: u32,
    back: u32,
    ticks_per_trial: i32,
    base_trials: u32,
    total_trials: u32,
    manual: bool,
    practice_next: bool,
    session_number: i32,
    fallback_progress: u32,
    fullscreen: bool,

    // Dashboard transient state
    help_open: bool,
    notice: String,
    banner: Option<SessionBanner>,
    setup_pack_thumbs: Vec<(String, Vec<Handle>)>,
    setup_shaded_sample: Option<Handle>,
    app_icon_handle: Option<Handle>,
    live_drawable_items: Vec<DrawableStimulus>,
    last_window_transform: Option<Instant>,
    cursor_y: f32,
    win_width: f32,
    win_height: f32,

    screen: Screen,
}

#[derive(Debug, Clone)]
enum Message {
    Dashboard(DashboardMsg),
    Setup(SetupMsg),
    Settings(SettingsMsg),
    Graph(GraphMsg),
    ScoringGuide(ScoringGuideMsg),
    User(UserMsg),
    GamePause,
    GameToggleZen,
    GameCancel,
    Tick,
    AppEvent(Event),
}

impl BrainWorkshopApp {
    fn new(init: InitBundle) -> (Self, Task<Message>) {
        let modes = ModeRegistry::build();
        let audio = AudioEngine::new(!init.nosound);
        let stats_path = init.data_dir.join(init.cfg.stats_filename());
        let jsonl_path = jsonl_path_for_user(&init.data_dir, &init.user);
        let stats = StatsStore::load_unified(
            &jsonl_path,
            &stats_path,
            &init.user,
            init.cfg.get_int("ROLLOVER_HOUR").max(0) as u32,
        );

        let raw_mode = init.cfg.get_int("GAME_MODE").max(0) as u32;
        let mode_id = if init.cfg.jaeggi_mode() {
            2
        } else if modes.contains(raw_mode) {
            raw_mode
        } else {
            2
        };

        let manual = if init.cfg.jaeggi_mode() {
            false
        } else {
            init.cfg.get_bool("MANUAL")
        };

        let mut app = Self {
            data_dir: init.data_dir,
            res: init.res,
            modes,
            audio,
            sprites: SpriteCache::default(),
            user: init.user,
            cfg: init.cfg,
            stats,
            mode_id,
            back: 2,
            ticks_per_trial: 30,
            base_trials: 20,
            total_trials: 24,
            manual,
            practice_next: false,
            session_number: 0,
            fallback_progress: 0,
            fullscreen: init.fullscreen,
            help_open: false,
            notice: String::new(),
            banner: None,
            setup_pack_thumbs: Vec::new(),
            setup_shaded_sample: None,
            app_icon_handle: Some(Handle::from_bytes(EMBEDDED_APP_ICON_PNG)),
            live_drawable_items: Vec::new(),
            last_window_transform: None,
            cursor_y: 200.0,
            win_width: init.initial_width,
            win_height: init.initial_height,
            screen: Screen::Dashboard,
        };
        app.sync_mode_parameters(true);
        app.setup_shaded_sample = app.sprites.shaded_square(1, &app.res);

        let task = if init.fullscreen {
            iced::window::get_latest()
                .and_then(|id| iced::window::change_mode(id, iced::window::Mode::Fullscreen))
        } else {
            Task::none()
        };
        (app, task)
    }

    fn title(&self) -> String {
        if self.user.eq_ignore_ascii_case("default") {
            format!("Brain Workshop {}", APP_VERSION)
        } else {
            format!("Brain Workshop {} - {}", APP_VERSION, self.user)
        }
    }

    fn theme(&self) -> Theme {
        theme::iced_theme_for(self.cfg.ui_theme())
    }

    fn subscription(&self) -> Subscription<Message> {
        let events = iced::event::listen().map(Message::AppEvent);
        match self.screen {
            // 120Hz high-precision loop ONLY during active session or saccadic exercise!
            // Idle Dashboard/Setup/Settings = ZERO timer ticks = ~0% CPU!
            Screen::Playing(_) | Screen::Saccadic(_) => {
                Subscription::batch([
                    events,
                    iced::time::every(Duration::from_millis(8)).map(|_| Message::Tick),
                ])
            }
            _ => events,
        }
    }

    fn config_path(&self) -> PathBuf {
        config_path_for_user(&self.data_dir, &self.user)
    }

    fn stats_path(&self) -> PathBuf {
        self.data_dir.join(self.cfg.stats_filename())
    }

    fn jsonl_path(&self) -> PathBuf {
        jsonl_path_for_user(&self.data_dir, &self.user)
    }

    fn sync_mode_parameters(&mut self, retrieve_from_stats: bool) {
        if self.cfg.jaeggi_mode() {
            self.mode_id = 2;
            self.manual = false;
        }
        self.base_trials = self.cfg.get_int("NUM_TRIALS").max(1) as u32;
        self.ticks_per_trial = self.cfg.default_ticks_for_mode(self.mode_id);
        let default_back = self.cfg.default_nback_for_mode(self.mode_id);
        if !self.manual && retrieve_from_stats {
            let (b, sn, prog) = self.stats.retrieve_progress(
                self.mode_id,
                default_back,
                self.cfg.get_bool("RESET_LEVEL"),
                self.cfg.threshold_advance(),
                self.cfg.threshold_fallback(),
                self.cfg.get_int("THRESHOLD_FALLBACK_SESSIONS").max(1) as u32,
                !self.cfg.jaeggi_scoring() && self.cfg.get_bool("ADVANCE_PER_MODALITY"),
            );
            self.back = b;
            self.session_number = sn;
            self.fallback_progress = prog;
        } else if retrieve_from_stats {
            self.back = default_back;
        }
        self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
    }

    fn build_sensory_summary(&self) -> String {
        let info = self.modes.get(self.mode_id);
        let mods = &info.modalities;
        let mut parts: Vec<String> = Vec::new();

        if mods.contains(&Modality::Image) {
            let n = self.cfg.get_str_list("IMAGE_SETS").len();
            parts.push(format!("Images: {} pack{}", n, if n == 1 { "" } else { "s" }));
        } else if mods.iter().any(|m| {
            matches!(
                m,
                Modality::Position1 | Modality::Color | Modality::VisVis | Modality::VisAudio | Modality::Vis1
            )
        }) {
            parts.push(
                if self.cfg.old_style_squares() {
                    "Flat Squares"
                } else {
                    "Shaded Squares"
                }
                .to_string(),
            );
        }

        if mods.contains(&Modality::Audio) {
            let sets = self.cfg.get_str_list("AUDIO1_SETS");
            let mut s: String = sets
                .iter()
                .take(2)
                .map(|x| capitalize_words(x))
                .collect::<Vec<_>>()
                .join(", ");
            if sets.len() > 2 {
                s.push_str(&format!(" +{}", sets.len() - 2));
            }
            parts.push(format!("Audio: {}", if s.is_empty() { "Default" } else { &s }));
        }
        if mods.contains(&Modality::Audio2) {
            let sets = self.cfg.get_str_list("AUDIO2_SETS");
            let mut s = sets.first().map(|x| capitalize_words(x)).unwrap_or_else(|| "Default".into());
            if sets.len() > 1 {
                s.push_str(&format!(" +{}", sets.len() - 1));
            }
            parts.push(format!("Audio 2: {}", s));
        }
        if mods.contains(&Modality::Arithmetic) {
            parts.push("Mental Math (0-9)".into());
        }

        let key_tags: Vec<String> = mods
            .iter()
            .filter_map(|m| m.key_name().map(|kn| key_code_label(self.cfg.get_int(kn))))
            .collect();
        if !key_tags.is_empty() {
            let shown = key_tags.iter().take(4).cloned().collect::<Vec<_>>().join(" / ");
            if key_tags.len() > 4 {
                parts.push(format!("Keys: {} ...", shown));
            } else {
                parts.push(format!("Keys: {}", shown));
            }
        }
        parts.join("  ·  ")
    }

    fn build_dashboard_chips(&self) -> (Vec<ModalityChip>, String, String) {
        let info = self.modes.get(self.mode_id);
        let mods = &info.modalities;

        let mut chips = Vec::new();
        for &m in mods {
            let key = m
                .key_name()
                .map(|kn| key_code_label(self.cfg.get_int(kn)))
                .unwrap_or_default();
            let tint = match m {
                Modality::Position1
                | Modality::Position2
                | Modality::Position3
                | Modality::Position4
                | Modality::VisVis => ModalityTint::Visual,
                Modality::Audio | Modality::Audio2 | Modality::VisAudio | Modality::AudioVis => {
                    ModalityTint::Audio
                }
                Modality::Color | Modality::Vis1 | Modality::Vis2 | Modality::Vis3 | Modality::Vis4 => {
                    ModalityTint::Color
                }
                Modality::Image => ModalityTint::Image,
                Modality::Arithmetic => ModalityTint::Neutral,
            };
            chips.push(ModalityChip {
                key,
                label: m.short_label(info.flags.multi).to_string(),
                tint,
            });
            if chips.len() >= 4 {
                break;
            }
        }

        // Concise 2nd-line subtitle for Training Setup card
        let sq_style = self.cfg.square_material().label();
        let audio_set = self
            .cfg
            .get_str_list("AUDIO1_SETS")
            .first()
            .map(|x| capitalize_words(x))
            .unwrap_or_else(|| "Letters".into());
        let setup_subtitle = if mods.contains(&Modality::Audio) {
            format!("{}  ·  Audio: {}", sq_style, audio_set)
        } else {
            format!("{}  ·  {}", sq_style, info.long_name)
        };

        let key_tags: Vec<String> = mods
            .iter()
            .filter_map(|m| m.key_name().map(|kn| key_code_label(self.cfg.get_int(kn))))
            .take(3)
            .collect();
        let key_summary = if key_tags.is_empty() {
            "0-9".into()
        } else {
            key_tags.join(" / ")
        };

        (chips, setup_subtitle, key_summary)
    }

    fn refresh_setup_thumbs(&mut self) {
        let dark = self.cfg.black_background();
        let tint = if dark { [147, 197, 253] } else { [37, 99, 235] };
        let packs = self.res.sprite_pack_names();
        self.setup_pack_thumbs = packs
            .into_iter()
            .map(|p| {
                let handles = self.sprites.pack_thumbnails(&p, tint, &self.res);
                (p, handles)
            })
            .collect();
        self.setup_shaded_sample = self.sprites.shaded_square(1, &self.res);
    }

    fn open_setup(&mut self, tab: SetupTab) {
        if self.cfg.jaeggi_mode() {
            self.notice = "Disable Jaeggi Mode in Settings to change training setup.".into();
            return;
        }
        self.notice.clear();
        self.help_open = false;
        self.refresh_setup_thumbs();
        let st = SetupDialogState::from_app(tab, self.mode_id, &self.cfg, &self.modes, &self.res);
        self.screen = Screen::Setup(st);
    }

    fn open_settings(&mut self) {
        self.notice.clear();
        self.help_open = false;
        let fname = self
            .config_path()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("config.ini")
            .to_string();
        let st = SettingsScreenState::new(&self.user, fname, &self.cfg.raw, &self.res);
        self.screen = Screen::Settings(st);
    }

    fn start_session(&mut self) {
        self.audio.stop_music();
        self.help_open = false;
        self.notice.clear();
        self.banner = None;
        self.session_number += 1;
        let sess = GameSession::start(
            self.mode_id,
            self.back,
            self.ticks_per_trial,
            self.total_trials,
            self.manual,
            self.session_number,
            &self.cfg,
            &self.modes,
            &self.res,
            &self.audio,
        );
        self.live_drawable_items.clear();
        self.screen = Screen::Playing(sess);
    }

    fn refresh_live_drawables(&mut self) {
        let Screen::Playing(ref sess) = self.screen else {
            return;
        };
        let items = sess.active_visual_items(&self.cfg);
        let sq_mat = self.cfg.square_material();
        let pal = theme::palette_for(self.cfg.ui_theme());
        let is_single_color_pos = !sess.modalities.contains(&Modality::Color) && sess.flags.multi <= 1;

        let mut out = Vec::with_capacity(items.len());
        for it in items {
            let mut rgba = self.cfg.stimulus_color(it.color_id);
            // In Soft Ceramic / Focus Dot mode for single-color Position N-Back, harmonize the primary tile/dot with the active theme!
            if is_single_color_pos && it.color_id == 1 && it.vis_id == 0 {
                if sq_mat == SquareMaterial::Ceramic {
                    let c = pal.stimulus_primary;
                    rgba = [
                        (c.r * 255.0).round() as u8,
                        (c.g * 255.0).round() as u8,
                        (c.b * 255.0).round() as u8,
                        255,
                    ];
                } else if sq_mat == SquareMaterial::FocusDot {
                    // Low-glare high-contrast ink dot (soft charcoal on light themes, soft crisp light on dark themes)
                    let c = pal.text;
                    rgba = [
                        (c.r * 255.0).round() as u8,
                        (c.g * 255.0).round() as u8,
                        (c.b * 255.0).round() as u8,
                        235,
                    ];
                }
            }
            let image = if it.text.is_some() {
                None
            } else if it.vis_id > 0 {
                sess.sprite_paths
                    .get((it.vis_id - 1) as usize)
                    .and_then(|p| self.sprites.tinted_sprite(p, [rgba[0], rgba[1], rgba[2]]))
            } else if sq_mat == SquareMaterial::Shaded {
                self.sprites.shaded_square(it.color_id, &self.res)
            } else {
                None
            };
            out.push(DrawableStimulus {
                position: it.position,
                color: rgba,
                text: it.text,
                image,
            });
        }
        self.live_drawable_items = out;
    }

    fn complete_session(&mut self, sess: GameSession) {
        let outcome = sess.evaluate(&self.cfg, self.fallback_progress);
        let is_practice = std::mem::take(&mut self.practice_next);

        let rec_for_dp = if is_practice {
            Some(crate::stats::build_session_record(
                &self.user,
                &self.modes,
                &sess,
                &outcome,
            ))
        } else {
            let jsonl_path = self.jsonl_path();
            let _ = self
                .stats
                .record_session_unified(&jsonl_path, &self.user, &self.modes, &sess, &outcome);

            if !sess.manual {
                self.back = outcome.new_back;
                self.fallback_progress = outcome.new_progress;
                self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
            }
            self.stats.records.last().cloned()
        };

        if !is_practice {
            if outcome.play_applause {
                if let Some(ref p) = self.res.applause {
                    self.audio
                        .play_sfx(p.clone(), self.cfg.get_float("SFX_VOLUME"), StereoPan::Center);
                }
            }
            if let Some(tier) = outcome.music_tier {
                if let Some(tracks) = self.res.music.get(tier) {
                    let mut rng = rand::thread_rng();
                    if let Some(track) = tracks.choose(&mut rng) {
                        self.audio
                            .play_music(track.clone(), self.cfg.get_float("MUSIC_VOLUME"));
                    }
                }
            }
        }

        let micro_insight = if is_practice {
            "Practice session — not saved to history or level progression.".into()
        } else {
            self.stats.build_post_session_highlights(
                sess.mode_id,
                &outcome,
                &sess,
                self.cfg.threshold_advance(),
                self.cfg.daily_goal_sessions(),
            )
        };

        let mut detail = outcome.detail.clone();
        if let Some(rec) = rec_for_dp {
            let mut dp_parts = Vec::new();
            if let Some(c) = rec.stream_counts("position1") {
                dp_parts.push(format!("Pos {:.2}", c.d_prime()));
            }
            if let Some(c) = rec.stream_counts("audio") {
                dp_parts.push(format!("Aud {:.2}", c.d_prime()));
            }
            if let Some(c) = rec.stream_counts("color") {
                dp_parts.push(format!("Col {:.2}", c.d_prime()));
            }
            if let Some(c) = rec.stream_counts("image") {
                dp_parts.push(format!("Img {:.2}", c.d_prime()));
            }
            if let Some(c) = rec.stream_counts("audio2") {
                dp_parts.push(format!("Aud2 {:.2}", c.d_prime()));
            }
            if !dp_parts.is_empty() {
                detail.push_str(&format!("   ·   d′ {}", dp_parts.join(" · ")));
            }
        }

        let (headline, tone) = if is_practice {
            (
                "Practice Session Complete (Not Saved)".to_string(),
                crate::engine::BannerTone::Neutral,
            )
        } else {
            (outcome.headline, outcome.tone)
        };

        self.banner = Some(SessionBanner {
            headline,
            detail,
            micro_insight,
            tone,
            can_replay: !is_practice,
        });
        self.live_drawable_items.clear();
        self.screen = Screen::Dashboard;
    }

    fn switch_user(&mut self, new_user: String) {
        self.audio.stop_music();
        self.user = new_user;
        let cfg_p = self.config_path();
        self.cfg = AppConfig::load(&cfg_p, &self.user);
        let stats_p = self.stats_path();
        let jsonl_p = self.jsonl_path();
        self.stats = StatsStore::load_unified(
            &jsonl_p,
            &stats_p,
            &self.user,
            self.cfg.get_int("ROLLOVER_HOUR").max(0) as u32,
        );
        self.manual = if self.cfg.jaeggi_mode() {
            false
        } else {
            self.cfg.get_bool("MANUAL")
        };
        if !self.cfg.jaeggi_mode() {
            if let Some(last) = self.stats.full_history.last() {
                if self.modes.contains(last.mode) {
                    self.mode_id = last.mode;
                }
            } else {
                let gm = self.cfg.get_int("GAME_MODE").max(0) as u32;
                self.mode_id = if self.modes.contains(gm) { gm } else { 2 };
            }
        } else {
            self.mode_id = 2;
        }
        self.banner = None;
        self.notice.clear();
        self.sync_mode_parameters(true);
        self.screen = Screen::Dashboard;
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Tick => match &mut self.screen {
                Screen::Playing(sess) => {
                    let prev_vis = sess.stimulus_visible;
                    let prev_trial = sess.trial_number;
                    let finished = sess.tick(&self.cfg, &self.audio);
                    if finished {
                        if let Screen::Playing(done_sess) =
                            std::mem::replace(&mut self.screen, Screen::Dashboard)
                        {
                            self.complete_session(done_sess);
                        }
                    } else if sess.stimulus_visible != prev_vis || sess.trial_number != prev_trial {
                        self.refresh_live_drawables();
                    }
                }
                Screen::Saccadic(sacc) => {
                    if sacc.tick() {
                        self.screen = Screen::Dashboard;
                    }
                }
                _ => {}
            },
            Message::GamePause => {
                if let Screen::Playing(sess) = &mut self.screen {
                    sess.toggle_pause();
                }
            }
            Message::GameToggleZen => {
                if let Screen::Playing(sess) = &mut self.screen {
                    sess.hide_text = !sess.hide_text;
                }
            }
            Message::GameCancel => {
                if let Screen::Playing(_) = self.screen {
                    self.session_number = self.session_number.saturating_sub(1);
                    self.live_drawable_items.clear();
                    self.screen = Screen::Dashboard;
                }
            }
            Message::Dashboard(dmsg) => {
                // Prevent accidental screen jumps caused by OS mouse events right after window drag/resize
                let is_nav = matches!(
                    dmsg,
                    DashboardMsg::OpenSetupMode
                        | DashboardMsg::OpenSetupSensory
                        | DashboardMsg::OpenProgress
                        | DashboardMsg::OpenProgressModalities
                        | DashboardMsg::OpenScoringGuide
                        | DashboardMsg::OpenSettings
                        | DashboardMsg::OpenSettingsControls
                        | DashboardMsg::OpenUser
                );
                if is_nav && is_window_transform_guard_active(self.last_window_transform, Instant::now()) {
                    return Task::none();
                }
                match dmsg {
                DashboardMsg::StartSession => self.start_session(),
                DashboardMsg::OpenSetupMode => self.open_setup(SetupTab::Mode),
                DashboardMsg::OpenSetupSensory => {
                    let info = self.modes.get(self.mode_id);
                    let has_vis = info.modalities.iter().any(|m| {
                        matches!(
                            m,
                            Modality::Position1 | Modality::Color | Modality::Image | Modality::VisVis | Modality::Vis1
                        )
                    });
                    self.open_setup(if has_vis { SetupTab::Visual } else { SetupTab::Audio });
                }
                DashboardMsg::OpenProgress => {
                    self.help_open = false;
                    self.screen = Screen::Graph(GraphState::new(self.mode_id, self.manual));
                }
                DashboardMsg::OpenProgressModalities => {
                    self.help_open = false;
                    let mut st = GraphState::new(self.mode_id, self.manual);
                    st.chart_view = graph::ChartView::Modalities;
                    self.screen = Screen::Graph(st);
                }
                DashboardMsg::OpenScoringGuide => {
                    self.help_open = false;
                    self.screen = Screen::ScoringGuide;
                }
                DashboardMsg::OpenSettings => self.open_settings(),
                DashboardMsg::OpenSettingsControls => {
                    self.open_settings();
                    if let Screen::Settings(ref mut st) = self.screen {
                        st.active_tab = "Controls & Audio".into();
                        st.selected_key = "KEY_POSITION1".into();
                    }
                }
                DashboardMsg::OpenUser => {
                    self.help_open = false;
                    let users = list_users(&self.data_dir);
                    self.screen = Screen::User(UserDialogState::new(users, self.user.clone()));
                }
                DashboardMsg::SetTheme(preset) => {
                    if !self.cfg.jaeggi_ui_force_extra() {
                        self.cfg.set_ui_theme(preset);
                        let _ = self.cfg.save(&self.config_path());
                    }
                }
                DashboardMsg::ToggleHelp => {
                    self.help_open = !self.help_open;
                }
                DashboardMsg::SetManual(en) => {
                    if !self.cfg.jaeggi_mode() && self.manual != en {
                        self.manual = en;
                        self.fallback_progress = 0;
                        if !self.manual {
                            self.sync_mode_parameters(true);
                        }
                    }
                }
                DashboardMsg::TogglePractice => {
                    if !self.cfg.jaeggi_mode() {
                        self.practice_next = !self.practice_next;
                    }
                }
                DashboardMsg::ReplayLastSession => {
                    self.help_open = false;
                    let mut st = GraphState::new(self.mode_id, self.manual);
                    st.chart_view = graph::ChartView::Replay;
                    st.replay_session_idx = 0;
                    // Jump directly to the first error trial of the latest session, if any.
                    let sessions = self.stats.replayable_sessions(st.mode_filter);
                    if let Some(rec) = sessions.first() {
                        let back = rec.back.max(1) as usize;
                        let first_err = rec.trials.iter().enumerate().skip(back).find_map(|(i, tr)| {
                            let matches = rec.trial_matches_at(i);
                            let err = matches.iter().any(|m| !tr.pressed.contains(m))
                                || tr.pressed.iter().any(|p| !matches.contains(p));
                            err.then_some(i)
                        });
                        st.replay_trial_idx =
                            first_err.unwrap_or_else(|| back.min(rec.trials.len().saturating_sub(1)));
                    }
                    self.screen = Screen::Graph(st);
                }
                DashboardMsg::AdjustBack(delta) => {
                    if self.manual {
                        self.back = ((self.back as i32) + delta).max(1) as u32;
                        self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                    }
                }
                DashboardMsg::AdjustTrials(delta) => {
                    if self.manual {
                        self.base_trials = ((self.base_trials as i32) + delta).max(5) as u32;
                        self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                    }
                }
                DashboardMsg::AdjustTicks(delta) => {
                    if self.manual {
                        self.ticks_per_trial = (self.ticks_per_trial + delta).clamp(4, 200);
                    }
                }
                DashboardMsg::AdjustDailyGoal(delta) => {
                    let cur = self.cfg.daily_goal_sessions() as i32;
                    let next = (cur + delta).clamp(1, 30);
                    self.cfg
                        .raw
                        .insert("DAILY_GOAL_SESSIONS".into(), ConfigValue::Int(next));
                    let _ = self.cfg.save(&self.config_path());
                }
                DashboardMsg::CycleFeedbackStyle => {
                    if !self.cfg.jaeggi_ui_force() {
                        let next = match self.cfg.feedback_style() {
                            FeedbackStyle::Classic => FeedbackStyle::Silent,
                            FeedbackStyle::Silent => FeedbackStyle::Edge,
                            FeedbackStyle::Edge => FeedbackStyle::Classic,
                        };
                        self.cfg
                            .raw
                            .insert("FEEDBACK_STYLE".into(), ConfigValue::Str(next.as_str().into()));
                        self.cfg
                            .raw
                            .insert("SHOW_FEEDBACK".into(), ConfigValue::Bool(true));
                        let _ = self.cfg.save(&self.config_path());
                    }
                }
                DashboardMsg::ToggleFocusLeadIn => {
                    if !self.cfg.jaeggi_ui_force_extra() {
                        let next = !self.cfg.focus_lead_in();
                        self.cfg
                            .raw
                            .insert("FOCUS_LEAD_IN".into(), ConfigValue::Bool(next));
                        let _ = self.cfg.save(&self.config_path());
                    }
                }
                DashboardMsg::ToggleZenMode => {
                    if !self.cfg.jaeggi_ui_force_extra() {
                        let next = !self.cfg.zen_mode();
                        self.cfg
                            .raw
                            .insert("HIDE_TEXT".into(), ConfigValue::Bool(next));
                        let _ = self.cfg.save(&self.config_path());
                    }
                }
                DashboardMsg::DismissBanner => {
                    self.banner = None;
                }
                DashboardMsg::OpenUrl(url) => {
                    let _ = open::that(url);
                }
                DashboardMsg::StartSaccadic => {
                    self.help_open = false;
                    self.screen = Screen::Saccadic(SaccadicSession::start(&self.cfg));
                }
                DashboardMsg::ClearTodayStats => {
                    self.stats.clear_today();
                    self.fallback_progress = 0;
                    self.help_open = false;
                }
                }
            },
            Message::Setup(smsg) => {
                if let Screen::Setup(ref mut st) = self.screen {
                    match smsg {
                        SetupMsg::SetTab(t) => st.active_tab = t,
                        SetupMsg::ApplyPreset(p) => st.sel.apply_preset(p),
                        SetupMsg::ToggleCustomDrawer => st.custom_open = !st.custom_open,
                        SetupMsg::ToggleModality(w) => st.sel.toggle_modality(w),
                        SetupMsg::SetMulti(n) => st.sel.set_multi(n),
                        SetupMsg::SetMultiMode(m) => st.multi_mode = m,
                        SetupMsg::ToggleVariable => st.variable_nback = !st.variable_nback,
                        SetupMsg::SetLure(v) => st.lure_chance = v.clamp(0.0, 1.0),
                        SetupMsg::StepLure(d) => st.step_lure(d),
                        SetupMsg::SetTheme(preset) => st.theme_preset = preset,
                        SetupMsg::SetSquareMaterial(mat) => st.square_material = mat,
                        SetupMsg::ToggleAnimate => st.animate_squares = !st.animate_squares,
                        SetupMsg::ToggleGridlines => st.gridlines = !st.gridlines,
                        SetupMsg::ToggleCrosshairs => st.crosshairs = !st.crosshairs,
                        SetupMsg::ToggleFeedback => st.show_feedback = !st.show_feedback,
                        SetupMsg::SetFeedbackStyle(style) => {
                            st.feedback_style = style;
                            st.show_feedback = true;
                        }
                        SetupMsg::ToggleFocusLeadIn => st.focus_lead_in = !st.focus_lead_in,
                        SetupMsg::ToggleHideText => st.hide_text = !st.hide_text,
                        SetupMsg::ToggleImagePack(pack) => {
                            if st.image_selected.contains(&pack) {
                                if st.image_selected.len() > 1 {
                                    st.image_selected.remove(&pack);
                                }
                            } else {
                                st.image_selected.insert(pack);
                            }
                        }
                        SetupMsg::StepSfxVol(d) => {
                            st.sfx_volume =
                                ((st.sfx_volume * 20.0).round() as i32 + d).clamp(0, 20) as f32 / 20.0;
                        }
                        SetupMsg::StepMusicVol(d) => {
                            st.music_volume =
                                ((st.music_volume * 20.0).round() as i32 + d).clamp(0, 20) as f32 / 20.0;
                            self.audio.set_music_volume(st.music_volume);
                        }
                        SetupMsg::ToggleMusic => st.use_music = !st.use_music,
                        SetupMsg::ToggleApplause => st.use_applause = !st.use_applause,
                        SetupMsg::SetChannelPan(ch, pan) => {
                            if ch == 1 {
                                st.chan1 = pan;
                            } else {
                                st.chan2 = pan;
                            }
                        }
                        SetupMsg::ToggleSoundSet(ch, sname) => {
                            let set = if ch == 1 {
                                &mut st.sound1_selected
                            } else {
                                &mut st.sound2_selected
                            };
                            if set.contains(&sname) {
                                if set.len() > 1 {
                                    set.remove(&sname);
                                }
                            } else {
                                set.insert(sname);
                            }
                        }
                        SetupMsg::PreviewSound(sname) => {
                            if let Some(map) = self.res.sounds.get(&sname) {
                                let files: Vec<&PathBuf> = map.values().collect();
                                let mut rng = rand::thread_rng();
                                if let Some(&p) = files.choose(&mut rng) {
                                    self.audio.play_sfx(p.clone(), st.sfx_volume, StereoPan::Center);
                                    st.last_preview = capitalize_words(&sname);
                                }
                            }
                        }
                        SetupMsg::Cancel => {
                            self.screen = Screen::Dashboard;
                        }
                        SetupMsg::Apply => {
                            if let Some(new_mode) = st.resolved_mode_id(&self.modes) {
                                self.mode_id = new_mode;
                                self.cfg.chance_of_interference = st.lure_chance;
                                let raw = &mut self.cfg.raw;
                                raw.insert("GAME_MODE".into(), ConfigValue::Int(new_mode as i32));
                                raw.insert(
                                    "VARIABLE_NBACK".into(),
                                    ConfigValue::Int(i32::from(st.variable_nback)),
                                );
                                raw.insert("MULTI_MODE".into(), ConfigValue::Str(st.multi_mode.clone()));
                                raw.insert(
                                    "DEFAULT_CHANCE_OF_INTERFERENCE".into(),
                                    ConfigValue::Float(st.lure_chance),
                                );
                                raw.insert(
                                    "UI_THEME".into(),
                                    ConfigValue::Str(st.theme_preset.as_str().into()),
                                );
                                raw.insert(
                                    "BLACK_BACKGROUND".into(),
                                    ConfigValue::Bool(st.theme_preset.is_dark()),
                                );
                                raw.insert(
                                    "SQUARE_MATERIAL".into(),
                                    ConfigValue::Str(st.square_material.as_str().into()),
                                );
                                raw.insert(
                                    "OLD_STYLE_SQUARES".into(),
                                    ConfigValue::Bool(st.square_material == SquareMaterial::Classic),
                                );
                                raw.insert(
                                    "ANIMATE_SQUARES".into(),
                                    ConfigValue::Bool(st.animate_squares),
                                );
                                raw.insert("GRIDLINES".into(), ConfigValue::Bool(st.gridlines));
                                raw.insert("CROSSHAIRS".into(), ConfigValue::Bool(st.crosshairs));
                                raw.insert(
                                    "SHOW_FEEDBACK".into(),
                                    ConfigValue::Bool(st.show_feedback),
                                );
                                raw.insert(
                                    "FEEDBACK_STYLE".into(),
                                    ConfigValue::Str(st.feedback_style.as_str().into()),
                                );
                                raw.insert(
                                    "FOCUS_LEAD_IN".into(),
                                    ConfigValue::Bool(st.focus_lead_in),
                                );
                                raw.insert(
                                    "HIDE_TEXT".into(),
                                    ConfigValue::Bool(st.hide_text),
                                );
                                raw.insert(
                                    "IMAGE_SETS".into(),
                                    ConfigValue::StrList(st.image_selected.iter().cloned().collect()),
                                );
                                raw.insert("SFX_VOLUME".into(), ConfigValue::Float(st.sfx_volume));
                                raw.insert("MUSIC_VOLUME".into(), ConfigValue::Float(st.music_volume));
                                raw.insert("USE_MUSIC".into(), ConfigValue::Bool(st.use_music));
                                raw.insert("USE_APPLAUSE".into(), ConfigValue::Bool(st.use_applause));
                                raw.insert(
                                    "AUDIO1_SETS".into(),
                                    ConfigValue::StrList(st.sound1_selected.iter().cloned().collect()),
                                );
                                raw.insert(
                                    "AUDIO2_SETS".into(),
                                    ConfigValue::StrList(st.sound2_selected.iter().cloned().collect()),
                                );
                                raw.insert("CHANNEL_AUDIO1".into(), ConfigValue::Str(st.chan1.clone()));
                                raw.insert("CHANNEL_AUDIO2".into(), ConfigValue::Str(st.chan2.clone()));

                                let _ = self.cfg.save(&self.config_path());
                                self.sync_mode_parameters(true);
                                self.screen = Screen::Dashboard;
                            }
                        }
                    }
                }
            }
            Message::Settings(smsg) => {
                let mut save_vals = None;
                let mut close = false;
                if let Screen::Settings(ref mut st) = self.screen {
                    match smsg {
                        SettingsMsg::Cancel => close = true,
                        SettingsMsg::SaveAndApply => {
                            save_vals = Some(st.values.clone());
                            close = true;
                        }
                        other => st.handle_msg(other, &self.modes),
                    }
                }
                if let Some(mut new_vals) = save_vals {
                    // Keep UI_THEME <-> BLACK_BACKGROUND synchronized if either was changed in Settings
                    let prev_theme = self.cfg.get_str("UI_THEME").to_string();
                    let prev_dark = self.cfg.get_bool("BLACK_BACKGROUND");
                    let next_theme = new_vals.get("UI_THEME").map(|v| v.as_str().to_string()).unwrap_or_default();
                    let next_dark = new_vals.get("BLACK_BACKGROUND").map(|v| v.as_bool()).unwrap_or(false);
                    if next_theme != prev_theme {
                        let p = ThemePreset::from_str(&next_theme);
                        new_vals.insert("BLACK_BACKGROUND".into(), ConfigValue::Bool(p.is_dark()));
                    } else if next_dark != prev_dark {
                        new_vals.insert(
                            "UI_THEME".into(),
                            ConfigValue::Str(if next_dark { "dark" } else { "light" }.into()),
                        );
                    }
                    self.cfg.raw = new_vals;
                    self.cfg.chance_of_interference = self.cfg.get_float("DEFAULT_CHANCE_OF_INTERFERENCE");
                    let _ = self.cfg.save(&self.config_path());

                    let gm = self.cfg.get_int("GAME_MODE").max(0) as u32;
                    if self.modes.contains(gm) {
                        self.mode_id = gm;
                    }
                    self.manual = if self.cfg.jaeggi_mode() {
                        false
                    } else {
                        self.cfg.get_bool("MANUAL")
                    };
                    let stats_p = self.stats_path();
                    let jsonl_p = self.jsonl_path();
                    self.stats = StatsStore::load_unified(
                        &jsonl_p,
                        &stats_p,
                        &self.user,
                        self.cfg.get_int("ROLLOVER_HOUR").max(0) as u32,
                    );
                    self.sync_mode_parameters(true);

                    let want_fs = self.cfg.jaeggi_ui_force_extra() || self.cfg.get_bool("WINDOW_FULLSCREEN");
                    if want_fs != self.fullscreen {
                        self.fullscreen = want_fs;
                        let mode = if want_fs {
                            iced::window::Mode::Fullscreen
                        } else {
                            iced::window::Mode::Windowed
                        };
                        self.screen = Screen::Dashboard;
                        return iced::window::get_latest()
                            .and_then(move |id| iced::window::change_mode(id, mode));
                    }
                }
                if close {
                    self.screen = Screen::Dashboard;
                }
            }
            Message::Graph(gmsg) => {
                let mut clip_task: Option<Task<Message>> = None;
                let data_dir = self.data_dir.clone();
                let user = self.user.clone();
                let jsonl_p = self.jsonl_path();
                if let Screen::Graph(ref mut st) = self.screen {
                    match gmsg {
                        GraphMsg::SetView(v) => {
                            st.chart_view = v;
                            st.hover_idx = None;
                        }
                        GraphMsg::SetMode(m) => {
                            st.mode_filter = m;
                            st.config_filter = None;
                            st.hover_idx = None;
                            st.replay_session_idx = 0;
                            st.replay_trial_idx = 0;
                        }
                        GraphMsg::SetRange(r) => {
                            st.range = r;
                            st.hover_idx = None;
                        }
                        GraphMsg::SetKind(k) => {
                            st.kind = k;
                            st.config_filter = None;
                            st.hover_idx = None;
                        }
                        GraphMsg::SetConfig(c) => {
                            st.config_filter = c;
                            st.hover_idx = None;
                        }
                        GraphMsg::HoverPoint(idx) => {
                            st.hover_idx = idx;
                        }
                        GraphMsg::SelectReplaySession(idx) => {
                            st.replay_session_idx = idx;
                            st.replay_trial_idx = 0;
                        }
                        GraphMsg::SelectReplayTrial(idx) => {
                            st.replay_trial_idx = idx;
                        }
                        GraphMsg::StepReplayTrial(delta) => {
                            let sessions = self.stats.replayable_sessions(st.mode_filter);
                            if let Some(rec) = sessions.get(st.replay_session_idx) {
                                let max_i = rec.trials.len().saturating_sub(1) as i32;
                                st.replay_trial_idx =
                                    ((st.replay_trial_idx as i32) + delta).clamp(0, max_i) as usize;
                            }
                        }
                        GraphMsg::ExportSessionsCsv => {
                            st.status = Some(write_export_file(
                                &data_dir,
                                &user,
                                "sessions",
                                "csv",
                                &self.stats.sessions_csv(),
                            ));
                        }
                        GraphMsg::ExportTrialsCsv => {
                            st.status = Some(write_export_file(
                                &data_dir,
                                &user,
                                "trials",
                                "csv",
                                &self.stats.trials_csv(),
                            ));
                        }
                        GraphMsg::ExportBackup => {
                            st.status = Some(write_export_file(
                                &data_dir,
                                &user,
                                "backup",
                                "jsonl",
                                &self.stats.backup_jsonl(),
                            ));
                        }
                        GraphMsg::ImportBackups => {
                            let import_dir = data_dir.join("import");
                            let _ = std::fs::create_dir_all(&import_dir);
                            let mut files = Vec::new();
                            if let Ok(rd) = std::fs::read_dir(&import_dir) {
                                for entry in rd.flatten() {
                                    let p = entry.path();
                                    let supported = p
                                        .extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| {
                                            e.eq_ignore_ascii_case("jsonl")
                                                || e.eq_ignore_ascii_case("json")
                                                || e.eq_ignore_ascii_case("csv")
                                        })
                                        .unwrap_or(false);
                                    if supported {
                                        files.push(p);
                                    }
                                }
                            }
                            files.sort();
                            if files.is_empty() {
                                st.status = Some(format!(
                                    "No .jsonl / .json / .csv files found in {}",
                                    import_dir.display()
                                ));
                            } else {
                                let mut total_added = 0usize;
                                let mut total_skipped = 0usize;
                                let mut errs = 0usize;
                                for p in &files {
                                    let fname = p
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("import.jsonl");
                                    match std::fs::read_to_string(p)
                                        .map_err(|e| e.to_string())
                                        .and_then(|c| {
                                            self.stats.import_any(&jsonl_p, fname, &c, &user)
                                        }) {
                                        Ok((a, s)) => {
                                            total_added += a;
                                            total_skipped += s;
                                        }
                                        Err(_) => errs += 1,
                                    }
                                }
                                st.status = Some(format!(
                                    "Imported {} new session{} from {} file{} ({} skipped{}).",
                                    total_added,
                                    if total_added == 1 { "" } else { "s" },
                                    files.len(),
                                    if files.len() == 1 { "" } else { "s" },
                                    total_skipped,
                                    if errs > 0 { format!(", {} failed", errs) } else { String::new() }
                                ));
                            }
                        }
                        GraphMsg::OpenDataFolder => {
                            let _ = open::that(&data_dir);
                            st.status = Some(format!("Opened {}", data_dir.display()));
                        }
                        GraphMsg::CopyTodayLog => {
                            let txt = self.stats.today_training_log(&self.modes);
                            st.status = Some("Copied today's training log to clipboard.".into());
                            clip_task = Some(iced::clipboard::write(txt));
                        }
                        GraphMsg::Close => self.screen = Screen::Dashboard,
                    }
                }
                if let Some(t) = clip_task {
                    return t;
                }
            }
            Message::ScoringGuide(ScoringGuideMsg::Close) => {
                self.screen = Screen::Dashboard;
            }
            Message::User(umsg) => {
                let mut switch_to = None;
                if let Screen::User(ref mut st) = self.screen {
                    match umsg {
                        UserMsg::Select(u) => switch_to = Some(u),
                        UserMsg::NewNameChanged(s) => {
                            st.new_name = s;
                            st.error.clear();
                        }
                        UserMsg::CreateNew => {
                            let clean: String = st
                                .new_name
                                .trim()
                                .chars()
                                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                                .collect();
                            if clean.is_empty() {
                                st.error = "Enter letters, numbers, '-' or '_'.".into();
                            } else {
                                switch_to = Some(clean);
                            }
                        }
                        UserMsg::Close => self.screen = Screen::Dashboard,
                    }
                }
                if let Some(u) = switch_to {
                    self.switch_user(u);
                }
            }
            Message::AppEvent(ev) => {
                return self.handle_event(ev);
            }
        }
        Task::none()
    }

    fn handle_event(&mut self, ev: Event) -> Task<Message> {
        match ev {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                ..
            }) => {
                return self.handle_key_press(key, physical_key, modifiers);
            }
            Event::Window(window::Event::Moved(_)) => {
                self.last_window_transform = Some(Instant::now());
            }
            Event::Window(window::Event::Resized(size)) => {
                self.last_window_transform = Some(Instant::now());
                self.win_width = size.width;
                self.win_height = size.height;
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.cursor_y = position.y;
            }
            Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                if let Screen::Playing(ref mut sess) = self.screen {
                    if is_game_board_mouse_click(self.cursor_y)
                        && self.cfg.enable_mouse()
                        && sess.modalities.len() == 2
                        && !sess.modalities.contains(&Modality::Arithmetic)
                    {
                        let pressed_mod = match btn {
                            mouse::Button::Left => Some(sess.modalities[0]),
                            mouse::Button::Right => Some(sess.modalities[1]),
                            _ => None,
                        };
                        if let Some(m) = pressed_mod {
                            if sess.press_modality(m) {
                                play_input_click_if_enabled(sess, m, &self.cfg, &self.audio);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn handle_key_press(
        &mut self,
        key: Key,
        physical_key: Physical,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        let phys_is = |c: Code| matches!(physical_key, Physical::Code(x) if x == c);
        match &mut self.screen {
            Screen::Dashboard => {
                if !dashboard_shortcut_allowed(modifiers) {
                    return Task::none();
                }
                match key.as_ref() {
                Key::Named(Named::Space) => self.start_session(),
                Key::Named(Named::Escape) => {
                    if self.help_open {
                        self.help_open = false;
                    } else {
                        return iced::exit();
                    }
                }
                Key::Character(s) if s.eq_ignore_ascii_case("x") => {
                    return iced::exit();
                }
                Key::Character(s) if s.eq_ignore_ascii_case("c") => {
                    self.open_setup(SetupTab::Mode);
                }
                Key::Character(s) if s.eq_ignore_ascii_case("i") => {
                    self.open_setup(SetupTab::Visual);
                }
                Key::Character(s) if s.eq_ignore_ascii_case("s") => {
                    self.open_setup(SetupTab::Audio);
                }
                Key::Character(s) if s.eq_ignore_ascii_case("g") => {
                    self.screen = Screen::Graph(GraphState::new(self.mode_id, self.manual));
                }
                Key::Character(s) if s.eq_ignore_ascii_case("o") => {
                    self.open_settings();
                }
                Key::Character(s) if s.eq_ignore_ascii_case("u") => {
                    let users = list_users(&self.data_dir);
                    self.screen = Screen::User(UserDialogState::new(users, self.user.clone()));
                }
                Key::Character(s) if s.eq_ignore_ascii_case("m") => {
                    if !self.cfg.jaeggi_mode() {
                        self.manual = !self.manual;
                        self.fallback_progress = 0;
                        if !self.manual {
                            self.sync_mode_parameters(true);
                        }
                    }
                }
                Key::Character(s) if s.eq_ignore_ascii_case("h") => {
                    self.help_open = false;
                    self.screen = Screen::ScoringGuide;
                }
                Key::Character(s) if s.eq_ignore_ascii_case("e") => {
                    self.screen = Screen::Saccadic(SaccadicSession::start(&self.cfg));
                }
                Key::Named(Named::F1) if self.manual => {
                    self.back = self.back.saturating_sub(1).max(1);
                    self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                }
                Key::Named(Named::F2) if self.manual => {
                    self.back += 1;
                    self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                }
                Key::Named(Named::F3) if self.manual => {
                    self.base_trials = self.base_trials.saturating_sub(5).max(5);
                    self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                }
                Key::Named(Named::F4) if self.manual => {
                    self.base_trials += 5;
                    self.total_trials = self.cfg.calc_trials_total(self.base_trials, self.back);
                }
                Key::Named(Named::F5) if self.manual => {
                    self.ticks_per_trial = (self.ticks_per_trial + 1).clamp(4, 200);
                }
                Key::Named(Named::F6) if self.manual => {
                    self.ticks_per_trial = (self.ticks_per_trial - 1).clamp(4, 200);
                }
                _ if phys_is(Code::Space) => self.start_session(),
                _ if phys_is(Code::Escape) => {
                    if self.help_open {
                        self.help_open = false;
                    } else {
                        return iced::exit();
                    }
                }
                _ => {}
                }
            },
            Screen::Setup(st) => match key.as_ref() {
                Key::Named(Named::Escape) => self.screen = Screen::Dashboard,
                Key::Named(Named::Tab) => st.active_tab = st.active_tab.next(),
                Key::Named(Named::Enter) => {
                    let _ = self.update(Message::Setup(SetupMsg::Apply));
                }
                _ if phys_is(Code::Escape) => self.screen = Screen::Dashboard,
                _ => {}
            },
            Screen::Settings(st) => {
                if st.capturing_key.is_some() {
                    if matches!(key.as_ref(), Key::Named(Named::Escape)) || phys_is(Code::Escape) {
                        st.capturing_key = None;
                    } else if let Some(code) = resolve_key_code(&key, physical_key) {
                        // Reserved keys: X (120), P (112), F8 (65477), F10 (65479)
                        if !matches!(code, 120 | 112 | 65477 | 65479) {
                            st.apply_captured_key(code);
                        } else {
                            st.status = "That key is reserved (ESC, X, P, F8, F10).".into();
                        }
                    }
                    return Task::none();
                }
                match key.as_ref() {
                    Key::Named(Named::Escape) => self.screen = Screen::Dashboard,
                    Key::Character(s) if s.eq_ignore_ascii_case("s") && modifiers.command() => {
                        return self.update(Message::Settings(SettingsMsg::SaveAndApply));
                    }
                    _ if phys_is(Code::Escape) => self.screen = Screen::Dashboard,
                    _ => {}
                }
            }
            Screen::Graph(st) => match key.as_ref() {
                Key::Named(Named::Escape) => self.screen = Screen::Dashboard,
                Key::Named(Named::Tab) => {
                    st.chart_view = st.chart_view.next();
                }
                Key::Named(Named::ArrowLeft) if st.chart_view == graph::ChartView::Replay => {
                    st.replay_trial_idx = st.replay_trial_idx.saturating_sub(1);
                }
                Key::Named(Named::ArrowRight) if st.chart_view == graph::ChartView::Replay => {
                    let sessions = self.stats.replayable_sessions(st.mode_filter);
                    if let Some(rec) = sessions.get(st.replay_session_idx) {
                        let max_i = rec.trials.len().saturating_sub(1);
                        st.replay_trial_idx = (st.replay_trial_idx + 1).min(max_i);
                    }
                }
                _ if phys_is(Code::Escape) => self.screen = Screen::Dashboard,
                _ => {}
            },
            Screen::ScoringGuide | Screen::User(_) => {
                if matches!(key.as_ref(), Key::Named(Named::Escape)) || phys_is(Code::Escape) {
                    self.screen = Screen::Dashboard;
                }
            }
            Screen::Saccadic(_) => {
                if is_exit_key(&key, physical_key)
                    || matches!(key.as_ref(), Key::Named(Named::Space))
                    || phys_is(Code::Space)
                    || matches!(key.as_ref(), Key::Character(s) if s.eq_ignore_ascii_case("e"))
                {
                    self.screen = Screen::Dashboard;
                }
            }
            Screen::Playing(sess) => {
                if is_exit_key(&key, physical_key) {
                    self.session_number = self.session_number.saturating_sub(1);
                    self.live_drawable_items.clear();
                    self.screen = Screen::Dashboard;
                    return Task::none();
                }
                if matches!(key.as_ref(), Key::Character(s) if s.eq_ignore_ascii_case("p"))
                    || phys_is(Code::KeyP)
                {
                    sess.toggle_pause();
                    return Task::none();
                }
                if matches!(key.as_ref(), Key::Named(Named::F8)) || phys_is(Code::F8) {
                    sess.hide_text = !sess.hide_text;
                    return Task::none();
                }
                match key.as_ref() {
                    Key::Named(Named::Backspace) => {
                        sess.pop_arithmetic_char();
                    }
                    Key::Named(Named::Delete) => {
                        sess.clear_arithmetic();
                    }
                    _ => {
                        if let Some(code) = resolve_key_code(&key, physical_key) {
                            if sess.flags.selfpaced && code == self.cfg.get_int("KEY_ADVANCE") {
                                sess.advance_selfpaced();
                                return Task::none();
                            }
                            for &m in &sess.modalities.clone() {
                                if let Some(kn) = m.key_name() {
                                    if code == self.cfg.get_int(kn) && sess.press_modality(m) {
                                        play_input_click_if_enabled(sess, m, &self.cfg, &self.audio);
                                    }
                                }
                            }
                        }
                        if let Some(ch) = arithmetic_char_from_key(&key, physical_key) {
                            sess.push_arithmetic_char(ch);
                        }
                    }
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let theme_preset = self.cfg.ui_theme();
        let dark = theme_preset.is_dark();
        let pal = theme::palette_for(theme_preset);

        match &self.screen {
            Screen::Dashboard => {
                let info = self.modes.get(self.mode_id);
                let v_prefix = if self.cfg.get_int("VARIABLE_NBACK") != 0 {
                    "V. "
                } else {
                    ""
                };
                let mode_title = format!("{} {}{}-Back", info.long_name, v_prefix, self.back);
                let (modality_chips, setup_subtitle, key_summary) = self.build_dashboard_chips();
                let data = DashboardViewData {
                    user: &self.user,
                    dark,
                    jaeggi_mode: self.cfg.jaeggi_mode(),
                    ui_forced: self.cfg.jaeggi_ui_force(),
                    ui_forced_extra: self.cfg.jaeggi_ui_force_extra(),
                    manual: self.manual,
                    practice_next: self.practice_next,
                    variable_nback: self.cfg.get_int("VARIABLE_NBACK") != 0,
                    crab: info.flags.crab,
                    selfpaced: info.flags.selfpaced,
                    mode_id: self.mode_id,
                    mode_title,
                    sensory_summary: self.build_sensory_summary(),
                    setup_subtitle,
                    key_summary,
                    modality_chips,
                    app_icon: self.app_icon_handle.clone(),
                    theme_preset,
                    square_material: self.cfg.square_material(),
                    gridlines: self.cfg.gridlines(),
                    crosshairs: self.cfg.crosshairs(),
                    shaded_sample: self.setup_shaded_sample.clone(),
                    back: self.back,
                    ticks_per_trial: self.ticks_per_trial,
                    base_trials: self.base_trials,
                    total_trials: self.total_trials,
                    lure_chance: self.cfg.chance_of_interference,
                    next_session_num: self.session_number + 1,
                    fallback_slots: self.cfg.get_int("THRESHOLD_FALLBACK_SESSIONS").saturating_sub(1).max(0) as u32,
                    fallback_progress: self.fallback_progress,
                    threshold_advance: self.cfg.threshold_advance(),
                    threshold_fallback: self.cfg.threshold_fallback(),
                    daily_goal: self.cfg.daily_goal_sessions(),
                    feedback_style: self.cfg.feedback_style(),
                    focus_lead_in: self.cfg.focus_lead_in(),
                    zen_mode: self.cfg.zen_mode(),
                    has_morse: self.cfg.get_str_list("AUDIO1_SETS").iter().any(|s| s == "morse")
                        || self.cfg.get_str_list("AUDIO2_SETS").iter().any(|s| s == "morse"),
                    fullscreen: self.fullscreen,
                    help_open: self.help_open,
                    notice: &self.notice,
                    banner: self.banner.as_ref(),
                    stats: &self.stats,
                    modes: &self.modes,
                    win_width: self.win_width,
                };
                dashboard::view(&data, pal).map(Message::Dashboard)
            }
            Screen::Setup(st) => setup::view(
                st,
                &self.cfg,
                &self.modes,
                &self.res,
                &self.setup_pack_thumbs,
                self.setup_shaded_sample.clone(),
                pal,
            )
            .map(Message::Setup),
            Screen::Settings(st) => settings::view(st, &self.modes, pal).map(Message::Settings),
            Screen::Graph(st) => graph::view(
                st,
                &self.stats,
                &self.modes,
                GraphThresholds {
                    adv_th: self.cfg.threshold_advance(),
                    flb_th: self.cfg.threshold_fallback(),
                    adv_std: self.cfg.get_int("THRESHOLD_ADVANCE"),
                    adv_jaeggi: self.cfg.get_int("JAEGGI_ADVANCE"),
                },
                pal,
            )
            .map(Message::Graph),
            Screen::ScoringGuide => scoring_guide::view(
                &ScoringGuideData {
                    jaeggi_scoring: self.cfg.jaeggi_scoring(),
                    jaeggi_mode: self.cfg.jaeggi_mode(),
                    adv_th: self.cfg.threshold_advance(),
                    flb_th: self.cfg.threshold_fallback(),
                    flb_sessions: self.cfg.get_int("THRESHOLD_FALLBACK_SESSIONS").max(1) as u32,
                    lure_chance: self.cfg.chance_of_interference,
                },
                pal,
            )
            .map(Message::ScoringGuide),
            Screen::User(st) => user::view(st, pal).map(Message::User),
            Screen::Saccadic(sacc) => container(view_saccadic(pal, sacc.on_right, sacc.remaining))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::bg_style(pal))
                .into(),
            Screen::Playing(sess) => self.view_game(sess, pal),
        }
    }

    fn view_game<'a>(&'a self, sess: &'a GameSession, pal: theme::Palette) -> Element<'a, Message> {
        let info = self.modes.get(sess.mode_id);
        let dark = self.cfg.black_background();

        let feedback_style = self.cfg.feedback_style();
        let show_fb = self.cfg.show_feedback();
        let focus_lead = self.cfg.focus_lead_in();
        let edge_feedback = if show_fb && feedback_style == FeedbackStyle::Edge {
            sess.peripheral_feedback()
        } else {
            PeripheralFeedback::None
        };
        let lead_in_text = if focus_lead {
            format!(
                "Focus on +   ·   {} {}-Back   ·   Ready in {}",
                info.long_name,
                sess.back,
                sess.lead_in_countdown()
            )
        } else {
            format!("Get ready... {} {}-Back", info.long_name, sess.back)
        };

        let field_canvas = view_game_field(GameFieldData {
            dark,
            pal,
            gridlines: self.cfg.gridlines(),
            crosshairs: self.cfg.crosshairs(),
            field_expand: self.cfg.jaeggi_ui_force_extra() || self.cfg.get_bool("FIELD_EXPAND"),
            square_material: self.cfg.square_material(),
            old_style_squares: self.cfg.old_style_squares(),
            sharp_corners: self.cfg.old_style_sharp_corners(),
            animate: self.cfg.animate_squares(),
            age_sec: sess.animation_age_sec(),
            items: &self.live_drawable_items,
            variable_n: sess.current_stim.variable_n,
            paused: sess.paused,
            hide_text: sess.hide_text,
            fallback_slots: self.cfg.get_int("THRESHOLD_FALLBACK_SESSIONS").saturating_sub(1).max(0) as u32,
            fallback_progress: self.fallback_progress,
            show_lead_in: sess.in_lead_in,
            focus_lead_in: focus_lead,
            lead_in_progress: sess.lead_in_progress(),
            lead_in_text,
            edge_feedback,
            trial_progress: if sess.in_lead_in {
                0.0
            } else {
                sess.trial_number as f32 / sess.num_trials_total.max(1) as f32
            },
            win_width: self.win_width,
            win_height: self.win_height,
        });

        // Top HUD bar — even in Zen HUD (F8), ALWAYS keep quiet exit/pause/restore controls so user is NEVER trapped!
        let trials_rem = sess.num_trials_total.saturating_sub(sess.trial_number);
        let top_hud = if sess.hide_text {
            container(
                row![
                    Space::with_width(Length::Fill),
                    button(text("Show HUD (F8)").size(11.5).color(pal.text_muted))
                        .padding([4, 9])
                        .style(theme::ghost_btn_style(pal, 6.0))
                        .on_press(Message::GameToggleZen),
                    button(
                        text(if sess.paused { "Resume (P)" } else { "Pause (P)" })
                            .size(11.5)
                            .color(pal.text_muted)
                    )
                    .padding([4, 9])
                    .style(theme::ghost_btn_style(pal, 6.0))
                    .on_press(Message::GamePause),
                    button(text("End (Esc)").size(11.5).color(pal.text_muted))
                        .padding([4, 9])
                        .style(theme::ghost_btn_style(pal, 6.0))
                        .on_press(Message::GameCancel),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 18])
            .width(Length::Fill)
        } else {
            container(
                row![
                    Space::with_width(Length::Fixed(80.0)),
                    text(format!("{} {}-Back", info.long_name, sess.back))
                        .size(15)
                        .color(pal.text_secondary),
                    Space::with_width(Length::Fill),
                    text(if sess.in_lead_in {
                        format!("{} trials", sess.num_trials_total)
                    } else {
                        format!("Trial {} / {}  ({} left)", sess.trial_number, sess.num_trials_total, trials_rem)
                    })
                    .size(12.5)
                    .color(pal.text_muted),
                    Space::with_width(Length::Fixed(16.0)),
                    button(text("Zen (F8)").size(11.5).color(pal.text_muted))
                        .padding([5, 10])
                        .style(theme::ghost_btn_style(pal, 6.0))
                        .on_press(Message::GameToggleZen),
                    button(
                        text(if sess.paused { "Resume (P)" } else { "Pause (P)" })
                            .size(11.5)
                            .color(pal.text_muted)
                    )
                    .padding([5, 10])
                    .style(theme::ghost_btn_style(pal, 6.0))
                    .on_press(Message::GamePause),
                    button(text("End (Esc)").size(11.5).color(pal.text_muted))
                        .padding([5, 10])
                        .style(theme::ghost_btn_style(pal, 6.0))
                        .on_press(Message::GameCancel),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 20])
            .width(Length::Fill)
        };

        // In Zen HUD (HIDE_TEXT = True), overlay top-right controls over the full-window board so
        // the 3x3 grid and breathing halo sit at the exact geometric center of the window.
        if sess.hide_text {
            let stage = iced::widget::Stack::new()
                .push(field_canvas)
                .push(
                    container(top_hud)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_y(Alignment::Start),
                )
                .width(Length::Fill)
                .height(Length::Fill);
            return container(stage)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::game_stage_style(pal))
                .into();
        }

        // Bottom live input prompt bar (Normal HUD: full left/right-click & hotkey prompts)
        let classic_colors = show_fb && feedback_style == FeedbackStyle::Classic;
        let col_ok = rgba_u8(self.cfg.get_color("COLOR_LABEL_CORRECT"));
        let col_oops = rgba_u8(self.cfg.get_color("COLOR_LABEL_OOPS"));
        let col_bad = rgba_u8(self.cfg.get_color("COLOR_LABEL_INCORRECT"));

        let mut fb_row = row![].spacing(14).align_y(Alignment::Center);
        let two_mouse = self.cfg.enable_mouse()
            && sess.modalities.len() == 2
            && !sess.modalities.contains(&Modality::Arithmetic);

        for (idx, &m) in sess.modalities.iter().enumerate() {
            if m == Modality::Arithmetic {
                let txt = format!("Answer: {}_", sess.arithmetic_buf);
                fb_row = fb_row.push(
                    container(text(txt).size(16).color(pal.accent))
                        .padding([8, 18])
                        .style(theme::card_style(pal, 8.0)),
                );
                continue;
            }

            let key_str = m
                .key_name()
                .map(|kn| key_code_label(self.cfg.get_int(kn)))
                .unwrap_or_default();
            let mouse_pfx = if two_mouse {
                if idx == 0 {
                    "Left-click or "
                } else {
                    "Right-click or "
                }
            } else {
                ""
            };
            let label_txt = format!(
                "{}{}: {} match",
                mouse_pfx,
                key_str,
                m.display_label(info.flags.multi)
            );

            let (is_match, pressed) = sess.live_modality_state(m);
            let flash_active = sess.modality_feedback_flash_active(m);
            let txt_col = if classic_colors && flash_active {
                if is_match {
                    col_ok
                } else {
                    col_bad
                }
            } else if classic_colors && sess.show_missed && is_match && !pressed {
                col_oops
            } else if flash_active {
                pal.accent
            } else {
                pal.text_muted
            };

            let bg_style = theme::selectable_card_style(pal, flash_active, 8.0);

            fb_row = fb_row.push(
                container(text(label_txt).size(14.5).color(txt_col))
                    .padding([8, 16])
                    .style(bg_style),
            );
        }

        if sess.flags.selfpaced && sess.selfpaced_waiting {
            let adv_k = key_code_label(self.cfg.get_int("KEY_ADVANCE"));
            fb_row = fb_row.push(
                container(text(format!("Press {} for next trial", adv_k)).size(13).color(pal.accent))
                    .padding([8, 14])
                    .style(theme::active_card_style(pal, 8.0)),
            );
        }

        let bottom_hud = container(fb_row)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding([10, 20]);

        // Overlay top & bottom HUD bars on the full-window board so unequal HUD heights
        // never push the 3x3 board or breathing halo off the exact center of the window.
        let stage = iced::widget::Stack::new()
            .push(field_canvas)
            .push(
                container(top_hud)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(Alignment::Start),
            )
            .push(
                container(bottom_hud)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(Alignment::End),
            )
            .width(Length::Fill)
            .height(Length::Fill);

        container(stage)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::game_stage_style(pal))
            .into()
    }
}

fn capitalize_words(s: &str) -> String {
    s.replace('-', " ")
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), c.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn play_input_click_if_enabled(
    sess: &GameSession,
    modality: Modality,
    cfg: &AppConfig,
    audio: &AudioEngine,
) {
    if !cfg.get_bool("USE_CLICK_SFX") {
        return;
    }
    let vol = cfg.get_float("SFX_VOLUME");
    let tone = if cfg.show_feedback()
        && cfg.feedback_style() != FeedbackStyle::Silent
        && sess.trial_number > sess.back
    {
        let (is_match, _) = sess.live_modality_state(modality);
        if is_match {
            ClickTone::Correct
        } else {
            ClickTone::Incorrect
        }
    } else {
        ClickTone::Neutral
    };
    audio.play_click(tone, vol);
}

fn write_export_file(
    data_dir: &std::path::Path,
    user: &str,
    kind: &str,
    ext: &str,
    content: &str,
) -> String {
    let exports_dir = data_dir.join("exports");
    if let Err(e) = std::fs::create_dir_all(&exports_dir) {
        return format!("Export failed: {}", e);
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let filename = format!("{}-{}-{}.{}", user, kind, stamp, ext);
    let path = exports_dir.join(&filename);
    match std::fs::write(&path, content) {
        Ok(()) => format!("Saved exports/{}", filename),
        Err(e) => format!("Export failed: {}", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_window_drag_guard_blocks_spurious_navigation_clicks() {
        let now = Instant::now();
        assert!(!is_window_transform_guard_active(None, now));
        assert!(is_window_transform_guard_active(Some(now), now + Duration::from_millis(50)));
        assert!(is_window_transform_guard_active(Some(now), now + Duration::from_millis(250)));
        assert!(!is_window_transform_guard_active(Some(now), now + Duration::from_millis(320)));
    }

    #[test]
    fn regression_dashboard_shortcuts_ignore_modifier_combos() {
        assert!(dashboard_shortcut_allowed(keyboard::Modifiers::empty()));
        assert!(dashboard_shortcut_allowed(keyboard::Modifiers::SHIFT));
        assert!(!dashboard_shortcut_allowed(keyboard::Modifiers::CTRL));
        assert!(!dashboard_shortcut_allowed(keyboard::Modifiers::ALT));
        assert!(!dashboard_shortcut_allowed(keyboard::Modifiers::LOGO));
    }

    #[test]
    fn regression_top_hud_mouse_click_does_not_trigger_game_input() {
        assert!(!is_game_board_mouse_click(12.0));
        assert!(!is_game_board_mouse_click(56.0));
        assert!(is_game_board_mouse_click(80.0));
        assert!(is_game_board_mouse_click(350.0));
    }

    #[test]
    fn regression_escape_and_x_physical_keys_always_exit_session() {
        assert!(is_exit_key(&Key::Unidentified, Physical::Code(Code::Escape)));
        assert!(is_exit_key(&Key::Unidentified, Physical::Code(Code::KeyX)));
        assert!(is_exit_key(&Key::Named(Named::Escape), Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified)));
        assert!(!is_exit_key(&Key::Unidentified, Physical::Code(Code::KeyA)));
    }
}
