"""
In-window pure-Pyglet Settings GUI for Brain Workshop.

Provides full mouse + keyboard editing of all 108 config.ini settings
organized into 8 categories with live search, RGBA color picker,
key-binding capture, multi-select checklists, visual color-order editor,
game mode configurator, comment-preserving config.ini persistence, and
clean save-and-restart support.
"""

import ast
import configparser
import copy
import os
import re
from io import StringIO

import pyglet
from pyglet import shapes
from pyglet.graphics import Group
from pyglet.window import key, mouse


# Keys forbidden for game input bindings (matches config.ini documentation)
FORBIDDEN_BIND_KEYS = {
    key.ESCAPE: 'ESC',
    key.X: 'X',
    key.P: 'P',
    key.F8: 'F8',
    key.F10: 'F10',
}

# Standard base game modes (matches Mode.mode_names & config.ini)
BASE_GAME_MODES = [
    (2, 'Dual'),
    (3, 'P-C-A (Triple)'),
    (4, 'Dual Combination'),
    (5, 'Tri Combination'),
    (6, 'Quad Combination'),
    (7, 'Arithmetic'),
    (8, 'Dual Arithmetic'),
    (9, 'Triple Arithmetic'),
    (10, 'Position'),
    (11, 'Sound'),
    (12, 'Tri Comb (Color)'),
    (20, 'P-C'),
    (21, 'P-I'),
    (22, 'C-A'),
    (23, 'I-A'),
    (24, 'C-I'),
    (25, 'P-C-I'),
    (26, 'P-I-A'),
    (27, 'C-I-A'),
    (28, 'Quad'),
    (100, 'A-A (Dual Audio)'),
    (101, 'P-A-A'),
    (102, 'C-A-A'),
    (103, 'I-A-A'),
    (104, 'P-C-A-A'),
    (105, 'P-I-A-A'),
    (106, 'C-I-A-A'),
    (107, 'P-C-I-A-A (Pentuple)'),
]
BASE_MODE_MAP = dict(BASE_GAME_MODES)

VISUAL_COLOR_NAMES = {
    1: 'Blue',
    2: 'Cyan',
    3: 'Green',
    4: 'Grey',
    5: 'Magenta',
    6: 'Red',
    7: 'White',
    8: 'Yellow',
}

PRESET_SWATCHES = [
    (0, 0, 255, 255),
    (0, 255, 255, 255),
    (0, 255, 0, 255),
    (255, 255, 0, 255),
    (255, 128, 0, 255),
    (255, 0, 0, 255),
    (255, 0, 255, 255),
    (128, 0, 255, 255),
    (0, 0, 0, 255),
    (48, 48, 48, 255),
    (128, 128, 128, 255),
    (208, 208, 208, 255),
    (240, 240, 240, 255),
    (255, 255, 255, 255),
    (64, 255, 64, 255),
    (64, 64, 255, 255),
    (255, 64, 64, 255),
]

QUICK_KEYS = [
    'BLACK_BACKGROUND',
    'WINDOW_FULLSCREEN',
    'WINDOW_WIDTH',
    'WINDOW_HEIGHT',
    'GAME_MODE',
    'MANUAL',
    'ENABLE_MOUSE',
    'TICKS_DEFAULT',
    'NUM_TRIALS',
    'THRESHOLD_ADVANCE',
    'THRESHOLD_FALLBACK',
    'DEFAULT_CHANCE_OF_INTERFERENCE',
    'USE_MUSIC',
    'MUSIC_VOLUME',
    'SFX_VOLUME',
    'KEY_POSITION1',
    'KEY_AUDIO',
]

RULES_SCORING_KEYS = [
    'GAME_MODE',
    'MANUAL',
    'VARIABLE_NBACK',
    'RESET_LEVEL',
    'TICKS_DEFAULT',
    'NUM_TRIALS',
    'THRESHOLD_ADVANCE',
    'THRESHOLD_FALLBACK',
    'THRESHOLD_FALLBACK_SESSIONS',
    'CHANCE_OF_GUARANTEED_MATCH',
    'DEFAULT_CHANCE_OF_INTERFERENCE',
    'JAEGGI_MODE',
]

CONTROLS_AUDIO_KEYS = [
    'ENABLE_MOUSE',
    'KEY_POSITION1',
    'KEY_AUDIO',
    'KEY_COLOR',
    'KEY_IMAGE',
    'KEY_AUDIO2',
    'KEY_ADVANCE',
    'USE_SESSION_FEEDBACK',
    'USE_MUSIC',
    'USE_MUSIC_MANUAL',
    'USE_APPLAUSE',
    'MUSIC_VOLUME',
    'SFX_VOLUME',
]

CURATED_TAB_KEYS = {
    'Quick': QUICK_KEYS,
    'Rules & Scoring': RULES_SCORING_KEYS,
    'Controls & Audio': CONTROLS_AUDIO_KEYS,
}

CATEGORIES = [
    'Display',
    'Gameplay',
    'Timing & Scoring',
    'Jaeggi',
    'Audio & Media',
    'Colors',
    'Keys',
    'Arithmetic & Misc',
]

ESSENTIAL_TABS = ['Quick', 'Display', 'Rules & Scoring', 'Controls & Audio']
ADVANCED_TABS = [c for c in CATEGORIES if c != 'Display']
SIDEBAR_TABS = ESSENTIAL_TABS + ADVANCED_TABS


class SettingSpec:
    __slots__ = (
        'key', 'category', 'label', 'kind', 'desc',
        'min_val', 'max_val', 'step', 'choices', 'source', 'unquoted',
    )

    def __init__(
        self,
        key_name,
        category,
        label,
        kind,
        desc,
        min_val=None,
        max_val=None,
        step=1,
        choices=None,
        source=None,
        unquoted=False,
    ):
        self.key = key_name
        self.category = category
        self.label = label
        self.kind = kind
        self.desc = desc
        self.min_val = min_val
        self.max_val = max_val
        self.step = step
        self.choices = choices
        self.source = source
        self.unquoted = unquoted


def build_setting_specs():
    """Return ordered list of SettingSpec covering all 108 config.ini keys."""
    S = SettingSpec
    return [
        # --- Display (13) ---
        S('WINDOW_FULLSCREEN', 'Display', 'Fullscreen Mode', 'bool',
          'Launch Brain Workshop in fullscreen mode instead of windowed mode.'),
        S('WINDOW_WIDTH', 'Display', 'Window Width', 'int',
          'Window width in pixels (windowed mode). Minimum: 800.',
          min_val=800, max_val=7680, step=16),
        S('WINDOW_HEIGHT', 'Display', 'Window Height', 'int',
          'Window height in pixels (windowed mode). Minimum: 600.',
          min_val=600, max_val=4320, step=16),
        S('BLACK_BACKGROUND', 'Display', 'Dark (Black) Background', 'bool',
          'Use a black background with light text instead of white background.'),
        S('SKIP_TITLE_SCREEN', 'Display', 'Skip Title Screen (Legacy)', 'bool',
          'Legacy config.ini flag (modern Dashboard already launches straight in).'),
        S('SHOW_FEEDBACK', 'Display', 'Show Input Feedback', 'bool',
          'Highlight correct, missed, and incorrect responses during trials.'),
        S('HIDE_TEXT', 'Display', 'Hide In-Game Text', 'bool',
          'Hide labels during sessions by default (also toggleable with F8).'),
        S('FIELD_EXPAND', 'Display', 'Expand Field to Full Height', 'bool',
          'Expand the stimulus grid to fill screen height (best with Hide Text).'),
        S('GRIDLINES', 'Display', 'Show Grid Lines', 'bool',
          'Draw the 3x3 grid lines around visual stimulus positions.'),
        S('CROSSHAIRS', 'Display', 'Show Center Crosshair', 'bool',
          'Draw the fixation crosshair in the center cell.'),
        S('ANIMATE_SQUARES', 'Display', 'Animate Squares', 'bool',
          'Animate stimulus squares as they appear.'),
        S('OLD_STYLE_SQUARES', 'Display', 'Flat Classic Squares', 'bool',
          'Use flat single-color squares (pre-4.1 style) instead of shaded sprites.'),
        S('OLD_STYLE_SHARP_CORNERS', 'Display', 'Sharp Square Corners', 'bool',
          'Use sharp 90-degree corners on flat squares instead of rounded corners.'),

        # --- Gameplay (16) ---
        S('GAME_MODE', 'Gameplay', 'Starting Game Mode', 'gamemode',
          'Default N-Back game mode on startup (supports Crab +128 & Multi modes).'),
        S('MANUAL', 'Gameplay', 'Start in Manual Mode', 'bool',
          'Start in Manual mode (adjust N, trials, and speed freely with F1-F6).'),
        S('ENABLE_MOUSE', 'Gameplay', 'Enable Mouse Input', 'bool',
          'Allow left/right mouse buttons for Dual N-Back input (disabled in Jaeggi).'),
        S('MULTI_MODE', 'Gameplay', 'Multi-Stimulus Identifier', 'choice',
          'How simultaneous visual stimuli are distinguished in multi-modes.',
          choices=[('color', 'Color'), ('image', 'Image')]),
        S('VARIABLE_NBACK', 'Gameplay', 'Variable N-Back', 'choice',
          'Use static N-back level or variable N-back per trial.',
          choices=[(0, 'Static (0)'), (1, 'Variable (1)')]),
        S('RESET_LEVEL', 'Gameplay', 'Reset Level Daily', 'bool',
          'Reset N-back level to mode default each day instead of resuming.'),
        S('NUM_TRIALS', 'Gameplay', 'Base Trials per Session', 'int',
          'Base trial count: Total = NUM_TRIALS + FACTOR * n^EXPONENT.',
          min_val=1, max_val=200, step=1),
        S('NUM_TRIALS_FACTOR', 'Gameplay', 'Trials Formula Factor', 'int',
          'Multiplier on n^EXPONENT added to base trials per session.',
          min_val=0, max_val=20, step=1),
        S('NUM_TRIALS_EXPONENT', 'Gameplay', 'Trials Formula Exponent', 'int',
          'Exponent applied to N-back level in trials formula.',
          min_val=0, max_val=5, step=1),
        S('BACK_DEFAULT', 'Gameplay', 'Default Starting N-Back', 'int',
          'Default starting N-back level for modes without a specific override.',
          min_val=1, max_val=30, step=1),
        S('BACK_4', 'Gameplay', 'Starting N: Dual Combination (4)', 'int',
          'Default starting N-back level for mode 4 (Dual Combination).',
          min_val=1, max_val=30, step=1),
        S('BACK_5', 'Gameplay', 'Starting N: Tri Combination (5)', 'int',
          'Default starting N-back level for mode 5 (Tri Combination).',
          min_val=1, max_val=30, step=1),
        S('BACK_6', 'Gameplay', 'Starting N: Quad Combination (6)', 'int',
          'Default starting N-back level for mode 6 (Quad Combination).',
          min_val=1, max_val=30, step=1),
        S('BACK_7', 'Gameplay', 'Starting N: Arithmetic (7)', 'int',
          'Default starting N-back level for mode 7 (Arithmetic).',
          min_val=1, max_val=30, step=1),
        S('BACK_8', 'Gameplay', 'Starting N: Dual Arithmetic (8)', 'int',
          'Default starting N-back level for mode 8 (Dual Arithmetic).',
          min_val=1, max_val=30, step=1),
        S('BACK_9', 'Gameplay', 'Starting N: Triple Arithmetic (9)', 'int',
          'Default starting N-back level for mode 9 (Triple Arithmetic).',
          min_val=1, max_val=30, step=1),

        # --- Timing & Scoring (18) ---
        S('TICKS_DEFAULT', 'Timing & Scoring', 'Default Trial Ticks (0.1s)', 'int',
          'Default trial duration in 0.1s ticks (30 = 3.0s). Minimum: 4.',
          min_val=4, max_val=200, step=1),
        S('TICKS_4', 'Timing & Scoring', 'Ticks: Dual Combination (4)', 'int',
          'Trial duration in 0.1s ticks for mode 4.',
          min_val=4, max_val=200, step=1),
        S('TICKS_5', 'Timing & Scoring', 'Ticks: Tri Combination (5)', 'int',
          'Trial duration in 0.1s ticks for mode 5.',
          min_val=4, max_val=200, step=1),
        S('TICKS_6', 'Timing & Scoring', 'Ticks: Quad Combination (6)', 'int',
          'Trial duration in 0.1s ticks for mode 6.',
          min_val=4, max_val=200, step=1),
        S('TICKS_7', 'Timing & Scoring', 'Ticks: Arithmetic (7)', 'int',
          'Trial duration in 0.1s ticks for mode 7.',
          min_val=4, max_val=200, step=1),
        S('TICKS_8', 'Timing & Scoring', 'Ticks: Dual Arithmetic (8)', 'int',
          'Trial duration in 0.1s ticks for mode 8.',
          min_val=4, max_val=200, step=1),
        S('TICKS_9', 'Timing & Scoring', 'Ticks: Triple Arithmetic (9)', 'int',
          'Trial duration in 0.1s ticks for mode 9.',
          min_val=4, max_val=200, step=1),
        S('BONUS_TICKS_CRAB', 'Timing & Scoring', 'Crab Mode Tick Bonus', 'int',
          'Extra 0.1s ticks added in Crab mode (can be negative).',
          min_val=-50, max_val=100, step=1),
        S('BONUS_TICKS_MULTI_2', 'Timing & Scoring', 'Double Mode Tick Bonus', 'int',
          'Extra 0.1s ticks added in Double (2x) simultaneous mode.',
          min_val=-50, max_val=100, step=1),
        S('BONUS_TICKS_MULTI_3', 'Timing & Scoring', 'Triple Mode Tick Bonus', 'int',
          'Extra 0.1s ticks added in Triple (3x) simultaneous mode.',
          min_val=-50, max_val=100, step=1),
        S('BONUS_TICKS_MULTI_4', 'Timing & Scoring', 'Quadruple Mode Tick Bonus', 'int',
          'Extra 0.1s ticks added in Quadruple (4x) simultaneous mode.',
          min_val=-50, max_val=100, step=1),
        S('THRESHOLD_ADVANCE', 'Timing & Scoring', 'Advance Threshold (%)', 'int',
          'Score percentage to advance N-back level (101 disables auto-advance).',
          min_val=0, max_val=101, step=1),
        S('THRESHOLD_FALLBACK', 'Timing & Scoring', 'Fallback Threshold (%)', 'int',
          'Score percentage below which fallback counts (0 disables fallback).',
          min_val=0, max_val=100, step=1),
        S('THRESHOLD_FALLBACK_SESSIONS', 'Timing & Scoring', 'Fallback Session Count', 'int',
          'Consecutive sessions below fallback threshold before decreasing N.',
          min_val=1, max_val=20, step=1),
        S('JAEGGI_ADVANCE', 'Timing & Scoring', 'Jaeggi Advance Threshold (%)', 'int',
          'Score percentage to advance level when Jaeggi scoring is active.',
          min_val=0, max_val=101, step=1),
        S('JAEGGI_FALLBACK', 'Timing & Scoring', 'Jaeggi Fallback Threshold (%)', 'int',
          'Score percentage to fall back a level when Jaeggi scoring is active.',
          min_val=0, max_val=100, step=1),
        S('CHANCE_OF_GUARANTEED_MATCH', 'Timing & Scoring', 'Guaranteed Match Chance', 'float',
          'Extra probability (0.0-1.0) of forcing a match beyond random 1/8.',
          min_val=0.0, max_val=1.0, step=0.025),
        S('DEFAULT_CHANCE_OF_INTERFERENCE', 'Timing & Scoring', 'Interference (Lure) Chance', 'float',
          'Default probability (0.0-1.0) of generating near-miss lure trials.',
          min_val=0.0, max_val=1.0, step=0.025),

        # --- Jaeggi (5) ---
        S('JAEGGI_INTERFACE_DEFAULT_SCORING', 'Jaeggi', 'Jaeggi UI + Default Scoring', 'bool',
          'Use Jaeggi dark fullscreen UI while keeping standard BW scoring & modes.'),
        S('JAEGGI_MODE', 'Jaeggi', 'Jaeggi Protocol Mode', 'bool',
          'Emulate original Jaeggi study protocol (4+4+2 matches, Dual N-Back only).'),
        S('JAEGGI_SCORING', 'Jaeggi', 'Jaeggi Scoring Formula', 'bool',
          'Score as (TP+TN)/(TP+TN+FP+FN) per modality and use the lowest score.'),
        S('JAEGGI_FORCE_OPTIONS', 'Jaeggi', 'Jaeggi Force Appearance/Audio', 'bool',
          'In Jaeggi mode, force letters audio, flat sharp squares, no feedback/grid.'),
        S('JAEGGI_FORCE_OPTIONS_ADDITIONAL', 'Jaeggi', 'Jaeggi Force Fullscreen/Dark', 'bool',
          'In Jaeggi mode, also force black background, fullscreen, hidden text, expand.'),

        # --- Audio & Media (11) ---
        S('USE_SESSION_FEEDBACK', 'Audio & Media', 'Session Performance Feedback', 'bool',
          'Show end-of-session feedback. Disabling also disables music & applause.'),
        S('USE_MUSIC', 'Audio & Media', 'Enable Reward Music', 'bool',
          'Play background music clips when achieving good/great/advance scores.'),
        S('USE_MUSIC_MANUAL', 'Audio & Media', 'Music in Manual Mode', 'bool',
          'Allow reward music to play in Manual mode as well.'),
        S('USE_APPLAUSE', 'Audio & Media', 'Enable Applause SFX', 'bool',
          'Play applause sound effect on level advance.'),
        S('MUSIC_VOLUME', 'Audio & Media', 'Music Volume', 'float',
          'Reward music volume from 0.0 (silent) to 1.0 (full).',
          min_val=0.0, max_val=1.0, step=0.05),
        S('SFX_VOLUME', 'Audio & Media', 'SFX / Applause Volume', 'float',
          'Sound effects and applause volume from 0.0 (silent) to 1.0 (full).',
          min_val=0.0, max_val=1.0, step=0.05),
        S('AUDIO1_SETS', 'Audio & Media', 'Primary Audio Sets', 'multiset',
          'Sound sets enabled for Audio Channel 1 (click to choose).',
          source='sounds'),
        S('AUDIO2_SETS', 'Audio & Media', 'Secondary Audio Sets (Dual Audio)', 'multiset',
          'Sound sets enabled for Audio Channel 2 in Dual Audio (A-A) modes.',
          source='sounds'),
        S('CHANNEL_AUDIO1', 'Audio & Media', 'Audio 1 Stereo Channel', 'choice',
          'Stereo pan position for Audio Channel 1 in Dual Audio tasks.',
          choices=[('left', 'Left'), ('center', 'Center'), ('right', 'Right')]),
        S('CHANNEL_AUDIO2', 'Audio & Media', 'Audio 2 Stereo Channel', 'choice',
          'Stereo pan position for Audio Channel 2 in Dual Audio tasks.',
          choices=[('left', 'Left'), ('center', 'Center'), ('right', 'Right')]),
        S('IMAGE_SETS', 'Audio & Media', 'Image Sprite Sets', 'multiset',
          'Subfolders in res/sprites/ enabled for Image N-Back modes.',
          source='sprites'),

        # --- Colors (16) ---
        S('VISUAL_COLORS', 'Colors', 'Non-Color Mode Square Colors', 'colorlist',
          'Color IDs (1-8) used for visual squares in non-Color modes.'),
        S('COLOR_1', 'Colors', 'Color 1 (Blue)', 'color',
          'RGBA color 1 (also primary Dual N-Back square when flat squares enabled).'),
        S('COLOR_2', 'Colors', 'Color 2 (Cyan)', 'color',
          'RGBA color 2 for Color N-Back / flat squares.'),
        S('COLOR_3', 'Colors', 'Color 3 (Green)', 'color',
          'RGBA color 3 for Color N-Back / flat squares.'),
        S('COLOR_4', 'Colors', 'Color 4 (Light BG)', 'color',
          'RGBA color 4 used when Black Background is False.'),
        S('COLOR_4_BLK', 'Colors', 'Color 4 (Dark BG)', 'color',
          'RGBA color 4 used when Black Background is True.'),
        S('COLOR_5', 'Colors', 'Color 5 (Magenta)', 'color',
          'RGBA color 5 for Color N-Back / flat squares.'),
        S('COLOR_6', 'Colors', 'Color 6 (Red)', 'color',
          'RGBA color 6 for Color N-Back / flat squares.'),
        S('COLOR_7', 'Colors', 'Color 7 (Light BG)', 'color',
          'RGBA color 7 used when Black Background is False.'),
        S('COLOR_7_BLK', 'Colors', 'Color 7 (Dark BG)', 'color',
          'RGBA color 7 used when Black Background is True.'),
        S('COLOR_8', 'Colors', 'Color 8 (Yellow)', 'color',
          'RGBA color 8 for Color N-Back / flat squares.'),
        S('COLOR_TEXT', 'Colors', 'Text Color (Light BG)', 'color',
          'Primary UI text RGBA color when Black Background is False.'),
        S('COLOR_TEXT_BLK', 'Colors', 'Text Color (Dark BG)', 'color',
          'Primary UI text RGBA color when Black Background is True.'),
        S('COLOR_LABEL_CORRECT', 'Colors', 'Feedback: Correct Color', 'color',
          'Input label RGBA color for a correct match press.'),
        S('COLOR_LABEL_OOPS', 'Colors', 'Feedback: Missed (Oops) Color', 'color',
          'Input label RGBA color when a match was missed.'),
        S('COLOR_LABEL_INCORRECT', 'Colors', 'Feedback: Incorrect Color', 'color',
          'Input label RGBA color for a false-positive press.'),

        # --- Keys (16) ---
        S('KEY_POSITION1', 'Keys', 'Position 1 Match', 'key',
          'Key for Position match (default: A / 97).'),
        S('KEY_AUDIO', 'Keys', 'Audio 1 Match', 'key',
          'Key for Audio 1 match (default: L / 108).'),
        S('KEY_AUDIO2', 'Keys', 'Audio 2 Match', 'key',
          'Key for Audio 2 match in Dual Audio modes (default: ; / 59).'),
        S('KEY_COLOR', 'Keys', 'Color Match', 'key',
          'Key for Color match (default: F / 102).'),
        S('KEY_IMAGE', 'Keys', 'Image Match', 'key',
          'Key for Image match (default: J / 106).'),
        S('KEY_POSITION2', 'Keys', 'Position 2 Match (Multi)', 'key',
          'Key for 2nd simultaneous position stimulus (default: S / 115).'),
        S('KEY_POSITION3', 'Keys', 'Position 3 Match (Multi)', 'key',
          'Key for 3rd simultaneous position stimulus (default: D / 100).'),
        S('KEY_POSITION4', 'Keys', 'Position 4 Match (Multi)', 'key',
          'Key for 4th simultaneous position stimulus (default: F / 102).'),
        S('KEY_VIS1', 'Keys', 'Visual 1 Match (Multi)', 'key',
          'Key for 1st color/image match in multi-stimulus mode (default: G / 103).'),
        S('KEY_VIS2', 'Keys', 'Visual 2 Match (Multi)', 'key',
          'Key for 2nd color/image match in multi-stimulus mode (default: H / 104).'),
        S('KEY_VIS3', 'Keys', 'Visual 3 Match (Multi)', 'key',
          'Key for 3rd color/image match in multi-stimulus mode (default: J / 106).'),
        S('KEY_VIS4', 'Keys', 'Visual 4 Match (Multi)', 'key',
          'Key for 4th color/image match in multi-stimulus mode (default: K / 107).'),
        S('KEY_VISVIS', 'Keys', 'Visual & N-Visual (Comb)', 'key',
          'Key for Visual/N-Visual match in Combination modes (default: S / 115).'),
        S('KEY_VISAUDIO', 'Keys', 'Visual & N-Audio (Comb)', 'key',
          'Key for Visual/N-Audio match in Combination modes (default: D / 100).'),
        S('KEY_AUDIOVIS', 'Keys', 'Audio & N-Visual (Comb)', 'key',
          'Key for Audio/N-Visual match in Combination modes (default: J / 106).'),
        S('KEY_ADVANCE', 'Keys', 'Self-Paced Advance Key', 'key',
          'Key to advance to the next trial in Self-Paced mode (default: Enter / 65293).'),

        # --- Arithmetic & Misc (13) ---
        S('ARITHMETIC_MAX_NUMBER', 'Arithmetic & Misc', 'Arithmetic Max Number', 'int',
          'Maximum operand value used in Arithmetic N-Back mode.',
          min_val=1, max_val=999, step=1),
        S('ARITHMETIC_USE_NEGATIVES', 'Arithmetic & Misc', 'Allow Negative Answers', 'bool',
          'Allow negative results in Arithmetic N-Back mode.'),
        S('ARITHMETIC_USE_ADDITION', 'Arithmetic & Misc', 'Enable Addition (+)', 'bool',
          'Include addition problems in Arithmetic N-Back mode.'),
        S('ARITHMETIC_USE_SUBTRACTION', 'Arithmetic & Misc', 'Enable Subtraction (-)', 'bool',
          'Include subtraction problems in Arithmetic N-Back mode.'),
        S('ARITHMETIC_USE_MULTIPLICATION', 'Arithmetic & Misc', 'Enable Multiplication (x)', 'bool',
          'Include multiplication problems in Arithmetic N-Back mode.'),
        S('ARITHMETIC_USE_DIVISION', 'Arithmetic & Misc', 'Enable Division (/)', 'bool',
          'Include division problems in Arithmetic N-Back mode.'),
        S('ARITHMETIC_ACCEPTABLE_DECIMALS', 'Arithmetic & Misc', 'Acceptable Decimals', 'strlist',
          'Comma-separated list of decimal strings allowed in Arithmetic division.'),
        S('SACCADIC_DELAY', 'Arithmetic & Misc', 'Saccadic Switch Delay (s)', 'float',
          'Seconds to wait before switching the dot in Saccadic eye exercise.',
          min_val=0.05, max_val=10.0, step=0.05),
        S('SACCADIC_REPETITIONS', 'Arithmetic & Misc', 'Saccadic Repetitions', 'int',
          'Number of dot switches per Saccadic eye exercise.',
          min_val=1, max_val=1000, step=5),
        S('STATSFILE', 'Arithmetic & Misc', 'Stats File Name', 'str',
          'Filename for session statistics inside data folder (default: stats.txt).',
          unquoted=True),
        S('ROLLOVER_HOUR', 'Arithmetic & Misc', 'Daily Rollover Hour (0-23)', 'int',
          'Hour of day (0-23) when daily stats roll over to a new day.',
          min_val=0, max_val=23, step=1),
        S('VERSION_CHECK_ON_STARTUP', 'Arithmetic & Misc', 'Check Updates on Startup', 'bool',
          'Check online for newer Brain Workshop versions when launching.'),
        S('PANHANDLE_FREQUENCY', 'Arithmetic & Misc', 'Donation Reminder Freq', 'int',
          'Show donation reminder every N sessions (0 disables reminders).',
          min_val=0, max_val=10000, step=10),
    ]


SETTING_SPECS = build_setting_specs()
SPEC_BY_KEY = {s.key: s for s in SETTING_SPECS}


# ---------------------------------------------------------------------------
# Config file reading & comment-preserving writing
# ---------------------------------------------------------------------------

def _safe_eval(text):
    stripped = text.strip()
    try:
        return ast.literal_eval(stripped)
    except Exception:
        return stripped


def load_raw_config(default_contents, filepath):
    """Return (defaults_dict, current_dict) directly from INI without runtime overrides."""
    default_cp = configparser.ConfigParser()
    default_cp.read_file(StringIO(default_contents))
    defaults = {k.upper(): _safe_eval(v) for k, v in default_cp.items('DEFAULT')}

    current = copy.deepcopy(defaults)
    if filepath and os.path.isfile(filepath):
        user_cp = configparser.ConfigParser()
        user_cp.read(filepath, encoding='utf-8')
        for k, v in user_cp.items('DEFAULT'):
            current[k.upper()] = _safe_eval(v)
    return defaults, current


def format_config_value(key_name, value):
    """Format a Python value cleanly for Brain Workshop's config.ini parser."""
    spec = SPEC_BY_KEY.get(key_name)
    if spec and spec.unquoted:
        return str(value).strip()
    if isinstance(value, bool):
        return 'True' if value else 'False'
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        # Clean decimal formatting avoiding 0.30000000000000004
        text = f'{value:.6f}'.rstrip('0').rstrip('.')
        if '.' not in text:
            text += '.0'
        return text
    if isinstance(value, tuple):
        return '(' + ', '.join(str(int(x)) for x in value) + ')'
    if isinstance(value, list):
        return repr(value)
    return repr(str(value))


_ASSIGN_RE = re.compile(r'^([A-Za-z_][A-Za-z0-9_]*)\s*=')


def serialize_config_text(template_text, values):
    """Update KEY = VALUE assignments inside template_text while keeping comments/header."""
    lines = template_text.splitlines(keepends=True)
    out = []
    written = set()
    i = 0
    n = len(lines)
    end_marker_idx = None

    while i < n:
        line = lines[i]
        stripped = line.strip()
        if stripped.startswith('# This is the end of the configuration file.'):
            end_marker_idx = len(out)
        m = _ASSIGN_RE.match(line)
        if m:
            k = m.group(1).upper()
            # Consume any indented continuation lines (ConfigParser multi-line values)
            j = i + 1
            while j < n:
                nxt = lines[j]
                if nxt and nxt[0] in (' ', '\t') and nxt.strip() != '' and not nxt.lstrip().startswith('#'):
                    j += 1
                else:
                    break
            if k in values:
                newline = '\n'
                if line.endswith('\r\n'):
                    newline = '\r\n'
                out.append(f'{k} = {format_config_value(k, values[k])}{newline}')
                written.add(k)
            else:
                out.extend(lines[i:j])
            i = j
            continue
        out.append(line)
        i += 1

    # Insert any missing known keys before the footer marker (or at end)
    missing_lines = []
    for spec in SETTING_SPECS:
        if spec.key in values and spec.key not in written:
            missing_lines.append(f'{spec.key} = {format_config_value(spec.key, values[spec.key])}\n')
            written.add(spec.key)
    if missing_lines:
        if end_marker_idx is not None:
            insert_at = max(0, end_marker_idx - 1)
            out[insert_at:insert_at] = ['\n'] + missing_lines + ['\n']
        else:
            out.append('\n')
            out.extend(missing_lines)

    return ''.join(out)


def save_config_file(default_contents, filepath, values):
    """Write updated values to filepath while preserving comments and header version."""
    base_text = default_contents
    if filepath and os.path.isfile(filepath):
        try:
            with open(filepath, 'r', encoding='utf-8') as f:
                existing = f.read()
            if 'generated by Brain Workshop' in existing and '[DEFAULT]' in existing:
                base_text = existing
        except Exception:
            base_text = default_contents

    new_text = serialize_config_text(base_text, values)
    os.makedirs(os.path.dirname(filepath), exist_ok=True)
    tmp_path = filepath + '.tmp'
    with open(tmp_path, 'w', encoding='utf-8') as f:
        f.write(new_text)
    os.replace(tmp_path, filepath)
    return new_text


# ---------------------------------------------------------------------------
# Formatting helpers
# ---------------------------------------------------------------------------

def format_key_name(code):
    try:
        name = key.symbol_string(int(code))
    except Exception:
        name = 'KEY'
    if name.startswith('_') and len(name) == 2 and name[1].isdigit():
        name = name[1]
    return f'{name} ({int(code)})'


def decode_game_mode(mode_num):
    """Return (base_mode, crab_bool, multi_count_1_to_4, selfpaced_bool)."""
    try:
        m = int(mode_num)
    except Exception:
        return 2, False, 1, False
    crab = bool(m & 128)
    multi_bits = (m & 768) >> 8
    multi = multi_bits + 1  # 1..4
    selfpaced = bool(m & 1024)
    base = m & ~(128 | 768 | 1024)
    if base not in BASE_MODE_MAP:
        base = 2
    return base, crab, multi, selfpaced


def encode_game_mode(base, crab, multi, selfpaced=False):
    val = int(base)
    if crab:
        val |= 128
    multi = max(1, min(4, int(multi)))
    if multi > 1:
        val |= (multi - 1) << 8
    if selfpaced:
        val |= 1024
    return val


def format_game_mode(mode_num):
    base, crab, multi, selfpaced = decode_game_mode(mode_num)
    parts = [f'{mode_num}: {BASE_MODE_MAP.get(base, str(base))}']
    if crab:
        parts.append('Crab')
    if multi > 1:
        parts.append(f'{multi}x')
    if selfpaced:
        parts.append('Self-Paced')
    return ' | '.join(parts)


def _clamp(v, lo, hi):
    if lo is not None and v < lo:
        v = lo
    if hi is not None and v > hi:
        v = hi
    return v


def _pt_in(x, y, rect):
    rx, ry, rw, rh = rect
    return rx <= x <= rx + rw and ry <= y <= ry + rh


def _truncate(text, max_chars):
    if len(text) <= max_chars:
        return text
    return text[:max(1, max_chars - 3)] + '...'


# ---------------------------------------------------------------------------
# Pure-Pyglet Embedded Settings Screen
# ---------------------------------------------------------------------------

class SettingsScreen:
    """
    Full-featured pure-Pyglet in-window settings interface.
    Pushes its own event handlers on top of the active Pyglet window and pops
    them cleanly on cancel, or saves config.ini and invokes on_save_restart().
    """

    def __init__(
        self,
        window,
        config_path,
        default_contents,
        resourcepaths,
        black_background=False,
        on_save_restart=None,
        on_close_callback=None,
    ):
        self.window = window
        self.config_path = config_path
        self.default_contents = default_contents
        self.resourcepaths = resourcepaths or {}
        self.dark = bool(black_background)
        self.on_save_restart = on_save_restart
        self.on_close_callback = on_close_callback

        self.defaults, self.saved_values = load_raw_config(default_contents, config_path)
        self.values = copy.deepcopy(self.saved_values)

        # Available resource sets for multiset pickers
        sound_keys = sorted(
            k for k in self.resourcepaths.get('sounds', {}).keys() if k != 'operations'
        )
        sprite_keys = sorted(self.resourcepaths.get('sprites', {}).keys())
        self.available_sets = {
            'sounds': sound_keys or ['letters', 'morse', 'nato', 'numbers', 'piano'],
            'sprites': sprite_keys or [
                'cartoon-faces', 'national-park-service', 'pentominoes',
                'polygons-basic', 'tetrominoes-fixed',
            ],
        }

        # Navigation state
        self.active_category = 'Quick'
        self.advanced_open = False
        self.search_text = ''
        self.search_focused = False
        self.selected_idx = 0
        self.scroll_offset = 0
        self.hover_row = -1
        self.hover_cat = None
        self.hover_btn = None
        self.status_msg = ''
        self.status_is_error = False
        self.confirm_reset_all = False

        # Inline editing state (for int/float/str)
        self.inline_edit_key = None
        self.inline_edit_buf = ''

        # Active modal overlay state: None or dict with 'type'
        # types: 'key', 'color', 'multiset', 'colorlist', 'gamemode', 'strlist'
        self.modal = None
        self.dragging_slider = None  # ('r'|'g'|'b'|'a', rect)
        self.dragging_scrollbar = False

        # Hitboxes populated during rebuild()
        self._hitboxes = []
        self._scrollbar_track = None
        self._scrollbar_thumb = None
        self._list_rect = (0, 0, 0, 0)
        self._search_rect = (0, 0, 0, 0)

        # Theme palette
        self._setup_palette()

        # Render batch & Z-order groups
        self.batch = pyglet.graphics.Batch()
        self.g_bg = Group(order=0)
        self.g_panel = Group(order=1)
        self.g_row = Group(order=2)
        self.g_ctrl = Group(order=3)
        self.g_ctrl_top = Group(order=4)
        self.g_text = Group(order=5)
        self.g_modal_bg = Group(order=10)
        self.g_modal_card = Group(order=11)
        self.g_modal_ctrl = Group(order=12)
        self.g_modal_ctrl_top = Group(order=13)
        self.g_modal_knob = Group(order=14)
        self.g_modal_text = Group(order=15)
        self._objects = []
        self._dirty = True
        self._last_size = (window.width, window.height)

        # Ensure mouse cursor is visible (fullscreen mode hides it!)
        self._prev_mouse_visible = getattr(window, '_mouse_visible', True)
        try:
            window.set_mouse_visible(True)
        except Exception:
            pass

        self._handlers = (
            self.on_draw,
            self.on_key_press,
            self.on_text,
            self.on_text_motion,
            self.on_mouse_press,
            self.on_mouse_release,
            self.on_mouse_motion,
            self.on_mouse_leave,
            self.on_mouse_drag,
            self.on_mouse_scroll,
        )
        window.push_handlers(*self._handlers)

        # Keep strong reference while active (pyglet push_handlers uses weak refs)
        SettingsScreen._active_instance = self

    _active_instance = None

    def _setup_palette(self):
        from ui.theme import get_palette
        base = get_palette(dark=self.dark)
        self.pal = {
            'bg': base['bg'],
            'header': base['surface'],
            'sidebar': base['surface_subtle'],
            'panel': base['surface'],
            'row_alt': base['bg'],
            'row_hover': base['surface_hover'],
            'row_sel': base['surface_active'],
            'border': base['border'],
            'text': base['text'],
            'text_muted': base['text_muted'],
            'accent': base['accent'],
            'accent_hover': base['accent_hover'],
            'accent_text': base['accent_text'],
            'danger': base['danger'],
            'warn': base['warn'],
            'ok': base['ok'],
            'btn': base['btn'],
            'btn_hover': base['btn_hover'],
            'input_bg': base['input_bg'],
            'toggle_off': base['toggle_off'],
            'modal_dim': base['modal_dim'],
            'modal_bg': base['modal_bg'],
        }

    # --- Filtering & dirty helpers ---

    def _visible_tabs(self):
        return list(ESSENTIAL_TABS) + (list(ADVANCED_TABS) if self.advanced_open else [])

    def _filtered_specs(self):
        q = self.search_text.strip().lower()
        if q:
            return [
                s for s in SETTING_SPECS
                if q in s.key.lower() or q in s.label.lower() or q in s.desc.lower()
                or q in s.category.lower()
            ]
        if self.active_category in CURATED_TAB_KEYS:
            return [SPEC_BY_KEY[k] for k in CURATED_TAB_KEYS[self.active_category] if k in SPEC_BY_KEY]
        return [s for s in SETTING_SPECS if s.category == self.active_category]

    def _is_modified(self, key_name):
        return self.values.get(key_name) != self.saved_values.get(key_name)

    def _is_non_default(self, key_name):
        return self.values.get(key_name) != self.defaults.get(key_name)

    def _modified_count(self):
        return sum(1 for s in SETTING_SPECS if self._is_modified(s.key))

    def _category_modified(self, cat):
        if cat in CURATED_TAB_KEYS:
            return any(self._is_modified(k) for k in CURATED_TAB_KEYS[cat])
        return any(self._is_modified(s.key) for s in SETTING_SPECS if s.category == cat)

    def _advanced_modified(self):
        return any(self._category_modified(c) for c in ADVANCED_TABS)

    def _category_count(self, cat):
        if cat in CURATED_TAB_KEYS:
            return len(CURATED_TAB_KEYS[cat])
        return sum(1 for s in SETTING_SPECS if s.category == cat)

    def _ui_scale(self):
        return _clamp(min(self.window.width / 912.0, self.window.height / 684.0), 1.0, 1.35)

    def _row_height(self):
        return int(round(44 * self._ui_scale()))

    def _visible_rows_count(self):
        _, _, _, list_h = self._compute_layout()['list']
        return max(1, int(list_h // self._row_height()))

    def _ensure_selection_visible(self, specs):
        if not specs:
            self.selected_idx = 0
            self.scroll_offset = 0
            return
        self.selected_idx = max(0, min(len(specs) - 1, self.selected_idx))
        vis = self._visible_rows_count()
        max_scroll = max(0, len(specs) - vis)
        if self.selected_idx < self.scroll_offset:
            self.scroll_offset = self.selected_idx
        elif self.selected_idx >= self.scroll_offset + vis:
            self.scroll_offset = self.selected_idx - vis + 1
        self.scroll_offset = max(0, min(max_scroll, self.scroll_offset))

    def _set_status(self, msg, is_error=False):
        self.status_msg = msg
        self.status_is_error = is_error
        self._dirty = True

    # --- Geometry layout ---

    def _compute_layout(self):
        w, h = self.window.width, self.window.height
        s = self._ui_scale()
        header_h = int(round(56 * s))
        footer_h = int(round(54 * s))
        info_h = int(round(46 * s))
        sidebar_w = min(int(round(270 * s)), max(int(round(198 * s)), int(w * 0.22)))
        body_y = footer_h + info_h
        body_h = max(120, h - header_h - body_y)
        sb_w = int(round(14 * s))
        list_x = sidebar_w + 1
        list_w = max(200, w - list_x - sb_w - 6)
        return {
            'w': w, 'h': h, 's': s,
            'header': (0, h - header_h, w, header_h),
            'sidebar': (0, body_y, sidebar_w, body_h),
            'list': (list_x, body_y, list_w, body_h),
            'scrollbar': (w - sb_w - 4, body_y + 4, sb_w, max(20, body_h - 8)),
            'info': (0, footer_h, w, info_h),
            'footer': (0, 0, w, footer_h),
        }

    # --- Drawing helpers ---

    def _rect(self, x, y, w, h, color, group):
        r = shapes.Rectangle(
            int(round(x)), int(round(y)), max(1, int(round(w))), max(1, int(round(h))),
            color=color, batch=self.batch, group=group,
        )
        self._objects.append(r)
        return r

    def _brect(self, x, y, w, h, color, border_color, group, border=1):
        r = shapes.BorderedRectangle(
            int(round(x)), int(round(y)), max(1, int(round(w))), max(1, int(round(h))),
            border=int(round(border)),
            color=color, border_color=border_color, batch=self.batch, group=group,
        )
        self._objects.append(r)
        return r

    def _label(self, text, x, y, size=11, color=None, bold=False, anchor_x='left',
               anchor_y='center', group=None, width=None, multiline=False, align='left', scale_font=True):
        fsize = round(size * self._ui_scale(), 1) if scale_font else size
        lbl = pyglet.text.Label(
            text,
            font_name=['Segoe UI', 'Arial', 'Helvetica', 'Sans'],
            font_size=fsize,
            weight='bold' if bold else 'normal',
            color=color or self.pal['text'],
            x=int(round(x)), y=int(round(y)),
            width=int(round(width)) if width is not None else None,
            multiline=multiline,
            align=align,
            anchor_x=anchor_x,
            anchor_y=anchor_y,
            batch=self.batch,
            group=group or self.g_text,
        )
        self._objects.append(lbl)
        return lbl

    def _add_hit(self, rect, kind, payload=None):
        self._hitboxes.append((rect, kind, payload))

    # --- Rebuild full scene ---

    def _rebuild(self):
        self._objects.clear()
        self._hitboxes.clear()
        self.batch = pyglet.graphics.Batch()

        L = self._compute_layout()
        w, h = L['w'], L['h']
        self._last_size = (w, h)
        P = self.pal
        specs = self._filtered_specs()
        self._ensure_selection_visible(specs)

        # Background
        self._rect(0, 0, w, h, P['bg'], self.g_bg)

        # Header
        hx, hy, hw, hh = L['header']
        self._rect(hx, hy, hw, hh, P['header'], self.g_panel)
        self._rect(hx, hy, hw, 1, P['border'], self.g_ctrl)
        self._label('Settings', 18, hy + hh * 0.62, size=15, bold=True)
        fname = os.path.basename(self.config_path)
        mod_n = self._modified_count()
        sub = f'{fname}  ({len(SETTING_SPECS)} options)'
        if mod_n:
            sub += f'   •   {mod_n} unsaved'
        self._label(sub, 18, hy + hh * 0.24, size=9,
                    color=P['warn'] if mod_n else P['text_muted'])

        # Search box in header right
        s = L['s']
        sw = min(int(round(320 * s)), max(int(round(190 * s)), int(w * 0.28)))
        sh = int(round(30 * s))
        sx = w - sw - 16
        sy = hy + (hh - sh) // 2
        self._search_rect = (sx, sy, sw, sh)
        s_border = P['accent'] if self.search_focused else P['border']
        self._brect(sx, sy, sw, sh, P['input_bg'], s_border, self.g_ctrl, border=2 if self.search_focused else 1)
        if self.search_text or self.search_focused:
            cursor = '|' if self.search_focused else ''
            self._label(_truncate(self.search_text + cursor, 30), sx + 10, sy + sh / 2, size=10)
        else:
            self._label('Search all 108 settings... (/)', sx + 10, sy + sh / 2, size=10, color=P['text_muted'])
        self._add_hit(self._search_rect, 'search')
        if self.search_text:
            cw_btn = int(round(24 * s))
            cx_rect = (sx + sw - cw_btn - 4, sy + 3, cw_btn, sh - 6)
            self._rect(*cx_rect, P['btn_hover'] if self.hover_btn == 'clear_search' else P['btn'], self.g_ctrl_top)
            self._label('x', cx_rect[0] + cw_btn / 2, cx_rect[1] + cx_rect[3] / 2, size=10, anchor_x='center')
            self._add_hit(cx_rect, 'clear_search')

        # Left Sidebar (2-tier: Essentials + collapsible Advanced All 108)
        sbx, sby, sbw, sbh = L['sidebar']
        self._rect(sbx, sby, sbw, sbh, P['sidebar'], self.g_panel)
        self._rect(sbx + sbw, sby, 1, sbh, P['border'], self.g_ctrl)

        searching = bool(self.search_text.strip())
        if self.advanced_open:
            tab_h = min(int(round(30 * s)), max(22, int((sbh - int(round(44 * s))) // 12) - 2))
            tab_gap = 2
        else:
            tab_h = int(round(34 * s))
            tab_gap = int(round(3 * s))

        cur_y = sby + sbh - int(round(12 * s))
        self._label('ESSENTIALS', sbx + 14, cur_y, size=7.5, bold=True, color=P['text_muted'])
        cur_y -= int(round(10 * s))

        def _draw_tab(cat_name, indent=0):
            nonlocal cur_y
            ty = cur_y - tab_h
            cur_y = ty - tab_gap
            if ty < sby + 4:
                return False
            trect = (sbx + 8 + indent, ty, sbw - 16 - indent, tab_h)
            is_active = (not searching) and (cat_name == self.active_category)
            is_hover = (self.hover_cat == cat_name)
            if is_active:
                self._rect(*trect, P['accent'], self.g_row)
                txt_col = P['accent_text']
                cnt_col = P['accent_text']
            elif is_hover:
                self._rect(*trect, P['row_hover'], self.g_row)
                txt_col = P['text']
                cnt_col = P['text_muted']
            else:
                txt_col = P['text']
                cnt_col = P['text_muted']
            disp_name = 'Quick Settings' if cat_name == 'Quick' else cat_name
            fsize = 9.3 if self.advanced_open else 9.8
            self._label(disp_name, trect[0] + 10, trect[1] + tab_h / 2, size=fsize,
                        bold=(is_active or cat_name == 'Quick'), color=txt_col)
            cnt_str = str(self._category_count(cat_name))
            self._label(cnt_str, trect[0] + trect[2] - 8, trect[1] + tab_h / 2, size=8.5,
                        anchor_x='right', color=cnt_col)
            if self._category_modified(cat_name):
                dot_col = P['accent_text'] if is_active else P['warn']
                self._rect(trect[0] + 3, trect[1] + tab_h / 2 - 3, 4, 6, dot_col, self.g_ctrl)
            self._add_hit(trect, 'category', cat_name)
            return True

        for cat in ESSENTIAL_TABS:
            _draw_tab(cat)

        # Divider + collapsible Advanced toggle header
        cur_y -= int(round(5 * s))
        self._rect(sbx + 12, cur_y, sbw - 24, 1, P['border'], self.g_ctrl)
        cur_y -= int(round(5 * s))

        adv_h = max(tab_h, int(round(28 * s)))
        adv_y = cur_y - adv_h
        cur_y = adv_y - tab_gap
        adv_rect = (sbx + 8, adv_y, sbw - 16, adv_h)
        adv_hov = (self.hover_cat == '__toggle_advanced__')
        if adv_hov:
            self._rect(*adv_rect, P['row_hover'], self.g_row)
        arrow = 'v' if self.advanced_open else '>'
        self._label(f'{arrow} Advanced (All {len(SETTING_SPECS)})', adv_rect[0] + 8, adv_rect[1] + adv_h / 2,
                    size=8.8, bold=True, color=P['text'] if self.advanced_open else P['text_muted'])
        if (not self.advanced_open) and self._advanced_modified():
            self._rect(adv_rect[0] + adv_rect[2] - 10, adv_rect[1] + adv_h / 2 - 3, 5, 6, P['warn'], self.g_ctrl)
        self._add_hit(adv_rect, 'toggle_advanced')

        if self.advanced_open:
            for cat in ADVANCED_TABS:
                _draw_tab(cat, indent=6)

        # Sidebar bottom keyboard hint
        if cur_y > sby + int(round(68 * s)):
            hint_lines = 'Tab: Category\nUp/Dn: Select\nL/R: Adjust\n/: Search all 108'
            self._label(hint_lines, sbx + 14, sby + 12, size=8.5,
                        color=P['text_muted'], anchor_y='bottom', multiline=True, width=sbw - 24)

        # Main List Panel
        lx, ly, lw, lh = L['list']
        self._list_rect = L['list']
        self._rect(lx, ly, lw + 28, lh, P['panel'], self.g_panel)

        row_h = self._row_height()
        vis = max(1, int(lh // row_h))
        if not specs:
            self._label('No matching settings found.', lx + lw / 2, ly + lh / 2,
                        size=12, color=P['text_muted'], anchor_x='center')
        else:
            visible_slice = specs[self.scroll_offset:self.scroll_offset + vis]
            for local_i, spec in enumerate(visible_slice):
                global_i = self.scroll_offset + local_i
                ry = ly + lh - (local_i + 1) * row_h
                rrect = (lx, ry, lw, row_h)

                is_sel = (global_i == self.selected_idx)
                is_hov = (global_i == self.hover_row)
                if is_sel:
                    bg = P['row_sel']
                elif is_hov:
                    bg = P['row_hover']
                elif local_i % 2 == 1:
                    bg = P['row_alt']
                else:
                    bg = P['panel']
                self._rect(*rrect, bg, self.g_row)
                if is_sel:
                    self._rect(lx, ry, 4, row_h, P['accent'], self.g_ctrl)
                self._rect(lx, ry, lw, 1, P['border'], self.g_row)

                # Right-side interactive control width
                ctrl_w = min(int(round(270 * s)), max(int(round(205 * s)), int(lw * 0.34)))

                # Label + key name
                mod_mark = ' *' if self._is_modified(spec.key) else ''
                label_max = max(18, int((lw - ctrl_w - 30) / (7.5 * s)))
                self._label(_truncate(spec.label + mod_mark, label_max),
                            lx + 16, ry + row_h * 0.65, size=10.5, bold=is_sel,
                            color=P['warn'] if self._is_modified(spec.key) else P['text'])
                key_sub = spec.key if not searching else f'{spec.key}  [{spec.category}]'
                self._label(_truncate(key_sub, label_max + 8),
                            lx + 16, ry + row_h * 0.25, size=8.5, color=P['text_muted'])

                ctrl_x = lx + lw - ctrl_w - 12
                ctrl_pad = int(round(7 * s))
                ctrl_y = ry + ctrl_pad
                ctrl_h = row_h - 2 * ctrl_pad
                self._draw_control(spec, global_i, ctrl_x, ctrl_y, ctrl_w, ctrl_h)

                # Row background hitbox (added after controls so controls match first!)
                self._add_hit(rrect, 'row', global_i)

        # Scrollbar
        scx, scy, scw, sch = L['scrollbar']
        self._scrollbar_track = L['scrollbar']
        self._rect(scx, scy, scw, sch, P['sidebar'], self.g_ctrl)
        if len(specs) > vis:
            ratio = vis / float(len(specs))
            thumb_h = max(24, int(sch * ratio))
            max_scroll = len(specs) - vis
            frac = self.scroll_offset / float(max_scroll)
            thumb_y = scy + int((sch - thumb_h) * (1.0 - frac))
            self._scrollbar_thumb = (scx + 2, thumb_y, scw - 4, thumb_h)
            self._rect(*self._scrollbar_thumb, P['accent'] if self.dragging_scrollbar else P['border'], self.g_ctrl_top)
        else:
            self._scrollbar_thumb = None

        # Info bar (selected/hovered setting description + status)
        ix, iy, iw, ih = L['info']
        self._rect(ix, iy, iw, ih, P['header'], self.g_panel)
        self._rect(ix, iy + ih - 1, iw, 1, P['border'], self.g_ctrl)
        self._rect(ix, iy, iw, 1, P['border'], self.g_ctrl)

        if self.status_msg:
            col = P['danger'] if self.status_is_error else P['ok']
            self._label(self.status_msg, 16, iy + ih / 2, size=10, bold=True, color=col)
        elif specs and 0 <= self.selected_idx < len(specs):
            cur = specs[self.selected_idx]
            def_val = format_config_value(cur.key, self.defaults.get(cur.key))
            info_txt = f'{cur.desc}   [Default: {_truncate(def_val, 36)}]'
            self._label(_truncate(info_txt, max(40, int(iw / 6.8))),
                        16, iy + ih / 2, size=9.5, color=P['text_muted'])

        # Footer Action Bar
        fx, fy, fw, fh = L['footer']
        self._rect(fx, fy, fw, fh, P['header'], self.g_panel)

        btn_h = int(round(34 * s))
        btn_y = fy + (fh - btn_h) // 2

        # Left buttons
        w_ri = int(round(122 * s))
        w_ra = int(round(166 * s))
        b_reset_item = (14, btn_y, w_ri, btn_h)
        self._draw_button(b_reset_item, 'Reset Item', 'reset_item', style='normal')

        reset_all_txt = 'Confirm Reset All?' if self.confirm_reset_all else 'Reset All Defaults'
        b_reset_all = (14 + w_ri + 10, btn_y, w_ra, btn_h)
        self._draw_button(b_reset_all, reset_all_txt, 'reset_all',
                          style='danger' if self.confirm_reset_all else 'normal')

        # Right buttons
        w_save = int(round(160 * s))
        w_cancel = int(round(112 * s))
        b_save = (fw - w_save - 14, btn_y, w_save, btn_h)
        self._draw_button(b_save, 'Save & Restart', 'save_restart', style='accent')

        b_cancel = (fw - w_save - w_cancel - 24, btn_y, w_cancel, btn_h)
        self._draw_button(b_cancel, 'Cancel (Esc)', 'cancel', style='normal')

        # Active modal overlay on top of everything
        if self.modal:
            self._draw_modal(w, h)

        self._dirty = False

    def _draw_button(self, rect, text, btn_id, style='normal', group_bg=None, group_txt=None):
        P = self.pal
        g_bg = group_bg or self.g_ctrl
        g_tx = group_txt or self.g_text
        hov = (self.hover_btn == btn_id)
        if style == 'accent':
            bg = P['accent_hover'] if hov else P['accent']
            fg = P['accent_text']
            border = bg
        elif style == 'danger':
            bg = P['danger']
            fg = P['accent_text']
            border = bg
        else:
            bg = P['btn_hover'] if hov else P['btn']
            fg = P['text']
            border = P['border']
        self._brect(rect[0], rect[1], rect[2], rect[3], bg, border, g_bg)
        self._label(text, rect[0] + rect[2] / 2, rect[1] + rect[3] / 2,
                    size=10, bold=(style != 'normal'), color=fg, anchor_x='center', group=g_tx)
        self._add_hit(rect, 'button', btn_id)

    def _sc(self, v):
        return int(round(v * self._ui_scale()))

    def _draw_control(self, spec, global_i, x, y, w, h):
        P = self.pal
        sc = self._sc
        val = self.values.get(spec.key)
        is_editing = (self.inline_edit_key == spec.key)

        if spec.kind == 'bool':
            pill_w = sc(78)
            px = x + w - pill_w
            on = bool(val)
            bg = P['accent'] if on else P['toggle_off']
            self._brect(px, y + 2, pill_w, h - 4, bg, bg, self.g_ctrl)
            knob_w = sc(24)
            kx = (px + pill_w - knob_w - 3) if on else (px + 3)
            self._rect(kx, y + 5, knob_w, h - 10, (255, 255, 255, 255), self.g_ctrl_top)
            lbl_x = (px + sc(24)) if on else (px + pill_w - sc(24))
            self._label('ON' if on else 'OFF', lbl_x, y + h / 2, size=9, bold=True,
                        color=(255, 255, 255, 255), anchor_x='center')
            self._add_hit((px, y, pill_w, h), 'ctrl_toggle', (global_i, spec.key))

        elif spec.kind in ('int', 'float'):
            bw = sc(28)
            minus_r = (x, y + 1, bw, h - 2)
            plus_r = (x + w - bw, y + 1, bw, h - 2)
            mid_r = (x + bw + 4, y + 1, w - 2 * bw - 8, h - 2)

            self._brect(*minus_r, P['btn'], P['border'], self.g_ctrl)
            self._label('-', minus_r[0] + bw / 2, minus_r[1] + minus_r[3] / 2,
                        size=12, bold=True, anchor_x='center')
            self._add_hit(minus_r, 'ctrl_step', (global_i, spec.key, -1))

            self._brect(*plus_r, P['btn'], P['border'], self.g_ctrl)
            self._label('+', plus_r[0] + bw / 2, plus_r[1] + plus_r[3] / 2,
                        size=12, bold=True, anchor_x='center')
            self._add_hit(plus_r, 'ctrl_step', (global_i, spec.key, +1))

            b_col = P['accent'] if is_editing else P['border']
            self._brect(*mid_r, P['input_bg'], b_col, self.g_ctrl, border=2 if is_editing else 1)
            txt = (self.inline_edit_buf + '|') if is_editing else format_config_value(spec.key, val)
            self._label(_truncate(txt, 18), mid_r[0] + mid_r[2] / 2, mid_r[1] + mid_r[3] / 2,
                        size=10, anchor_x='center')
            self._add_hit(mid_r, 'ctrl_inline', (global_i, spec.key))

        elif spec.kind in ('choice', 'gamemode'):
            bw = sc(26)
            prev_r = (x, y + 1, bw, h - 2)
            next_r = (x + w - bw, y + 1, bw, h - 2)
            mid_r = (x + bw + 4, y + 1, w - 2 * bw - 8, h - 2)

            self._brect(*prev_r, P['btn'], P['border'], self.g_ctrl)
            self._label('<', prev_r[0] + bw / 2, prev_r[1] + prev_r[3] / 2,
                        size=10, bold=True, anchor_x='center')
            self._add_hit(prev_r, 'ctrl_step', (global_i, spec.key, -1))

            self._brect(*next_r, P['btn'], P['border'], self.g_ctrl)
            self._label('>', next_r[0] + bw / 2, next_r[1] + next_r[3] / 2,
                        size=10, bold=True, anchor_x='center')
            self._add_hit(next_r, 'ctrl_step', (global_i, spec.key, +1))

            self._brect(*mid_r, P['input_bg'], P['border'], self.g_ctrl)
            if spec.kind == 'gamemode':
                disp = format_game_mode(val)
                self._add_hit(mid_r, 'ctrl_modal', (global_i, spec.key))
            else:
                cmap = dict(spec.choices)
                disp = cmap.get(val, str(val))
                self._add_hit(mid_r, 'ctrl_step', (global_i, spec.key, +1))
            self._label(_truncate(disp, 20), mid_r[0] + mid_r[2] / 2, mid_r[1] + mid_r[3] / 2,
                        size=9.5, anchor_x='center')

        elif spec.kind == 'key':
            rect = (x, y + 1, w, h - 2)
            self._brect(*rect, P['btn'], P['border'], self.g_ctrl)
            self._label(format_key_name(val), rect[0] + rect[2] / 2, rect[1] + rect[3] / 2,
                        size=9.5, bold=True, anchor_x='center')
            self._add_hit(rect, 'ctrl_modal', (global_i, spec.key))

        elif spec.kind == 'color':
            rect = (x, y + 1, w, h - 2)
            self._brect(*rect, P['input_bg'], P['border'], self.g_ctrl)
            rgba = tuple(int(_clamp(c, 0, 255)) for c in (val if isinstance(val, (list, tuple)) and len(val) == 4 else (128, 128, 128, 255)))
            sw_r = (x + 5, y + 5, sc(26), h - 10)
            self._brect(*sw_r, rgba, P['border'], self.g_ctrl_top)
            self._label(f'({rgba[0]}, {rgba[1]}, {rgba[2]}, {rgba[3]})',
                        x + sc(38), y + h / 2, size=9)
            self._add_hit(rect, 'ctrl_modal', (global_i, spec.key))

        elif spec.kind == 'colorlist':
            rect = (x, y + 1, w, h - 2)
            self._brect(*rect, P['input_bg'], P['border'], self.g_ctrl)
            cids = val if isinstance(val, list) else [1, 3, 8, 6]
            sx = x + 8
            max_swatches = max(1, (w - sc(64)) // sc(22))
            for cid in cids[:max_swatches]:
                col = self._preview_color_id(cid)
                self._brect(sx, y + 6, sc(18), h - 12, col, P['border'], self.g_ctrl_top)
                sx += sc(22)
            self._label(f'Edit ({len(cids)})', x + w - 8, y + h / 2, size=8.5,
                        color=P['text_muted'], anchor_x='right')
            self._add_hit(rect, 'ctrl_modal', (global_i, spec.key))

        elif spec.kind == 'multiset':
            rect = (x, y + 1, w, h - 2)
            self._brect(*rect, P['btn'], P['border'], self.g_ctrl)
            items = val if isinstance(val, list) else []
            summary = ', '.join(items) if len(items) <= 2 else f'{len(items)} selected'
            self._label(_truncate(summary or '(none)', 26), rect[0] + rect[2] / 2,
                        rect[1] + rect[3] / 2, size=9.5, anchor_x='center')
            self._add_hit(rect, 'ctrl_modal', (global_i, spec.key))

        elif spec.kind == 'str':
            rect = (x, y + 1, w, h - 2)
            b_col = P['accent'] if is_editing else P['border']
            self._brect(*rect, P['input_bg'], b_col, self.g_ctrl, border=2 if is_editing else 1)
            txt = (self.inline_edit_buf + '|') if is_editing else str(val)
            self._label(_truncate(txt, 26), rect[0] + 8, rect[1] + rect[3] / 2, size=9.5)
            self._add_hit(rect, 'ctrl_inline', (global_i, spec.key))

        elif spec.kind == 'strlist':
            rect = (x, y + 1, w, h - 2)
            self._brect(*rect, P['btn'], P['border'], self.g_ctrl)
            items = val if isinstance(val, list) else []
            self._label(f'Edit list ({len(items)} items)', rect[0] + rect[2] / 2,
                        rect[1] + rect[3] / 2, size=9.5, anchor_x='center')
            self._add_hit(rect, 'ctrl_modal', (global_i, spec.key))

    def _preview_color_id(self, cid):
        k = f'COLOR_{cid}'
        if cid in (4, 7) and self.values.get('BLACK_BACKGROUND'):
            k = f'COLOR_{cid}_BLK'
        col = self.values.get(k, (128, 128, 128, 255))
        if isinstance(col, (list, tuple)) and len(col) == 4:
            return tuple(int(_clamp(c, 0, 255)) for c in col)
        return (128, 128, 128, 255)

    # --- Modal Overlays ---

    def _draw_modal(self, w, h):
        P = self.pal
        sc = self._sc
        m = self.modal
        mtype = m['type']
        spec = SPEC_BY_KEY[m['key']]

        # Dim backdrop (swallows all clicks outside modal)
        self._rect(0, 0, w, h, P['modal_dim'], self.g_modal_bg)
        self._add_hit((0, 0, w, h), 'modal_backdrop')

        if mtype == 'key':
            cw, ch = min(sc(480), w - 60), sc(215)
        elif mtype == 'color':
            cw, ch = min(sc(520), w - 60), sc(395)
        elif mtype == 'multiset':
            cw, ch = min(sc(460), w - 60), min(sc(460), h - 80)
        elif mtype == 'colorlist':
            cw, ch = min(sc(520), w - 60), sc(365)
        elif mtype == 'gamemode':
            cw, ch = min(sc(660), w - 40), min(sc(530), h - 48)
        else:  # strlist
            cw, ch = min(sc(580), w - 60), sc(320)

        cx = (w - cw) // 2
        cy = (h - ch) // 2
        card = (cx, cy, cw, ch)
        self._brect(*card, P['modal_bg'], P['accent'], self.g_modal_card, border=2)
        self._add_hit(card, 'modal_card')

        # Modal Header
        self._label(spec.label, cx + sc(20), cy + ch - sc(26), size=13, bold=True, group=self.g_modal_text)
        self._label(spec.key, cx + sc(20), cy + ch - sc(46), size=9, color=P['text_muted'], group=self.g_modal_text)
        self._rect(cx + sc(12), cy + ch - sc(58), cw - sc(24), 1, P['border'], self.g_modal_ctrl)

        mb_w, mb_h = sc(96), sc(32)
        mb_y = cy + sc(14)

        if mtype == 'key':
            cur = self.values.get(spec.key)
            self._label(f'Current key: {format_key_name(cur)}',
                        cx + cw / 2, cy + ch - sc(92), size=11, anchor_x='center', group=self.g_modal_text)
            self._label('Press any key to bind...',
                        cx + cw / 2, cy + ch - sc(126), size=13, bold=True, color=P['accent'],
                        anchor_x='center', group=self.g_modal_text)
            err = m.get('error', '')
            hint = err or 'Forbidden keys: ESC, X, P, F8, F10  (ESC cancels)'
            self._label(hint, cx + cw / 2, cy + sc(58), size=9.5,
                        color=P['danger'] if err else P['text_muted'],
                        anchor_x='center', group=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

        elif mtype == 'color':
            rgba = m['rgba']  # [r, g, b, a]
            prev_r = (cx + sc(20), cy + ch - sc(122), sc(90), sc(50))
            self._brect(*prev_r, tuple(rgba), P['border'], self.g_modal_ctrl, border=2)
            self._label(f'RGBA: ({rgba[0]}, {rgba[1]}, {rgba[2]}, {rgba[3]})',
                        cx + sc(126), cy + ch - sc(90), size=11, bold=True, group=self.g_modal_text)
            self._label(f'Hex: #{rgba[0]:02X}{rgba[1]:02X}{rgba[2]:02X}',
                        cx + sc(126), cy + ch - sc(110), size=9.5, color=P['text_muted'], group=self.g_modal_text)

            ch_info = [('R', 0, (220, 60, 60, 255)), ('G', 1, (50, 190, 80, 255)),
                       ('B', 2, (60, 120, 240, 255)), ('A', 3, (140, 140, 160, 255))]
            sl_x = cx + sc(52)
            sl_w = cw - sc(128)
            for idx, (ch_lbl, ch_i, bar_col) in enumerate(ch_info):
                sy = cy + ch - sc(160) - idx * sc(34)
                self._label(ch_lbl, cx + sc(26), sy + sc(9), size=10.5, bold=True, group=self.g_modal_text)
                track = (sl_x, sy + sc(3), sl_w, sc(12))
                self._brect(*track, P['input_bg'], P['border'], self.g_modal_ctrl)
                fill_w = int(sl_w * (rgba[ch_i] / 255.0))
                if fill_w > 0:
                    self._rect(sl_x + 1, sy + sc(3) + 1, max(1, fill_w - 2), sc(12) - 2, bar_col, self.g_modal_ctrl_top)
                kx = sl_x + int(sl_w * (rgba[ch_i] / 255.0)) - sc(6)
                self._brect(kx, sy, sc(12), sc(18), (255, 255, 255, 255), P['accent'], self.g_modal_knob, border=2)
                self._label(str(rgba[ch_i]), sl_x + sl_w + sc(14), sy + sc(9), size=9.5, group=self.g_modal_text)
                self._add_hit((sl_x - 6, sy - 4, sl_w + 12, sc(26)), 'color_slider', (ch_i, track))

            self._label('Presets:', cx + sc(20), cy + sc(94), size=9, color=P['text_muted'], group=self.g_modal_text)
            sw_x0 = cx + sc(82)
            for si, swc in enumerate(PRESET_SWATCHES):
                row_i = si // 9
                col_i = si % 9
                sr = (sw_x0 + col_i * sc(34), cy + sc(82) - row_i * sc(26), sc(26), sc(20))
                self._brect(*sr, swc, P['border'], self.g_modal_ctrl)
                self._add_hit(sr, 'color_preset', swc)

            self._draw_button((cx + cw - 2 * mb_w - sc(26), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Apply', 'modal_apply',
                              style='accent', group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

        elif mtype == 'multiset':
            opts = m['options']
            selected = m['selected']
            rh = sc(34)
            start_y = cy + ch - sc(72)
            for idx, opt in enumerate(opts):
                ry = start_y - (idx + 1) * rh
                if ry < cy + sc(56):
                    break
                rrect = (cx + sc(18), ry, cw - sc(36), rh - 4)
                checked = opt in selected
                bg = P['row_sel'] if checked else P['panel']
                self._brect(*rrect, bg, P['accent'] if checked else P['border'], self.g_modal_ctrl)
                bsz = sc(16)
                box = (rrect[0] + sc(10), rrect[1] + (rrect[3] - bsz) // 2, bsz, bsz)
                self._brect(*box, P['accent'] if checked else P['input_bg'], P['border'], self.g_modal_ctrl_top)
                if checked:
                    self._label('v', box[0] + bsz / 2, box[1] + bsz / 2, size=9, bold=True,
                                color=P['accent_text'], anchor_x='center', group=self.g_modal_text)
                self._label(opt, rrect[0] + sc(36), rrect[1] + rrect[3] / 2, size=10.5, group=self.g_modal_text)
                self._add_hit(rrect, 'multiset_toggle', opt)

            self._label('At least one set must stay enabled.', cx + sc(20), cy + sc(28),
                        size=9, color=P['text_muted'], group=self.g_modal_text)
            self._draw_button((cx + cw - 2 * mb_w - sc(26), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Apply', 'modal_apply',
                              style='accent', group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

        elif mtype == 'colorlist':
            cids = m['cids']
            self._label('Current sequence (click a chip to remove):',
                        cx + sc(20), cy + ch - sc(78), size=9.5, color=P['text_muted'], group=self.g_modal_text)
            sx = cx + sc(20)
            sy = cy + ch - sc(122)
            for idx, cid in enumerate(cids[:10]):
                chip = (sx, sy, sc(42), sc(30))
                col = self._preview_color_id(cid)
                self._brect(*chip, col, P['border'], self.g_modal_ctrl, border=2)
                lum = 0.299 * col[0] + 0.587 * col[1] + 0.114 * col[2]
                tcol = (0, 0, 0, 255) if lum > 140 else (255, 255, 255, 255)
                self._label(str(cid), sx + sc(21), sy + sc(15), size=10, bold=True,
                            color=tcol, anchor_x='center', group=self.g_modal_text)
                self._add_hit(chip, 'colorlist_remove', idx)
                sx += sc(46)

            self._label('Click a color below to append (1-8):',
                        cx + sc(20), cy + ch - sc(154), size=9.5, color=P['text_muted'], group=self.g_modal_text)
            for idx, cid in enumerate(range(1, 9)):
                row_i = idx // 4
                col_i = idx % 4
                br = (cx + sc(20) + col_i * sc(120), cy + ch - sc(204) - row_i * sc(44), sc(112), sc(34))
                col = self._preview_color_id(cid)
                self._brect(*br, P['btn'], P['border'], self.g_modal_ctrl)
                self._brect(br[0] + sc(6), br[1] + sc(7), sc(20), sc(20), col, P['border'], self.g_modal_ctrl_top)
                self._label(f'{cid}: {VISUAL_COLOR_NAMES[cid]}', br[0] + sc(32), br[1] + br[3] / 2,
                            size=9.5, group=self.g_modal_text)
                self._add_hit(br, 'colorlist_add', cid)

            self._draw_button((cx + sc(20), mb_y, sc(126), mb_h), 'Reset [1,3,8,6]', 'colorlist_reset',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - 2 * mb_w - sc(26), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Apply', 'modal_apply',
                              style='accent', group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

        elif mtype == 'gamemode':
            base, crab, multi, selfpaced = m['base'], m['crab'], m['multi'], m.get('selfpaced', False)
            encoded = encode_game_mode(base, crab, multi, selfpaced)
            self._label(f'Result: {format_game_mode(encoded)}',
                        cx + sc(20), cy + ch - sc(76), size=10.5, bold=True, color=P['accent'], group=self.g_modal_text)

            crab_r = (cx + sc(20), cy + ch - sc(118), sc(142), sc(30))
            self._brect(*crab_r, P['accent'] if crab else P['btn'], P['border'], self.g_modal_ctrl)
            self._label(f'Crab (+128): {"ON" if crab else "OFF"}',
                        crab_r[0] + crab_r[2] / 2, crab_r[1] + crab_r[3] / 2, size=8.8, bold=crab,
                        color=P['accent_text'] if crab else P['text'], anchor_x='center', group=self.g_modal_text)
            self._add_hit(crab_r, 'gm_crab')

            sp_r = (cx + sc(170), cy + ch - sc(118), sc(176), sc(30))
            self._brect(*sp_r, P['accent'] if selfpaced else P['btn'], P['border'], self.g_modal_ctrl)
            self._label(f'Self-Paced (+1024): {"ON" if selfpaced else "OFF"}',
                        sp_r[0] + sp_r[2] / 2, sp_r[1] + sp_r[3] / 2, size=8.8, bold=selfpaced,
                        color=P['accent_text'] if selfpaced else P['text'], anchor_x='center', group=self.g_modal_text)
            self._add_hit(sp_r, 'gm_selfpaced')

            for mi in range(1, 5):
                mr = (cx + sc(358) + (mi - 1) * sc(66), cy + ch - sc(118), sc(58), sc(30))
                active = (multi == mi)
                self._brect(*mr, P['accent'] if active else P['btn'], P['border'], self.g_modal_ctrl)
                self._label(f'{mi}x', mr[0] + mr[2] / 2, mr[1] + mr[3] / 2, size=9.2, bold=active,
                            color=P['accent_text'] if active else P['text'], anchor_x='center', group=self.g_modal_text)
                self._add_hit(mr, 'gm_multi', mi)

            cols = 3
            col_w = (cw - sc(40) - (cols - 1) * sc(8)) // cols
            row_h = sc(26)
            top_y = cy + ch - sc(130)
            for idx, (m_id, m_name) in enumerate(BASE_GAME_MODES):
                r_i = idx // cols
                c_i = idx % cols
                br = (cx + sc(20) + c_i * (col_w + sc(8)), top_y - (r_i + 1) * (row_h + sc(4)), col_w, row_h)
                if br[1] < cy + sc(52):
                    break
                active = (base == m_id)
                self._brect(*br, P['accent'] if active else P['btn'], P['border'], self.g_modal_ctrl)
                self._label(_truncate(f'{m_id}: {m_name}', 22), br[0] + sc(8), br[1] + row_h / 2,
                            size=8.8, bold=active,
                            color=P['accent_text'] if active else P['text'], group=self.g_modal_text)
                self._add_hit(br, 'gm_base', m_id)

            self._draw_button((cx + cw - 2 * mb_w - sc(26), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Apply', 'modal_apply',
                              style='accent', group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

        elif mtype == 'strlist':
            self._label('Comma-separated decimal values (type directly, Backspace to delete):',
                        cx + sc(20), cy + ch - sc(78), size=9.5, color=P['text_muted'], group=self.g_modal_text)
            box = (cx + sc(20), cy + sc(72), cw - sc(40), ch - sc(166))
            self._brect(*box, P['input_bg'], P['accent'], self.g_modal_ctrl, border=2)
            self._label(m['buf'] + '|', box[0] + sc(10), box[1] + box[3] - sc(12),
                        size=10, anchor_y='top', multiline=True, width=box[2] - sc(20), group=self.g_modal_text)
            if m.get('error'):
                self._label(m['error'], cx + sc(20), cy + sc(54), size=9, color=P['danger'], group=self.g_modal_text)
            self._draw_button((cx + cw - 2 * mb_w - sc(26), mb_y, mb_w, mb_h), 'Cancel', 'modal_cancel',
                              group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)
            self._draw_button((cx + cw - mb_w - sc(16), mb_y, mb_w, mb_h), 'Apply', 'modal_apply',
                              style='accent', group_bg=self.g_modal_ctrl, group_txt=self.g_modal_text)

    # --- Value mutation helpers ---

    def _commit_inline_edit(self):
        if not self.inline_edit_key:
            return True
        k = self.inline_edit_key
        buf = self.inline_edit_buf.strip()
        spec = SPEC_BY_KEY[k]
        ok = True
        if spec.kind == 'int':
            try:
                v = int(buf)
                v = int(_clamp(v, spec.min_val, spec.max_val))
                self.values[k] = v
                self._set_status('')
            except ValueError:
                self._set_status(f'Invalid integer for {spec.label}: "{buf}"', is_error=True)
                ok = False
        elif spec.kind == 'float':
            try:
                v = float(buf)
                v = round(float(_clamp(v, spec.min_val, spec.max_val)), 6)
                self.values[k] = v
                self._set_status('')
            except ValueError:
                self._set_status(f'Invalid number for {spec.label}: "{buf}"', is_error=True)
                ok = False
        elif spec.kind == 'str':
            if not buf:
                self._set_status(f'{spec.label} cannot be empty.', is_error=True)
                ok = False
            elif k == 'STATSFILE' and (
                '..' in buf or any(ch in buf for ch in '\\/:*?"<>|%') or buf.endswith('.')
            ):
                self._set_status(
                    f'Invalid filename for {spec.label}: avoid \\ / : * ? " < > | % and ..',
                    is_error=True,
                )
                ok = False
            else:
                self.values[k] = buf
                self._set_status('')
        self.inline_edit_key = None
        self.inline_edit_buf = ''
        self._dirty = True
        return ok

    def _step_value(self, key_name, direction, big=False):
        self._commit_inline_edit()
        spec = SPEC_BY_KEY[key_name]
        val = self.values.get(key_name)
        mult = 10 if big else 1
        if spec.kind == 'bool':
            self.values[key_name] = not bool(val)
        elif spec.kind == 'int':
            nv = int(val) + direction * int(spec.step) * mult
            self.values[key_name] = int(_clamp(nv, spec.min_val, spec.max_val))
        elif spec.kind == 'float':
            nv = round(float(val) + direction * float(spec.step) * mult, 6)
            self.values[key_name] = round(float(_clamp(nv, spec.min_val, spec.max_val)), 6)
        elif spec.kind == 'choice':
            vals = [c[0] for c in spec.choices]
            idx = vals.index(val) if val in vals else 0
            self.values[key_name] = vals[(idx + direction) % len(vals)]
        elif spec.kind == 'gamemode':
            base, crab, multi, selfpaced = decode_game_mode(val)
            b_ids = [m[0] for m in BASE_GAME_MODES]
            idx = b_ids.index(base) if base in b_ids else 0
            new_base = b_ids[(idx + direction) % len(b_ids)]
            self.values[key_name] = encode_game_mode(new_base, crab, multi, selfpaced)
        self.confirm_reset_all = False
        self._set_status('')
        self._dirty = True

    def _open_modal_for(self, key_name):
        self._commit_inline_edit()
        spec = SPEC_BY_KEY[key_name]
        val = self.values.get(key_name)
        if spec.kind == 'key':
            self.modal = {'type': 'key', 'key': key_name, 'error': ''}
        elif spec.kind == 'color':
            rgba = list(val) if isinstance(val, (list, tuple)) and len(val) == 4 else [128, 128, 128, 255]
            self.modal = {'type': 'color', 'key': key_name, 'rgba': [int(_clamp(c, 0, 255)) for c in rgba]}
        elif spec.kind == 'multiset':
            opts = list(self.available_sets.get(spec.source, []))
            cur = [x for x in (val if isinstance(val, list) else [])]
            for c in cur:
                if c not in opts:
                    opts.append(c)
            self.modal = {'type': 'multiset', 'key': key_name, 'options': opts, 'selected': set(cur)}
        elif spec.kind == 'colorlist':
            cids = list(val) if isinstance(val, list) and val else [1, 3, 8, 6]
            self.modal = {'type': 'colorlist', 'key': key_name, 'cids': cids}
        elif spec.kind == 'gamemode':
            base, crab, multi, selfpaced = decode_game_mode(val)
            self.modal = {'type': 'gamemode', 'key': key_name, 'base': base, 'crab': crab, 'multi': multi, 'selfpaced': selfpaced}
        elif spec.kind == 'strlist':
            buf = ', '.join(str(x) for x in (val if isinstance(val, list) else []))
            self.modal = {'type': 'strlist', 'key': key_name, 'buf': buf, 'error': ''}
        self._dirty = True

    def _apply_modal(self):
        if not self.modal:
            return
        m = self.modal
        k = m['key']
        t = m['type']
        if t == 'color':
            self.values[k] = tuple(int(_clamp(c, 0, 255)) for c in m['rgba'])
        elif t == 'multiset':
            chosen = [opt for opt in m['options'] if opt in m['selected']]
            if not chosen:
                chosen = [m['options'][0]]
            self.values[k] = chosen
        elif t == 'colorlist':
            self.values[k] = list(m['cids']) if m['cids'] else [1]
        elif t == 'gamemode':
            self.values[k] = encode_game_mode(m['base'], m['crab'], m['multi'], m.get('selfpaced', False))
        elif t == 'strlist':
            parts = [p.strip() for p in m['buf'].split(',') if p.strip()]
            if not parts:
                m['error'] = 'List cannot be empty.'
                self._dirty = True
                return
            if k == 'ARITHMETIC_ACCEPTABLE_DECIMALS':
                from decimal import Decimal, InvalidOperation
                for p in parts:
                    try:
                        d = Decimal(p)
                        if not d.is_finite():
                            raise InvalidOperation
                    except InvalidOperation:
                        m['error'] = f'Invalid decimal value: "{_truncate(p, 20)}"'
                        self._dirty = True
                        return
            self.values[k] = parts
        self.modal = None
        self.dragging_slider = None
        self._set_status('')
        self._dirty = True

    def _activate_selected(self):
        specs = self._filtered_specs()
        if not specs or not (0 <= self.selected_idx < len(specs)):
            return
        spec = specs[self.selected_idx]
        if spec.kind == 'bool':
            self._step_value(spec.key, +1)
        elif spec.kind == 'choice':
            self._step_value(spec.key, +1)
        elif spec.kind in ('int', 'float', 'str'):
            self.inline_edit_key = spec.key
            self.inline_edit_buf = format_config_value(spec.key, self.values.get(spec.key))
            if spec.kind == 'str':
                self.inline_edit_buf = str(self.values.get(spec.key))
            self._dirty = True
        else:
            self._open_modal_for(spec.key)

    def _save_and_restart(self):
        if not self._commit_inline_edit():
            return
        try:
            save_config_file(self.default_contents, self.config_path, self.values)
        except Exception as e:
            self._set_status(f'Failed to save config: {e}', is_error=True)
            return
        self.close()
        if self.on_save_restart:
            self.on_save_restart()

    def close(self):
        try:
            self.window.remove_handlers(*self._handlers)
        except Exception:
            pass
        try:
            self.window.set_mouse_visible(self._prev_mouse_visible)
        except Exception:
            pass
        if SettingsScreen._active_instance is self:
            SettingsScreen._active_instance = None
        if self.on_close_callback:
            self.on_close_callback()

    # --- Pyglet event handlers ---

    def on_draw(self):
        if self._dirty or self._last_size != (self.window.width, self.window.height):
            self._rebuild()
        self.window.clear()
        self.batch.draw()
        return pyglet.event.EVENT_HANDLED

    def on_key_press(self, symbol, modifiers):
        # 1. Modal active
        if self.modal:
            m = self.modal
            if m['type'] == 'key':
                if symbol == key.ESCAPE:
                    self.modal = None
                    self._dirty = True
                elif symbol in FORBIDDEN_BIND_KEYS:
                    m['error'] = f'Key {FORBIDDEN_BIND_KEYS[symbol]} is reserved and cannot be bound!'
                    self._dirty = True
                else:
                    self.values[m['key']] = int(symbol)
                    self.modal = None
                    self._set_status(f'Bound {SPEC_BY_KEY[m["key"]].label} to {format_key_name(symbol)}')
                    self._dirty = True
                return pyglet.event.EVENT_HANDLED

            if symbol == key.ESCAPE:
                self.modal = None
                self.dragging_slider = None
                self._dirty = True
            elif symbol in (key.RETURN, key.ENTER):
                self._apply_modal()
            return pyglet.event.EVENT_HANDLED

        # 2. Inline editing active
        if self.inline_edit_key:
            if symbol == key.ESCAPE:
                self.inline_edit_key = None
                self.inline_edit_buf = ''
                self._dirty = True
            elif symbol in (key.RETURN, key.ENTER):
                self._commit_inline_edit()
            return pyglet.event.EVENT_HANDLED

        # 3. Search box focused
        if self.search_focused:
            if symbol == key.ESCAPE:
                if self.search_text:
                    self.search_text = ''
                    self.selected_idx = 0
                    self.scroll_offset = 0
                else:
                    self.search_focused = False
                self._dirty = True
            elif symbol in (key.RETURN, key.ENTER, key.DOWN):
                self.search_focused = False
                self._dirty = True
            return pyglet.event.EVENT_HANDLED

        # 4. Global shortcuts
        if symbol == key.ESCAPE:
            self.close()
        elif symbol == key.S and (modifiers & key.MOD_CTRL):
            self._save_and_restart()
        elif symbol == key.F and (modifiers & key.MOD_CTRL):
            self.search_focused = True
            self._dirty = True
        elif symbol == key.SLASH:
            self.search_focused = True
            self._dirty = True
        elif symbol == key.TAB:
            step = -1 if (modifiers & key.MOD_SHIFT) else 1
            tabs = self._visible_tabs()
            idx = tabs.index(self.active_category) if self.active_category in tabs else 0
            self.active_category = tabs[(idx + step) % len(tabs)]
            self.search_text = ''
            self.selected_idx = 0
            self.scroll_offset = 0
            self.confirm_reset_all = False
            self._dirty = True
        elif symbol in (key.SPACE, key.RETURN, key.ENTER):
            self._activate_selected()
        elif symbol == key.LEFT:
            specs = self._filtered_specs()
            if specs and 0 <= self.selected_idx < len(specs):
                s = specs[self.selected_idx]
                if s.kind in ('bool', 'int', 'float', 'choice', 'gamemode'):
                    self._step_value(s.key, -1, big=bool(modifiers & key.MOD_SHIFT))
        elif symbol == key.RIGHT:
            specs = self._filtered_specs()
            if specs and 0 <= self.selected_idx < len(specs):
                s = specs[self.selected_idx]
                if s.kind in ('bool', 'int', 'float', 'choice', 'gamemode'):
                    self._step_value(s.key, +1, big=bool(modifiers & key.MOD_SHIFT))
        return pyglet.event.EVENT_HANDLED

    def on_text(self, text):
        if not text:
            return pyglet.event.EVENT_HANDLED
        clean = ''.join(ch for ch in text if ord(ch) >= 32)
        if not clean:
            return pyglet.event.EVENT_HANDLED
        if self.modal and self.modal['type'] == 'strlist':
            self.modal['buf'] += clean
            self.modal['error'] = ''
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if self.inline_edit_key:
            spec = SPEC_BY_KEY[self.inline_edit_key]
            if spec.kind == 'int':
                clean = ''.join(ch for ch in clean if ch in '0123456789-')
            elif spec.kind == 'float':
                clean = ''.join(ch for ch in clean if ch in '0123456789.-')
            if not clean:
                return pyglet.event.EVENT_HANDLED
            self.inline_edit_buf += clean
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if self.search_focused:
            if clean == '/' and not self.search_text:
                return pyglet.event.EVENT_HANDLED
            self.search_text += clean
            self.selected_idx = 0
            self.scroll_offset = 0
            self._dirty = True
            return pyglet.event.EVENT_HANDLED
        return pyglet.event.EVENT_HANDLED

    def on_text_motion(self, motion):
        if self.modal:
            if self.modal['type'] == 'strlist' and motion == key.MOTION_BACKSPACE:
                self.modal['buf'] = self.modal['buf'][:-1]
                self.modal['error'] = ''
                self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if self.inline_edit_key:
            if motion == key.MOTION_BACKSPACE:
                self.inline_edit_buf = self.inline_edit_buf[:-1]
                self._dirty = True
            return pyglet.event.EVENT_HANDLED
        if self.search_focused:
            if motion == key.MOTION_BACKSPACE:
                self.search_text = self.search_text[:-1]
                self.selected_idx = 0
                self.scroll_offset = 0
                self._dirty = True
            return pyglet.event.EVENT_HANDLED
        specs = self._filtered_specs()
        if not specs:
            return pyglet.event.EVENT_HANDLED
        vis = self._visible_rows_count()
        if motion == key.MOTION_UP:
            self.selected_idx = max(0, self.selected_idx - 1)
        elif motion == key.MOTION_DOWN:
            self.selected_idx = min(len(specs) - 1, self.selected_idx + 1)
        elif motion == key.MOTION_PREVIOUS_PAGE:
            self.selected_idx = max(0, self.selected_idx - vis)
        elif motion == key.MOTION_NEXT_PAGE:
            self.selected_idx = min(len(specs) - 1, self.selected_idx + vis)
        elif motion == key.MOTION_BEGINNING_OF_FILE:
            self.selected_idx = 0
        elif motion == key.MOTION_END_OF_FILE:
            self.selected_idx = len(specs) - 1
        else:
            return pyglet.event.EVENT_HANDLED
        self._ensure_selection_visible(specs)
        self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_scroll(self, x, y, scroll_x, scroll_y):
        if self.modal:
            return pyglet.event.EVENT_HANDLED
        specs = self._filtered_specs()
        vis = self._visible_rows_count()
        max_scroll = max(0, len(specs) - vis)
        delta = -int(scroll_y * 2) if abs(scroll_y) >= 1 else (-1 if scroll_y > 0 else 1)
        self.scroll_offset = max(0, min(max_scroll, self.scroll_offset + delta))
        self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_motion(self, x, y, dx, dy):
        new_hov_row = -1
        new_hov_cat = None
        new_hov_btn = None
        if not self.modal:
            for rect, kind, payload in reversed(self._hitboxes):
                if _pt_in(x, y, rect):
                    if kind == 'row':
                        new_hov_row = payload
                        break
                    elif kind == 'category':
                        new_hov_cat = payload
                        break
                    elif kind == 'toggle_advanced':
                        new_hov_cat = '__toggle_advanced__'
                        break
                    elif kind == 'button':
                        new_hov_btn = payload
                        break
                    elif kind == 'clear_search':
                        new_hov_btn = 'clear_search'
                        break
        else:
            for rect, kind, payload in reversed(self._hitboxes):
                if kind == 'button' and _pt_in(x, y, rect):
                    new_hov_btn = payload
                    break

        if (new_hov_row != self.hover_row or new_hov_cat != self.hover_cat
                or new_hov_btn != self.hover_btn):
            self.hover_row = new_hov_row
            self.hover_cat = new_hov_cat
            self.hover_btn = new_hov_btn
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_leave(self, x, y):
        if self.hover_row != -1 or self.hover_cat is not None or self.hover_btn is not None:
            self.hover_row = -1
            self.hover_cat = None
            self.hover_btn = None
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def _update_slider_from_x(self, ch_i, track, x):
        tx, _, tw, _ = track
        frac = _clamp((x - tx) / float(max(1, tw)), 0.0, 1.0)
        self.modal['rgba'][ch_i] = int(round(frac * 255))
        self._dirty = True

    def _update_scroll_from_y(self, y):
        specs = self._filtered_specs()
        vis = self._visible_rows_count()
        max_scroll = max(0, len(specs) - vis)
        if not self._scrollbar_track or max_scroll <= 0:
            return
        _, sy, _, sh = self._scrollbar_track
        frac = 1.0 - _clamp((y - sy) / float(max(1, sh)), 0.0, 1.0)
        self.scroll_offset = int(round(frac * max_scroll))
        self._dirty = True

    def on_mouse_drag(self, x, y, dx, dy, buttons, modifiers):
        if self.dragging_slider and self.modal and self.modal['type'] == 'color':
            ch_i, track = self.dragging_slider
            self._update_slider_from_x(ch_i, track, x)
        elif self.dragging_scrollbar:
            self._update_scroll_from_y(y)
        return pyglet.event.EVENT_HANDLED

    def on_mouse_release(self, x, y, button, modifiers):
        self.dragging_slider = None
        if self.dragging_scrollbar:
            self.dragging_scrollbar = False
            self._dirty = True
        return pyglet.event.EVENT_HANDLED

    def on_mouse_press(self, x, y, button, modifiers):
        if button != mouse.LEFT:
            return pyglet.event.EVENT_HANDLED

        # Handle modal clicks first (search hitboxes in reverse so top-most modal controls win)
        if self.modal:
            for rect, kind, payload in reversed(self._hitboxes):
                if not _pt_in(x, y, rect):
                    continue
                if kind == 'button':
                    if payload == 'modal_cancel':
                        self.modal = None
                        self._dirty = True
                    elif payload == 'modal_apply':
                        self._apply_modal()
                    elif payload == 'colorlist_reset':
                        self.modal['cids'] = [1, 3, 8, 6]
                        self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'color_slider':
                    ch_i, track = payload
                    self.dragging_slider = (ch_i, track)
                    self._update_slider_from_x(ch_i, track, x)
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'color_preset':
                    self.modal['rgba'] = list(payload)
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'multiset_toggle':
                    sel = self.modal['selected']
                    if payload in sel:
                        if len(sel) > 1:
                            sel.remove(payload)
                    else:
                        sel.add(payload)
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'colorlist_remove':
                    cids = self.modal['cids']
                    if len(cids) > 1 and 0 <= payload < len(cids):
                        cids.pop(payload)
                        self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'colorlist_add':
                    if len(self.modal['cids']) < 10:
                        self.modal['cids'].append(payload)
                        self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'gm_crab':
                    self.modal['crab'] = not self.modal['crab']
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'gm_selfpaced':
                    self.modal['selfpaced'] = not self.modal.get('selfpaced', False)
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'gm_multi':
                    self.modal['multi'] = payload
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'gm_base':
                    self.modal['base'] = payload
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'modal_card':
                    return pyglet.event.EVENT_HANDLED
                elif kind == 'modal_backdrop':
                    self.modal = None
                    self._dirty = True
                    return pyglet.event.EVENT_HANDLED
            return pyglet.event.EVENT_HANDLED

        # Scrollbar click/drag
        if self._scrollbar_track and _pt_in(x, y, self._scrollbar_track):
            self.dragging_scrollbar = True
            self._update_scroll_from_y(y)
            return pyglet.event.EVENT_HANDLED

        # Commit inline edit if clicking outside current control
        clicked_inline_same = False
        for rect, kind, payload in reversed(self._hitboxes):
            if not _pt_in(x, y, rect):
                continue
            if kind == 'clear_search':
                self.search_text = ''
                self.search_focused = False
                self.selected_idx = 0
                self.scroll_offset = 0
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'search':
                self._commit_inline_edit()
                self.search_focused = True
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'toggle_advanced':
                self._commit_inline_edit()
                self.search_focused = False
                self.advanced_open = not self.advanced_open
                if (not self.advanced_open) and (self.active_category in ADVANCED_TABS):
                    self.active_category = 'Quick'
                    self.selected_idx = 0
                    self.scroll_offset = 0
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'category':
                self._commit_inline_edit()
                self.search_focused = False
                self.search_text = ''
                self.active_category = payload
                self.selected_idx = 0
                self.scroll_offset = 0
                self.confirm_reset_all = False
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'button':
                self.search_focused = False
                if payload == 'cancel':
                    self.close()
                elif payload == 'save_restart':
                    self._save_and_restart()
                elif payload == 'reset_item':
                    self._commit_inline_edit()
                    specs = self._filtered_specs()
                    if specs and 0 <= self.selected_idx < len(specs):
                        k = specs[self.selected_idx].key
                        self.values[k] = copy.deepcopy(self.defaults[k])
                        self._set_status(f'Reset {specs[self.selected_idx].label} to default.')
                elif payload == 'reset_all':
                    self._commit_inline_edit()
                    if not self.confirm_reset_all:
                        self.confirm_reset_all = True
                        self._set_status('Click "Confirm Reset All?" again to reset all 108 settings.')
                    else:
                        self.values = copy.deepcopy(self.defaults)
                        self.confirm_reset_all = False
                        self._set_status('All 108 settings reset to defaults (click Save & Restart to apply).')
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'ctrl_toggle':
                self.search_focused = False
                gi, k = payload
                self.selected_idx = gi
                self._step_value(k, +1)
                return pyglet.event.EVENT_HANDLED
            if kind == 'ctrl_step':
                self.search_focused = False
                gi, k, direction = payload
                self.selected_idx = gi
                self._step_value(k, direction, big=bool(modifiers & key.MOD_SHIFT))
                return pyglet.event.EVENT_HANDLED
            if kind == 'ctrl_inline':
                self.search_focused = False
                gi, k = payload
                self.selected_idx = gi
                if self.inline_edit_key != k:
                    self._commit_inline_edit()
                    self.inline_edit_key = k
                    spec = SPEC_BY_KEY[k]
                    self.inline_edit_buf = (
                        str(self.values.get(k)) if spec.kind == 'str'
                        else format_config_value(k, self.values.get(k))
                    )
                clicked_inline_same = True
                self._dirty = True
                return pyglet.event.EVENT_HANDLED
            if kind == 'ctrl_modal':
                self.search_focused = False
                gi, k = payload
                self.selected_idx = gi
                self._open_modal_for(k)
                return pyglet.event.EVENT_HANDLED
            if kind == 'row':
                self.search_focused = False
                self._commit_inline_edit()
                self.selected_idx = payload
                self.confirm_reset_all = False
                self._dirty = True
                return pyglet.event.EVENT_HANDLED

        if not clicked_inline_same:
            self._commit_inline_edit()
        self.search_focused = False
        self._dirty = True
        return pyglet.event.EVENT_HANDLED
