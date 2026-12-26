use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Instant;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::audio::{AudioEngine, StereoPan};
use crate::config::{key_code_label, AppConfig, ResourcePaths};
use crate::modes::{Modality, ModeFlags, ModeRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralFeedback {
    None,
    Hit,
    Miss,
    FalseAlarm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOp {
    None,
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl ArithmeticOp {
    pub fn sound_key(self) -> Option<&'static str> {
        match self {
            ArithmeticOp::Add => Some("add"),
            ArithmeticOp::Subtract => Some("subtract"),
            ArithmeticOp::Multiply => Some("multiply"),
            ArithmeticOp::Divide => Some("divide"),
            ArithmeticOp::None => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StimulusSnapshot {
    pub positions: [i32; 4], // 1..=8 (0 = center)
    pub vis_multi: [i32; 4], // 1..=8 (color or image id in multi mode)
    pub color: i32,          // 1..=8
    pub vis: i32,            // 0 = square, 1..=8 = image/letter
    pub audio: i32,          // 1..=8
    pub audio2: i32,         // 1..=8
    pub number: i32,
    pub operation: ArithmeticOp,
    pub variable_n: u32,     // 0 when static
}

impl Default for StimulusSnapshot {
    fn default() -> Self {
        Self {
            positions: [0; 4],
            vis_multi: [0; 4],
            color: 1,
            vis: 0,
            audio: 1,
            audio2: 1,
            number: 0,
            operation: ArithmeticOp::None,
            variable_n: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrialRecord {
    pub stim: StimulusSnapshot,
    pub inputs: HashMap<Modality, bool>,
    pub input_rts_ms: HashMap<Modality, u32>,
    pub lure_modalities: Vec<Modality>,
    pub arithmetic_input: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerTone {
    Advance,
    Fallback,
    Neutral,
}

#[derive(Debug, Clone)]
pub struct SessionOutcome {
    pub percent: i32, // 100 when no_matches == true (0 matches, 0 errors -> 100%, N-Back held)
    pub no_matches: bool,
    pub category_percents: BTreeMap<Modality, i32>, // -1 when modality had 0 opportunities & 0 errors
    pub total_tp: i32,
    pub total_fp: i32,
    pub total_fn: i32,
    pub lure_exposed: u32,
    pub lure_fooled: u32,
    pub median_rt_ms: Option<u32>,
    pub headline: String,
    pub detail: String,
    pub tone: BannerTone,
    pub new_back: u32,
    pub new_progress: u32,
    pub play_applause: bool,
    pub music_tier: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct VisualItem {
    pub position: i32, // 0 = center, 1..=8 = outer cells
    pub color_id: i32, // 1..=8
    pub vis_id: i32,   // 0 = square, 1..=8 = image or letter
    pub text: Option<String>,
}

pub struct GameSession {
    pub mode_id: u32,
    pub modalities: Vec<Modality>,
    pub flags: ModeFlags,
    pub back: u32,
    pub ticks_per_trial: i32,
    pub num_trials_total: u32,
    pub manual: bool,
    pub session_number: i32,
    pub variable_nback: bool,
    pub jaeggi_mode: bool,
    pub jaeggi_scoring: bool,
    pub multi_mode: String,

    pub trial_number: u32,
    pub paused: bool,
    pub hide_text: bool,

    // Smooth high-precision timing
    pub lead_in_sec: f32,
    pub trial_dur_sec: f32,
    pub stim_vis_sec: f32,
    pub visual_delay_sec: f32,
    pub phase_elapsed: f32,
    pub in_lead_in: bool,
    pub last_tick_instant: Instant,
    pub stimulus_visible: bool,
    pub show_missed: bool,
    pub selfpaced_waiting: bool,

    // Current trial state
    pub current_stim: StimulusSnapshot,
    pub inputs: HashMap<Modality, bool>,
    pub current_input_rts_ms: HashMap<Modality, u32>,
    pub current_lure_modalities: Vec<Modality>,
    pub lure_chance: f32,
    pub arithmetic_buf: String,
    pub records: Vec<TrialRecord>,

    // Session assets chosen on start
    pub letters1: Vec<String>,
    pub letters2: Vec<String>,
    pub sound_paths1: Vec<PathBuf>,
    pub sound_paths2: Vec<PathBuf>,
    pub op_sounds: HashMap<String, PathBuf>,
    pub sprite_pack: Option<String>,
    pub sprite_paths: Vec<PathBuf>,

    // Precomputed sequences
    pub bt_sequence: [Vec<i32>; 2],
    pub variable_list: Vec<u32>,
}

impl GameSession {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        mode_id: u32,
        back: u32,
        ticks_per_trial: i32,
        num_trials_total: u32,
        manual: bool,
        session_number: i32,
        cfg: &AppConfig,
        modes: &ModeRegistry,
        res: &ResourcePaths,
        audio: &AudioEngine,
    ) -> Self {
        let info = modes.get(mode_id);
        let flags = info.flags;
        let modalities = info.modalities.clone();
        let multi = flags.multi.max(1);
        let multi_mode = cfg.get_str("MULTI_MODE").to_string();
        let jaeggi_mode = cfg.jaeggi_mode();
        let jaeggi_scoring = cfg.jaeggi_scoring();
        let variable_nback = cfg.get_int("VARIABLE_NBACK") != 0;

        let effective_trials = if jaeggi_mode {
            num_trials_total.max(back + 10)
        } else {
            num_trials_total
        };

        let mut rng = rand::thread_rng();

        // Pick sound sets for channel 1 & channel 2
        let avail_sounds = res.sound_set_names();
        let pick_sound_set = |key: &str, rng: &mut rand::rngs::ThreadRng| -> Option<String> {
            let wanted: Vec<String> = if jaeggi_mode && cfg.get_bool("JAEGGI_FORCE_OPTIONS") && key == "AUDIO1_SETS" {
                vec!["letters".into()]
            } else {
                cfg.get_str_list(key)
                    .iter()
                    .filter(|s| res.sounds.contains_key(s.as_str()))
                    .cloned()
                    .collect()
            };
            if let Some(c) = wanted.choose(rng) {
                Some(c.clone())
            } else {
                avail_sounds.choose(rng).cloned()
            }
        };

        let (letters1, sound_paths1) = sample_sound_set(pick_sound_set("AUDIO1_SETS", &mut rng), res, &mut rng);
        let (letters2, sound_paths2) = sample_sound_set(pick_sound_set("AUDIO2_SETS", &mut rng), res, &mut rng);

        let mut op_sounds = HashMap::new();
        if let Some(ops) = res.sounds.get("operations") {
            for (k, v) in ops {
                op_sounds.insert(k.clone(), v.clone());
            }
        }

        // Preload chosen session audio into RAM PCM cache immediately (zero in-trial disk I/O!)
        let mut preload_paths = Vec::new();
        if modalities.contains(&Modality::Audio) {
            preload_paths.extend(sound_paths1.iter().cloned());
        }
        if modalities.contains(&Modality::Audio2) {
            preload_paths.extend(sound_paths2.iter().cloned());
        }
        if modalities.contains(&Modality::Arithmetic) {
            preload_paths.extend(op_sounds.values().cloned());
        }
        if !preload_paths.is_empty() {
            audio.preload(preload_paths);
        }

        // Pick image sprite pack & 8 distinct sprites
        let wanted_packs: Vec<String> = cfg
            .get_str_list("IMAGE_SETS")
            .iter()
            .filter(|s| res.sprites.contains_key(s.as_str()))
            .cloned()
            .collect();
        let chosen_pack = wanted_packs
            .choose(&mut rng)
            .cloned()
            .or_else(|| res.sprite_pack_names().choose(&mut rng).cloned());
        let sprite_paths = if let Some(ref pack) = chosen_pack {
            if let Some(files) = res.sprites.get(pack) {
                let mut pool = files.clone();
                pool.shuffle(&mut rng);
                while pool.len() < 8 && !files.is_empty() {
                    pool.push(files[pool.len() % files.len()].clone());
                }
                pool.truncate(8);
                pool
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        // Jaeggi 4+4+2 sequence (6 pos matches, 6 audio matches, 2 simultaneous)
        let bt_sequence = if jaeggi_mode {
            compute_bt_sequence(back as usize, effective_trials as usize, &mut rng)
        } else {
            [Vec::new(), Vec::new()]
        };

        // Variable N-Back sequence using Beta(back / 2, 1) -> u^(2/back)
        let mut variable_list = Vec::new();
        if variable_nback && effective_trials > back {
            let count = (effective_trials - back) as usize;
            let alpha = (back as f64) / 2.0;
            for _ in 0..count {
                let u: f64 = rng.gen_range(0.0001..1.0);
                let beta_val = u.powf(1.0 / alpha);
                let v = ((beta_val * (back as f64)) as u32 + 1).clamp(1, back);
                variable_list.push(v);
            }
        }

        // Exact lead-in timing matching Python new_session(), extended gently to 1.6s when Focus Breathing Lead-in is enabled
        let mut lead_ticks = 10i32 + 5 * (multi as i32 - 1);
        if multi_mode == "image" {
            lead_ticks += 5 * (multi as i32 - 1);
        }
        let mut lead_in_sec = lead_ticks as f32 * 0.1;
        if cfg.focus_lead_in() {
            lead_in_sec = lead_in_sec.max(1.6);
        }
        let trial_dur_sec = (ticks_per_trial.max(4) as f32) * 0.1;
        let pos_count = modalities.iter().filter(|m| m.is_position()).count().saturating_sub(1) as i32;
        let vis_ticks = (5 + pos_count).min(ticks_per_trial.max(4) - 1);
        let stim_vis_sec = vis_ticks as f32 * 0.1;
        let has_audio = modalities
            .iter()
            .any(|m| matches!(m, Modality::Audio | Modality::Audio2 | Modality::Arithmetic));
        let visual_delay_sec = if has_audio {
            let req = cfg.get_int("AUDIO_SYNC_MS").clamp(0, 300) as f32 / 1000.0;
            req.min((trial_dur_sec - stim_vis_sec - 0.1).max(0.0))
        } else {
            0.0
        };

        let mut inputs = HashMap::new();
        for &m in &modalities {
            inputs.insert(m, false);
        }

        Self {
            mode_id,
            modalities,
            flags,
            back: back.max(1),
            ticks_per_trial: ticks_per_trial.max(4),
            num_trials_total: effective_trials,
            manual,
            session_number,
            variable_nback,
            jaeggi_mode,
            jaeggi_scoring,
            multi_mode,
            trial_number: 0,
            paused: false,
            hide_text: cfg.jaeggi_ui_force_extra() || cfg.get_bool("HIDE_TEXT"),
            lead_in_sec,
            trial_dur_sec,
            stim_vis_sec,
            visual_delay_sec,
            phase_elapsed: 0.0,
            in_lead_in: true,
            last_tick_instant: Instant::now(),
            stimulus_visible: false,
            show_missed: false,
            selfpaced_waiting: false,
            current_stim: StimulusSnapshot::default(),
            inputs,
            current_input_rts_ms: HashMap::new(),
            current_lure_modalities: Vec::new(),
            lure_chance: cfg.chance_of_interference,
            arithmetic_buf: String::new(),
            records: Vec::with_capacity(effective_trials as usize),
            letters1,
            letters2,
            sound_paths1,
            sound_paths2,
            op_sounds,
            sprite_pack: chosen_pack,
            sprite_paths,
            bt_sequence,
            variable_list,
        }
    }

    /// Advance session timer; returns `true` when the session has completed all trials.
    pub fn tick(&mut self, cfg: &AppConfig, audio: &AudioEngine) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick_instant).as_secs_f32().min(0.1);
        self.last_tick_instant = now;

        if self.paused {
            return false;
        }

        if self.in_lead_in {
            self.phase_elapsed += dt;
            if self.phase_elapsed >= self.lead_in_sec {
                self.in_lead_in = false;
                self.phase_elapsed = 0.0;
                self.start_next_trial(cfg, audio);
            }
            return false;
        }

        // Self-paced holds after stimulus hides until KEY_ADVANCE is pressed
        if self.flags.selfpaced && self.selfpaced_waiting {
            return false;
        }

        self.phase_elapsed += dt;

        // Audio sync offset: show visual after `visual_delay_sec`, hide after `visual_delay_sec + stim_vis_sec`.
        let vis_start = self.visual_delay_sec;
        let vis_end = vis_start + self.stim_vis_sec;
        if !self.stimulus_visible && self.phase_elapsed >= vis_start && self.phase_elapsed < vis_end {
            self.stimulus_visible = true;
        }
        if self.stimulus_visible && self.phase_elapsed >= vis_end {
            self.stimulus_visible = false;
            if self.flags.selfpaced && !self.show_missed {
                self.selfpaced_waiting = true;
                return false;
            }
        }

        // Show missed feedback in the last 0.2s of trial
        let feedback_start = (self.trial_dur_sec - 0.2).max(vis_end);
        if !self.show_missed && self.phase_elapsed >= feedback_start {
            self.show_missed = true;
        }

        if self.phase_elapsed >= self.trial_dur_sec {
            self.save_current_trial();
            if self.trial_number >= self.num_trials_total {
                return true;
            }
            self.phase_elapsed = 0.0;
            self.start_next_trial(cfg, audio);
        }
        false
    }

    pub fn advance_selfpaced(&mut self) {
        if self.flags.selfpaced && !self.in_lead_in && !self.paused {
            self.selfpaced_waiting = false;
            self.stimulus_visible = false;
            self.show_missed = true;
            self.phase_elapsed = (self.trial_dur_sec - 0.2).max(self.stim_vis_sec);
        }
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.last_tick_instant = Instant::now();
    }

    /// Progress through lead-in phase in `0.0..=1.0`.
    pub fn lead_in_progress(&self) -> f32 {
        if !self.in_lead_in || self.lead_in_sec <= 0.001 {
            1.0
        } else {
            (self.phase_elapsed / self.lead_in_sec).clamp(0.0, 1.0)
        }
    }

    /// Calm 3 -> 2 -> 1 countdown for Focus Breathing Lead-in.
    pub fn lead_in_countdown(&self) -> u32 {
        let p = self.lead_in_progress();
        if p < 0.34 {
            3
        } else if p < 0.67 {
            2
        } else {
            1
        }
    }

    /// True only during the brief (~450 ms) flash window immediately after pressing `modality`,
    /// so green/red feedback confirms the press cleanly without lingering for the entire trial.
    pub fn modality_feedback_flash_active(&self, modality: Modality) -> bool {
        let pressed = self.inputs.get(&modality).copied().unwrap_or(false);
        if !pressed {
            return false;
        }
        const FLASH_SEC: f32 = 0.45;
        match self.current_input_rts_ms.get(&modality) {
            Some(&rt_ms) => (self.phase_elapsed - (rt_ms as f32 / 1000.0)).max(0.0) <= FLASH_SEC,
            None => true,
        }
    }

    /// Aggregated live feedback state for Peripheral Edge Glow mode (never requires looking away from '+').
    pub fn peripheral_feedback(&self) -> PeripheralFeedback {
        if self.in_lead_in || self.trial_number == 0 {
            return PeripheralFeedback::None;
        }
        let mut any_false_alarm = false;
        let mut any_hit = false;
        let mut any_miss = false;
        for &m in &self.modalities {
            if m == Modality::Arithmetic {
                continue;
            }
            let (is_match, pressed) = self.live_modality_state(m);
            if pressed {
                if self.modality_feedback_flash_active(m) {
                    if is_match {
                        any_hit = true;
                    } else {
                        any_false_alarm = true;
                    }
                }
            } else if self.show_missed && is_match {
                any_miss = true;
            }
        }
        if any_false_alarm {
            PeripheralFeedback::FalseAlarm
        } else if any_hit {
            PeripheralFeedback::Hit
        } else if any_miss {
            PeripheralFeedback::Miss
        } else {
            PeripheralFeedback::None
        }
    }

    pub fn press_modality(&mut self, modality: Modality) -> bool {
        if self.paused || self.in_lead_in || self.trial_number == 0 {
            return false;
        }
        if let Some(slot) = self.inputs.get_mut(&modality) {
            if !*slot {
                *slot = true;
                let rt_ms = (self.phase_elapsed.max(0.0) * 1000.0).round() as u32;
                self.current_input_rts_ms.insert(modality, rt_ms);
                return true;
            }
        }
        false
    }

    pub fn push_arithmetic_char(&mut self, ch: char) {
        if self.paused || self.in_lead_in || self.trial_number == 0 {
            return;
        }
        if !self.modalities.contains(&Modality::Arithmetic) {
            return;
        }
        match ch {
            '0'..='9' => {
                if self.arithmetic_buf.len() < 10 {
                    self.arithmetic_buf.push(ch);
                }
            }
            '-' => {
                if self.arithmetic_buf.starts_with('-') {
                    self.arithmetic_buf.remove(0);
                } else {
                    self.arithmetic_buf.insert(0, '-');
                }
            }
            '.' => {
                if !self.arithmetic_buf.contains('.') {
                    self.arithmetic_buf.push('.');
                }
            }
            _ => {}
        }
    }

    pub fn pop_arithmetic_char(&mut self) {
        self.arithmetic_buf.pop();
    }

    pub fn clear_arithmetic(&mut self) {
        self.arithmetic_buf.clear();
    }

    fn save_current_trial(&mut self) {
        let arith_val = self.arithmetic_buf.trim().parse::<f64>().ok();
        self.records.push(TrialRecord {
            stim: self.current_stim.clone(),
            inputs: self.inputs.clone(),
            input_rts_ms: self.current_input_rts_ms.clone(),
            lure_modalities: self.current_lure_modalities.clone(),
            arithmetic_input: arith_val,
        });
    }

    pub fn audio1_label(&self, aud_id: i32) -> String {
        if aud_id >= 1 {
            if let Some(s) = self.letters1.get((aud_id - 1) as usize) {
                return s.to_ascii_uppercase();
            }
        }
        format!("#{}", aud_id)
    }

    pub fn effective_back_for_trial(&self, trial_idx_0: usize) -> usize {
        let mut real_back = if self.flags.crab {
            1 + 2 * (trial_idx_0 % (self.back as usize))
        } else {
            self.back as usize
        };
        if self.variable_nback {
            let vi = trial_idx_0.saturating_sub(real_back);
            if let Some(&v) = self.variable_list.get(vi) {
                real_back = v as usize;
            }
        }
        real_back.max(1)
    }

    /// Evaluate live match status for feedback coloring during a trial.
    /// Returns `(is_true_match, pressed)`.
    pub fn live_modality_state(&self, modality: Modality) -> (bool, bool) {
        let pressed = self.inputs.get(&modality).copied().unwrap_or(false);
        if self.trial_number <= self.back || self.in_lead_in {
            return (false, pressed);
        }
        let idx = (self.trial_number - 1) as usize;
        let back = self.effective_back_for_trial(idx);
        if idx < back {
            return (false, pressed);
        }
        let prev = &self.records[idx - back].stim;
        let cur = &self.current_stim;
        let is_match = modality_matches(modality, cur, prev);
        (is_match, pressed)
    }

    /// Build visual items to draw on the 3x3 field when `stimulus_visible` is true.
    pub fn active_visual_items(&self, cfg: &AppConfig) -> Vec<VisualItem> {
        if !self.stimulus_visible || self.in_lead_in || self.trial_number == 0 {
            return Vec::new();
        }
        let multi = self.flags.multi.max(1) as usize;
        let vis_colors = cfg.get_int_list("VISUAL_COLORS");
        let default_col = |i: usize| vis_colors.get(i).copied().unwrap_or(1);

        let is_arith = self.modalities.contains(&Modality::Arithmetic);
        let is_comb = self.modalities.contains(&Modality::VisVis);

        let mut items = Vec::with_capacity(multi);
        if multi == 1 {
            let text = if is_arith {
                Some(self.current_stim.number.to_string())
            } else if is_comb && self.current_stim.vis >= 1 {
                self.letters1
                    .get((self.current_stim.vis - 1) as usize)
                    .map(|s| s.to_ascii_uppercase())
            } else {
                None
            };
            items.push(VisualItem {
                position: self.current_stim.positions[0],
                color_id: self.current_stim.color,
                vis_id: self.current_stim.vis,
                text,
            });
        } else {
            for i in 0..multi {
                if self.multi_mode == "color" {
                    items.push(VisualItem {
                        position: self.current_stim.positions[i],
                        color_id: default_col(i),
                        vis_id: self.current_stim.vis_multi[i],
                        text: None,
                    });
                } else {
                    items.push(VisualItem {
                        position: self.current_stim.positions[i],
                        color_id: self.current_stim.vis_multi[i],
                        vis_id: (i + 1) as i32,
                        text: None,
                    });
                }
            }
        }
        items
    }

    pub fn animation_age_sec(&self) -> f32 {
        if self.in_lead_in || !self.stimulus_visible {
            0.0
        } else {
            self.phase_elapsed.max(0.0)
        }
    }

    fn start_next_trial(&mut self, cfg: &AppConfig, audio: &AudioEngine) {
        self.trial_number += 1;
        self.show_missed = false;
        self.selfpaced_waiting = false;
        self.arithmetic_buf.clear();
        self.current_input_rts_ms.clear();
        self.current_lure_modalities.clear();
        for v in self.inputs.values_mut() {
            *v = false;
        }

        let mut rng = rand::thread_rng();
        let mut positions_pool: Vec<i32> = (1..=8).collect();
        positions_pool.shuffle(&mut rng);
        let mut stim = StimulusSnapshot {
            positions: [
                positions_pool[0],
                positions_pool[1],
                positions_pool[2],
                positions_pool[3],
            ],
            vis_multi: [
                rng.gen_range(1..=8),
                rng.gen_range(1..=8),
                rng.gen_range(1..=8),
                rng.gen_range(1..=8),
            ],
            color: rng.gen_range(1..=8),
            vis: rng.gen_range(1..=8),
            audio: rng.gen_range(1..=8),
            audio2: rng.gen_range(1..=8),
            number: 0,
            operation: ArithmeticOp::None,
            variable_n: 0,
        };

        // Arithmetic generation
        let mut ops = Vec::new();
        if cfg.get_bool("ARITHMETIC_USE_ADDITION") {
            ops.push(ArithmeticOp::Add);
        }
        if cfg.get_bool("ARITHMETIC_USE_SUBTRACTION") {
            ops.push(ArithmeticOp::Subtract);
        }
        if cfg.get_bool("ARITHMETIC_USE_MULTIPLICATION") {
            ops.push(ArithmeticOp::Multiply);
        }
        if cfg.get_bool("ARITHMETIC_USE_DIVISION") {
            ops.push(ArithmeticOp::Divide);
        }
        if ops.is_empty() {
            ops.push(ArithmeticOp::Add);
        }
        stim.operation = *ops.choose(&mut rng).unwrap_or(&ArithmeticOp::Add);

        let max_num = cfg.get_int("ARITHMETIC_MAX_NUMBER").max(1);
        let min_num = if cfg.get_bool("ARITHMETIC_USE_NEGATIVES") {
            -max_num
        } else {
            0
        };
        if stim.operation == ArithmeticOp::Divide && self.modalities.contains(&Modality::Arithmetic) {
            if self.records.len() >= self.back as usize {
                let prev_num = self.records[self.records.len() - self.back as usize].stim.number;
                let acceptable: Vec<f64> = cfg
                    .get_str_list("ARITHMETIC_ACCEPTABLE_DECIMALS")
                    .iter()
                    .filter_map(|s| s.parse::<f64>().ok())
                    .collect();
                let mut possibilities = Vec::new();
                for x in min_num..=max_num {
                    if x == 0 {
                        continue;
                    }
                    if prev_num % x == 0 {
                        possibilities.push(x);
                        continue;
                    }
                    let frac = (prev_num.abs() as f64 / x.abs() as f64).fract();
                    if acceptable.iter().any(|&a| (frac - a).abs() < 1e-6) {
                        possibilities.push(x);
                    }
                }
                stim.number = *possibilities.choose(&mut rng).unwrap_or(&1);
            } else {
                let mut n = rng.gen_range(min_num..=max_num);
                while n == 0 {
                    n = rng.gen_range(min_num..=max_num);
                }
                stim.number = n;
            }
        } else {
            stim.number = rng.gen_range(min_num..=max_num);
        }

        let multi = self.flags.multi.max(1) as usize;
        let idx0 = (self.trial_number - 1) as usize;
        let real_back = self.effective_back_for_trial(idx0);

        let only_arith = self.modalities.len() == 1 && self.modalities[0] == Modality::Arithmetic;
        if !only_arith && self.trial_number > self.back && !self.jaeggi_mode {
            let match_chance = cfg.get_float("CHANCE_OF_GUARANTEED_MATCH");
            let lure_chance = cfg.chance_of_interference;

            for &m in &self.modalities {
                if m == Modality::Arithmetic {
                    continue;
                }
                let r1: f32 = rng.gen();
                let mut r2: f32 = rng.gen();
                if multi > 1 {
                    r2 *= 1.5;
                }

                let mut chosen_back: Option<usize> = None;
                let mut is_lure = false;
                if r1 < match_chance {
                    chosen_back = Some(real_back);
                } else if r2 < lure_chance && self.back > 1 {
                    let mut offsets: Vec<isize> = if real_back < 3 {
                        vec![1, self.back as isize]
                    } else {
                        vec![-1, 1, self.back as isize]
                    };
                    offsets.shuffle(&mut rng);
                    let true_val = read_back_field(m, &self.records[idx0 - real_back].stim);
                    let mut found = None;
                    for off in offsets {
                        let candidate = (real_back as isize) + off;
                        if candidate > 0 && (candidate as usize) <= idx0 {
                            let cand_val = read_back_field(m, &self.records[idx0 - candidate as usize].stim);
                            if cand_val != true_val {
                                found = Some(candidate as usize);
                            }
                        }
                    }
                    if found.is_some() {
                        is_lure = true;
                    }
                    chosen_back = found;
                }

                if let Some(b) = chosen_back {
                    if b <= idx0 {
                        let matching_val = read_back_field(m, &self.records[idx0 - b].stim);
                        if multi > 1 {
                            if let Some(p_idx) = m.position_index() {
                                // Swap colliding position in multi-stim mode
                                for other in 0..multi {
                                    if other != p_idx && stim.positions[other] == matching_val {
                                        stim.positions[other] = stim.positions[p_idx];
                                    }
                                }
                            }
                        }
                        write_current_field(m, &mut stim, matching_val);
                        if is_lure && !self.current_lure_modalities.contains(&m) {
                            self.current_lure_modalities.push(m);
                        }
                    }
                }
            }

            // Multi-stim reversal interference
            if multi > 1 && rng.gen::<f32>() < lure_chance / 3.0 && real_back <= idx0 {
                let use_vis = self.modalities.contains(&Modality::Vis1) && rng.gen_bool(0.5);
                let offset = rng.gen_range(1..multi);
                let prev = &self.records[idx0 - real_back].stim;
                for i in 0..multi {
                    let src_i = (i + offset) % multi;
                    if use_vis {
                        stim.vis_multi[i] = prev.vis_multi[src_i];
                    } else {
                        stim.positions[i] = prev.positions[src_i];
                    }
                }
            }
        }

        // Static defaults for inactive modalities
        let vis_colors = cfg.get_int_list("VISUAL_COLORS");
        let default_col = vis_colors.first().copied().unwrap_or(1);
        if !self.modalities.contains(&Modality::Color) {
            stim.color = default_col;
        }
        if !self.modalities.contains(&Modality::Position1) {
            stim.positions[0] = 0;
        }
        if !self.modalities.contains(&Modality::VisVis)
            && !self.modalities.contains(&Modality::Arithmetic)
            && !self.modalities.contains(&Modality::Image)
        {
            stim.vis = 0;
        }
        if multi > 1 && !self.modalities.contains(&Modality::Vis1) {
            for i in 0..4 {
                stim.vis_multi[i] = if self.multi_mode == "image" { default_col } else { 0 };
            }
        }

        // Jaeggi predetermined sequence
        if self.jaeggi_mode {
            let ti = (self.trial_number - 1) as usize;
            if let Some(&p) = self.bt_sequence[0].get(ti) {
                stim.positions[0] = p;
            }
            if let Some(&a) = self.bt_sequence[1].get(ti) {
                stim.audio = a;
            }
        }

        // Variable N indicator
        if self.variable_nback && self.trial_number > self.back {
            let vi = (self.trial_number - 1 - self.back) as usize;
            stim.variable_n = self.variable_list.get(vi).copied().unwrap_or(self.back);
        } else {
            stim.variable_n = 0;
        }

        // Trigger native low-latency audio
        let sfx_vol = cfg.get_float("SFX_VOLUME");
        if self.modalities.contains(&Modality::Arithmetic) && self.trial_number > self.back {
            if let Some(op_key) = stim.operation.sound_key() {
                if let Some(path) = self.op_sounds.get(op_key) {
                    audio.play_sfx(path.clone(), sfx_vol, StereoPan::Center);
                }
            }
        } else if self.modalities.contains(&Modality::Audio2) {
            let pan1 = StereoPan::from_str(cfg.get_str("CHANNEL_AUDIO1"));
            let pan2 = StereoPan::from_str(cfg.get_str("CHANNEL_AUDIO2"));
            if let Some(p1) = self.sound_paths1.get((stim.audio - 1).max(0) as usize) {
                audio.play_sfx(p1.clone(), sfx_vol, pan1);
            }
            if let Some(p2) = self.sound_paths2.get((stim.audio2 - 1).max(0) as usize) {
                audio.play_sfx(p2.clone(), sfx_vol, pan2);
            }
        } else if self.modalities.contains(&Modality::Audio) {
            if let Some(p1) = self.sound_paths1.get((stim.audio - 1).max(0) as usize) {
                audio.play_sfx(p1.clone(), sfx_vol, StereoPan::Center);
            }
        }

        self.current_stim = stim;
        self.stimulus_visible = self.visual_delay_sec <= 0.001;
    }

    /// Compute exact Brain Workshop / Jaeggi session score and advance/fallback progression.
    /// Includes the 0-match / 0-error rule: scores 100% (perfect discipline), holds N-Back level
    /// unchanged (no advance and no fallback strike), while keeping 0-match channels as N/A (`-1`).
    pub fn evaluate(&self, cfg: &AppConfig, cur_progress: u32) -> SessionOutcome {
        let mut rights: BTreeMap<Modality, i32> = BTreeMap::new();
        let mut wrongs: BTreeMap<Modality, i32> = BTreeMap::new();
        let mut cat_percents: BTreeMap<Modality, i32> = BTreeMap::new();
        for &m in &Modality::ALL_SCORED {
            rights.insert(m, 0);
            wrongs.insert(m, 0);
            cat_percents.insert(m, -1);
        }

        let mut total_tp = 0i32;
        let mut total_fp = 0i32;
        let mut total_fn = 0i32;
        let mut lure_exposed = 0u32;
        let mut lure_fooled = 0u32;
        let mut all_rts: Vec<u32> = Vec::new();

        for &m in &self.modalities {
            for x in (self.back as usize)..self.records.len() {
                let back = self.effective_back_for_trial(x);
                if x < back {
                    continue;
                }
                let cur = &self.records[x];
                let prev = &self.records[x - back];

                if let Some(&rt) = cur.input_rts_ms.get(&m) {
                    if rt > 0 {
                        all_rts.push(rt);
                    }
                }

                if m == Modality::Arithmetic {
                    let expected = compute_arithmetic(prev.stim.number, cur.stim.number, cur.stim.operation);
                    let ok = match (expected, cur.arithmetic_input) {
                        (Some(exp), Some(ans)) => (exp - ans).abs() < 1e-6,
                        _ => false,
                    };
                    if ok {
                        *rights.get_mut(&m).unwrap() += 1;
                        total_tp += 1;
                    } else {
                        *wrongs.get_mut(&m).unwrap() += 1;
                        total_fn += 1;
                    }
                } else {
                    let is_match = modality_matches(m, &cur.stim, &prev.stim);
                    let pressed = cur.inputs.get(&m).copied().unwrap_or(false);
                    if is_match && pressed {
                        *rights.get_mut(&m).unwrap() += 1;
                        total_tp += 1;
                    } else if is_match && !pressed {
                        *wrongs.get_mut(&m).unwrap() += 1;
                        total_fn += 1;
                    } else if !is_match && pressed {
                        *wrongs.get_mut(&m).unwrap() += 1;
                        total_fp += 1;
                    } else if self.jaeggi_scoring {
                        *rights.get_mut(&m).unwrap() += 1;
                    }

                    if !is_match && cur.lure_modalities.contains(&m) {
                        lure_exposed += 1;
                        if pressed {
                            lure_fooled += 1;
                        }
                    }
                }
            }
        }

        let median_rt_ms = if all_rts.is_empty() {
            None
        } else {
            all_rts.sort_unstable();
            Some(all_rts[all_rts.len() / 2])
        };

        let calc_pct = |r: i32, w: i32| -> Option<i32> {
            if r + w > 0 {
                Some(((r as f64) * 100.0 / ((r + w) as f64)) as i32)
            } else {
                None
            }
        };

        let mut total_r = 0;
        let mut total_w = 0;
        for &m in &self.modalities {
            let r = rights[&m];
            let w = wrongs[&m];
            total_r += r;
            total_w += w;
            cat_percents.insert(m, calc_pct(r, w).unwrap_or(-1));
        }

        let no_matches = !self.jaeggi_scoring && total_r == 0 && total_w == 0;
        let percent = if no_matches {
            100
        } else if self.jaeggi_scoring {
            self.modalities
                .iter()
                .filter_map(|m| {
                    let v = cat_percents[m];
                    if v >= 0 { Some(v) } else { None }
                })
                .min()
                .unwrap_or(0)
        } else {
            calc_pct(total_r, total_w).unwrap_or(0)
        };

        // Detail breakdown string (e.g. "Correct-Errors: A:5-1  L:4-0  Score: 90%")
        let detail = if no_matches {
            "0 matches, 0 errors  ·  Score: 100% (N-Back held; no fallback penalty)".to_string()
        } else {
            let mut parts = vec!["Correct-Errors:".to_string()];
            for &m in &self.modalities {
                let tag = if let Some(kname) = m.key_name() {
                    key_code_label(cfg.get_int(kname))
                } else {
                    "Arithmetic".into()
                };
                parts.push(format!("{}:{}-{}", tag, rights[&m], wrongs[&m]));
            }
            if self.jaeggi_scoring {
                parts.push(format!("Lowest score: {}%", percent));
            } else {
                parts.push(format!("Score: {}%", percent));
            }
            parts.join("   ")
        };

        let adv_th = cfg.threshold_advance();
        let flb_th = cfg.threshold_fallback();
        let flb_sessions = cfg.get_int("THRESHOLD_FALLBACK_SESSIONS").max(1) as u32;

        let mut new_back = self.back;
        let mut new_progress = cur_progress;
        let mut advance = false;
        let mut fallback = false;
        let mut play_applause = false;
        let mut headline = format!("Session #{} Complete", self.session_number);
        let mut tone = BannerTone::Neutral;

        let per_mod_adv = !self.jaeggi_scoring && cfg.get_bool("ADVANCE_PER_MODALITY");
        let meets_advance = if per_mod_adv {
            let active_pcts: Vec<i32> = self
                .modalities
                .iter()
                .filter_map(|m| {
                    let v = cat_percents[m];
                    if v >= 0 { Some(v) } else { None }
                })
                .collect();
            !active_pcts.is_empty() && active_pcts.iter().all(|&v| v >= adv_th)
        } else {
            percent >= adv_th
        };

        if no_matches {
            headline = if self.manual {
                "Manual Session Complete — 100% (No matches)".to_string()
            } else if cfg.get_bool("USE_SESSION_FEEDBACK") {
                "Perfect discipline! 100% (No matches — N-Back held)".to_string()
            } else {
                format!(
                    "Session #{} Complete — 100% (No matches — N-Back held)",
                    self.session_number
                )
            };
        } else if self.manual {
            headline = "Manual Session Complete".to_string();
        } else {
            if meets_advance {
                new_back += 1;
                new_progress = 0;
                advance = true;
                play_applause = cfg.get_bool("USE_SESSION_FEEDBACK") && cfg.get_bool("USE_APPLAUSE");
                tone = BannerTone::Advance;
            } else if self.back > 1 && percent < flb_th {
                if self.jaeggi_mode || cur_progress + 1 >= flb_sessions {
                    new_back = self.back.saturating_sub(1).max(1);
                    new_progress = 0;
                    fallback = true;
                    tone = BannerTone::Fallback;
                } else {
                    new_progress = cur_progress + 1;
                }
            }

            if cfg.get_bool("USE_SESSION_FEEDBACK") {
                let mut h = String::new();
                if percent == 100 {
                    h.push_str("Perfect score! ");
                } else if meets_advance {
                    h.push_str("Awesome score! ");
                } else if percent >= (adv_th + flb_th) / 2 {
                    h.push_str("Great score! ");
                } else if percent >= flb_th {
                    h.push_str("Not bad! ");
                } else {
                    h.push_str("Keep trying. You're getting there! ");
                }
                if advance {
                    h.push_str("N-Back increased");
                } else if fallback {
                    h.push_str("N-Back decreased");
                }
                headline = h.trim().to_string();
            } else if advance {
                headline = "N-Back increased".into();
            } else if fallback {
                headline = "N-Back decreased".into();
            }
        }

        let allow_music = !no_matches
            && cfg.get_bool("USE_SESSION_FEEDBACK")
            && cfg.get_bool("USE_MUSIC")
            && (!self.manual || cfg.get_bool("USE_MUSIC_MANUAL"));
        let music_tier = if allow_music {
            if percent >= adv_th {
                Some("advance")
            } else if percent >= (adv_th + flb_th) / 2 {
                Some("great")
            } else if percent >= flb_th {
                Some("good")
            } else {
                None
            }
        } else {
            None
        };

        SessionOutcome {
            percent,
            no_matches,
            category_percents: cat_percents,
            total_tp,
            total_fp,
            total_fn,
            lure_exposed,
            lure_fooled,
            median_rt_ms,
            headline,
            detail,
            tone,
            new_back,
            new_progress,
            play_applause,
            music_tier,
        }
    }
}

pub struct SaccadicSession {
    pub delay_sec: f32,
    pub remaining: u32,
    pub on_right: bool,
    pub elapsed: f32,
    pub last_instant: Instant,
}

impl SaccadicSession {
    pub fn start(cfg: &AppConfig) -> Self {
        Self {
            delay_sec: cfg.get_float("SACCADIC_DELAY").max(0.05),
            remaining: cfg.get_int("SACCADIC_REPETITIONS").max(1) as u32,
            on_right: false,
            elapsed: 0.0,
            last_instant: Instant::now(),
        }
    }

    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_instant).as_secs_f32().min(0.1);
        self.last_instant = now;
        self.elapsed += dt;
        if self.elapsed >= self.delay_sec {
            self.elapsed -= self.delay_sec;
            self.on_right = !self.on_right;
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                return true;
            }
        }
        false
    }
}

fn sample_sound_set(
    set_name: Option<String>,
    res: &ResourcePaths,
    rng: &mut rand::rngs::ThreadRng,
) -> (Vec<String>, Vec<PathBuf>) {
    let Some(name) = set_name else {
        return (
            vec!["c", "h", "k", "l", "q", "r", "s", "t"]
                .into_iter()
                .map(String::from)
                .collect(),
            Vec::new(),
        );
    };
    let Some(map) = res.sounds.get(&name) else {
        return (Vec::new(), Vec::new());
    };
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.shuffle(rng);
    while keys.len() < 8 && !map.is_empty() {
        let extra = keys[keys.len() % map.len()].clone();
        keys.push(extra);
    }
    keys.truncate(8);
    let paths: Vec<PathBuf> = keys.iter().filter_map(|k| map.get(k).cloned()).collect();
    (keys, paths)
}

fn compute_bt_sequence(back: usize, total: usize, rng: &mut rand::rngs::ThreadRng) -> [Vec<i32>; 2] {
    let mut pos = vec![0i32; total];
    let mut aud = vec![0i32; total];
    for x in 0..back.min(total) {
        pos[x] = rng.gen_range(1..=8);
        aud[x] = rng.gen_range(1..=8);
    }
    loop {
        let mut p_matches = 0;
        for x in back..total {
            pos[x] = rng.gen_range(1..=8);
            if pos[x] == pos[x - back] {
                p_matches += 1;
            }
        }
        if p_matches != 6 {
            continue;
        }
        loop {
            let mut a_matches = 0;
            for x in back..total {
                aud[x] = rng.gen_range(1..=8);
                if aud[x] == aud[x - back] {
                    a_matches += 1;
                }
            }
            if a_matches == 6 {
                break;
            }
        }
        let mut both = 0;
        for x in back..total {
            if pos[x] == pos[x - back] && aud[x] == aud[x - back] {
                both += 1;
            }
        }
        if both == 2 {
            break;
        }
    }
    [pos, aud]
}

fn read_back_field(m: Modality, stim: &StimulusSnapshot) -> i32 {
    match m {
        Modality::Position1 => stim.positions[0],
        Modality::Position2 => stim.positions[1],
        Modality::Position3 => stim.positions[2],
        Modality::Position4 => stim.positions[3],
        Modality::Vis1 => stim.vis_multi[0],
        Modality::Vis2 => stim.vis_multi[1],
        Modality::Vis3 => stim.vis_multi[2],
        Modality::Vis4 => stim.vis_multi[3],
        Modality::Color => stim.color,
        Modality::Image | Modality::VisVis | Modality::AudioVis => stim.vis,
        Modality::Audio | Modality::VisAudio => stim.audio,
        Modality::Audio2 => stim.audio2,
        Modality::Arithmetic => stim.number,
    }
}

fn write_current_field(m: Modality, stim: &mut StimulusSnapshot, val: i32) {
    match m {
        Modality::Position1 => stim.positions[0] = val,
        Modality::Position2 => stim.positions[1] = val,
        Modality::Position3 => stim.positions[2] = val,
        Modality::Position4 => stim.positions[3] = val,
        Modality::Vis1 => stim.vis_multi[0] = val,
        Modality::Vis2 => stim.vis_multi[1] = val,
        Modality::Vis3 => stim.vis_multi[2] = val,
        Modality::Vis4 => stim.vis_multi[3] = val,
        Modality::Color => stim.color = val,
        Modality::Image | Modality::VisVis | Modality::VisAudio => stim.vis = val,
        Modality::Audio | Modality::AudioVis => stim.audio = val,
        Modality::Audio2 => stim.audio2 = val,
        Modality::Arithmetic => stim.number = val,
    }
}

pub fn modality_matches(m: Modality, cur: &StimulusSnapshot, prev: &StimulusSnapshot) -> bool {
    match m {
        Modality::Position1 => cur.positions[0] == prev.positions[0],
        Modality::Position2 => cur.positions[1] == prev.positions[1],
        Modality::Position3 => cur.positions[2] == prev.positions[2],
        Modality::Position4 => cur.positions[3] == prev.positions[3],
        Modality::Vis1 => cur.vis_multi[0] == prev.vis_multi[0],
        Modality::Vis2 => cur.vis_multi[1] == prev.vis_multi[1],
        Modality::Vis3 => cur.vis_multi[2] == prev.vis_multi[2],
        Modality::Vis4 => cur.vis_multi[3] == prev.vis_multi[3],
        Modality::Color => cur.color == prev.color,
        Modality::Image => cur.vis == prev.vis,
        Modality::Audio => cur.audio == prev.audio,
        Modality::Audio2 => cur.audio2 == prev.audio2,
        Modality::VisVis => cur.vis == prev.vis,
        Modality::VisAudio => cur.vis == prev.audio,
        Modality::AudioVis => cur.audio == prev.vis,
        Modality::Arithmetic => false,
    }
}

fn compute_arithmetic(prev: i32, cur: i32, op: ArithmeticOp) -> Option<f64> {
    match op {
        ArithmeticOp::Add => Some((prev + cur) as f64),
        ArithmeticOp::Subtract => Some((prev - cur) as f64),
        ArithmeticOp::Multiply => Some((prev * cur) as f64),
        ArithmeticOp::Divide => {
            if cur == 0 {
                None
            } else {
                Some((prev as f64) / (cur as f64))
            }
        }
        ArithmeticOp::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config_values;

    #[test]
    fn jaeggi_bt_sequence_has_exact_4_4_2_matches() {
        let mut rng = rand::thread_rng();
        let [pos, aud] = compute_bt_sequence(2, 24, &mut rng);
        let mut pm = 0;
        let mut am = 0;
        let mut both = 0;
        for i in 2..24 {
            let p = pos[i] == pos[i - 2];
            let a = aud[i] == aud[i - 2];
            if p { pm += 1; }
            if a { am += 1; }
            if p && a { both += 1; }
        }
        assert_eq!(pm, 6);
        assert_eq!(am, 6);
        assert_eq!(both, 2);
    }

    #[test]
    fn standard_and_jaeggi_scoring_exact() {
        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.125,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 6, false, 1, &cfg, &reg, &res, &audio);
        // Synthetic 6 trials: pos = [1, 2, 1(M), 3, 1(M), 4], aud = [5, 6, 7, 6(M), 8, 6(M)]
        let seq = [(1, 5), (2, 6), (1, 7), (3, 6), (1, 8), (4, 6)];
        for (i, &(p, a)) in seq.iter().enumerate() {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            let mut inp = HashMap::new();
            // Answer perfectly on all matches!
            inp.insert(Modality::Position1, i == 2 || i == 4);
            inp.insert(Modality::Audio, i == 3 || i == 5);
            sess.records.push(TrialRecord {
                stim: st,
                inputs: inp,
                input_rts_ms: HashMap::new(),
                lure_modalities: Vec::new(),
                arithmetic_input: None,
            });
        }
        let out = sess.evaluate(&cfg, 0);
        assert_eq!(out.percent, 100);
        assert!(!out.no_matches);
        assert_eq!(out.new_back, 3);
        assert_eq!(out.tone, BannerTone::Advance);
    }

    #[test]
    fn regression_zero_match_zero_error_never_penalizes_fallback() {
        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.0,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 6, false, 1, &cfg, &reg, &res, &audio);
        // Strictly distinct sequence -> 0 pos matches, 0 audio matches, 0 false alarms
        let seq = [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)];
        for &(p, a) in &seq {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            let mut inp = HashMap::new();
            inp.insert(Modality::Position1, false);
            inp.insert(Modality::Audio, false);
            sess.records.push(TrialRecord {
                stim: st,
                inputs: inp,
                input_rts_ms: HashMap::new(),
                lure_modalities: Vec::new(),
                arithmetic_input: None,
            });
        }
        // Even if player already had 2 fallback strikes (1 away from dropping N!), 0-match/0-error
        // MUST score 100%, hold N-Back unchanged (no advance, no fallback), and keep 0-match channels N/A!
        let out = sess.evaluate(&cfg, 2);
        assert!(out.no_matches, "0 match / 0 error must be marked no_matches");
        assert_eq!(out.percent, 100, "0 match / 0 error must score 100%");
        assert_eq!(out.new_back, 2, "Must hold N-back level (no advance, no fallback)");
        assert_eq!(out.new_progress, 2, "Must NOT increment fallback strikes");
        assert_eq!(out.tone, BannerTone::Neutral);
        assert_eq!(
            out.category_percents[&Modality::Position1], -1,
            "0-match visual channel stays N/A (-1) for Visual/Audio chart accuracy"
        );
        assert_eq!(
            out.category_percents[&Modality::Audio], -1,
            "0-match audio channel stays N/A (-1) for Visual/Audio chart accuracy"
        );
    }

    #[test]
    fn regression_zero_match_with_false_alarm_still_scores_zero() {
        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.0,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 6, false, 1, &cfg, &reg, &res, &audio);
        let seq = [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)];
        for (i, &(p, a)) in seq.iter().enumerate() {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            let mut inp = HashMap::new();
            // False alarm on trial 3!
            inp.insert(Modality::Position1, i == 3);
            inp.insert(Modality::Audio, false);
            sess.records.push(TrialRecord {
                stim: st,
                inputs: inp,
                input_rts_ms: HashMap::new(),
                lure_modalities: if i == 3 { vec![Modality::Position1] } else { Vec::new() },
                arithmetic_input: None,
            });
        }
        let out = sess.evaluate(&cfg, 0);
        assert!(!out.no_matches);
        assert_eq!(out.percent, 0);
        assert_eq!(out.total_fp, 1);
        assert_eq!(out.lure_exposed, 1);
        assert_eq!(out.lure_fooled, 1);
        assert_eq!(out.new_progress, 1, "Genuine false alarm should count as fallback strike");
    }

    #[test]
    fn regression_natural_generation_never_forces_last_trial_match() {
        let reg = ModeRegistry::build();
        let mut raw = default_config_values("default");
        raw.insert(
            "CHANCE_OF_GUARANTEED_MATCH".into(),
            crate::config::ConfigValue::Float(0.0),
        );
        let cfg = AppConfig {
            raw,
            chance_of_interference: 0.0,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        // Across 30 synthetic 4-trial sessions with 0% guaranteed match, natural random generation
        // must be allowed to produce non-matching final trials (not rigged to 100% match).
        let mut non_match_final = 0usize;
        for _ in 0..30 {
            let mut sess = GameSession::start(2, 2, 30, 4, false, 1, &cfg, &reg, &res, &audio);
            sess.in_lead_in = false;
            for (p, a) in [(1, 1), (2, 2), (3, 3)] {
                let mut st = StimulusSnapshot::default();
                st.positions[0] = p;
                st.audio = a;
                sess.records.push(TrialRecord {
                    stim: st,
                    inputs: HashMap::new(),
                    input_rts_ms: HashMap::new(),
                    lure_modalities: Vec::new(),
                    arithmetic_input: None,
                });
                sess.trial_number += 1;
            }
            sess.start_next_trial(&cfg, &audio);
            let prev = &sess.records[1].stim;
            let matched = modality_matches(Modality::Position1, &sess.current_stim, prev)
                || modality_matches(Modality::Audio, &sess.current_stim, prev);
            if !matched {
                non_match_final += 1;
            }
        }
        assert!(
            non_match_final > 0,
            "Natural generation should not artificially force a match on the final trial"
        );
    }

    #[test]
    fn regression_peripheral_feedback_and_focus_lead_in_progress() {
        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.0,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 10, false, 1, &cfg, &reg, &res, &audio);

        // Focus lead-in extends to at least 1.6s and counts down 3 -> 2 -> 1
        assert!(sess.lead_in_sec >= 1.6);
        assert_eq!(sess.lead_in_countdown(), 3);
        sess.phase_elapsed = sess.lead_in_sec * 0.5;
        assert_eq!(sess.lead_in_countdown(), 2);
        sess.phase_elapsed = sess.lead_in_sec * 0.85;
        assert_eq!(sess.lead_in_countdown(), 1);
        assert_eq!(sess.peripheral_feedback(), PeripheralFeedback::None);

        // Build 2 prior trials and a 3rd trial where Position matches trial 1 (p=1), Audio does NOT match (a=5)
        sess.in_lead_in = false;
        for (p, a) in [(1, 1), (2, 2)] {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            sess.records.push(TrialRecord {
                stim: st,
                inputs: HashMap::new(),
                input_rts_ms: HashMap::new(),
                lure_modalities: Vec::new(),
                arithmetic_input: None,
            });
        }
        sess.trial_number = 3;
        sess.current_stim = StimulusSnapshot::default();
        sess.current_stim.positions[0] = 1; // match
        sess.current_stim.audio = 5;        // non-match
        sess.inputs.insert(Modality::Position1, false);
        sess.inputs.insert(Modality::Audio, false);
        sess.show_missed = false;
        assert_eq!(sess.peripheral_feedback(), PeripheralFeedback::None);

        // Miss window triggers Miss when unpressed
        sess.show_missed = true;
        assert_eq!(sess.peripheral_feedback(), PeripheralFeedback::Miss);

        // Correct press triggers Hit
        sess.inputs.insert(Modality::Position1, true);
        assert_eq!(sess.peripheral_feedback(), PeripheralFeedback::Hit);

        // Adding a false alarm escalates to FalseAlarm
        sess.inputs.insert(Modality::Audio, true);
        assert_eq!(sess.peripheral_feedback(), PeripheralFeedback::FalseAlarm);
    }

    #[test]
    fn per_modality_advance_requires_every_active_stream() {
        let mut cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.125,
        };
        let reg = ModeRegistry::build();
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 10, false, 1, &cfg, &reg, &res, &audio);

        // 2 warmup + 5 scored trials:
        // Position: 5/5 hits (100%). Audio: 3/5 hits + 2 misses (60%).
        // Pooled: 8/10 = 80% (>= 80%).
        let mut recs = Vec::new();
        for (p, a, press_p, press_a) in [
            (1, 1, false, false), // warmup 0
            (2, 2, false, false), // warmup 1
            (1, 1, true, true),   // match both -> hit both
            (2, 2, true, true),   // match both -> hit both
            (1, 1, true, true),   // match both -> hit both
            (2, 2, true, false),  // match both -> miss audio
            (1, 1, true, false),  // match both -> miss audio
        ] {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            let mut inputs = HashMap::new();
            inputs.insert(Modality::Position1, press_p);
            inputs.insert(Modality::Audio, press_a);
            recs.push(TrialRecord {
                stim: st,
                inputs,
                input_rts_ms: HashMap::new(),
                lure_modalities: Vec::new(),
                arithmetic_input: None,
            });
        }
        sess.records = recs;

        // Default pooled rule: 80% advances 2 -> 3
        cfg.raw.insert("ADVANCE_PER_MODALITY".into(), crate::config::ConfigValue::Bool(false));
        let out_pooled = sess.evaluate(&cfg, 0);
        assert_eq!(out_pooled.percent, 80);
        assert_eq!(out_pooled.new_back, 3);

        // Per-modality rule: Audio is 60% < 80%, so N-Back must hold at 2
        cfg.raw.insert("ADVANCE_PER_MODALITY".into(), crate::config::ConfigValue::Bool(true));
        let out_strict = sess.evaluate(&cfg, 0);
        assert_eq!(out_strict.percent, 80);
        assert_eq!(out_strict.new_back, 2);
    }

    #[test]
    fn audio_sync_delays_visual_stimulus_window() {
        let mut cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.125,
        };
        cfg.raw.insert("AUDIO_SYNC_MS".into(), crate::config::ConfigValue::Int(180));
        let reg = ModeRegistry::build();
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 10, false, 1, &cfg, &reg, &res, &audio);
        assert!((sess.visual_delay_sec - 0.18).abs() < 1e-4);

        sess.in_lead_in = false;
        sess.start_next_trial(&cfg, &audio);
        assert!(!sess.stimulus_visible, "visual must stay hidden during audio sync delay");

        sess.phase_elapsed = 0.20;
        sess.last_tick_instant = Instant::now();
        sess.tick(&cfg, &audio);
        assert!(sess.stimulus_visible, "visual must appear once delay has elapsed");

        sess.phase_elapsed = sess.visual_delay_sec + sess.stim_vis_sec + 0.02;
        sess.last_tick_instant = Instant::now();
        sess.tick(&cfg, &audio);
        assert!(!sess.stimulus_visible, "visual must hide after delay + stim_vis_sec");
    }
}
