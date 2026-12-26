use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::Key;

use crate::modes::ModeRegistry;

pub const APP_VERSION: &str = "5.2.0";

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Bool(bool),
    Int(i32),
    Float(f32),
    Str(String),
    Color([u8; 4]),
    StrList(Vec<String>),
    IntList(Vec<i32>),
}

impl ConfigValue {
    pub fn as_bool(&self) -> bool {
        match self {
            ConfigValue::Bool(b) => *b,
            ConfigValue::Int(i) => *i != 0,
            _ => false,
        }
    }

    pub fn as_int(&self) -> i32 {
        match self {
            ConfigValue::Int(i) => *i,
            ConfigValue::Bool(b) => i32::from(*b),
            ConfigValue::Float(f) => f.round() as i32,
            _ => 0,
        }
    }

    pub fn as_float(&self) -> f32 {
        match self {
            ConfigValue::Float(f) => *f,
            ConfigValue::Int(i) => *i as f32,
            _ => 0.0,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            ConfigValue::Str(s) => s.as_str(),
            _ => "",
        }
    }

    pub fn as_color(&self) -> [u8; 4] {
        match self {
            ConfigValue::Color(c) => *c,
            _ => [0, 0, 255, 255],
        }
    }

    pub fn as_str_list(&self) -> &[String] {
        match self {
            ConfigValue::StrList(v) => v.as_slice(),
            _ => &[],
        }
    }

    pub fn as_int_list(&self) -> &[i32] {
        match self {
            ConfigValue::IntList(v) => v.as_slice(),
            _ => &[],
        }
    }

    pub fn format_ini(&self, unquoted: bool) -> String {
        match self {
            ConfigValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
            ConfigValue::Int(i) => i.to_string(),
            ConfigValue::Float(f) => {
                let s = format!("{:.4}", f);
                let trimmed = s.trim_end_matches('0');
                if trimmed.ends_with('.') {
                    format!("{}0", trimmed)
                } else {
                    trimmed.to_string()
                }
            }
            ConfigValue::Str(s) => {
                if unquoted {
                    s.clone()
                } else {
                    format!("'{}'", s.replace('\'', "\\'"))
                }
            }
            ConfigValue::Color([r, g, b, a]) => format!("({}, {}, {}, {})", r, g, b, a),
            ConfigValue::StrList(items) => {
                let parts: Vec<String> = items
                    .iter()
                    .map(|s| format!("'{}'", s.replace('\'', "\\'")))
                    .collect();
                format!("[{}]", parts.join(", "))
            }
            ConfigValue::IntList(items) => {
                let parts: Vec<String> = items.iter().map(|i| i.to_string()).collect();
                format!("[{}]", parts.join(", "))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Bool,
    Int { min: i32, max: i32, step: i32 },
    Float { min_x1000: i32, max_x1000: i32, step_x1000: i32 },
    Choice,
    GameMode,
    Key,
    Color,
    ColorList,
    MultiSound,
    MultiSprite,
    Str { unquoted: bool },
    StrList,
}

#[derive(Debug, Clone)]
pub struct SettingSpec {
    pub key: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub kind: SettingKind,
    pub desc: &'static str,
    pub choices: &'static [(&'static str, &'static str)],
}

pub const ESSENTIAL_TABS: &[&str] = &["Quick", "Display", "Rules & Scoring", "Controls & Audio"];
pub const ALL_CATEGORIES: &[&str] = &[
    "Display",
    "Gameplay",
    "Timing & Scoring",
    "Jaeggi",
    "Audio & Media",
    "Colors",
    "Keys",
    "Arithmetic & Misc",
];
pub const ADVANCED_TABS: &[&str] = &[
    "Gameplay",
    "Timing & Scoring",
    "Jaeggi",
    "Audio & Media",
    "Colors",
    "Keys",
    "Arithmetic & Misc",
];

pub const QUICK_KEYS: &[&str] = &[
    "UI_THEME",
    "SQUARE_MATERIAL",
    "BLACK_BACKGROUND",
    "WINDOW_FULLSCREEN",
    "WINDOW_WIDTH",
    "WINDOW_HEIGHT",
    "GAME_MODE",
    "MANUAL",
    "DAILY_GOAL_SESSIONS",
    "FEEDBACK_STYLE",
    "FOCUS_LEAD_IN",
    "HIDE_TEXT",
    "ENABLE_MOUSE",
    "TICKS_DEFAULT",
    "NUM_TRIALS",
    "THRESHOLD_ADVANCE",
    "ADVANCE_PER_MODALITY",
    "THRESHOLD_FALLBACK",
    "DEFAULT_CHANCE_OF_INTERFERENCE",
    "USE_MUSIC",
    "MUSIC_VOLUME",
    "SFX_VOLUME",
    "KEY_POSITION1",
    "KEY_AUDIO",
];

pub const RULES_SCORING_KEYS: &[&str] = &[
    "GAME_MODE",
    "MANUAL",
    "VARIABLE_NBACK",
    "RESET_LEVEL",
    "TICKS_DEFAULT",
    "NUM_TRIALS",
    "THRESHOLD_ADVANCE",
    "ADVANCE_PER_MODALITY",
    "THRESHOLD_FALLBACK",
    "THRESHOLD_FALLBACK_SESSIONS",
    "CHANCE_OF_GUARANTEED_MATCH",
    "DEFAULT_CHANCE_OF_INTERFERENCE",
    "JAEGGI_MODE",
];

pub const CONTROLS_AUDIO_KEYS: &[&str] = &[
    "ENABLE_MOUSE",
    "KEY_POSITION1",
    "KEY_AUDIO",
    "KEY_COLOR",
    "KEY_IMAGE",
    "KEY_AUDIO2",
    "KEY_ADVANCE",
    "USE_SESSION_FEEDBACK",
    "USE_MUSIC",
    "USE_MUSIC_MANUAL",
    "USE_APPLAUSE",
    "USE_CLICK_SFX",
    "MUSIC_VOLUME",
    "SFX_VOLUME",
    "AUDIO_SYNC_MS",
];

const CHOICES_MULTI_MODE: &[(&str, &str)] = &[("color", "Color"), ("image", "Image")];
const CHOICES_VARIABLE: &[(&str, &str)] = &[("0", "Static (0)"), ("1", "Variable (1)")];
const CHOICES_CHANNEL: &[(&str, &str)] = &[("left", "Left"), ("center", "Center"), ("right", "Right")];
const CHOICES_FEEDBACK_STYLE: &[(&str, &str)] = &[
    ("classic", "Classic Labels"),
    ("silent", "Silent Confirm (Jaeggi Pure)"),
    ("edge", "Peripheral Edge Glow"),
];
const CHOICES_UI_THEME: &[(&str, &str)] = &[
    ("light", "Crisp Light"),
    ("dark", "Midnight Dark"),
    ("paper", "Warm Paper"),
    ("matcha", "Matcha Zen"),
    ("ocean", "Deep Ocean"),
];
const CHOICES_SQUARE_MATERIAL: &[(&str, &str)] = &[
    ("ceramic", "Soft Ceramic"),
    ("focus_dot", "Focus Dot"),
    ("shaded", "Legacy Shaded"),
    ("classic", "Crisp Classic"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreset {
    Light,
    Dark,
    Paper,
    Matcha,
    Ocean,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 5] = [
        ThemePreset::Light,
        ThemePreset::Paper,
        ThemePreset::Matcha,
        ThemePreset::Ocean,
        ThemePreset::Dark,
    ];

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Self::Dark,
            "paper" => Self::Paper,
            "matcha" => Self::Matcha,
            "ocean" => Self::Ocean,
            _ => Self::Light,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Paper => "paper",
            Self::Matcha => "matcha",
            Self::Ocean => "ocean",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Crisp Light",
            Self::Dark => "Midnight Dark",
            Self::Paper => "Warm Paper",
            Self::Matcha => "Matcha Zen",
            Self::Ocean => "Deep Ocean",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::Ocean)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquareMaterial {
    /// Modern matte ceramic tile with subtle luminous rim (calibrated per theme).
    Ceramic,
    /// Minimalist 8-slot cards with open center and medium-sized dot stimulus (low afterimage).
    FocusDot,
    /// Classic pre-rendered shaded square PNG sprite.
    Shaded,
    /// Flat single-color square (pre-4.1 / Jaeggi style).
    Classic,
}

impl SquareMaterial {
    pub const ALL: [(SquareMaterial, &'static str); 4] = [
        (SquareMaterial::Ceramic, "Soft Ceramic"),
        (SquareMaterial::FocusDot, "Focus Dot"),
        (SquareMaterial::Shaded, "Legacy Shaded"),
        (SquareMaterial::Classic, "Crisp Classic"),
    ];

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "focus_dot" | "focusdot" | "dot" => Self::FocusDot,
            "shaded" => Self::Shaded,
            "classic" => Self::Classic,
            _ => Self::Ceramic,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ceramic => "ceramic",
            Self::FocusDot => "focus_dot",
            Self::Shaded => "shaded",
            Self::Classic => "classic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ceramic => "Soft Ceramic",
            Self::FocusDot => "Focus Dot",
            Self::Shaded => "Legacy Shaded",
            Self::Classic => "Crisp Classic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackStyle {
    /// Traditional colored hit/miss/false-alarm bottom key labels.
    Classic,
    /// Neutral press confirmation only — never reveals right/wrong mid-trial (Jaeggi 2008 pure).
    Silent,
    /// Subtle colored border glow around the 3x3 board for peripheral vision without dropping gaze.
    Edge,
}

impl FeedbackStyle {
    pub const ALL: [(FeedbackStyle, &'static str, &'static str); 3] = [
        (FeedbackStyle::Classic, "Classic", "classic"),
        (FeedbackStyle::Silent, "Silent Confirm", "silent"),
        (FeedbackStyle::Edge, "Edge Glow", "edge"),
    ];

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "silent" => Self::Silent,
            "edge" => Self::Edge,
            _ => Self::Classic,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Silent => "silent",
            Self::Edge => "edge",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Silent => "Silent",
            Self::Edge => "Edge Glow",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPreset {
    TwoHandClassic,
    LeftHandCompact,
    RightHandCompact,
}

impl KeyPreset {
    pub const ALL: [KeyPreset; 3] = [
        KeyPreset::TwoHandClassic,
        KeyPreset::LeftHandCompact,
        KeyPreset::RightHandCompact,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwoHandClassic => "Two-Hand (A / L)",
            Self::LeftHandCompact => "Left Hand (A / S)",
            Self::RightHandCompact => "Right Hand (K / L)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::TwoHandClassic => "Jaeggi default: Position A, Audio L (separate hands reduce motor confusion)",
            Self::LeftHandCompact => "One-hand left: Position A, Audio S, Color D, Image F, Audio2 W",
            Self::RightHandCompact => "One-hand right: Position K, Audio L, Color J, Image ;, Audio2 I",
        }
    }

    /// Key mappings `(KEY_POSITION1, KEY_AUDIO, KEY_COLOR, KEY_IMAGE, KEY_AUDIO2)`.
    pub fn primary_codes(self) -> (i32, i32, i32, i32, i32) {
        match self {
            // A=97, L=108, F=102, J=106, ;=59
            Self::TwoHandClassic => (97, 108, 102, 106, 59),
            // A=97, S=115, D=100, F=102, W=119
            Self::LeftHandCompact => (97, 115, 100, 102, 119),
            // K=107, L=108, J=106, ;=59, I=105
            Self::RightHandCompact => (107, 108, 106, 59, 105),
        }
    }

    pub fn apply_to(self, map: &mut BTreeMap<String, ConfigValue>) {
        let (pos1, aud1, col, img, aud2) = self.primary_codes();
        map.insert("KEY_POSITION1".into(), ConfigValue::Int(pos1));
        map.insert("KEY_AUDIO".into(), ConfigValue::Int(aud1));
        map.insert("KEY_COLOR".into(), ConfigValue::Int(col));
        map.insert("KEY_IMAGE".into(), ConfigValue::Int(img));
        map.insert("KEY_AUDIO2".into(), ConfigValue::Int(aud2));
    }

    pub fn detect(map: &BTreeMap<String, ConfigValue>) -> Option<Self> {
        let p1 = map.get("KEY_POSITION1").map(|v| v.as_int()).unwrap_or(97);
        let a1 = map.get("KEY_AUDIO").map(|v| v.as_int()).unwrap_or(108);
        for preset in Self::ALL {
            let (ep1, ea1, _, _, _) = preset.primary_codes();
            if p1 == ep1 && a1 == ea1 {
                return Some(preset);
            }
        }
        None
    }
}

pub fn build_setting_specs() -> Vec<SettingSpec> {
    use SettingKind::*;
    let mut v = Vec::with_capacity(113);
    macro_rules! s {
        ($key:expr, $cat:expr, $lbl:expr, $kind:expr, $desc:expr) => {
            v.push(SettingSpec { key: $key, category: $cat, label: $lbl, kind: $kind, desc: $desc, choices: &[] });
        };
        ($key:expr, $cat:expr, $lbl:expr, $kind:expr, $desc:expr, $ch:expr) => {
            v.push(SettingSpec { key: $key, category: $cat, label: $lbl, kind: $kind, desc: $desc, choices: $ch });
        };
    }

    // --- Display (13) ---
    s!("WINDOW_FULLSCREEN", "Display", "Fullscreen Mode", Bool, "Launch Brain Workshop in fullscreen mode instead of windowed mode.");
    s!("WINDOW_WIDTH", "Display", "Window Width", Int { min: 800, max: 7680, step: 16 }, "Window width in pixels (windowed mode). Minimum: 800.");
    s!("WINDOW_HEIGHT", "Display", "Window Height", Int { min: 600, max: 4320, step: 16 }, "Window height in pixels (windowed mode). Minimum: 600.");
    s!("BLACK_BACKGROUND", "Display", "Dark (Black) Background", Bool, "Legacy dark toggle (automatically synced with UI Theme).");
    s!("UI_THEME", "Display", "Atmosphere Theme", Choice, "Cohesive high-contrast theme shared across Lobby and clean distraction-free Gameplay.", CHOICES_UI_THEME);
    s!("SQUARE_MATERIAL", "Display", "Stimulus Square Material", Choice, "Visual style for N-Back board: Soft Ceramic, Focus Dot (minimalist slots), Legacy Shaded, or Crisp Classic.", CHOICES_SQUARE_MATERIAL);
    s!("SKIP_TITLE_SCREEN", "Display", "Skip Title Screen (Legacy)", Bool, "Legacy config.ini flag (modern Dashboard already launches straight in).");
    s!("SHOW_FEEDBACK", "Display", "Show Input Feedback", Bool, "Highlight correct, missed, and incorrect responses during trials.");
    s!("FEEDBACK_STYLE", "Display", "Mid-Trial Feedback Style", Choice, "Choose Classic bottom colors, Silent Confirm (no hit/miss spoiler), or Peripheral Edge Glow around the grid.", CHOICES_FEEDBACK_STYLE);
    s!("FOCUS_LEAD_IN", "Display", "Focus Breathing Lead-in", Bool, "Show a gentle 1.6s contracting halo around center '+' before Trial 1 to anchor attention.");
    s!("HIDE_TEXT", "Display", "Zen Mode (Hide In-Game HUD)", Bool, "Hide labels and counters during sessions for pure zero-distraction focus (also toggleable with F8).");
    s!("FIELD_EXPAND", "Display", "Expand Field to Full Height", Bool, "Expand the stimulus grid to fill screen height (best with Hide Text).");
    s!("GRIDLINES", "Display", "Show Grid Lines", Bool, "Draw the 3x3 grid lines around visual stimulus positions.");
    s!("CROSSHAIRS", "Display", "Show Center Crosshair", Bool, "Draw the fixation crosshair in the center cell.");
    s!("ANIMATE_SQUARES", "Display", "Animate Squares", Bool, "Smoothly animate stimulus squares as they appear.");
    s!("OLD_STYLE_SQUARES", "Display", "Flat Classic Squares", Bool, "Use flat single-color squares (pre-4.1 style) instead of shaded sprites.");
    s!("OLD_STYLE_SHARP_CORNERS", "Display", "Sharp Square Corners", Bool, "Use sharp 90-degree corners on flat squares instead of rounded corners.");

    // --- Gameplay (16) ---
    s!("GAME_MODE", "Gameplay", "Starting Game Mode", GameMode, "Default N-Back game mode on startup (supports all 220 modes).");
    s!("MANUAL", "Gameplay", "Start in Manual Mode", Bool, "Start in Manual mode (adjust N, trials, and speed freely with F1-F6).");
    s!("ENABLE_MOUSE", "Gameplay", "Enable Mouse Input", Bool, "Allow left/right mouse buttons for Dual N-Back input (disabled in Jaeggi).");
    s!("MULTI_MODE", "Gameplay", "Multi-Stimulus Identifier", Choice, "How simultaneous visual stimuli are distinguished in multi-modes.", CHOICES_MULTI_MODE);
    s!("VARIABLE_NBACK", "Gameplay", "Variable N-Back", Choice, "Use static N-back level or variable N-back per trial.", CHOICES_VARIABLE);
    s!("RESET_LEVEL", "Gameplay", "Reset Level Daily", Bool, "Reset N-back level to mode default each day instead of resuming.");
    s!("DAILY_GOAL_SESSIONS", "Gameplay", "Daily Session Goal", Int { min: 1, max: 30, step: 1 }, "Daily micro-goal target displayed on the Dashboard progress bar (default: 5 sessions).");
    s!("NUM_TRIALS", "Gameplay", "Base Trials per Session", Int { min: 1, max: 200, step: 1 }, "Base trial count: Total = NUM_TRIALS + FACTOR * n^EXPONENT.");
    s!("NUM_TRIALS_FACTOR", "Gameplay", "Trials Formula Factor", Int { min: 0, max: 20, step: 1 }, "Multiplier on n^EXPONENT added to base trials per session.");
    s!("NUM_TRIALS_EXPONENT", "Gameplay", "Trials Formula Exponent", Int { min: 0, max: 5, step: 1 }, "Exponent applied to N-back level in trials formula.");
    s!("BACK_DEFAULT", "Gameplay", "Default Starting N-Back", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for modes without a specific override.");
    s!("BACK_4", "Gameplay", "Starting N: Dual Combination (4)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 4 (Dual Combination).");
    s!("BACK_5", "Gameplay", "Starting N: Tri Combination (5)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 5 (Tri Combination).");
    s!("BACK_6", "Gameplay", "Starting N: Quad Combination (6)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 6 (Quad Combination).");
    s!("BACK_7", "Gameplay", "Starting N: Arithmetic (7)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 7 (Arithmetic).");
    s!("BACK_8", "Gameplay", "Starting N: Dual Arithmetic (8)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 8 (Dual Arithmetic).");
    s!("BACK_9", "Gameplay", "Starting N: Triple Arithmetic (9)", Int { min: 1, max: 30, step: 1 }, "Default starting N-back level for mode 9 (Triple Arithmetic).");

    // --- Timing & Scoring (18) ---
    s!("TICKS_DEFAULT", "Timing & Scoring", "Default Trial Ticks (0.1s)", Int { min: 4, max: 200, step: 1 }, "Default trial duration in 0.1s ticks (30 = 3.0s). Minimum: 4.");
    s!("TICKS_4", "Timing & Scoring", "Ticks: Dual Combination (4)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 4.");
    s!("TICKS_5", "Timing & Scoring", "Ticks: Tri Combination (5)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 5.");
    s!("TICKS_6", "Timing & Scoring", "Ticks: Quad Combination (6)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 6.");
    s!("TICKS_7", "Timing & Scoring", "Ticks: Arithmetic (7)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 7.");
    s!("TICKS_8", "Timing & Scoring", "Ticks: Dual Arithmetic (8)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 8.");
    s!("TICKS_9", "Timing & Scoring", "Ticks: Triple Arithmetic (9)", Int { min: 4, max: 200, step: 1 }, "Trial duration in 0.1s ticks for mode 9.");
    s!("BONUS_TICKS_CRAB", "Timing & Scoring", "Crab Mode Tick Bonus", Int { min: -50, max: 100, step: 1 }, "Extra 0.1s ticks added in Crab mode.");
    s!("BONUS_TICKS_MULTI_2", "Timing & Scoring", "Double Mode Tick Bonus", Int { min: -50, max: 100, step: 1 }, "Extra 0.1s ticks added in Double (2x) simultaneous mode.");
    s!("BONUS_TICKS_MULTI_3", "Timing & Scoring", "Triple Mode Tick Bonus", Int { min: -50, max: 100, step: 1 }, "Extra 0.1s ticks added in Triple (3x) simultaneous mode.");
    s!("BONUS_TICKS_MULTI_4", "Timing & Scoring", "Quadruple Mode Tick Bonus", Int { min: -50, max: 100, step: 1 }, "Extra 0.1s ticks added in Quadruple (4x) simultaneous mode.");
    s!("THRESHOLD_ADVANCE", "Timing & Scoring", "Advance Threshold (%)", Int { min: 0, max: 101, step: 1 }, "Score percentage to advance N-back level (101 disables auto-advance).");
    s!("ADVANCE_PER_MODALITY", "Timing & Scoring", "Per-Stream Advance Rule", Bool, "Require every active modality (e.g. both Position and Audio) to individually reach Advance Threshold % to level up.");
    s!("THRESHOLD_FALLBACK", "Timing & Scoring", "Fallback Threshold (%)", Int { min: 0, max: 100, step: 1 }, "Score percentage below which fallback counts (0 disables fallback).");
    s!("THRESHOLD_FALLBACK_SESSIONS", "Timing & Scoring", "Fallback Session Count", Int { min: 1, max: 20, step: 1 }, "Consecutive sessions below fallback threshold before decreasing N.");
    s!("JAEGGI_ADVANCE", "Timing & Scoring", "Jaeggi Advance Threshold (%)", Int { min: 0, max: 101, step: 1 }, "Score percentage to advance level when Jaeggi scoring is active.");
    s!("JAEGGI_FALLBACK", "Timing & Scoring", "Jaeggi Fallback Threshold (%)", Int { min: 0, max: 100, step: 1 }, "Score percentage to fall back a level when Jaeggi scoring is active.");
    s!("CHANCE_OF_GUARANTEED_MATCH", "Timing & Scoring", "Guaranteed Match Chance", Float { min_x1000: 0, max_x1000: 1000, step_x1000: 25 }, "Extra probability (0.0-1.0) of forcing a match beyond random 1/8.");
    s!("DEFAULT_CHANCE_OF_INTERFERENCE", "Timing & Scoring", "Interference (Lure) Chance", Float { min_x1000: 0, max_x1000: 1000, step_x1000: 25 }, "Default probability (0.0-1.0) of generating near-miss lure trials.");

    // --- Jaeggi (5) ---
    s!("JAEGGI_INTERFACE_DEFAULT_SCORING", "Jaeggi", "Jaeggi UI + Default Scoring", Bool, "Use Jaeggi dark fullscreen UI while keeping standard BW scoring & modes.");
    s!("JAEGGI_MODE", "Jaeggi", "Jaeggi Protocol Mode", Bool, "Emulate original Jaeggi study protocol (4+4+2 matches, Dual N-Back only).");
    s!("JAEGGI_SCORING", "Jaeggi", "Jaeggi Scoring Formula", Bool, "Score as (TP+TN)/(TP+TN+FP+FN) per modality and use the lowest score.");
    s!("JAEGGI_FORCE_OPTIONS", "Jaeggi", "Jaeggi Force Appearance/Audio", Bool, "In Jaeggi mode, force letters audio, flat sharp squares, no feedback/grid.");
    s!("JAEGGI_FORCE_OPTIONS_ADDITIONAL", "Jaeggi", "Jaeggi Force Fullscreen/Dark", Bool, "In Jaeggi mode, also force black background, fullscreen, hidden text, expand.");

    // --- Audio & Media (11) ---
    s!("USE_SESSION_FEEDBACK", "Audio & Media", "Session Performance Feedback", Bool, "Show end-of-session feedback. Disabling also disables music & applause.");
    s!("USE_MUSIC", "Audio & Media", "Enable Reward Music", Bool, "Play background music clips when achieving good/great/advance scores.");
    s!("USE_MUSIC_MANUAL", "Audio & Media", "Music in Manual Mode", Bool, "Allow reward music to play in Manual mode as well.");
    s!("USE_APPLAUSE", "Audio & Media", "Enable Applause SFX", Bool, "Play applause sound effect on level advance.");
    s!("USE_CLICK_SFX", "Audio & Media", "Input Click Sound", Bool, "Play a subtle short sound when pressing match keys or clicking during a session.");
    s!("MUSIC_VOLUME", "Audio & Media", "Music Volume", Float { min_x1000: 0, max_x1000: 1000, step_x1000: 50 }, "Reward music volume from 0.0 (silent) to 1.0 (full).");
    s!("SFX_VOLUME", "Audio & Media", "SFX / Applause Volume", Float { min_x1000: 0, max_x1000: 1000, step_x1000: 50 }, "Sound effects and applause volume from 0.0 (silent) to 1.0 (full).");
    s!("AUDIO_SYNC_MS", "Audio & Media", "Audio Sync Offset (ms)", Int { min: 0, max: 300, step: 30 }, "Delay visual tile after audio starts to compensate for Bluetooth headphone latency (0 = off, typical BT: 120-240 ms).");
    s!("AUDIO1_SETS", "Audio & Media", "Primary Audio Sets", MultiSound, "Sound sets enabled for Audio Channel 1.");
    s!("AUDIO2_SETS", "Audio & Media", "Secondary Audio Sets (Dual Audio)", MultiSound, "Sound sets enabled for Audio Channel 2 in Dual Audio (A-A) modes.");
    s!("CHANNEL_AUDIO1", "Audio & Media", "Audio 1 Stereo Channel", Choice, "Stereo pan position for Audio Channel 1 in Dual Audio tasks.", CHOICES_CHANNEL);
    s!("CHANNEL_AUDIO2", "Audio & Media", "Audio 2 Stereo Channel", Choice, "Stereo pan position for Audio Channel 2 in Dual Audio tasks.", CHOICES_CHANNEL);
    s!("IMAGE_SETS", "Audio & Media", "Image Sprite Sets", MultiSprite, "Subfolders in res/sprites/ enabled for Image N-Back modes.");

    // --- Colors (16) ---
    s!("VISUAL_COLORS", "Colors", "Non-Color Mode Square Colors", ColorList, "Color IDs (1-8) used for visual squares in non-Color modes.");
    s!("COLOR_1", "Colors", "Color 1 (Blue)", Color, "RGBA color 1 (also primary Dual N-Back square when flat squares enabled).");
    s!("COLOR_2", "Colors", "Color 2 (Cyan)", Color, "RGBA color 2 for Color N-Back / flat squares.");
    s!("COLOR_3", "Colors", "Color 3 (Green)", Color, "RGBA color 3 for Color N-Back / flat squares.");
    s!("COLOR_4", "Colors", "Color 4 (Light BG)", Color, "RGBA color 4 used when Black Background is False.");
    s!("COLOR_4_BLK", "Colors", "Color 4 (Dark BG)", Color, "RGBA color 4 used when Black Background is True.");
    s!("COLOR_5", "Colors", "Color 5 (Magenta)", Color, "RGBA color 5 for Color N-Back / flat squares.");
    s!("COLOR_6", "Colors", "Color 6 (Red)", Color, "RGBA color 6 for Color N-Back / flat squares.");
    s!("COLOR_7", "Colors", "Color 7 (Light BG)", Color, "RGBA color 7 used when Black Background is False.");
    s!("COLOR_7_BLK", "Colors", "Color 7 (Dark BG)", Color, "RGBA color 7 used when Black Background is True.");
    s!("COLOR_8", "Colors", "Color 8 (Yellow)", Color, "RGBA color 8 for Color N-Back / flat squares.");
    s!("COLOR_TEXT", "Colors", "Text Color (Light BG)", Color, "Primary UI text RGBA color when Black Background is False.");
    s!("COLOR_TEXT_BLK", "Colors", "Text Color (Dark BG)", Color, "Primary UI text RGBA color when Black Background is True.");
    s!("COLOR_LABEL_CORRECT", "Colors", "Feedback: Correct Color", Color, "Input label RGBA color for a correct match press.");
    s!("COLOR_LABEL_OOPS", "Colors", "Feedback: Missed (Oops) Color", Color, "Input label RGBA color when a match was missed.");
    s!("COLOR_LABEL_INCORRECT", "Colors", "Feedback: Incorrect Color", Color, "Input label RGBA color for a false-positive press.");

    // --- Keys (16) ---
    s!("KEY_POSITION1", "Keys", "Position 1 Match", Key, "Key for Position match (default: A / 97).");
    s!("KEY_AUDIO", "Keys", "Audio 1 Match", Key, "Key for Audio 1 match (default: L / 108).");
    s!("KEY_AUDIO2", "Keys", "Audio 2 Match", Key, "Key for Audio 2 match in Dual Audio modes (default: ; / 59).");
    s!("KEY_COLOR", "Keys", "Color Match", Key, "Key for Color match (default: F / 102).");
    s!("KEY_IMAGE", "Keys", "Image Match", Key, "Key for Image match (default: J / 106).");
    s!("KEY_POSITION2", "Keys", "Position 2 Match (Multi)", Key, "Key for 2nd simultaneous position stimulus (default: S / 115).");
    s!("KEY_POSITION3", "Keys", "Position 3 Match (Multi)", Key, "Key for 3rd simultaneous position stimulus (default: D / 100).");
    s!("KEY_POSITION4", "Keys", "Position 4 Match (Multi)", Key, "Key for 4th simultaneous position stimulus (default: F / 102).");
    s!("KEY_VIS1", "Keys", "Visual 1 Match (Multi)", Key, "Key for 1st color/image match in multi-stimulus mode (default: G / 103).");
    s!("KEY_VIS2", "Keys", "Visual 2 Match (Multi)", Key, "Key for 2nd color/image match in multi-stimulus mode (default: H / 104).");
    s!("KEY_VIS3", "Keys", "Visual 3 Match (Multi)", Key, "Key for 3rd color/image match in multi-stimulus mode (default: J / 106).");
    s!("KEY_VIS4", "Keys", "Visual 4 Match (Multi)", Key, "Key for 4th color/image match in multi-stimulus mode (default: K / 107).");
    s!("KEY_VISVIS", "Keys", "Visual & N-Visual (Comb)", Key, "Key for Visual/N-Visual match in Combination modes (default: S / 115).");
    s!("KEY_VISAUDIO", "Keys", "Visual & N-Audio (Comb)", Key, "Key for Visual/N-Audio match in Combination modes (default: D / 100).");
    s!("KEY_AUDIOVIS", "Keys", "Audio & N-Visual (Comb)", Key, "Key for Audio/N-Visual match in Combination modes (default: J / 106).");
    s!("KEY_ADVANCE", "Keys", "Self-Paced Advance Key", Key, "Key to advance to the next trial in Self-Paced mode (default: Enter / 65293).");

    // --- Arithmetic & Misc (13) ---
    s!("ARITHMETIC_MAX_NUMBER", "Arithmetic & Misc", "Arithmetic Max Number", Int { min: 1, max: 999, step: 1 }, "Maximum operand value used in Arithmetic N-Back mode.");
    s!("ARITHMETIC_USE_NEGATIVES", "Arithmetic & Misc", "Allow Negative Answers", Bool, "Allow negative results in Arithmetic N-Back mode.");
    s!("ARITHMETIC_USE_ADDITION", "Arithmetic & Misc", "Enable Addition (+)", Bool, "Include addition problems in Arithmetic N-Back mode.");
    s!("ARITHMETIC_USE_SUBTRACTION", "Arithmetic & Misc", "Enable Subtraction (-)", Bool, "Include subtraction problems in Arithmetic N-Back mode.");
    s!("ARITHMETIC_USE_MULTIPLICATION", "Arithmetic & Misc", "Enable Multiplication (x)", Bool, "Include multiplication problems in Arithmetic N-Back mode.");
    s!("ARITHMETIC_USE_DIVISION", "Arithmetic & Misc", "Enable Division (/)", Bool, "Include division problems in Arithmetic N-Back mode.");
    s!("ARITHMETIC_ACCEPTABLE_DECIMALS", "Arithmetic & Misc", "Acceptable Division Decimals", StrList, "Comma-separated fractional parts allowed in division problems.");
    s!("SACCADIC_DELAY", "Arithmetic & Misc", "Saccadic Exercise Delay (s)", Float { min_x1000: 50, max_x1000: 5000, step_x1000: 50 }, "Seconds to wait before switching the dot in Saccadic eye exercise.");
    s!("SACCADIC_REPETITIONS", "Arithmetic & Misc", "Saccadic Repetitions", Int { min: 1, max: 500, step: 5 }, "Number of dot switches per Saccadic eye exercise.");
    s!("STATSFILE", "Arithmetic & Misc", "Stats File Name", Str { unquoted: true }, "Filename in data directory where session history is stored.");
    s!("ROLLOVER_HOUR", "Arithmetic & Misc", "Daily Rollover Hour (0-23)", Int { min: 0, max: 23, step: 1 }, "Hour of day when daily stats roll over to a new day (default: 4 AM).");
    s!("VERSION_CHECK_ON_STARTUP", "Arithmetic & Misc", "Check Updates on Startup", Bool, "Legacy startup version check flag (disabled by default).");
    s!("PANHANDLE_FREQUENCY", "Arithmetic & Misc", "Donation Reminder Interval", Int { min: 0, max: 10000, step: 10 }, "Remind about donations every N sessions (0 disables).");

    v
}

pub fn default_config_values(user: &str) -> BTreeMap<String, ConfigValue> {
    use ConfigValue::*;
    let mut m = BTreeMap::new();
    let stats_name = if user.eq_ignore_ascii_case("default") {
        "stats.txt".to_string()
    } else {
        format!("{}-stats.txt", user)
    };

    // Display
    m.insert("WINDOW_FULLSCREEN".into(), Bool(false));
    m.insert("WINDOW_WIDTH".into(), Int(1280));
    m.insert("WINDOW_HEIGHT".into(), Int(900));
    m.insert("BLACK_BACKGROUND".into(), Bool(false));
    m.insert("UI_THEME".into(), Str("paper".into()));
    m.insert("SQUARE_MATERIAL".into(), Str("focus_dot".into()));
    m.insert("SKIP_TITLE_SCREEN".into(), Bool(false));
    m.insert("SHOW_FEEDBACK".into(), Bool(true));
    m.insert("FEEDBACK_STYLE".into(), Str("classic".into()));
    m.insert("FOCUS_LEAD_IN".into(), Bool(true));
    m.insert("HIDE_TEXT".into(), Bool(false));
    m.insert("FIELD_EXPAND".into(), Bool(false));
    m.insert("GRIDLINES".into(), Bool(true));
    m.insert("CROSSHAIRS".into(), Bool(true));
    m.insert("ANIMATE_SQUARES".into(), Bool(false));
    m.insert("OLD_STYLE_SQUARES".into(), Bool(false));
    m.insert("OLD_STYLE_SHARP_CORNERS".into(), Bool(false));

    // Gameplay
    m.insert("GAME_MODE".into(), Int(2));
    m.insert("MANUAL".into(), Bool(false));
    m.insert("ENABLE_MOUSE".into(), Bool(true));
    m.insert("MULTI_MODE".into(), Str("color".into()));
    m.insert("VARIABLE_NBACK".into(), Int(0));
    m.insert("RESET_LEVEL".into(), Bool(false));
    m.insert("DAILY_GOAL_SESSIONS".into(), Int(5));
    m.insert("NUM_TRIALS".into(), Int(20));
    m.insert("NUM_TRIALS_FACTOR".into(), Int(1));
    m.insert("NUM_TRIALS_EXPONENT".into(), Int(2));
    m.insert("BACK_DEFAULT".into(), Int(2));
    m.insert("BACK_4".into(), Int(1));
    m.insert("BACK_5".into(), Int(1));
    m.insert("BACK_6".into(), Int(1));
    m.insert("BACK_7".into(), Int(1));
    m.insert("BACK_8".into(), Int(1));
    m.insert("BACK_9".into(), Int(1));

    // Timing & Scoring
    m.insert("TICKS_DEFAULT".into(), Int(30));
    m.insert("TICKS_4".into(), Int(35));
    m.insert("TICKS_5".into(), Int(35));
    m.insert("TICKS_6".into(), Int(35));
    m.insert("TICKS_7".into(), Int(40));
    m.insert("TICKS_8".into(), Int(40));
    m.insert("TICKS_9".into(), Int(40));
    m.insert("BONUS_TICKS_CRAB".into(), Int(0));
    m.insert("BONUS_TICKS_MULTI_2".into(), Int(5));
    m.insert("BONUS_TICKS_MULTI_3".into(), Int(10));
    m.insert("BONUS_TICKS_MULTI_4".into(), Int(15));
    m.insert("THRESHOLD_ADVANCE".into(), Int(80));
    m.insert("ADVANCE_PER_MODALITY".into(), Bool(false));
    m.insert("THRESHOLD_FALLBACK".into(), Int(50));
    m.insert("THRESHOLD_FALLBACK_SESSIONS".into(), Int(3));
    m.insert("JAEGGI_ADVANCE".into(), Int(90));
    m.insert("JAEGGI_FALLBACK".into(), Int(75));
    m.insert("CHANCE_OF_GUARANTEED_MATCH".into(), Float(0.125));
    m.insert("DEFAULT_CHANCE_OF_INTERFERENCE".into(), Float(0.125));

    // Jaeggi
    m.insert("JAEGGI_INTERFACE_DEFAULT_SCORING".into(), Bool(false));
    m.insert("JAEGGI_MODE".into(), Bool(false));
    m.insert("JAEGGI_SCORING".into(), Bool(false));
    m.insert("JAEGGI_FORCE_OPTIONS".into(), Bool(true));
    m.insert("JAEGGI_FORCE_OPTIONS_ADDITIONAL".into(), Bool(true));

    // Audio & Media
    m.insert("USE_SESSION_FEEDBACK".into(), Bool(true));
    m.insert("USE_MUSIC".into(), Bool(true));
    m.insert("USE_MUSIC_MANUAL".into(), Bool(false));
    m.insert("USE_APPLAUSE".into(), Bool(true));
    m.insert("USE_CLICK_SFX".into(), Bool(true));
    m.insert("MUSIC_VOLUME".into(), Float(1.0));
    m.insert("SFX_VOLUME".into(), Float(1.0));
    m.insert("AUDIO_SYNC_MS".into(), Int(0));
    m.insert("AUDIO1_SETS".into(), StrList(vec!["letters".into()]));
    m.insert("AUDIO2_SETS".into(), StrList(vec!["letters".into()]));
    m.insert("CHANNEL_AUDIO1".into(), Str("left".into()));
    m.insert("CHANNEL_AUDIO2".into(), Str("right".into()));
    m.insert(
        "IMAGE_SETS".into(),
        StrList(vec![
            "polygons-basic".into(),
            "national-park-service".into(),
            "pentominoes".into(),
            "tetrominoes-fixed".into(),
            "cartoon-faces".into(),
        ]),
    );

    // Colors
    m.insert("VISUAL_COLORS".into(), IntList(vec![1, 3, 8, 6]));
    m.insert("COLOR_1".into(), Color([0, 0, 255, 255]));
    m.insert("COLOR_2".into(), Color([0, 255, 255, 255]));
    m.insert("COLOR_3".into(), Color([0, 255, 0, 255]));
    m.insert("COLOR_4".into(), Color([48, 48, 48, 255]));
    m.insert("COLOR_4_BLK".into(), Color([255, 255, 255, 255]));
    m.insert("COLOR_5".into(), Color([255, 0, 255, 255]));
    m.insert("COLOR_6".into(), Color([255, 0, 0, 255]));
    m.insert("COLOR_7".into(), Color([208, 208, 208, 255]));
    m.insert("COLOR_7_BLK".into(), Color([64, 64, 64, 255]));
    m.insert("COLOR_8".into(), Color([255, 255, 0, 255]));
    m.insert("COLOR_TEXT".into(), Color([0, 0, 0, 255]));
    m.insert("COLOR_TEXT_BLK".into(), Color([240, 240, 240, 255]));
    m.insert("COLOR_LABEL_CORRECT".into(), Color([64, 255, 64, 255]));
    m.insert("COLOR_LABEL_OOPS".into(), Color([64, 64, 255, 255]));
    m.insert("COLOR_LABEL_INCORRECT".into(), Color([255, 64, 64, 255]));

    // Keys (Pyglet key codes for 100% config.ini compatibility)
    m.insert("KEY_POSITION1".into(), Int(97));   // A
    m.insert("KEY_AUDIO".into(), Int(108));      // L
    m.insert("KEY_AUDIO2".into(), Int(59));      // ;
    m.insert("KEY_COLOR".into(), Int(102));      // F
    m.insert("KEY_IMAGE".into(), Int(106));      // J
    m.insert("KEY_POSITION2".into(), Int(115));  // S
    m.insert("KEY_POSITION3".into(), Int(100));  // D
    m.insert("KEY_POSITION4".into(), Int(102));  // F
    m.insert("KEY_VIS1".into(), Int(103));       // G
    m.insert("KEY_VIS2".into(), Int(104));       // H
    m.insert("KEY_VIS3".into(), Int(106));       // J
    m.insert("KEY_VIS4".into(), Int(107));       // K
    m.insert("KEY_VISVIS".into(), Int(115));     // S
    m.insert("KEY_VISAUDIO".into(), Int(100));   // D
    m.insert("KEY_AUDIOVIS".into(), Int(106));   // J
    m.insert("KEY_ADVANCE".into(), Int(65293));  // Enter

    // Arithmetic & Misc
    m.insert("ARITHMETIC_MAX_NUMBER".into(), Int(12));
    m.insert("ARITHMETIC_USE_NEGATIVES".into(), Bool(false));
    m.insert("ARITHMETIC_USE_ADDITION".into(), Bool(true));
    m.insert("ARITHMETIC_USE_SUBTRACTION".into(), Bool(true));
    m.insert("ARITHMETIC_USE_MULTIPLICATION".into(), Bool(true));
    m.insert("ARITHMETIC_USE_DIVISION".into(), Bool(true));
    m.insert(
        "ARITHMETIC_ACCEPTABLE_DECIMALS".into(),
        StrList(
            [
                "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "0.125", "0.25",
                "0.375", "0.625", "0.75", "0.875", "0.15", "0.35", "0.45", "0.55", "0.65", "0.85",
                "0.95",
            ]
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        ),
    );
    m.insert("SACCADIC_DELAY".into(), Float(0.5));
    m.insert("SACCADIC_REPETITIONS".into(), Int(60));
    m.insert("STATSFILE".into(), Str(stats_name));
    m.insert("ROLLOVER_HOUR".into(), Int(4));
    m.insert("VERSION_CHECK_ON_STARTUP".into(), Bool(false));
    m.insert("PANHANDLE_FREQUENCY".into(), Int(100));

    m
}

/// Parse Python-style INI (supporting multi-line bracketed lists like IMAGE_SETS & ARITHMETIC_ACCEPTABLE_DECIMALS).
pub fn parse_ini_file(path: &Path, user: &str) -> BTreeMap<String, ConfigValue> {
    let mut vals = default_config_values(user);
    let Ok(raw) = fs::read_to_string(path) else {
        return vals;
    };

    // Collapse continuation lines (indented lines or unclosed brackets)
    let mut pairs: Vec<(String, String)> = Vec::new();
    for raw_line in raw.lines() {
        let stripped = raw_line.trim();
        if stripped.is_empty() || stripped.starts_with('#') || stripped.starts_with(';') || stripped.starts_with('[') {
            continue;
        }
        let is_indented = raw_line.starts_with(' ') || raw_line.starts_with('\t');
        if is_indented && !pairs.is_empty() && !stripped.contains('=') {
            if let Some(last) = pairs.last_mut() {
                last.1.push(' ');
                last.1.push_str(stripped);
            }
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            pairs.push((k.trim().to_uppercase(), v.trim().to_string()));
        } else if let Some(last) = pairs.last_mut() {
            last.1.push(' ');
            last.1.push_str(stripped);
        }
    }

    let mut saw_ui_theme = false;
    let mut saw_square_material = false;
    for (key, raw_val) in pairs {
        if key == "UI_THEME" {
            saw_ui_theme = true;
        }
        if key == "SQUARE_MATERIAL" {
            saw_square_material = true;
        }
        if let Some(default_val) = vals.get(&key).cloned() {
            if let Some(parsed) = parse_value_for_type(&raw_val, &default_val) {
                vals.insert(key, parsed);
            }
        }
    }

    // Legacy compatibility: if loading an older config.ini without UI_THEME / SQUARE_MATERIAL,
    // inherit from BLACK_BACKGROUND and OLD_STYLE_SQUARES cleanly.
    if !saw_ui_theme && vals.get("BLACK_BACKGROUND").map(|v| v.as_bool()).unwrap_or(false) {
        vals.insert("UI_THEME".into(), ConfigValue::Str("dark".into()));
    }
    if !saw_square_material && vals.get("OLD_STYLE_SQUARES").map(|v| v.as_bool()).unwrap_or(false) {
        vals.insert("SQUARE_MATERIAL".into(), ConfigValue::Str("classic".into()));
    }

    vals
}

fn strip_inline_comment(s: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return s[..i].trim(),
            _ => {}
        }
    }
    s.trim()
}

fn parse_value_for_type(raw: &str, template: &ConfigValue) -> Option<ConfigValue> {
    let s = strip_inline_comment(raw);
    match template {
        ConfigValue::Bool(_) => match s.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(ConfigValue::Bool(true)),
            "false" | "0" | "no" | "off" => Some(ConfigValue::Bool(false)),
            _ => None,
        },
        ConfigValue::Int(_) => s.parse::<i32>().ok().map(ConfigValue::Int),
        ConfigValue::Float(_) => s.parse::<f32>().ok().map(ConfigValue::Float),
        ConfigValue::Str(_) => {
            let unq = s
                .strip_prefix('\'')
                .and_then(|x| x.strip_suffix('\''))
                .or_else(|| s.strip_prefix('"').and_then(|x| x.strip_suffix('"')))
                .unwrap_or(s);
            Some(ConfigValue::Str(unq.to_string()))
        }
        ConfigValue::Color(_) => {
            let inner = s.trim_start_matches(['(', '[']).trim_end_matches([')', ']']);
            let nums: Vec<u8> = inner
                .split(',')
                .filter_map(|p| p.trim().parse::<i32>().ok())
                .map(|n| n.clamp(0, 255) as u8)
                .collect();
            if nums.len() >= 3 {
                let a = nums.get(3).copied().unwrap_or(255);
                Some(ConfigValue::Color([nums[0], nums[1], nums[2], a]))
            } else {
                None
            }
        }
        ConfigValue::StrList(_) => {
            let inner = s.trim_start_matches(['[', '(']).trim_end_matches([']', ')']);
            let mut out = Vec::new();
            for part in inner.split(',') {
                let p = part.trim();
                if p.is_empty() {
                    continue;
                }
                let unq = p
                    .strip_prefix('\'')
                    .and_then(|x| x.strip_suffix('\''))
                    .or_else(|| p.strip_prefix('"').and_then(|x| x.strip_suffix('"')))
                    .unwrap_or(p);
                if !unq.is_empty() {
                    out.push(unq.to_string());
                }
            }
            Some(ConfigValue::StrList(out))
        }
        ConfigValue::IntList(_) => {
            let inner = s.trim_start_matches(['[', '(']).trim_end_matches([']', ')']);
            let nums: Vec<i32> = inner
                .split(',')
                .filter_map(|p| p.trim().parse::<i32>().ok())
                .collect();
            if nums.is_empty() {
                None
            } else {
                Some(ConfigValue::IntList(nums))
            }
        }
    }
}

/// Write a clean, 100% Python-compatible `config.ini`.
pub fn save_ini_file(path: &Path, values: &BTreeMap<String, ConfigValue>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let specs = build_setting_specs();
    let mut out = String::with_capacity(4096);
    out.push_str("######################################################################\n");
    out.push_str(&format!("# Brain Workshop configuration file (v{})\n", APP_VERSION));
    out.push_str("# Compatible with Python Brain Workshop 4.8 - 5.x & Rust Native Edition\n");
    out.push_str("######################################################################\n\n");
    out.push_str("[DEFAULT]\n\n");

    let mut cur_cat = "";
    for spec in &specs {
        if spec.category != cur_cat {
            if !cur_cat.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("# --- {} ---\n", spec.category));
            cur_cat = spec.category;
        }
        if let Some(val) = values.get(spec.key) {
            let unquoted = matches!(spec.kind, SettingKind::Str { unquoted: true });
            out.push_str(&format!("{} = {}\n", spec.key, val.format_ini(unquoted)));
        }
    }

    let tmp_path = path.with_extension("ini.tmp");
    fs::write(&tmp_path, out).map_err(|e| format!("Failed to write temp config: {}", e))?;
    if fs::rename(&tmp_path, path).is_err() {
        fs::copy(&tmp_path, path).map_err(|e| format!("Failed to save config: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub raw: BTreeMap<String, ConfigValue>,
    pub chance_of_interference: f32,
}

impl AppConfig {
    pub fn load(config_path: &Path, user: &str) -> Self {
        let raw = parse_ini_file(config_path, user);
        if !config_path.exists() {
            let _ = save_ini_file(config_path, &raw);
        }
        let inf = raw
            .get("DEFAULT_CHANCE_OF_INTERFERENCE")
            .map(|v| v.as_float())
            .unwrap_or(0.125);
        Self {
            raw,
            chance_of_interference: inf,
        }
    }

    pub fn save(&self, config_path: &Path) -> Result<(), String> {
        save_ini_file(config_path, &self.raw)
    }

    pub fn get_bool(&self, k: &str) -> bool {
        self.raw.get(k).map(|v| v.as_bool()).unwrap_or(false)
    }

    pub fn get_int(&self, k: &str) -> i32 {
        self.raw.get(k).map(|v| v.as_int()).unwrap_or(0)
    }

    pub fn get_float(&self, k: &str) -> f32 {
        self.raw.get(k).map(|v| v.as_float()).unwrap_or(0.0)
    }

    pub fn get_str(&self, k: &str) -> &str {
        self.raw.get(k).map(|v| v.as_str()).unwrap_or("")
    }

    pub fn get_color(&self, k: &str) -> [u8; 4] {
        self.raw
            .get(k)
            .map(|v| v.as_color())
            .unwrap_or([0, 0, 255, 255])
    }

    pub fn get_str_list(&self, k: &str) -> &[String] {
        self.raw.get(k).map(|v| v.as_str_list()).unwrap_or(&[])
    }

    pub fn get_int_list(&self, k: &str) -> &[i32] {
        self.raw.get(k).map(|v| v.as_int_list()).unwrap_or(&[])
    }

    // Effective getters respecting JAEGGI_MODE / JAEGGI_INTERFACE_DEFAULT_SCORING overrides
    pub fn jaeggi_mode(&self) -> bool {
        self.get_bool("JAEGGI_MODE")
    }

    pub fn jaeggi_scoring(&self) -> bool {
        self.jaeggi_mode() || self.get_bool("JAEGGI_SCORING")
    }

    pub fn jaeggi_ui_force(&self) -> bool {
        self.get_bool("JAEGGI_INTERFACE_DEFAULT_SCORING")
            || (self.jaeggi_mode() && self.get_bool("JAEGGI_FORCE_OPTIONS"))
    }

    pub fn jaeggi_ui_force_extra(&self) -> bool {
        self.get_bool("JAEGGI_INTERFACE_DEFAULT_SCORING")
            || (self.jaeggi_mode() && self.get_bool("JAEGGI_FORCE_OPTIONS_ADDITIONAL"))
    }

    pub fn ui_theme(&self) -> ThemePreset {
        if self.jaeggi_ui_force_extra() {
            ThemePreset::Dark
        } else {
            ThemePreset::from_str(self.get_str("UI_THEME"))
        }
    }

    pub fn set_ui_theme(&mut self, preset: ThemePreset) {
        self.raw
            .insert("UI_THEME".into(), ConfigValue::Str(preset.as_str().into()));
        self.raw
            .insert("BLACK_BACKGROUND".into(), ConfigValue::Bool(preset.is_dark()));
    }

    pub fn black_background(&self) -> bool {
        if self.jaeggi_ui_force_extra() {
            true
        } else {
            self.ui_theme().is_dark()
        }
    }

    pub fn square_material(&self) -> SquareMaterial {
        if self.jaeggi_ui_force() {
            SquareMaterial::Classic
        } else {
            SquareMaterial::from_str(self.get_str("SQUARE_MATERIAL"))
        }
    }

    pub fn animate_squares(&self) -> bool {
        if self.jaeggi_ui_force() {
            false
        } else {
            self.get_bool("ANIMATE_SQUARES")
        }
    }

    pub fn old_style_squares(&self) -> bool {
        if self.jaeggi_ui_force() {
            true
        } else {
            self.get_bool("OLD_STYLE_SQUARES")
        }
    }

    pub fn old_style_sharp_corners(&self) -> bool {
        if self.jaeggi_ui_force() {
            true
        } else {
            self.get_bool("OLD_STYLE_SHARP_CORNERS")
        }
    }

    pub fn show_feedback(&self) -> bool {
        if self.jaeggi_ui_force() {
            false
        } else {
            self.get_bool("SHOW_FEEDBACK")
        }
    }

    pub fn feedback_style(&self) -> FeedbackStyle {
        if self.jaeggi_ui_force() {
            FeedbackStyle::Silent
        } else {
            FeedbackStyle::from_str(self.get_str("FEEDBACK_STYLE"))
        }
    }

    pub fn focus_lead_in(&self) -> bool {
        if self.jaeggi_ui_force_extra() {
            false
        } else {
            self.get_bool("FOCUS_LEAD_IN")
        }
    }

    pub fn zen_mode(&self) -> bool {
        self.jaeggi_ui_force_extra() || self.get_bool("HIDE_TEXT")
    }

    pub fn daily_goal_sessions(&self) -> u32 {
        self.get_int("DAILY_GOAL_SESSIONS").clamp(1, 30) as u32
    }

    pub fn gridlines(&self) -> bool {
        if self.jaeggi_ui_force() {
            false
        } else {
            self.get_bool("GRIDLINES")
        }
    }

    pub fn crosshairs(&self) -> bool {
        if self.jaeggi_ui_force() {
            true
        } else {
            self.get_bool("CROSSHAIRS")
        }
    }

    pub fn enable_mouse(&self) -> bool {
        if self.jaeggi_mode() {
            false
        } else {
            self.get_bool("ENABLE_MOUSE")
        }
    }

    pub fn threshold_advance(&self) -> i32 {
        if self.jaeggi_scoring() {
            self.get_int("JAEGGI_ADVANCE")
        } else {
            self.get_int("THRESHOLD_ADVANCE")
        }
    }

    pub fn threshold_fallback(&self) -> i32 {
        if self.jaeggi_scoring() {
            self.get_int("JAEGGI_FALLBACK")
        } else {
            self.get_int("THRESHOLD_FALLBACK")
        }
    }

    pub fn stimulus_color(&self, color_id: i32) -> [u8; 4] {
        let dark = self.black_background();
        let id = color_id.clamp(1, 8);
        match (id, dark) {
            (4, true) => self.get_color("COLOR_4_BLK"),
            (7, true) => self.get_color("COLOR_7_BLK"),
            _ => self.get_color(&format!("COLOR_{}", id)),
        }
    }

    pub fn default_nback_for_mode(&self, mode_id: u32) -> u32 {
        let key = format!("BACK_{}", mode_id);
        if let Some(v) = self.raw.get(&key) {
            return v.as_int().max(1) as u32;
        }
        if mode_id > 127 {
            return self.default_nback_for_mode(mode_id % 128);
        }
        self.get_int("BACK_DEFAULT").max(1) as u32
    }

    pub fn default_ticks_for_mode(&self, mode_id: u32) -> i32 {
        let key = format!("TICKS_{}", mode_id);
        if let Some(v) = self.raw.get(&key) {
            return v.as_int().max(4);
        }
        if mode_id > 127 {
            let mut bonus = if (mode_id & 128) != 0 {
                self.get_int("BONUS_TICKS_CRAB")
            } else {
                0
            };
            let multi_bits = (mode_id & 768) / 256;
            if multi_bits > 0 {
                bonus += self.get_int(&format!("BONUS_TICKS_MULTI_{}", multi_bits + 1));
            }
            return (bonus + self.default_ticks_for_mode(mode_id % 128)).max(4);
        }
        self.get_int("TICKS_DEFAULT").max(4)
    }

    pub fn calc_trials_total(&self, base_trials: u32, back: u32) -> u32 {
        let factor = self.get_int("NUM_TRIALS_FACTOR").max(0) as u32;
        let exp = self.get_int("NUM_TRIALS_EXPONENT").max(0) as u32;
        base_trials + factor * back.pow(exp)
    }

    pub fn stats_filename(&self) -> String {
        let s = self.get_str("STATSFILE").trim();
        if s.is_empty() {
            "stats.txt".to_string()
        } else {
            s.to_string()
        }
    }
}

/// Resolve data directory matching Python Brain Workshop's exact path priority.
pub fn resolve_data_dir(cli_datadir: Option<&str>) -> PathBuf {
    if let Some(p) = cli_datadir {
        let pb = PathBuf::from(p);
        let _ = fs::create_dir_all(&pb);
        return pb;
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let base = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Brain Workshop")
        .join("data");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".brainworkshop")
        .join("data");

    let _ = fs::create_dir_all(&base);
    base
}

/// Resolve `res/` directory next to executable, macOS bundle Resources, ancestor repo dirs
/// (e.g. when double-clicking `target/release/brainworkshop.exe`), or current working directory.
pub fn resolve_res_dir(cli_resdir: Option<&str>) -> PathBuf {
    let exe = std::env::current_exe().ok();
    resolve_res_dir_from(cli_resdir, exe.as_deref())
}

pub fn resolve_res_dir_from(cli_resdir: Option<&str>, exe_path: Option<&Path>) -> PathBuf {
    if let Some(p) = cli_resdir {
        return PathBuf::from(p);
    }
    if let Some(exe) = exe_path {
        if let Some(parent) = exe.parent() {
            // 1. Direct sibling `res/` (installed / release zip layout)
            let direct = parent.join("res");
            if direct.is_dir() {
                return direct;
            }
            // 2. macOS `.app/Contents/Resources/res`
            let mac_res = parent.join("../Resources/res");
            if mac_res.is_dir() {
                return mac_res;
            }
            // 3. Ancestor directories (handles `target/release/`, `target/debug/`, `target/<triple>/release/`)
            let mut cur = parent.to_path_buf();
            for _ in 0..4 {
                if let Some(up) = cur.parent() {
                    let cand = up.join("res");
                    if cand.is_dir() {
                        return cand;
                    }
                    cur = up.to_path_buf();
                } else {
                    break;
                }
            }
        }
    }
    PathBuf::from("res")
}

pub fn config_path_for_user(data_dir: &Path, user: &str) -> PathBuf {
    if user.eq_ignore_ascii_case("default") {
        data_dir.join("config.ini")
    } else {
        data_dir.join(format!("{}-config.ini", user))
    }
}

pub fn list_users(data_dir: &Path) -> Vec<String> {
    let mut users = vec!["default".to_string()];
    if let Ok(rd) = fs::read_dir(data_dir) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(prefix) = name.strip_suffix("-config.ini") {
                if !prefix.is_empty() && !prefix.eq_ignore_ascii_case("default") {
                    users.push(prefix.to_string());
                }
            }
        }
    }
    users.sort();
    users.dedup();
    users
}

#[derive(Debug, Clone, Default)]
pub struct ResourcePaths {
    pub sprites: BTreeMap<String, Vec<PathBuf>>,
    pub sounds: BTreeMap<String, BTreeMap<String, PathBuf>>,
    pub music: BTreeMap<String, Vec<PathBuf>>,
    pub colored_squares: BTreeMap<String, PathBuf>,
    pub applause: Option<PathBuf>,
    pub brain_icon: Option<PathBuf>,
}

impl ResourcePaths {
    pub fn scan(res_dir: &Path) -> Self {
        let mut rp = Self::default();

        // Sprites
        let sprites_dir = res_dir.join("sprites");
        if let Ok(rd) = fs::read_dir(&sprites_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let pack = entry.file_name().to_string_lossy().to_string();
                    let mut files = collect_files(&p, &["png", "jpg", "jpeg", "gif", "bmp"]);
                    files.sort();
                    if !files.is_empty() {
                        rp.sprites.insert(pack, files);
                    }
                }
            }
        }

        // Sounds
        let sounds_dir = res_dir.join("sounds");
        if let Ok(rd) = fs::read_dir(&sounds_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let set_name = entry.file_name().to_string_lossy().to_string();
                    let files = collect_files(&p, &["wav", "ogg", "mp3", "m4a", "flac"]);
                    let mut by_stem = BTreeMap::new();
                    for f in files {
                        if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
                            let key = stem.to_ascii_lowercase();
                            // Prefer wav over other formats if duplicate stem exists
                            let replace = match by_stem.get(&key) {
                                None => true,
                                Some(prev) => {
                                    f.extension().and_then(|e| e.to_str()).unwrap_or("").eq_ignore_ascii_case("wav")
                                        && !Path::new(prev).extension().and_then(|e| e.to_str()).unwrap_or("").eq_ignore_ascii_case("wav")
                                }
                            };
                            if replace {
                                by_stem.insert(key, f);
                            }
                        }
                    }
                    if !by_stem.is_empty() {
                        rp.sounds.insert(set_name, by_stem);
                    }
                }
            }
        }

        // Music
        let music_dir = res_dir.join("music");
        if let Ok(rd) = fs::read_dir(&music_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let tier = entry.file_name().to_string_lossy().to_string();
                    let mut files = collect_files(&p, &["m4a", "ogg", "mp3", "wav", "flac"]);
                    files.sort();
                    if !files.is_empty() {
                        rp.music.insert(tier, files);
                    }
                }
            }
        }

        // Colored shaded squares
        let sq_dir = res_dir.join("misc").join("colored-squares");
        for f in collect_files(&sq_dir, &["png"]) {
            if let Some(stem) = f.file_stem().and_then(|s| s.to_str()) {
                rp.colored_squares.insert(stem.to_ascii_lowercase(), f);
            }
        }

        // Applause & icon
        let app_files = collect_files(&res_dir.join("misc").join("applause"), &["wav", "ogg", "mp3", "m4a"]);
        rp.applause = app_files.into_iter().next();
        let icon_files = collect_files(&res_dir.join("misc").join("brain"), &["png"]);
        rp.brain_icon = icon_files.into_iter().next();

        rp
    }

    pub fn sprite_pack_names(&self) -> Vec<String> {
        self.sprites.keys().cloned().collect()
    }

    pub fn sound_set_names(&self) -> Vec<String> {
        self.sounds
            .keys()
            .filter(|k| k.as_str() != "operations")
            .cloned()
            .collect()
    }

    pub fn shaded_square_path(&self, color_id: i32) -> Option<&PathBuf> {
        let name = match color_id.clamp(1, 8) {
            1 => "spr_square_blue",
            2 => "spr_square_cyan",
            3 => "spr_square_green",
            4 => "spr_square_grey",
            5 => "spr_square_magenta",
            6 => "spr_square_red",
            7 => "spr_square_white",
            8 => "spr_square_yellow",
            _ => "spr_square_blue",
        };
        self.colored_squares.get(name)
    }
}

fn collect_files(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if exts.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Convert Pyglet key code (stored in config.ini) to human-readable short label.
pub fn key_code_label(code: i32) -> String {
    match code {
        32 => "SPACE".into(),
        59 => ";".into(),
        44 => ",".into(),
        46 => ".".into(),
        47 => "/".into(),
        39 => "'".into(),
        91 => "[".into(),
        93 => "]".into(),
        45 => "-".into(),
        61 => "=".into(),
        65293 => "ENTER".into(),
        65289 => "TAB".into(),
        65288 => "BKSP".into(),
        65361 => "LEFT".into(),
        65362 => "UP".into(),
        65363 => "RIGHT".into(),
        65364 => "DOWN".into(),
        c if (97..=122).contains(&c) => ((c as u8 as char).to_ascii_uppercase()).to_string(),
        c if (48..=57).contains(&c) => (c as u8 as char).to_string(),
        c if (65470..=65481).contains(&c) => format!("F{}", c - 65469),
        other => format!("#{}", other),
    }
}

/// Convert `iced::keyboard::Key` to legacy Pyglet key code so `config.ini` bindings work seamlessly.
pub fn iced_key_to_code(key: &Key) -> Option<i32> {
    match key.as_ref() {
        Key::Character(s) => {
            let ch = s.chars().next()?.to_ascii_lowercase();
            let code = ch as u32;
            if (32..=126).contains(&code) {
                Some(code as i32)
            } else {
                None
            }
        }
        Key::Named(n) => match n {
            Named::Space => Some(32),
            Named::Enter => Some(65293),
            Named::Tab => Some(65289),
            Named::Backspace => Some(65288),
            Named::ArrowLeft => Some(65361),
            Named::ArrowUp => Some(65362),
            Named::ArrowRight => Some(65363),
            Named::ArrowDown => Some(65364),
            Named::F1 => Some(65470),
            Named::F2 => Some(65471),
            Named::F3 => Some(65472),
            Named::F4 => Some(65473),
            Named::F5 => Some(65474),
            Named::F6 => Some(65475),
            Named::F7 => Some(65476),
            Named::F8 => Some(65477),
            Named::F9 => Some(65478),
            Named::F10 => Some(65479),
            Named::F11 => Some(65480),
            Named::F12 => Some(65481),
            _ => None,
        },
        _ => None,
    }
}

/// Convert physical key code (independent of IME / keyboard layout) to legacy Pyglet key code.
/// Ensures hotkeys (`A`, `L`, `X`, `P`, `Space`, `F8`, etc.) work reliably even with Chinese IME active.
pub fn physical_key_to_code(phys: Physical) -> Option<i32> {
    let Physical::Code(code) = phys else {
        return None;
    };
    Some(match code {
        Code::KeyA => 97,
        Code::KeyB => 98,
        Code::KeyC => 99,
        Code::KeyD => 100,
        Code::KeyE => 101,
        Code::KeyF => 102,
        Code::KeyG => 103,
        Code::KeyH => 104,
        Code::KeyI => 105,
        Code::KeyJ => 106,
        Code::KeyK => 107,
        Code::KeyL => 108,
        Code::KeyM => 109,
        Code::KeyN => 110,
        Code::KeyO => 111,
        Code::KeyP => 112,
        Code::KeyQ => 113,
        Code::KeyR => 114,
        Code::KeyS => 115,
        Code::KeyT => 116,
        Code::KeyU => 117,
        Code::KeyV => 118,
        Code::KeyW => 119,
        Code::KeyX => 120,
        Code::KeyY => 121,
        Code::KeyZ => 122,
        Code::Digit0 | Code::Numpad0 => 48,
        Code::Digit1 | Code::Numpad1 => 49,
        Code::Digit2 | Code::Numpad2 => 50,
        Code::Digit3 | Code::Numpad3 => 51,
        Code::Digit4 | Code::Numpad4 => 52,
        Code::Digit5 | Code::Numpad5 => 53,
        Code::Digit6 | Code::Numpad6 => 54,
        Code::Digit7 | Code::Numpad7 => 55,
        Code::Digit8 | Code::Numpad8 => 56,
        Code::Digit9 | Code::Numpad9 => 57,
        Code::Space => 32,
        Code::Semicolon => 59,
        Code::Comma => 44,
        Code::Period => 46,
        Code::Slash => 47,
        Code::Quote => 39,
        Code::BracketLeft => 91,
        Code::BracketRight => 93,
        Code::Minus => 45,
        Code::Equal => 61,
        Code::Enter | Code::NumpadEnter => 65293,
        Code::Tab => 65289,
        Code::Backspace => 65288,
        Code::ArrowLeft => 65361,
        Code::ArrowUp => 65362,
        Code::ArrowRight => 65363,
        Code::ArrowDown => 65364,
        Code::F1 => 65470,
        Code::F2 => 65471,
        Code::F3 => 65472,
        Code::F4 => 65473,
        Code::F5 => 65474,
        Code::F6 => 65475,
        Code::F7 => 65476,
        Code::F8 => 65477,
        Code::F9 => 65478,
        Code::F10 => 65479,
        Code::F11 => 65480,
        Code::F12 => 65481,
        _ => return None,
    })
}

/// Resolve key code preferring logical key and falling back to physical key (IME-safe).
pub fn resolve_key_code(key: &Key, phys: Physical) -> Option<i32> {
    iced_key_to_code(key).or_else(|| physical_key_to_code(phys))
}

/// Map an arithmetic answer key to a char, falling back to the physical key when IME
/// rewrites `Key::Character` (e.g. Chinese IME composing digits).
pub fn arithmetic_char_from_key(key: &Key, phys: Physical) -> Option<char> {
    if let Key::Character(s) = key.as_ref() {
        if let Some(ch) = s.chars().next() {
            if ch.is_ascii_digit() || ch == '-' || ch == '.' {
                return Some(ch);
            }
        }
    }
    let Physical::Code(code) = phys else {
        return None;
    };
    match code {
        Code::Digit0 | Code::Numpad0 => Some('0'),
        Code::Digit1 | Code::Numpad1 => Some('1'),
        Code::Digit2 | Code::Numpad2 => Some('2'),
        Code::Digit3 | Code::Numpad3 => Some('3'),
        Code::Digit4 | Code::Numpad4 => Some('4'),
        Code::Digit5 | Code::Numpad5 => Some('5'),
        Code::Digit6 | Code::Numpad6 => Some('6'),
        Code::Digit7 | Code::Numpad7 => Some('7'),
        Code::Digit8 | Code::Numpad8 => Some('8'),
        Code::Digit9 | Code::Numpad9 => Some('9'),
        Code::Minus | Code::NumpadSubtract => Some('-'),
        Code::Period | Code::NumpadDecimal => Some('.'),
        _ => None,
    }
}

/// Format a value nicely for the Settings UI.
pub fn format_setting_display(spec: &SettingSpec, val: &ConfigValue, modes: &ModeRegistry) -> String {
    match spec.kind {
        SettingKind::Bool => if val.as_bool() { "ON" } else { "OFF" }.to_string(),
        SettingKind::Int { .. } => val.as_int().to_string(),
        SettingKind::Float { .. } => format!("{:.3}", val.as_float())
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string(),
        SettingKind::Choice => {
            let key_s = match val {
                ConfigValue::Int(i) => i.to_string(),
                ConfigValue::Str(s) => s.clone(),
                _ => String::new(),
            };
            spec.choices
                .iter()
                .find(|(v, _)| *v == key_s)
                .map(|(_, l)| (*l).to_string())
                .unwrap_or(key_s)
        }
        SettingKind::GameMode => {
            let id = val.as_int().max(0) as u32;
            format!("{}: {}", id, modes.get(id).long_name)
        }
        SettingKind::Key => format!("{} ({})", key_code_label(val.as_int()), val.as_int()),
        SettingKind::Color => {
            let [r, g, b, a] = val.as_color();
            format!("({}, {}, {}, {})", r, g, b, a)
        }
        SettingKind::ColorList => {
            let nums: Vec<String> = val.as_int_list().iter().map(|i| i.to_string()).collect();
            format!("[{}]", nums.join(", "))
        }
        SettingKind::MultiSound | SettingKind::MultiSprite => {
            let items = val.as_str_list();
            if items.len() <= 2 {
                items.join(", ")
            } else {
                format!("{} +{} more", items[..2].join(", "), items.len() - 2)
            }
        }
        SettingKind::Str { .. } => val.as_str().to_string(),
        SettingKind::StrList => format!("{} items", val.as_str_list().len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_config_keys_roundtrip() {
        let specs = build_setting_specs();
        assert_eq!(specs.len(), 116, "Must cover all 108 legacy + 8 modern config.ini keys");

        let defaults = default_config_values("default");
        assert_eq!(defaults.len(), 116);
        for spec in &specs {
            assert!(defaults.contains_key(spec.key), "Missing default for {}", spec.key);
        }

        let tmp = std::env::temp_dir().join("bw_rust_cfg_test.ini");
        save_ini_file(&tmp, &defaults).unwrap();
        let reloaded = parse_ini_file(&tmp, "default");
        assert_eq!(reloaded.len(), 116);
        for (k, v) in &defaults {
            assert_eq!(reloaded.get(k), Some(v), "Mismatch on key {}", k);
        }
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn regression_setup_dialog_uses_effective_feedback_getters() {
        let mut cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.125,
        };
        cfg.raw.insert("JAEGGI_INTERFACE_DEFAULT_SCORING".into(), ConfigValue::Bool(true));
        cfg.raw.insert("SHOW_FEEDBACK".into(), ConfigValue::Bool(true));
        cfg.raw.insert("FEEDBACK_STYLE".into(), ConfigValue::Str("classic".into()));
        assert!(cfg.get_bool("SHOW_FEEDBACK"), "raw value is on");
        assert!(!cfg.show_feedback(), "Jaeggi force must suppress feedback");
        assert_eq!(cfg.feedback_style(), FeedbackStyle::Silent);

        let modes = crate::modes::ModeRegistry::build();
        let res = ResourcePaths::default();
        let st = crate::ui::setup::SetupDialogState::from_app(
            crate::ui::setup::SetupTab::Visual,
            2,
            &cfg,
            &modes,
            &res,
        );
        assert!(!st.show_feedback, "Setup must mirror effective show_feedback()");
        assert_eq!(st.feedback_style, FeedbackStyle::Silent, "Setup must mirror effective feedback_style()");
    }

    #[test]
    fn regression_legacy_config_without_batch2_keys_loads_clean_defaults() {
        let tmp = std::env::temp_dir().join("bw_rust_legacy_cfg_test.ini");
        let legacy_ini = "[DEFAULT]\nGAME_MODE = 2\nBLACK_BACKGROUND = True\nOLD_STYLE_SQUARES = True\nKEY_POSITION1 = 97\nKEY_AUDIO = 108\n";
        fs::write(&tmp, legacy_ini).unwrap();
        let cfg = AppConfig::load(&tmp, "default");
        assert!(cfg.black_background());
        assert_eq!(cfg.ui_theme(), ThemePreset::Dark, "Legacy BLACK_BACKGROUND=True must inherit Dark theme");
        assert_eq!(cfg.square_material(), SquareMaterial::Classic, "Legacy OLD_STYLE_SQUARES=True must inherit Classic material");
        assert_eq!(cfg.feedback_style(), FeedbackStyle::Classic);
        assert!(cfg.focus_lead_in());
        assert_eq!(cfg.daily_goal_sessions(), 5);
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn regression_key_presets_apply_detect_and_avoid_collisions() {
        let mut map = default_config_values("default");
        assert_eq!(KeyPreset::detect(&map), Some(KeyPreset::TwoHandClassic));

        for preset in KeyPreset::ALL {
            preset.apply_to(&mut map);
            assert_eq!(KeyPreset::detect(&map), Some(preset));
            let (p1, a1, col, img, a2) = preset.primary_codes();
            let uniq: std::collections::HashSet<i32> = [p1, a1, col, img, a2].into_iter().collect();
            assert_eq!(uniq.len(), 5, "Preset {:?} must have 5 distinct primary keys", preset);
        }

        // Custom combination should return None from detect
        map.insert("KEY_POSITION1".into(), ConfigValue::Int(113)); // Q
        assert_eq!(KeyPreset::detect(&map), None);
    }

    #[test]
    fn regression_physical_key_fallback_works_under_ime() {
        // Simulate Chinese IME delivering Key::Unidentified while physical key is known
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::KeyA)), Some(97));
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::KeyL)), Some(108));
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::KeyX)), Some(120));
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::KeyP)), Some(112));
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::Space)), Some(32));
        assert_eq!(resolve_key_code(&Key::Unidentified, Physical::Code(Code::F8)), Some(65477));
    }

    #[test]
    fn regression_resolve_res_dir_finds_repo_res_from_target_release() {
        let fake_root = std::env::temp_dir().join("bw_rust_res_resolve_test");
        let _ = fs::remove_dir_all(&fake_root);
        let res_dir = fake_root.join("res");
        let rel_dir = fake_root.join("target").join("release");
        fs::create_dir_all(&res_dir).unwrap();
        fs::create_dir_all(&rel_dir).unwrap();

        let fake_exe = rel_dir.join("brainworkshop.exe");
        let resolved = resolve_res_dir_from(None, Some(&fake_exe));
        assert_eq!(
            resolved, res_dir,
            "Launching target/release/brainworkshop.exe directly must still locate repo root res/"
        );

        let _ = fs::remove_dir_all(&fake_root);
    }

    #[test]
    fn regression_dashboard_effective_getters_respect_jaeggi_ui_force() {
        let mut cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.2,
        };
        // Exact C2 scenario: interface default scoring forced, but JAEGGI_MODE off.
        cfg.raw.insert("JAEGGI_MODE".into(), ConfigValue::Bool(false));
        cfg.raw.insert(
            "JAEGGI_INTERFACE_DEFAULT_SCORING".into(),
            ConfigValue::Bool(true),
        );
        assert!(!cfg.jaeggi_mode());
        assert!(cfg.jaeggi_ui_force());
        assert!(cfg.jaeggi_ui_force_extra());
        assert_eq!(cfg.feedback_style(), FeedbackStyle::Silent);
        assert_eq!(cfg.ui_theme(), ThemePreset::Dark);
        assert!(!cfg.focus_lead_in());
        assert!(
            cfg.zen_mode(),
            "zen_mode must match GameSession's forced hide_text, not raw HIDE_TEXT"
        );
        assert!(!cfg.get_bool("HIDE_TEXT"), "raw HIDE_TEXT remains untouched");
    }

    #[test]
    fn regression_arithmetic_char_from_key_ime_fallback() {
        // Normal ASCII path still wins when physical key is unrelated.
        assert_eq!(
            arithmetic_char_from_key(&Key::Character("7".into()), Physical::Code(Code::KeyA)),
            Some('7')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Character("-".into()), Physical::Code(Code::KeyA)),
            Some('-')
        );
        // IME path: Key::Unidentified or composed non-ASCII text falls back to physical key.
        assert_eq!(
            arithmetic_char_from_key(&Key::Unidentified, Physical::Code(Code::Digit7)),
            Some('7')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Character("中".into()), Physical::Code(Code::Digit5)),
            Some('5')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Unidentified, Physical::Code(Code::Numpad3)),
            Some('3')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Unidentified, Physical::Code(Code::Minus)),
            Some('-')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Unidentified, Physical::Code(Code::NumpadDecimal)),
            Some('.')
        );
        assert_eq!(
            arithmetic_char_from_key(&Key::Unidentified, Physical::Code(Code::KeyA)),
            None
        );
    }
}
