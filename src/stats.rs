use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{Duration, Local, NaiveDate, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::engine::{modality_matches, GameSession, SessionOutcome};
use crate::modes::{Modality, ModeRegistry};

#[derive(Debug, Clone)]
pub struct StatsEntry {
    pub timestamp: NaiveDateTime,
    pub short_name: String,
    pub percent: i32, // 0..=100 (or legacy -1 for older neutral 0-match rows)
    pub no_matches: bool,
    pub mode: u32,
    pub back: u32,
    pub ticks: i32,
    pub trials: u32,
    pub manual: bool,
    pub session_number: i32,
    pub duration_sec: u64,
    // Modality category accuracy percentages (0..=100)
    pub pos1_pct: Option<i32>,
    pub audio_pct: Option<i32>,
    pub color_pct: Option<i32>,
    pub image_pct: Option<i32>,
    pub audio2_pct: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct DailyPoint {
    pub date: NaiveDate,
    pub avg_back: f32,
    pub max_back: u32,
    pub avg_percent: f32,
    pub sessions: u32,
    pub avg_visual_pct: Option<f32>,
    pub avg_audio_pct: Option<f32>,
    pub avg_color_pct: Option<f32>,
    pub avg_image_pct: Option<f32>,
    pub avg_audio2_pct: Option<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct JsonlInsights {
    pub sessions_logged: usize,
    pub total_tp: i64,
    pub total_fp: i64,
    pub total_fn: i64,
    pub lure_exposed: u64,
    pub lure_fooled: u64,
    pub median_rt_ms: Option<u32>,
}

fn default_schema_ver() -> u32 {
    2
}
fn default_mode_id() -> u32 {
    2
}
fn default_back() -> u32 {
    2
}
fn default_ticks() -> i32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrialJsonRecord {
    pub t: u32,
    pub pos: i32,
    pub aud: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aud_label: String,
    #[serde(default)]
    pub col: i32,
    #[serde(default)]
    pub vis: i32,
    #[serde(default)]
    pub matches: Vec<String>,
    #[serde(default)]
    pub pressed: Vec<String>,
    #[serde(default)]
    pub lures: Vec<String>,
    #[serde(default)]
    pub rt_ms: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionJsonRecord {
    #[serde(default = "default_schema_ver")]
    pub version: u32,
    pub timestamp: String,
    #[serde(default)]
    pub user: String,
    #[serde(default = "default_mode_id")]
    pub mode_id: u32,
    #[serde(default)]
    pub mode_short: String,
    #[serde(default = "default_back")]
    pub back: u32,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub session_number: i32,
    #[serde(default)]
    pub jaeggi_scoring: bool,
    #[serde(default = "default_ticks")]
    pub ticks: i32,
    #[serde(default)]
    pub trials_total: u32,
    #[serde(default)]
    pub duration_sec: u64,
    #[serde(default)]
    pub lure_chance: f32,
    #[serde(default)]
    pub percent: i32,
    #[serde(default)]
    pub no_matches: bool,
    #[serde(default)]
    pub tp: i32,
    #[serde(default)]
    pub fp: i32,
    #[serde(default, rename = "fn")]
    pub fn_count: i32,
    #[serde(default)]
    pub lure_exposed: u32,
    #[serde(default)]
    pub lure_fooled: u32,
    #[serde(default)]
    pub median_rt_ms: Option<u32>,
    #[serde(default)]
    pub category_pct: BTreeMap<String, i32>,
    #[serde(default)]
    pub trials: Vec<TrialJsonRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl SessionJsonRecord {
    pub fn parsed_timestamp(&self) -> Option<NaiveDateTime> {
        parse_flexible_ts(&self.timestamp)
    }

    pub fn effective_duration_sec(&self) -> u64 {
        if self.duration_sec > 0 {
            self.duration_sec
        } else {
            ((self.ticks.max(4) as f64) * 0.1 * (self.trials_total as f64))
                .round()
                .max(0.0) as u64
        }
    }

    pub fn to_stats_entry(&self) -> Option<StatsEntry> {
        let ts = self.parsed_timestamp()?;
        let get_cat = |k: &str| self.category_pct.get(k).copied().filter(|&v| v >= 0);
        Some(StatsEntry {
            timestamp: ts,
            short_name: if self.mode_short.is_empty() {
                format!("M{}B{}", self.mode_id, self.back)
            } else {
                self.mode_short.clone()
            },
            percent: self.percent,
            no_matches: self.no_matches || self.percent < 0,
            mode: self.mode_id,
            back: self.back.max(1),
            ticks: self.ticks.max(4),
            trials: self.trials_total,
            manual: self.manual,
            session_number: if self.manual { 0 } else { self.session_number },
            duration_sec: self.effective_duration_sec(),
            pos1_pct: get_cat("position1"),
            audio_pct: get_cat("audio"),
            color_pct: get_cat("color"),
            image_pct: get_cat("image"),
            audio2_pct: get_cat("audio2"),
        })
    }

    /// Resolve effective ground-truth `matches` for trial index `idx` (handles both v2 stored `matches`
    /// and v1 legacy JSONL lines by comparing against `trials[idx - back]`).
    pub fn trial_matches_at(&self, idx: usize) -> Vec<String> {
        let Some(tr) = self.trials.get(idx) else {
            return Vec::new();
        };
        if !tr.matches.is_empty() || self.version >= 2 {
            return tr.matches.clone();
        }
        let back = self.back.max(1) as usize;
        if idx < back {
            return Vec::new();
        }
        let prev = &self.trials[idx - back];
        let mut out = Vec::new();
        if tr.pos > 0 && tr.pos == prev.pos {
            out.push("position1".into());
        }
        if tr.aud > 0 && tr.aud == prev.aud {
            out.push("audio".into());
        }
        if tr.col > 0 && tr.col == prev.col {
            out.push("color".into());
        }
        if tr.vis > 0 && tr.vis == prev.vis {
            out.push("image".into());
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
pub struct RtBucket {
    pub label: &'static str,
    pub count: u32,
}

#[derive(Debug, Clone, Default)]
pub struct RtDistribution {
    pub total_samples: usize,
    pub buckets: Vec<RtBucket>,
    pub p10_ms: Option<u32>,
    pub p50_ms: Option<u32>,
    pub p90_ms: Option<u32>,
    pub visual_avg_ms: Option<u32>,
    pub audio_avg_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CellErrorStat {
    pub pos: i32, // 1..=8
    pub exposures: u32,
    pub hits: u32,
    pub fp: u32,
    pub fn_miss: u32,
}

impl CellErrorStat {
    pub fn errors(&self) -> u32 {
        self.fp + self.fn_miss
    }

    pub fn error_rate(&self) -> f32 {
        if self.exposures == 0 {
            0.0
        } else {
            self.errors() as f32 / self.exposures as f32
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ErrorHotspots {
    pub sessions_analyzed: usize,
    pub trials_analyzed: usize,
    /// Indexed by `pos` (1..=8); index 0 unused.
    pub cells: [CellErrorStat; 9],
    pub pos_fp: u32,
    pub pos_fn: u32,
    pub aud_fp: u32,
    pub aud_fn: u32,
    pub lure_exposed: u32,
    pub lure_fooled: u32,
    pub worst_cell: Option<(i32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct StatsStore {
    pub full_history: Vec<StatsEntry>,
    pub today_history: Vec<StatsEntry>,
    pub sessions_today: u32,
    pub time_today: u64,
    pub sessions_24h: u32,
    pub time_24h: u64,
    pub jsonl_insights: JsonlInsights,
    /// Complete unified JSONL records (newest at end) powering Deep Diagnostics & Trial Replay.
    pub records: Vec<SessionJsonRecord>,
    /// Count of legacy rows auto-imported from `stats.txt` during startup migration.
    pub migrated_from_legacy: usize,
    /// Daily rollover hour used to bucket sessions into training days.
    pub rollover_hour: u32,
}

/// Training day bucket for a timestamp, honoring `ROLLOVER_HOUR`:
/// sessions before the rollover hour belong to the previous calendar day.
fn training_day(ts: NaiveDateTime, rollover_hour: u32) -> NaiveDate {
    let rollover = rollover_hour.min(23);
    if ts.hour() < rollover {
        ts.date() - Duration::days(1)
    } else {
        ts.date()
    }
}

fn parse_flexible_ts(raw: &str) -> Option<NaiveDateTime> {
    let s = raw.trim();
    if s.len() < 19 {
        return None;
    }
    let prefix = &s[..19];
    NaiveDateTime::parse_from_str(prefix, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(prefix, "%Y-%m-%d %H:%M:%S"))
        .ok()
}

fn dedup_key(ts: NaiveDateTime, mode_id: u32, back: u32) -> (String, u32, u32) {
    (ts.format("%Y-%m-%dT%H:%M:%S").to_string(), mode_id, back.max(1))
}

fn parse_opt_pct(cols: &[&str], idx: usize) -> Option<i32> {
    let raw = cols.get(idx)?.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(v) = raw.parse::<i32>() {
        if (0..=100).contains(&v) {
            return Some(v);
        }
    }
    None
}

pub fn jsonl_path_for_user(data_dir: &Path, user: &str) -> PathBuf {
    if user.eq_ignore_ascii_case("default") {
        data_dir.join("sessions.jsonl")
    } else {
        data_dir.join(format!("{}-sessions.jsonl", user))
    }
}

/// Read legacy 27-column `stats.txt` rows as `SessionJsonRecord` for lossless one-time migration.
fn read_legacy_stats_records(stats_path: &Path, user: &str) -> Vec<SessionJsonRecord> {
    let Ok(content) = fs::read_to_string(stats_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim_start_matches('\u{FEFF}').trim();
        if line.is_empty() || !line.as_bytes()[0].is_ascii_digit() || line.len() < 19 {
            continue;
        }
        let Some(ts) = parse_flexible_ts(&line[..19]) else {
            continue;
        };
        let sep = if line.contains('\t') { '\t' } else { ',' };
        let cols: Vec<&str> = line.split(sep).collect();
        if cols.len() < 9 {
            continue;
        }
        let percent = cols[2].trim().parse::<i32>().unwrap_or(0);
        let mode_id = cols[3].trim().parse::<u32>().unwrap_or(2);
        let back = cols[4].trim().parse::<u32>().unwrap_or(2).max(1);
        let ticks = cols[5].trim().parse::<i32>().unwrap_or(30).max(4);
        let trials_total = cols[6].trim().parse::<u32>().unwrap_or(20);
        let manual = cols[7].trim().parse::<i32>().unwrap_or(0) != 0;
        let session_number = if manual {
            0
        } else {
            cols[8].trim().parse::<i32>().unwrap_or(0)
        };
        let raw_dur = cols
            .get(25)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|f| f.round().max(0.0) as u64)
            .unwrap_or(0);
        let duration_sec = if raw_dur > 0 {
            raw_dur
        } else {
            ((ticks as f64) * 0.1 * (trials_total as f64)).round().max(0.0) as u64
        };

        let mut category_pct = BTreeMap::new();
        if let Some(v) = parse_opt_pct(&cols, 9) {
            category_pct.insert("position1".into(), v);
        }
        if let Some(v) = parse_opt_pct(&cols, 10) {
            category_pct.insert("audio".into(), v);
        }
        if let Some(v) = parse_opt_pct(&cols, 11) {
            category_pct.insert("color".into(), v);
        }
        if let Some(v) = parse_opt_pct(&cols, 15) {
            category_pct.insert("image".into(), v);
        }
        if let Some(v) = parse_opt_pct(&cols, 17) {
            category_pct.insert("audio2".into(), v);
        }

        out.push(SessionJsonRecord {
            version: 2,
            timestamp: ts.format("%Y-%m-%dT%H:%M:%S").to_string(),
            user: user.to_string(),
            mode_id,
            mode_short: cols[1].trim().to_string(),
            back,
            manual,
            session_number,
            jaeggi_scoring: false,
            ticks,
            trials_total,
            duration_sec,
            lure_chance: 0.0,
            percent,
            no_matches: percent < 0,
            tp: 0,
            fp: 0,
            fn_count: 0,
            lure_exposed: 0,
            lure_fooled: 0,
            median_rt_ms: None,
            category_pct,
            trials: Vec::new(),
            source: Some("legacy_stats_import".into()),
        });
    }
    out
}

fn append_jsonl_records(jsonl_path: &Path, recs: &[SessionJsonRecord]) -> Result<(), String> {
    if recs.is_empty() {
        return Ok(());
    }
    if let Some(parent) = jsonl_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(jsonl_path)
        .map_err(|e| e.to_string())?;
    for rec in recs {
        let line = serde_json::to_string(rec).map_err(|e| e.to_string())?;
        writeln!(f, "{}", line).map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl StatsStore {
    /// Unified single-source-of-truth loader:
    /// 1. Reads `sessions.jsonl`
    /// 2. Automatically & idempotently imports any missing rows from legacy `stats.txt` (read-only!)
    /// 3. Rebuilds all in-memory views (`full_history`, `today_history`, `jsonl_insights`, `records`)
    pub fn load_unified(
        jsonl_path: &Path,
        legacy_stats_path: &Path,
        user: &str,
        rollover_hour: u32,
    ) -> Self {
        let mut records: Vec<SessionJsonRecord> = Vec::new();
        let mut seen: HashSet<(String, u32, u32)> = HashSet::new();

        if let Ok(raw) = fs::read_to_string(jsonl_path) {
            for raw_line in raw.lines() {
                let line = raw_line.trim_start_matches('\u{FEFF}').trim();
                if line.is_empty() || !line.starts_with('{') {
                    continue;
                }
                if let Ok(rec) = serde_json::from_str::<SessionJsonRecord>(line) {
                    if let Some(ts) = rec.parsed_timestamp() {
                        seen.insert(dedup_key(ts, rec.mode_id, rec.back));
                        records.push(rec);
                    }
                }
            }
        }

        // Lossless one-time idempotent migration from legacy `stats.txt` (original file untouched!)
        let mut newly_imported = Vec::new();
        if legacy_stats_path.is_file() {
            for leg in read_legacy_stats_records(legacy_stats_path, user) {
                if let Some(ts) = leg.parsed_timestamp() {
                    let k = dedup_key(ts, leg.mode_id, leg.back);
                    if !seen.contains(&k) {
                        seen.insert(k);
                        newly_imported.push(leg);
                    }
                }
            }
        }
        let migrated_from_legacy = newly_imported.len();
        if !newly_imported.is_empty() {
            let _ = append_jsonl_records(jsonl_path, &newly_imported);
            records.extend(newly_imported);
        }

        records.sort_by_key(|r| r.parsed_timestamp());

        let mut store = Self {
            records,
            migrated_from_legacy,
            rollover_hour,
            ..Self::default()
        };
        store.rebuild_derived();
        store
    }

    fn rebuild_derived(&mut self) {
        self.full_history.clear();
        self.today_history.clear();
        self.sessions_today = 0;
        self.time_today = 0;
        self.sessions_24h = 0;
        self.time_24h = 0;

        let now = Local::now().naive_local();
        let today_bucket = training_day(now, self.rollover_hour);
        let cutoff_24h = now - Duration::hours(24);

        for rec in &self.records {
            let Some(entry) = rec.to_stats_entry() else {
                continue;
            };
            let ts = entry.timestamp;
            let is_today = training_day(ts, self.rollover_hour) == today_bucket;
            let is_24h = ts >= cutoff_24h;

            if is_24h {
                self.sessions_24h += 1;
                self.time_24h += entry.duration_sec;
            }
            if is_today {
                self.sessions_today += 1;
                self.time_today += entry.duration_sec;
                self.today_history.push(entry.clone());
            }
            self.full_history.push(entry);
        }

        self.jsonl_insights = aggregate_jsonl_insights(&self.records);
    }

    pub fn clear_today(&mut self) {
        self.today_history.clear();
        self.sessions_today = 0;
        self.time_today = 0;
        self.sessions_24h = 0;
        self.time_24h = 0;
    }

    /// Append a completed session exclusively to unified `sessions.jsonl` and update in-memory state.
    pub fn record_session_unified(
        &mut self,
        jsonl_path: &Path,
        user: &str,
        modes: &ModeRegistry,
        sess: &GameSession,
        outcome: &SessionOutcome,
    ) -> Result<(), String> {
        let rec = build_session_record(user, modes, sess, outcome);
        append_jsonl_records(jsonl_path, std::slice::from_ref(&rec))?;

        if let Some(entry) = rec.to_stats_entry() {
            self.sessions_today += 1;
            self.time_today += entry.duration_sec;
            self.sessions_24h += 1;
            self.time_24h += entry.duration_sec;
            self.today_history.push(entry.clone());
            self.full_history.push(entry);
        }
        self.records.push(rec);
        self.jsonl_insights = aggregate_jsonl_insights(&self.records);
        Ok(())
    }

    /// Compute resumed `(back, session_number, fallback_progress)` for Standard mode,
    /// matching original Brain Workshop while keeping 0-match / 0-error sessions neutral
    /// for progression (they score 100% and increment session_number, but never advance or penalize N).
    pub fn retrieve_progress(
        &self,
        mode_id: u32,
        default_back: u32,
        reset_level: bool,
        adv_th: i32,
        flb_th: i32,
        flb_sessions: u32,
        per_mod_adv: bool,
    ) -> (u32, i32, u32) {
        let src = if reset_level {
            &self.today_history
        } else {
            &self.full_history
        };
        let sessions: Vec<&StatsEntry> = src
            .iter()
            .filter(|e| !e.manual && e.mode == mode_id)
            .collect();
        let Some(ls) = sessions.last() else {
            return (default_back, 0, 0);
        };
        let mut back = ls.back.max(1);
        let last_meets_adv = if per_mod_adv {
            let cats: Vec<i32> = [ls.pos1_pct, ls.audio_pct, ls.color_pct, ls.image_pct, ls.audio2_pct]
                .into_iter()
                .flatten()
                .collect();
            if cats.is_empty() {
                ls.percent >= adv_th
            } else {
                cats.iter().all(|&c| c >= adv_th)
            }
        } else {
            ls.percent >= adv_th
        };
        if !ls.no_matches && last_meets_adv {
            back += 1;
        }
        let session_number = ls.session_number;
        let mut progress: u32 = 0;
        for s in &sessions {
            if s.no_matches || s.percent < 0 {
                continue;
            }
            if s.back == back && s.percent < flb_th {
                progress += 1;
            } else if s.back != back {
                progress = 0;
            }
        }
        if progress >= flb_sessions.max(1) {
            progress = 0;
            if back > 1 {
                back -= 1;
            }
        }
        (back, session_number, progress)
    }

    /// Build honest, data-backed post-session micro-progress highlights (strictly post-session).
    pub fn build_post_session_highlights(
        &self,
        mode_id: u32,
        outcome: &SessionOutcome,
        sess: &GameSession,
        adv_th: i32,
        daily_goal: u32,
    ) -> String {
        let mut hints: Vec<String> = Vec::new();
        let goal = daily_goal.max(1);

        if self.sessions_today == goal {
            hints.push(format!("Daily goal complete ({}/{})!", self.sessions_today, goal));
        } else if self.sessions_today + 1 == goal {
            hints.push(format!(
                "1 more session to hit today's goal ({}/{})",
                self.sessions_today, goal
            ));
        }

        if !sess.manual && !outcome.no_matches && outcome.percent >= 0 && outcome.percent < adv_th {
            let gap = adv_th - outcome.percent;
            if gap <= 5 {
                hints.push(format!(
                    "Only {}% away from advancing to {}-Back",
                    gap,
                    sess.back + 1
                ));
            }
        }

        let prior_slice = if self.full_history.is_empty() {
            &self.full_history[..]
        } else {
            &self.full_history[..self.full_history.len() - 1]
        };
        let cutoff = Local::now().naive_local() - Duration::days(7);
        let mut prior_pcts: Vec<i32> = Vec::new();
        let mut prior_vis: Vec<i32> = Vec::new();
        let mut prior_aud: Vec<i32> = Vec::new();
        for e in prior_slice {
            if e.mode == mode_id && e.manual == sess.manual && e.timestamp >= cutoff && e.percent >= 0 {
                prior_pcts.push(e.percent);
                if let Some(v) = e.pos1_pct {
                    prior_vis.push(v);
                }
                if let Some(a) = e.audio_pct {
                    prior_aud.push(a);
                }
            }
        }

        if !outcome.no_matches && outcome.percent >= 0 && !prior_pcts.is_empty() {
            let avg = prior_pcts.iter().sum::<i32>() as f32 / prior_pcts.len() as f32;
            let diff = (outcome.percent as f32 - avg).round() as i32;
            if diff >= 5 {
                hints.push(format!("+{}% vs your 7-day avg", diff));
            }
        }

        if hints.len() < 2 {
            let cur_aud = outcome
                .category_percents
                .get(&Modality::Audio)
                .copied()
                .filter(|&v| v >= 0);
            let cur_vis = outcome
                .category_percents
                .get(&Modality::Position1)
                .copied()
                .filter(|&v| v >= 0);
            if let (Some(a), false) = (cur_aud, prior_aud.is_empty()) {
                let avg_a = prior_aud.iter().sum::<i32>() as f32 / prior_aud.len() as f32;
                let diff = (a as f32 - avg_a).round() as i32;
                if diff >= 6 && a >= 70 {
                    hints.push(format!("Audio +{}% above 7-day avg ({}%)", diff, a));
                }
            }
            if let (Some(v), false) = (cur_vis, prior_vis.is_empty()) {
                let avg_v = prior_vis.iter().sum::<i32>() as f32 / prior_vis.len() as f32;
                let diff = (v as f32 - avg_v).round() as i32;
                if diff >= 6 && v >= 70 {
                    hints.push(format!("Visual +{}% above 7-day avg ({}%)", diff, v));
                }
            }
        }

        if hints.len() < 2 && outcome.lure_exposed >= 2 && outcome.lure_fooled == 0 {
            hints.push(format!(
                "100% lure resistance ({} traps avoided)",
                outcome.lure_exposed
            ));
        }

        hints.truncate(2);
        hints.join("   ·   ")
    }

    pub fn mode_recent_average(&self, mode_id: u32) -> f32 {
        let mut recent: Vec<u32> = self
            .full_history
            .iter()
            .rev()
            .filter(|e| !e.manual && e.mode == mode_id)
            .take(20)
            .map(|e| e.back)
            .collect();
        if recent.is_empty() {
            return 0.0;
        }
        recent.reverse();
        recent.iter().sum::<u32>() as f32 / recent.len() as f32
    }

    pub fn recorded_modes(&self) -> Vec<u32> {
        let mut seen = BTreeMap::<u32, usize>::new();
        for e in &self.full_history {
            *seen.entry(e.mode).or_insert(0) += 1;
        }
        let mut v: Vec<(u32, usize)> = seen.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.into_iter().map(|(m, _)| m).collect()
    }

    pub fn daily_series(
        &self,
        mode_filter: Option<u32>,
        kind: SessionKind,
        days_limit: Option<usize>,
        _modes: &ModeRegistry,
    ) -> Vec<DailyPoint> {
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        // d days inclusive: cutoff is (d - 1) days back from today's training day.
        let cutoff = days_limit.map(|d| today - Duration::days(d.saturating_sub(1) as i64));
        let mut by_day: BTreeMap<NaiveDate, Vec<&StatsEntry>> = BTreeMap::new();
        for e in &self.full_history {
            if !kind.admits(e.manual) {
                continue;
            }
            if let Some(m) = mode_filter {
                if e.mode != m {
                    continue;
                }
            }
            let d = training_day(e.timestamp, self.rollover_hour);
            if let Some(c) = cutoff {
                if d < c {
                    continue;
                }
            }
            by_day.entry(d).or_default().push(e);
        }

        by_day
            .into_iter()
            .map(|(date, list)| {
                let sessions = list.len() as u32;
                let avg_back = list.iter().map(|e| e.back as f32).sum::<f32>() / sessions as f32;
                let max_back = list.iter().map(|e| e.back).max().unwrap_or(1);

                let scored: Vec<i32> = list
                    .iter()
                    .map(|e| e.percent)
                    .filter(|&p| p >= 0)
                    .collect();
                let avg_percent = if scored.is_empty() {
                    0.0
                } else {
                    scored.iter().map(|&p| p as f32).sum::<f32>() / scored.len() as f32
                };

                let avg_opt = |f: fn(&StatsEntry) -> Option<i32>| -> Option<f32> {
                    let vals: Vec<f32> = list.iter().filter_map(|e| f(e).map(|v| v as f32)).collect();
                    if vals.is_empty() {
                        None
                    } else {
                        Some(vals.iter().sum::<f32>() / vals.len() as f32)
                    }
                };

                DailyPoint {
                    date,
                    avg_back,
                    max_back,
                    avg_percent,
                    sessions,
                    avg_visual_pct: avg_opt(|e| e.pos1_pct),
                    avg_audio_pct: avg_opt(|e| e.audio_pct),
                    avg_color_pct: avg_opt(|e| e.color_pct),
                    avg_image_pct: avg_opt(|e| e.image_pct),
                    avg_audio2_pct: avg_opt(|e| e.audio2_pct),
                }
            })
            .collect()
    }

    pub fn activity_heatmap(&self, weeks: usize) -> Vec<(NaiveDate, u32)> {
        let total_days = weeks.clamp(1, 52) * 7;
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        let start = today - Duration::days((total_days as i64) - 1);
        let mut counts: BTreeMap<NaiveDate, u32> = BTreeMap::new();
        for e in &self.full_history {
            let d = training_day(e.timestamp, self.rollover_hour);
            if d >= start && d <= today {
                *counts.entry(d).or_insert(0) += 1;
            }
        }
        (0..total_days)
            .map(|i| {
                let d = start + Duration::days(i as i64);
                (d, counts.get(&d).copied().unwrap_or(0))
            })
            .collect()
    }

    pub fn current_streak_days(&self) -> u32 {
        let mut active: BTreeMap<NaiveDate, bool> = BTreeMap::new();
        for e in &self.full_history {
            active.insert(training_day(e.timestamp, self.rollover_hour), true);
        }
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        let mut cur = if active.contains_key(&today) {
            today
        } else if active.contains_key(&(today - Duration::days(1))) {
            today - Duration::days(1)
        } else {
            return 0;
        };
        let mut streak = 0u32;
        while active.contains_key(&cur) {
            streak += 1;
            cur -= Duration::days(1);
        }
        streak
    }

    fn filter_detailed_records(
        &self,
        mode_filter: Option<u32>,
        kind: SessionKind,
        days_limit: Option<usize>,
    ) -> Vec<&SessionJsonRecord> {
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        let cutoff = days_limit.map(|d| today - Duration::days(d.saturating_sub(1) as i64));
        self.records
            .iter()
            .filter(|r| !r.trials.is_empty())
            .filter(|r| kind.admits(r.manual))
            .filter(|r| mode_filter.map(|m| r.mode_id == m).unwrap_or(true))
            .filter(|r| {
                if let (Some(c), Some(ts)) = (cutoff, r.parsed_timestamp()) {
                    training_day(ts, self.rollover_hour) >= c
                } else {
                    true
                }
            })
            .collect()
    }

    /// Recent sessions that contain per-trial logs (newest first) for interactive Trial Replay.
    pub fn replayable_sessions(&self, mode_filter: Option<u32>) -> Vec<&SessionJsonRecord> {
        self.records
            .iter()
            .rev()
            .filter(|r| !r.trials.is_empty())
            .filter(|r| mode_filter.map(|m| r.mode_id == m).unwrap_or(true))
            .take(40)
            .collect()
    }

    /// Reaction time histogram + percentiles + Visual vs Audio RT breakdown.
    pub fn rt_distribution(
        &self,
        mode_filter: Option<u32>,
        kind: SessionKind,
        days_limit: Option<usize>,
    ) -> RtDistribution {
        let filtered = self.filter_detailed_records(mode_filter, kind, days_limit);
        let mut all_rts: Vec<u32> = Vec::new();
        let mut vis_rts: Vec<u32> = Vec::new();
        let mut aud_rts: Vec<u32> = Vec::new();

        for rec in filtered {
            for tr in &rec.trials {
                for (k, &ms) in &tr.rt_ms {
                    if ms == 0 || ms > 15_000 {
                        continue;
                    }
                    all_rts.push(ms);
                    if k.starts_with("position") || k == "color" || k == "image" {
                        vis_rts.push(ms);
                    } else if k.starts_with("audio") {
                        aud_rts.push(ms);
                    }
                }
            }
        }

        let bounds: [(&'static str, u32, u32); 8] = [
            ("<400", 0, 400),
            ("400-600", 400, 600),
            ("600-800", 600, 800),
            ("800-1k", 800, 1000),
            ("1.0-1.25s", 1000, 1250),
            ("1.25-1.5s", 1250, 1500),
            ("1.5-2.0s", 1500, 2000),
            (">2.0s", 2000, u32::MAX),
        ];
        let mut buckets: Vec<RtBucket> = bounds
            .iter()
            .map(|&(label, _, _)| RtBucket { label, count: 0 })
            .collect();

        for &ms in &all_rts {
            for (i, &(_, lo, hi)) in bounds.iter().enumerate() {
                if ms >= lo && ms < hi {
                    buckets[i].count += 1;
                    break;
                }
            }
        }

        all_rts.sort_unstable();
        let pct = |v: &[u32], p: f32| -> Option<u32> {
            if v.is_empty() {
                None
            } else {
                let idx = (((v.len() - 1) as f32) * p).round() as usize;
                Some(v[idx.min(v.len() - 1)])
            }
        };
        let avg = |v: &[u32]| -> Option<u32> {
            if v.is_empty() {
                None
            } else {
                let sum: u64 = v.iter().map(|&x| x as u64).sum();
                Some((sum as f64 / v.len() as f64).round() as u32)
            }
        };

        RtDistribution {
            total_samples: all_rts.len(),
            buckets,
            p10_ms: pct(&all_rts, 0.10),
            p50_ms: pct(&all_rts, 0.50),
            p90_ms: pct(&all_rts, 0.90),
            visual_avg_ms: avg(&vis_rts),
            audio_avg_ms: avg(&aud_rts),
        }
    }

    /// 3x3 Spatial Error Hotspot Heatmap + Position/Audio FP vs Miss + Lure Trap diagnostics.
    pub fn error_hotspots(
        &self,
        mode_filter: Option<u32>,
        kind: SessionKind,
        days_limit: Option<usize>,
    ) -> ErrorHotspots {
        let filtered = self.filter_detailed_records(mode_filter, kind, days_limit);
        let mut hs = ErrorHotspots::default();
        for p in 1..=8 {
            hs.cells[p].pos = p as i32;
        }
        hs.sessions_analyzed = filtered.len();

        for rec in filtered {
            hs.lure_exposed += rec.lure_exposed;
            hs.lure_fooled += rec.lure_fooled;
            let back = rec.back.max(1) as usize;

            for (idx, tr) in rec.trials.iter().enumerate() {
                if idx < back {
                    continue;
                }
                hs.trials_analyzed += 1;
                let matches = rec.trial_matches_at(idx);

                let pos_is_match = matches.iter().any(|m| m == "position1");
                let pos_pressed = tr.pressed.iter().any(|m| m == "position1");
                if (1..=8).contains(&tr.pos) {
                    let cell = &mut hs.cells[tr.pos as usize];
                    cell.exposures += 1;
                    match (pos_is_match, pos_pressed) {
                        (true, true) => cell.hits += 1,
                        (false, true) => {
                            cell.fp += 1;
                            hs.pos_fp += 1;
                        }
                        (true, false) => {
                            cell.fn_miss += 1;
                            hs.pos_fn += 1;
                        }
                        (false, false) => {}
                    }
                }

                let aud_is_match = matches.iter().any(|m| m == "audio");
                let aud_pressed = tr.pressed.iter().any(|m| m == "audio");
                match (aud_is_match, aud_pressed) {
                    (false, true) => hs.aud_fp += 1,
                    (true, false) => hs.aud_fn += 1,
                    _ => {}
                }
            }
        }

        let mut worst: Option<(i32, f32)> = None;
        for p in 1..=8 {
            let c = &hs.cells[p];
            if c.exposures >= 2 && c.errors() > 0 {
                let r = c.error_rate();
                if worst.map(|(_, wr)| r > wr).unwrap_or(true) {
                    worst = Some((p as i32, r));
                }
            }
        }
        hs.worst_cell = worst;
        hs
    }
}

fn aggregate_jsonl_insights(records: &[SessionJsonRecord]) -> JsonlInsights {
    let mut ins = JsonlInsights::default();
    let mut rts: Vec<u32> = Vec::new();
    let detailed: Vec<&SessionJsonRecord> = records
        .iter()
        .filter(|r| r.source.as_deref() != Some("legacy_stats_import"))
        .collect();
    let start = detailed.len().saturating_sub(30);
    for rec in &detailed[start..] {
        ins.sessions_logged += 1;
        ins.total_tp += rec.tp as i64;
        ins.total_fp += rec.fp as i64;
        ins.total_fn += rec.fn_count as i64;
        ins.lure_exposed += rec.lure_exposed as u64;
        ins.lure_fooled += rec.lure_fooled as u64;
        if let Some(rt) = rec.median_rt_ms {
            if rt > 0 && rt < 60_000 {
                rts.push(rt);
            }
        }
    }
    if !rts.is_empty() {
        rts.sort_unstable();
        ins.median_rt_ms = Some(rts[rts.len() / 2]);
    }
    ins
}

pub fn build_session_record(
    user: &str,
    modes: &ModeRegistry,
    sess: &GameSession,
    outcome: &SessionOutcome,
) -> SessionJsonRecord {
    let ts = Local::now()
        .naive_local()
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    let short = modes.short_name_with_back(sess.mode_id, sess.back);
    let duration_sec = ((sess.ticks_per_trial as f64) * 0.1 * (sess.num_trials_total as f64))
        .round()
        .max(0.0) as u64;

    let mut category_pct = BTreeMap::new();
    for (&m, &pct) in &outcome.category_percents {
        if pct >= 0 {
            category_pct.insert(format!("{:?}", m).to_ascii_lowercase(), pct);
        }
    }

    let mut trials = Vec::with_capacity(sess.records.len());
    for (idx, tr) in sess.records.iter().enumerate() {
        let mut rt_ms = BTreeMap::new();
        for (&m, &ms) in &tr.input_rts_ms {
            rt_ms.insert(format!("{:?}", m).to_ascii_lowercase(), ms);
        }
        let lures: Vec<String> = tr
            .lure_modalities
            .iter()
            .map(|m| format!("{:?}", m).to_ascii_lowercase())
            .collect();
        let pressed: Vec<String> = tr
            .inputs
            .iter()
            .filter_map(|(&m, &p)| {
                if p {
                    Some(format!("{:?}", m).to_ascii_lowercase())
                } else {
                    None
                }
            })
            .collect();

        // Compute exact ground-truth matches for Trial Replay & Error Hotspot Heatmap!
        let mut matches = Vec::new();
        let eff_back = sess.effective_back_for_trial(idx);
        if idx >= eff_back {
            let prev = &sess.records[idx - eff_back].stim;
            for &m in &sess.modalities {
                if m != Modality::Arithmetic && modality_matches(m, &tr.stim, prev) {
                    matches.push(format!("{:?}", m).to_ascii_lowercase());
                }
            }
        }

        let aud_label = if tr.stim.audio >= 1 {
            sess.audio1_label(tr.stim.audio)
        } else {
            String::new()
        };

        trials.push(TrialJsonRecord {
            t: (idx + 1) as u32,
            pos: tr.stim.positions[0],
            aud: tr.stim.audio,
            aud_label,
            col: tr.stim.color,
            vis: tr.stim.vis,
            matches,
            pressed,
            lures,
            rt_ms,
        });
    }

    SessionJsonRecord {
        version: 2,
        timestamp: ts,
        user: user.to_string(),
        mode_id: sess.mode_id,
        mode_short: short,
        back: sess.back,
        manual: sess.manual,
        session_number: if sess.manual { 0 } else { sess.session_number },
        jaeggi_scoring: sess.jaeggi_scoring,
        ticks: sess.ticks_per_trial,
        trials_total: sess.num_trials_total,
        duration_sec,
        lure_chance: sess.lure_chance,
        percent: outcome.percent,
        no_matches: outcome.no_matches,
        tp: outcome.total_tp,
        fp: outcome.total_fp,
        fn_count: outcome.total_fn,
        lure_exposed: outcome.lure_exposed,
        lure_fooled: outcome.lure_fooled,
        median_rt_ms: outcome.median_rt_ms,
        category_pct,
        trials,
        source: None,
    }
}

/// Exact spatial name matching Brain Workshop's 3x3 grid mapping (`pos=0` center, `1..=8` outer cells).
pub fn cell_name(pos: i32) -> &'static str {
    let col_off = ((pos + 1).rem_euclid(3)) - 1; // -1 Left, 0 Center, +1 Right
    let row_pyglet = (((pos.div_euclid(3)) + 1).rem_euclid(3)) - 1; // -1 Bottom, 0 Mid, +1 Top
    match (1 - row_pyglet, col_off + 1) {
        (0, 0) => "Top-Left",
        (0, 1) => "Top-Center",
        (0, 2) => "Top-Right",
        (1, 0) => "Mid-Left",
        (1, 1) => "Center",
        (1, 2) => "Mid-Right",
        (2, 0) => "Bottom-Left",
        (2, 1) => "Bottom-Center",
        (2, 2) => "Bottom-Right",
        _ => "Center",
    }
}

pub fn format_duration(secs: u64) -> String {
    let m = secs / 60;
    let s = secs % 60;
    if m > 0 {
        format!("{}m {:02}s", m, s)
    } else {
        format!("{}s", s)
    }
}

/// Human friendly long duration (e.g. `3h 05m`, `12m`).
pub fn format_hours(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{}h {:02}m", h, m)
    } else {
        format!("{}m", m)
    }
}

// ============================================================================
// Advanced analytics: session-type filter, per-stream d′, per-session series,
// per-configuration personal bests, first-pass milestones, time trained,
// export / import.
// ============================================================================

/// Which sessions feed trend analytics. Standard (adaptive) and Manual (free N/speed/trials)
/// sessions are not comparable, so trend charts default to Standard only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionKind {
    #[default]
    Standard,
    Manual,
    All,
}

impl SessionKind {
    pub const ALL: [SessionKind; 3] = [SessionKind::Standard, SessionKind::Manual, SessionKind::All];

    pub fn label(self) -> &'static str {
        match self {
            SessionKind::Standard => "Standard",
            SessionKind::Manual => "Manual",
            SessionKind::All => "All",
        }
    }

    pub fn admits(self, manual: bool) -> bool {
        match self {
            SessionKind::Standard => !manual,
            SessionKind::Manual => manual,
            SessionKind::All => true,
        }
    }
}

/// Signal-detection outcome counts for one stream.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamCounts {
    pub hits: u32,
    pub misses: u32,
    pub false_alarms: u32,
    pub correct_rejections: u32,
}

impl StreamCounts {
    pub fn d_prime(&self) -> f32 {
        d_prime(self.hits, self.misses, self.false_alarms, self.correct_rejections)
    }
}

/// Inverse standard normal CDF (Acklam's rational approximation, |err| < 1.15e-9).
fn inv_norm_cdf(p: f64) -> f64 {
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    let p_low = 0.02425;
    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= 1.0 - p_low {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    }
}

/// d′ = z(H) − z(F) with the log-linear correction (add 0.5 to every cell) so perfect
/// rates never produce infinities (Hautus 1995; Stanislaw & Todorov 1999).
pub fn d_prime(hits: u32, misses: u32, false_alarms: u32, correct_rejections: u32) -> f32 {
    let h = (hits as f64 + 0.5) / ((hits + misses) as f64 + 1.0);
    let f = (false_alarms as f64 + 0.5) / ((false_alarms + correct_rejections) as f64 + 1.0);
    (inv_norm_cdf(h) - inv_norm_cdf(f)) as f32
}

/// Median of a slice (returns `None` when empty).
pub fn median_f32(vals: &[f32]) -> Option<f32> {
    if vals.is_empty() {
        return None;
    }
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) * 0.5
    })
}

/// Linearly interpolated percentile `p` in `0.0..=1.0` (returns `None` when empty).
pub fn percentile_f32(vals: &[f32], p: f32) -> Option<f32> {
    if vals.is_empty() {
        return None;
    }
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n == 1 {
        return Some(v[0]);
    }
    let pos = p.clamp(0.0, 1.0) * (n - 1) as f32;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f32;
    Some(v[lo] * (1.0 - frac) + v[hi] * frac)
}

/// Trailing rolling median (window includes the current point).
pub fn rolling_median(vals: &[f32], window: usize) -> Vec<f32> {
    let w = window.max(1);
    (0..vals.len())
        .map(|i| {
            let lo = (i + 1).saturating_sub(w);
            median_f32(&vals[lo..=i]).unwrap_or(0.0)
        })
        .collect()
}

/// Trailing rolling interquartile range `(p25, p75)` for each point.
pub fn rolling_iqr(vals: &[f32], window: usize) -> Vec<(f32, f32)> {
    let w = window.max(1);
    (0..vals.len())
        .map(|i| {
            let lo = (i + 1).saturating_sub(w);
            let slice = &vals[lo..=i];
            let p25 = percentile_f32(slice, 0.25).unwrap_or(0.0);
            let p75 = percentile_f32(slice, 0.75).unwrap_or(0.0);
            (p25, p75)
        })
        .collect()
}

/// Identity of a training configuration: sessions are only compared with sessions
/// sharing the same mode, N, pace, length, and session type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConfigKey {
    pub mode_id: u32,
    pub back: u32,
    pub ticks: i32,
    pub trials: u32,
    pub manual: bool,
    pub jaeggi: bool,
}

impl ConfigKey {
    pub fn label(&self, modes: &ModeRegistry) -> String {
        let mut s = format!(
            "{}NB {}-Back · {:.1}s · {} trials",
            modes.get(self.mode_id).short_name,
            self.back,
            self.ticks as f32 / 10.0,
            self.trials
        );
        if self.jaeggi {
            s.push_str(" · Jaeggi");
        }
        s
    }

    pub fn short_label(&self) -> String {
        format!("{}B · {:.1}s · {}T", self.back, self.ticks as f32 / 10.0, self.trials)
    }
}

impl SessionJsonRecord {
    /// Per-stream hits / misses / false alarms / correct rejections reconstructed from the trial log.
    /// `key` is a lowercase modality key such as `position1` or `audio`.
    pub fn stream_counts(&self, key: &str) -> Option<StreamCounts> {
        if self.trials.is_empty() {
            return None;
        }
        let back = self.back.max(1) as usize;
        let mut present = self.category_pct.contains_key(key);
        let mut c = StreamCounts::default();
        for idx in back..self.trials.len() {
            let tr = &self.trials[idx];
            let matches = self.trial_matches_at(idx);
            let is_match = matches.iter().any(|m| m == key);
            let pressed = tr.pressed.iter().any(|m| m == key);
            if is_match || pressed {
                present = true;
            }
            match (is_match, pressed) {
                (true, true) => c.hits += 1,
                (true, false) => c.misses += 1,
                (false, true) => c.false_alarms += 1,
                (false, false) => c.correct_rejections += 1,
            }
        }
        if present {
            Some(c)
        } else {
            None
        }
    }

    pub fn config_key(&self) -> ConfigKey {
        ConfigKey {
            mode_id: self.mode_id,
            back: self.back.max(1),
            ticks: self.ticks.max(4),
            trials: self.trials_total,
            manual: self.manual,
            jaeggi: self.jaeggi_scoring,
        }
    }
}

/// One recorded session, ready for per-session charts.
#[derive(Debug, Clone)]
pub struct SessionPoint {
    pub ts: NaiveDateTime,
    pub back: u32,
    pub percent: i32,
    pub no_matches: bool,
    pub pos_pct: Option<i32>,
    pub aud_pct: Option<i32>,
    pub col_pct: Option<i32>,
    pub img_pct: Option<i32>,
    pub aud2_pct: Option<i32>,
    pub d_pos: Option<f32>,
    pub d_aud: Option<f32>,
    pub d_col: Option<f32>,
    pub d_img: Option<f32>,
    pub d_aud2: Option<f32>,
    pub manual: bool,
    pub key: ConfigKey,
    pub duration_sec: u64,
}

/// Personal best and summary for one configuration.
#[derive(Debug, Clone)]
pub struct ConfigRecord {
    pub key: ConfigKey,
    pub sessions: u32,
    pub best_pct: Option<i32>,
    pub best_ts: Option<NaiveDateTime>,
    pub last_ts: NaiveDateTime,
    pub median_last10: Option<f32>,
    pub total_secs: u64,
}

/// First time a level was passed in Standard play.
#[derive(Debug, Clone)]
pub struct Milestone {
    pub mode_id: u32,
    pub back: u32,
    pub first_ts: NaiveDateTime,
    pub pass_ts: Option<NaiveDateTime>,
    /// Sessions played at this N from the first one through the passing one (inclusive),
    /// or so far when not yet passed.
    pub sessions: u32,
    pub days_to_pass: Option<i64>,
}

/// Training time per mode.
#[derive(Debug, Clone, Default)]
pub struct ModeTime {
    pub mode_id: u32,
    pub sessions: u32,
    pub standard_secs: u64,
    pub manual_secs: u64,
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt_i32(v: Option<i32>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

impl StatsStore {
    fn day_cutoff(&self, days_limit: Option<usize>) -> Option<NaiveDate> {
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        days_limit.map(|d| today - Duration::days(d.saturating_sub(1) as i64))
    }

    /// Chronological per-session series (oldest first) for the given filters.
    pub fn session_series(
        &self,
        mode_filter: Option<u32>,
        kind: SessionKind,
        days_limit: Option<usize>,
        config: Option<&ConfigKey>,
    ) -> Vec<SessionPoint> {
        let cutoff = self.day_cutoff(days_limit);
        self.records
            .iter()
            .filter(|r| kind.admits(r.manual))
            .filter(|r| mode_filter.map(|m| r.mode_id == m).unwrap_or(true))
            .filter(|r| r.percent >= 0)
            .filter(|r| config.map(|k| &r.config_key() == k).unwrap_or(true))
            .filter_map(|r| {
                let ts = r.parsed_timestamp()?;
                if let Some(c) = cutoff {
                    if training_day(ts, self.rollover_hour) < c {
                        return None;
                    }
                }
                let cat = |k: &str| r.category_pct.get(k).copied().filter(|&v| v >= 0);
                Some(SessionPoint {
                    ts,
                    back: r.back.max(1),
                    percent: r.percent,
                    no_matches: r.no_matches,
                    pos_pct: cat("position1"),
                    aud_pct: cat("audio"),
                    col_pct: cat("color"),
                    img_pct: cat("image"),
                    aud2_pct: cat("audio2"),
                    d_pos: r.stream_counts("position1").map(|c| c.d_prime()),
                    d_aud: r.stream_counts("audio").map(|c| c.d_prime()),
                    d_col: r.stream_counts("color").map(|c| c.d_prime()),
                    d_img: r.stream_counts("image").map(|c| c.d_prime()),
                    d_aud2: r.stream_counts("audio2").map(|c| c.d_prime()),
                    manual: r.manual,
                    key: r.config_key(),
                    duration_sec: r.effective_duration_sec(),
                })
            })
            .collect()
    }

    /// Personal bests grouped by configuration (most recently played first).
    pub fn personal_records(&self, mode_filter: Option<u32>, kind: SessionKind) -> Vec<ConfigRecord> {
        let mut groups: BTreeMap<ConfigKey, Vec<(&SessionJsonRecord, NaiveDateTime)>> = BTreeMap::new();
        for r in &self.records {
            if !kind.admits(r.manual) || mode_filter.map(|m| r.mode_id != m).unwrap_or(false) {
                continue;
            }
            if let Some(ts) = r.parsed_timestamp() {
                groups.entry(r.config_key()).or_default().push((r, ts));
            }
        }
        let mut out: Vec<ConfigRecord> = groups
            .into_iter()
            .map(|(key, list)| {
                let mut best: Option<(i32, NaiveDateTime)> = None;
                for &(r, ts) in &list {
                    if r.no_matches || r.percent < 0 {
                        continue;
                    }
                    if best.map(|(b, _)| r.percent > b).unwrap_or(true) {
                        best = Some((r.percent, ts));
                    }
                }
                let scored: Vec<f32> = list
                    .iter()
                    .filter(|(r, _)| !r.no_matches && r.percent >= 0)
                    .map(|(r, _)| r.percent as f32)
                    .collect();
                let tail = &scored[scored.len().saturating_sub(10)..];
                ConfigRecord {
                    key,
                    sessions: list.len() as u32,
                    best_pct: best.map(|b| b.0),
                    best_ts: best.map(|b| b.1),
                    last_ts: list.iter().map(|(_, ts)| *ts).max().unwrap_or_default(),
                    median_last10: median_f32(tail),
                    total_secs: list.iter().map(|(r, _)| r.effective_duration_sec()).sum(),
                }
            })
            .collect();
        out.sort_by(|a, b| b.last_ts.cmp(&a.last_ts));
        out
    }

    /// First-pass milestones per (mode, N) from Standard sessions only.
    /// `adv_std` / `adv_jaeggi` are the advance thresholds for normal and Jaeggi scoring.
    pub fn milestones(&self, mode_filter: Option<u32>, adv_std: i32, adv_jaeggi: i32) -> Vec<Milestone> {
        let mut map: BTreeMap<(u32, u32), Milestone> = BTreeMap::new();
        for r in &self.records {
            if r.manual || mode_filter.map(|m| r.mode_id != m).unwrap_or(false) {
                continue;
            }
            let Some(ts) = r.parsed_timestamp() else {
                continue;
            };
            let back = r.back.max(1);
            let ms = map.entry((r.mode_id, back)).or_insert(Milestone {
                mode_id: r.mode_id,
                back,
                first_ts: ts,
                pass_ts: None,
                sessions: 0,
                days_to_pass: None,
            });
            if ms.pass_ts.is_some() {
                continue;
            }
            ms.sessions += 1;
            let th = if r.jaeggi_scoring { adv_jaeggi } else { adv_std };
            if !r.no_matches && r.percent >= th && th <= 100 {
                ms.pass_ts = Some(ts);
                let d0 = training_day(ms.first_ts, self.rollover_hour);
                let d1 = training_day(ts, self.rollover_hour);
                ms.days_to_pass = Some((d1 - d0).num_days());
            }
        }
        map.into_values().collect()
    }

    /// Training time per mode within the range (all session types, split Standard / Manual).
    pub fn time_by_mode(&self, days_limit: Option<usize>) -> Vec<ModeTime> {
        let cutoff = self.day_cutoff(days_limit);
        let mut map: BTreeMap<u32, ModeTime> = BTreeMap::new();
        for e in &self.full_history {
            if let Some(c) = cutoff {
                if training_day(e.timestamp, self.rollover_hour) < c {
                    continue;
                }
            }
            let mt = map.entry(e.mode).or_insert(ModeTime {
                mode_id: e.mode,
                ..ModeTime::default()
            });
            mt.sessions += 1;
            if e.manual {
                mt.manual_secs += e.duration_sec;
            } else {
                mt.standard_secs += e.duration_sec;
            }
        }
        let mut v: Vec<ModeTime> = map.into_values().collect();
        v.sort_by(|a, b| (b.standard_secs + b.manual_secs).cmp(&(a.standard_secs + a.manual_secs)));
        v
    }

    /// Plain-text log of today's training day, suitable for the clipboard.
    pub fn today_training_log(&self, modes: &ModeRegistry) -> String {
        let today = training_day(Local::now().naive_local(), self.rollover_hour);
        let todays: Vec<&SessionJsonRecord> = self
            .records
            .iter()
            .filter(|r| {
                r.parsed_timestamp()
                    .map(|ts| training_day(ts, self.rollover_hour) == today)
                    .unwrap_or(false)
            })
            .collect();
        let total_secs: u64 = todays.iter().map(|r| r.effective_duration_sec()).sum();
        let mut out = format!(
            "Brain Workshop training log, {}\n{} session{}, {}\n",
            today.format("%Y-%m-%d"),
            todays.len(),
            if todays.len() == 1 { "" } else { "s" },
            format_hours(total_secs)
        );
        if todays.is_empty() {
            return out;
        }
        let mut by_mode: BTreeMap<u32, Vec<&SessionJsonRecord>> = BTreeMap::new();
        for r in &todays {
            by_mode.entry(r.mode_id).or_default().push(r);
        }
        for (mode, list) in &by_mode {
            let secs: u64 = list.iter().map(|r| r.effective_duration_sec()).sum();
            let max_n = list.iter().map(|r| r.back).max().unwrap_or(0);
            out.push_str(&format!(
                "\n{}NB: {} session{}, {}, peak {}-Back\n",
                modes.get(*mode).short_name,
                list.len(),
                if list.len() == 1 { "" } else { "s" },
                format_hours(secs),
                max_n
            ));
            for r in list {
                let time = r
                    .parsed_timestamp()
                    .map(|t| t.format("%H:%M").to_string())
                    .unwrap_or_default();
                let mut line = format!(
                    "  {} {}-Back {}{}%",
                    time,
                    r.back,
                    if r.manual { "[Manual] " } else { "" },
                    r.percent
                );
                if let Some(p) = r.category_pct.get("position1") {
                    line.push_str(&format!("  P {}%", p));
                }
                if let Some(a) = r.category_pct.get("audio") {
                    line.push_str(&format!("  A {}%", a));
                }
                if let Some(c) = r.category_pct.get("color") {
                    line.push_str(&format!("  C {}%", c));
                }
                if let Some(im) = r.category_pct.get("image") {
                    line.push_str(&format!("  I {}%", im));
                }
                if let Some(a2) = r.category_pct.get("audio2") {
                    line.push_str(&format!("  A2 {}%", a2));
                }
                let dp_entries: Vec<String> = [
                    ("P", "position1"),
                    ("A", "audio"),
                    ("C", "color"),
                    ("I", "image"),
                    ("A2", "audio2"),
                ]
                .into_iter()
                .filter_map(|(lbl, key)| {
                    r.stream_counts(key)
                        .map(|c| format!("{} {:.2}", lbl, c.d_prime()))
                })
                .collect();
                if !dp_entries.is_empty() {
                    line.push_str(&format!("  d′ {}", dp_entries.join(" ")));
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }

    /// One row per session (all sessions, all types) as CSV.
    pub fn sessions_csv(&self) -> String {
        let mut out = String::from(
            "timestamp,mode_id,mode,back,manual,jaeggi_scoring,ticks,trials,duration_sec,percent,no_matches,\
position_pct,audio_pct,color_pct,image_pct,audio2_pct,tp,fp,fn,\
pos_hits,pos_misses,pos_false_alarms,pos_correct_rejections,pos_dprime,\
aud_hits,aud_misses,aud_false_alarms,aud_correct_rejections,aud_dprime,\
lure_exposed,lure_fooled,median_rt_ms,source\n",
        );
        for r in &self.records {
            let cat = |k: &str| opt_i32(r.category_pct.get(k).copied());
            let sc = |k: &str| -> String {
                match r.stream_counts(k) {
                    Some(c) => format!(
                        "{},{},{},{},{:.3}",
                        c.hits,
                        c.misses,
                        c.false_alarms,
                        c.correct_rejections,
                        c.d_prime()
                    ),
                    None => ",,,,".into(),
                }
            };
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                r.timestamp,
                r.mode_id,
                csv_field(&r.mode_short),
                r.back,
                r.manual as u8,
                r.jaeggi_scoring as u8,
                r.ticks,
                r.trials_total,
                r.effective_duration_sec(),
                r.percent,
                r.no_matches as u8,
                cat("position1"),
                cat("audio"),
                cat("color"),
                cat("image"),
                cat("audio2"),
                r.tp,
                r.fp,
                r.fn_count,
                sc("position1"),
                sc("audio"),
                r.lure_exposed,
                r.lure_fooled,
                r.median_rt_ms.map(|v| v.to_string()).unwrap_or_default(),
                csv_field(r.source.as_deref().unwrap_or("")),
            ));
        }
        out
    }

    /// One row per trial (sessions with a trial log only) as CSV.
    pub fn trials_csv(&self) -> String {
        let mut out = String::from(
            "session_timestamp,mode_id,mode,back,manual,trial,position,audio,audio_label,color,image,\
matches,pressed,lures,rt_position_ms,rt_audio_ms,rt_other\n",
        );
        for r in &self.records {
            for (idx, tr) in r.trials.iter().enumerate() {
                let matches = r.trial_matches_at(idx);
                let other: Vec<String> = tr
                    .rt_ms
                    .iter()
                    .filter(|(k, _)| k.as_str() != "position1" && k.as_str() != "audio")
                    .map(|(k, v)| format!("{}:{}", k, v))
                    .collect();
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    r.timestamp,
                    r.mode_id,
                    csv_field(&r.mode_short),
                    r.back,
                    r.manual as u8,
                    tr.t,
                    tr.pos,
                    tr.aud,
                    csv_field(&tr.aud_label),
                    tr.col,
                    tr.vis,
                    matches.join(";"),
                    tr.pressed.join(";"),
                    tr.lures.join(";"),
                    tr.rt_ms.get("position1").map(|v| v.to_string()).unwrap_or_default(),
                    tr.rt_ms.get("audio").map(|v| v.to_string()).unwrap_or_default(),
                    other.join(";"),
                ));
            }
        }
        out
    }

    /// Full lossless backup in the same JSONL format as `sessions.jsonl`.
    pub fn backup_jsonl(&self) -> String {
        let mut out = String::new();
        for r in &self.records {
            if let Ok(line) = serde_json::to_string(r) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }

    /// Merge sessions from JSONL content (a backup or another user's `sessions.jsonl`).
    /// Sessions already present (same timestamp, mode and N) are skipped.
    /// Returns `(added, skipped)`.
    pub fn import_jsonl(&mut self, jsonl_path: &Path, content: &str) -> Result<(usize, usize), String> {
        let mut parsed = Vec::new();
        let mut skipped = 0usize;
        for raw_line in content.lines() {
            let line = raw_line.trim_start_matches('\u{FEFF}').trim();
            if line.is_empty() || !line.starts_with('{') {
                continue;
            }
            match serde_json::from_str::<SessionJsonRecord>(line) {
                Ok(rec) if rec.parsed_timestamp().is_some() => parsed.push(rec),
                _ => skipped += 1,
            }
        }
        self.merge_imported_records(jsonl_path, parsed, skipped)
    }

    /// Auto-detect and import sessions from `.jsonl` backups, Brain Workshop `sessions.csv`,
    /// or external (e.g. iqmaxxing / Cognitive Suite) `.json` or `.csv` exports.
    /// Returns `(added, skipped)`.
    pub fn import_any(
        &mut self,
        jsonl_path: &Path,
        filename: &str,
        content: &str,
        user: &str,
    ) -> Result<(usize, usize), String> {
        let trimmed = content.trim_start_matches('\u{FEFF}').trim();
        if trimmed.is_empty() {
            return Ok((0, 0));
        }
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        if ext == "jsonl" {
            return self.import_jsonl(jsonl_path, trimmed);
        }
        if ext == "json" || trimmed.starts_with('[') || trimmed.starts_with('{') {
            // If multi-line JSONL with `.json` extension, try JSONL when whole-doc parse fails
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                let (recs, skipped) = parse_external_json_value(&val, user);
                return self.merge_imported_records(jsonl_path, recs, skipped);
            }
            return self.import_jsonl(jsonl_path, trimmed);
        }
        // CSV fallback (Brain Workshop sessions CSV or external CSV)
        let (recs, skipped) = parse_external_csv(trimmed, user);
        self.merge_imported_records(jsonl_path, recs, skipped)
    }

    fn merge_imported_records(
        &mut self,
        jsonl_path: &Path,
        recs: Vec<SessionJsonRecord>,
        mut skipped: usize,
    ) -> Result<(usize, usize), String> {
        let mut seen: HashSet<(String, u32, u32)> = self
            .records
            .iter()
            .filter_map(|r| r.parsed_timestamp().map(|ts| dedup_key(ts, r.mode_id, r.back)))
            .collect();
        let mut added = Vec::new();
        for rec in recs {
            let Some(ts) = rec.parsed_timestamp() else {
                skipped += 1;
                continue;
            };
            if seen.insert(dedup_key(ts, rec.mode_id, rec.back)) {
                added.push(rec);
            } else {
                skipped += 1;
            }
        }
        append_jsonl_records(jsonl_path, &added)?;
        let n = added.len();
        if n > 0 {
            self.records.extend(added);
            self.records.sort_by_key(|r| r.parsed_timestamp());
            self.rebuild_derived();
        }
        Ok((n, skipped))
    }
}

fn infer_mode_id(raw: &str) -> u32 {
    let s = raw.trim().to_ascii_lowercase();
    if let Ok(id) = s.parse::<u32>() {
        return id;
    }
    if s.contains("quad") || s.starts_with("q") {
        11 // Quad N-Back
    } else if s.contains("triple") || s.starts_with("t") {
        3 // Triple N-Back
    } else if s.contains("single") || s == "p" || s == "position" {
        20 // Position N-Back
    } else if s.contains("arith") {
        7
    } else {
        2 // Dual N-Back default
    }
}

fn parse_any_timestamp(val: &serde_json::Value) -> Option<NaiveDateTime> {
    if let Some(s) = val.as_str() {
        return parse_flexible_ts(s).or_else(|| {
            NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(12, 0, 0))
        });
    }
    if let Some(num) = val.as_i64() {
        let secs = if num > 10_000_000_000 { num / 1000 } else { num };
        return chrono::DateTime::from_timestamp(secs, 0).map(|dt| dt.naive_local());
    }
    None
}

fn json_pct(v: Option<&serde_json::Value>) -> Option<i32> {
    let val = v?;
    let f = val
        .as_f64()
        .or_else(|| val.as_str().and_then(|s| s.trim_end_matches('%').trim().parse::<f64>().ok()))?;
    let pct = if (0.0..=1.0).contains(&f) && f != 0.0 && f != 1.0 {
        (f * 100.0).round() as i32
    } else {
        f.round() as i32
    };
    (0..=100).contains(&pct).then_some(pct)
}

fn parse_external_json_value(val: &serde_json::Value, user: &str) -> (Vec<SessionJsonRecord>, usize) {
    let mut items: Vec<&serde_json::Value> = Vec::new();
    match val {
        serde_json::Value::Array(arr) => items.extend(arr.iter()),
        serde_json::Value::Object(map) => {
            for key in ["sessions", "history", "records", "runs", "dual"] {
                if let Some(serde_json::Value::Array(arr)) = map.get(key) {
                    items.extend(arr.iter());
                }
            }
            if items.is_empty() {
                items.push(val);
            }
        }
        _ => return (Vec::new(), 1),
    }

    let mut out = Vec::new();
    let mut skipped = 0usize;
    for item in items {
        let Some(obj) = item.as_object() else {
            skipped += 1;
            continue;
        };
        // Only treat as native SessionJsonRecord when it carries native schema keys.
        if obj.contains_key("mode_id") || obj.contains_key("mode_short") || obj.contains_key("version") {
            if let Ok(rec) = serde_json::from_value::<SessionJsonRecord>(item.clone()) {
                if rec.parsed_timestamp().is_some() {
                    out.push(rec);
                    continue;
                }
            }
        }
        let ts = ["timestamp", "ts", "date", "createdAt", "created_at", "time"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(parse_any_timestamp));
        let Some(ts) = ts else {
            skipped += 1;
            continue;
        };
        let mode_id = obj
            .get("mode_id")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .or_else(|| {
                ["mode", "game", "variant", "type"]
                    .iter()
                    .find_map(|k| obj.get(*k).and_then(|v| v.as_str()).map(infer_mode_id))
            })
            .unwrap_or(2);
        let back = ["back", "n", "level", "nBack", "n_back"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(|v| v.as_u64()))
            .unwrap_or(2)
            .max(1) as u32;
        let pos_pct = ["position_pct", "pos_pct", "position", "pos", "visual", "visual_pct"]
            .iter()
            .find_map(|k| json_pct(obj.get(*k)));
        let aud_pct = ["audio_pct", "aud_pct", "audio", "aud", "sound"]
            .iter()
            .find_map(|k| json_pct(obj.get(*k)));
        let percent = ["percent", "score", "accuracy", "total"]
            .iter()
            .find_map(|k| json_pct(obj.get(*k)))
            .or_else(|| match (pos_pct, aud_pct) {
                (Some(p), Some(a)) => Some((p + a) / 2),
                (Some(p), None) => Some(p),
                (None, Some(a)) => Some(a),
                _ => None,
            })
            .unwrap_or(0);
        let ticks = obj
            .get("ticks")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .or_else(|| {
                ["pace", "pace_sec", "speed", "interval"]
                    .iter()
                    .find_map(|k| obj.get(*k).and_then(|v| v.as_f64()))
                    .map(|s| (s * 10.0).round() as i32)
            })
            .unwrap_or(30)
            .max(4);
        let trials_total = ["trials", "trials_total", "length"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(|v| v.as_u64()))
            .unwrap_or(20 + back as u64 * back as u64) as u32;
        let manual = obj
            .get("manual")
            .and_then(|v| v.as_bool().or_else(|| v.as_i64().map(|n| n != 0)))
            .unwrap_or(false);

        let mut category_pct = BTreeMap::new();
        if let Some(p) = pos_pct {
            category_pct.insert("position1".into(), p);
        }
        if let Some(a) = aud_pct {
            category_pct.insert("audio".into(), a);
        }
        let duration_sec = obj
            .get("duration_sec")
            .and_then(|v| v.as_u64())
            .unwrap_or_else(|| ((ticks as f64) * 0.1 * (trials_total as f64)).round() as u64);

        out.push(SessionJsonRecord {
            version: 2,
            timestamp: ts.format("%Y-%m-%dT%H:%M:%S").to_string(),
            user: user.to_string(),
            mode_id,
            mode_short: format!("D{}B", back),
            back,
            manual,
            session_number: 0,
            jaeggi_scoring: obj.get("jaeggi_scoring").and_then(|v| v.as_bool()).unwrap_or(false),
            ticks,
            trials_total,
            duration_sec,
            lure_chance: 0.125,
            percent,
            no_matches: false,
            tp: obj.get("tp").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            fp: obj.get("fp").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            fn_count: obj.get("fn").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            lure_exposed: 0,
            lure_fooled: 0,
            median_rt_ms: obj.get("median_rt_ms").and_then(|v| v.as_u64()).map(|v| v as u32),
            category_pct,
            trials: Vec::new(),
            source: Some("external_json_import".into()),
        });
    }
    (out, skipped)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn parse_external_csv(content: &str, user: &str) -> (Vec<SessionJsonRecord>, usize) {
    let mut lines = content.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return (Vec::new(), 0);
    };
    let headers: Vec<String> = split_csv_line(header_line)
        .into_iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let col_idx = |names: &[&str]| -> Option<usize> {
        names.iter().find_map(|n| headers.iter().position(|h| h == n))
    };

    let i_ts = col_idx(&["timestamp", "date", "time", "created_at", "datetime"]);
    let Some(i_ts) = i_ts else {
        return (Vec::new(), 1);
    };
    let i_mode_id = col_idx(&["mode_id"]);
    let i_mode = col_idx(&["mode", "game", "variant"]);
    let i_back = col_idx(&["back", "n", "level", "n_back"]);
    let i_manual = col_idx(&["manual"]);
    let i_jaeggi = col_idx(&["jaeggi_scoring", "jaeggi"]);
    let i_ticks = col_idx(&["ticks"]);
    let i_pace = col_idx(&["pace", "pace_sec", "speed"]);
    let i_trials = col_idx(&["trials", "trials_total", "length"]);
    let i_dur = col_idx(&["duration_sec", "duration"]);
    let i_pct = col_idx(&["percent", "score", "accuracy"]);
    let i_pos = col_idx(&["position_pct", "pos_pct", "position", "visual_pct", "visual"]);
    let i_aud = col_idx(&["audio_pct", "aud_pct", "audio"]);
    let i_col = col_idx(&["color_pct", "color"]);
    let i_img = col_idx(&["image_pct", "image"]);
    let i_tp = col_idx(&["tp", "hits"]);
    let i_fp = col_idx(&["fp", "false_alarms"]);
    let i_fn = col_idx(&["fn", "misses"]);

    let mut out = Vec::new();
    let mut skipped = 0usize;
    for line in lines {
        let cols = split_csv_line(line);
        let get = |i: Option<usize>| i.and_then(|idx| cols.get(idx)).map(|s| s.as_str()).unwrap_or("");
        let ts_raw = get(Some(i_ts));
        let ts = parse_flexible_ts(ts_raw).or_else(|| {
            NaiveDate::parse_from_str(ts_raw.trim(), "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(12, 0, 0))
        });
        let Some(ts) = ts else {
            skipped += 1;
            continue;
        };
        let mode_id = get(i_mode_id)
            .parse::<u32>()
            .ok()
            .unwrap_or_else(|| infer_mode_id(get(i_mode)));
        let back = get(i_back).parse::<u32>().unwrap_or(2).max(1);
        let manual = matches!(get(i_manual).to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "manual");
        let jaeggi_scoring = matches!(get(i_jaeggi).to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        let ticks = get(i_ticks)
            .parse::<i32>()
            .ok()
            .or_else(|| get(i_pace).parse::<f32>().ok().map(|p| (p * 10.0).round() as i32))
            .unwrap_or(30)
            .max(4);
        let trials_total = get(i_trials).parse::<u32>().unwrap_or(20 + back * back);
        let duration_sec = get(i_dur)
            .parse::<u64>()
            .unwrap_or_else(|_| ((ticks as f64) * 0.1 * (trials_total as f64)).round() as u64);

        let parse_pct_s = |s: &str| -> Option<i32> {
            let f = s.trim().trim_end_matches('%').parse::<f32>().ok()?;
            let v = if (0.0..=1.0).contains(&f) && f != 0.0 && f != 1.0 {
                (f * 100.0).round() as i32
            } else {
                f.round() as i32
            };
            (0..=100).contains(&v).then_some(v)
        };
        let pos_pct = parse_pct_s(get(i_pos));
        let aud_pct = parse_pct_s(get(i_aud));
        let percent = parse_pct_s(get(i_pct))
            .or_else(|| match (pos_pct, aud_pct) {
                (Some(p), Some(a)) => Some((p + a) / 2),
                (Some(p), None) => Some(p),
                (None, Some(a)) => Some(a),
                _ => None,
            })
            .unwrap_or(0);

        let mut category_pct = BTreeMap::new();
        if let Some(v) = pos_pct {
            category_pct.insert("position1".into(), v);
        }
        if let Some(v) = aud_pct {
            category_pct.insert("audio".into(), v);
        }
        if let Some(v) = parse_pct_s(get(i_col)) {
            category_pct.insert("color".into(), v);
        }
        if let Some(v) = parse_pct_s(get(i_img)) {
            category_pct.insert("image".into(), v);
        }

        let mode_short = {
            let m = get(i_mode);
            if !m.is_empty() {
                m.to_string()
            } else {
                format!("D{}B", back)
            }
        };

        out.push(SessionJsonRecord {
            version: 2,
            timestamp: ts.format("%Y-%m-%dT%H:%M:%S").to_string(),
            user: user.to_string(),
            mode_id,
            mode_short,
            back,
            manual,
            session_number: 0,
            jaeggi_scoring,
            ticks,
            trials_total,
            duration_sec,
            lure_chance: 0.125,
            percent,
            no_matches: false,
            tp: get(i_tp).parse::<i32>().unwrap_or(0),
            fp: get(i_fp).parse::<i32>().unwrap_or(0),
            fn_count: get(i_fn).parse::<i32>().unwrap_or(0),
            lure_exposed: 0,
            lure_fooled: 0,
            median_rt_ms: None,
            category_pct,
            trials: Vec::new(),
            source: Some("csv_import".into()),
        });
    }
    (out, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioEngine;
    use crate::config::{default_config_values, AppConfig, ResourcePaths};
    use crate::engine::{StimulusSnapshot, TrialRecord};
    use std::collections::HashMap;

    #[test]
    fn regression_unified_jsonl_migrates_legacy_stats_losslessly_and_idempotently() {
        let dir = std::env::temp_dir().join("bw_rust_unified_migrate_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let legacy_p = dir.join("stats.txt");
        let jsonl_p = dir.join("sessions.jsonl");

        let ts = Local::now().naive_local().format("%Y-%m-%d %H:%M:%S");
        // Include UTF-8 BOM + col 25 == 0 to verify BOM stripping & duration fallback during migration!
        let legacy_content = format!(
            "\u{FEFF}{},D2B,84,2,2,30,20,0,1,90,78,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,0,-1\n",
            ts
        );
        fs::write(&legacy_p, &legacy_content).unwrap();

        // 1st load: imports 1 row into sessions.jsonl
        let s1 = StatsStore::load_unified(&jsonl_p, &legacy_p, "default", 4);
        assert_eq!(s1.migrated_from_legacy, 1);
        assert_eq!(s1.full_history.len(), 1);
        assert_eq!(s1.full_history[0].pos1_pct, Some(90));
        assert_eq!(s1.full_history[0].audio_pct, Some(78));
        assert_eq!(s1.full_history[0].duration_sec, 60);
        assert!(jsonl_p.is_file());
        assert!(legacy_p.is_file(), "Legacy stats.txt must stay untouched as backup");

        // 2nd load: MUST be 100% idempotent (0 duplicate imports!)
        let s2 = StatsStore::load_unified(&jsonl_p, &legacy_p, "default", 4);
        assert_eq!(s2.migrated_from_legacy, 0);
        assert_eq!(s2.full_history.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn regression_retrieve_progress_ignores_neutral_zero_match_rows() {
        let mut store = StatsStore::default();
        let now = Local::now().naive_local();
        for (idx, pct, no_m, pos_p, aud_p) in [
            (1, 40, false, Some(80), Some(64)),
            (2, 40, false, Some(82), None),       // single-channel audio 0-match -> N/A
            (3, 100, true, None, None),           // full 0-match / 0-error -> 100%, N held
        ] {
            store.full_history.push(StatsEntry {
                timestamp: now,
                short_name: "D2B".into(),
                percent: pct,
                no_matches: no_m,
                mode: 2,
                back: 2,
                ticks: 30,
                trials: 20,
                manual: false,
                session_number: idx,
                duration_sec: 60,
                pos1_pct: pos_p,
                audio_pct: aud_p,
                color_pct: None,
                image_pct: None,
                audio2_pct: None,
            });
        }
        let (back, sn, prog) = store.retrieve_progress(2, 2, false, 80, 50, 3, false);
        assert_eq!(back, 2, "100% no_matches session must NOT advance N-Back on reload");
        assert_eq!(sn, 3, "0-match session still counts as a normal completed session");
        assert_eq!(prog, 2, "0-match session preserves prior fallback strikes without adding one");

        // Verify Visual vs Audio daily series skips N/A 0-match channel samples (Approach A)
        let reg = ModeRegistry::build();
        let pts = store.daily_series(Some(2), SessionKind::Standard, Some(7), &reg);
        assert_eq!(pts.len(), 1);
        assert!((pts[0].avg_visual_pct.unwrap() - 81.0).abs() < 0.01);
        assert!((pts[0].avg_audio_pct.unwrap() - 64.0).abs() < 0.01);
    }

    #[test]
    fn regression_unified_jsonl_powers_rt_distribution_error_hotspots_and_replay() {
        let dir = std::env::temp_dir().join("bw_rust_deep_analytics_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jsonl_p = dir.join("sessions.jsonl");
        let legacy_p = dir.join("stats.txt");

        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.25,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let mut sess = GameSession::start(2, 2, 30, 5, false, 1, &cfg, &reg, &res, &audio);

        // 5 trials (2-back):
        // t1: pos=1, aud=5
        // t2: pos=2, aud=6
        // t3: pos=1 (MATCH!), aud=7 -> player hits Pos (520ms)
        // t4: pos=3 (non-match, LURE!), aud=6 (MATCH!) -> player FP on Pos (840ms), hits Audio (710ms)
        // t5: pos=1 (MATCH!), aud=8 -> player MISSES Pos!
        let seq = [(1, 5), (2, 6), (1, 7), (3, 6), (1, 8)];
        for (i, &(p, a)) in seq.iter().enumerate() {
            let mut st = StimulusSnapshot::default();
            st.positions[0] = p;
            st.audio = a;
            let mut inp = HashMap::new();
            inp.insert(Modality::Position1, i == 2 || i == 3);
            inp.insert(Modality::Audio, i == 3);
            let mut rts = HashMap::new();
            if i == 2 {
                rts.insert(Modality::Position1, 520);
            }
            if i == 3 {
                rts.insert(Modality::Position1, 840);
                rts.insert(Modality::Audio, 710);
            }
            sess.records.push(TrialRecord {
                stim: st,
                inputs: inp,
                input_rts_ms: rts,
                lure_modalities: if i == 3 { vec![Modality::Position1] } else { Vec::new() },
                arithmetic_input: None,
            });
        }
        let outcome = sess.evaluate(&cfg, 0);
        let mut store = StatsStore::default();
        store
            .record_session_unified(&jsonl_p, "default", &reg, &sess, &outcome)
            .unwrap();

        // Reload from disk exclusively via unified sessions.jsonl (stats.txt does NOT exist!)
        assert!(!legacy_p.exists(), "Unified mode must NOT create stats.txt");
        let loaded = StatsStore::load_unified(&jsonl_p, &legacy_p, "default", 4);
        assert_eq!(loaded.full_history.len(), 1);
        assert_eq!(loaded.replayable_sessions(Some(2)).len(), 1);

        // Verify ground-truth matches stored for Trial Replay
        let rec = loaded.replayable_sessions(Some(2))[0];
        assert_eq!(rec.trials.len(), 5);
        assert!(rec.trial_matches_at(2).contains(&"position1".to_string()));
        assert!(rec.trial_matches_at(3).contains(&"audio".to_string()));
        assert!(rec.trial_matches_at(4).contains(&"position1".to_string()));

        // Verify RT Distribution
        let rt = loaded.rt_distribution(Some(2), SessionKind::Standard, Some(30));
        assert_eq!(rt.total_samples, 3);
        assert_eq!(rt.p50_ms, Some(710));
        assert_eq!(rt.visual_avg_ms, Some(680)); // (520 + 840) / 2
        assert_eq!(rt.audio_avg_ms, Some(710));

        // Verify 3x3 Spatial Error Hotspots
        let hs = loaded.error_hotspots(Some(2), SessionKind::Standard, Some(30));
        assert_eq!(hs.pos_fp, 1);
        assert_eq!(hs.pos_fn, 1);
        assert_eq!(hs.cells[1].exposures, 2); // t3 (hit) + t5 (miss)
        assert_eq!(hs.cells[1].hits, 1);
        assert_eq!(hs.cells[1].fn_miss, 1);
        assert_eq!(hs.cells[3].exposures, 1); // t4 (FP)
        assert_eq!(hs.cells[3].fp, 1);
        assert_eq!(hs.lure_exposed, 1);
        assert_eq!(hs.lure_fooled, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn regression_post_session_highlights_compute_goal_and_micro_gains() {
        let reg = ModeRegistry::build();
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.2,
        };
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let sess = GameSession::start(2, 3, 30, 20, false, 5, &cfg, &reg, &res, &audio);

        let now = Local::now().naive_local();
        let mut store = StatsStore::default();
        for i in 0..4 {
            store.full_history.push(StatsEntry {
                timestamp: now - Duration::days(1),
                short_name: "D3B".into(),
                mode: 2,
                back: 3,
                percent: 70,
                no_matches: false,
                ticks: 30,
                trials: 20,
                manual: false,
                session_number: i + 1,
                duration_sec: 60,
                pos1_pct: Some(74),
                audio_pct: Some(66),
                color_pct: None,
                image_pct: None,
                audio2_pct: None,
            });
        }
        store.full_history.push(StatsEntry {
            timestamp: now,
            short_name: "D3B".into(),
            mode: 2,
            back: 3,
            percent: 78,
            no_matches: false,
            ticks: 30,
            trials: 20,
            manual: false,
            session_number: 5,
            duration_sec: 60,
            pos1_pct: Some(82),
            audio_pct: Some(74),
            color_pct: None,
            image_pct: None,
            audio2_pct: None,
        });
        store.sessions_today = 5;

        let mut cat = BTreeMap::new();
        cat.insert(Modality::Position1, 82);
        cat.insert(Modality::Audio, 74);
        let outcome = SessionOutcome {
            percent: 78,
            no_matches: false,
            category_percents: cat,
            total_tp: 8,
            total_fp: 1,
            total_fn: 1,
            lure_exposed: 3,
            lure_fooled: 0,
            median_rt_ms: Some(650),
            new_back: 3,
            new_progress: 0,
            headline: "Session #5: 78%".into(),
            detail: String::new(),
            tone: crate::engine::BannerTone::Neutral,
            play_applause: false,
            music_tier: None,
        };

        let msg = store.build_post_session_highlights(2, &outcome, &sess, 80, 5);
        assert!(msg.contains("Daily goal complete (5/5)"), "Got: {}", msg);
        assert!(
            msg.contains("Only 2% away from advancing to 4-Back"),
            "Got: {}",
            msg
        );
    }

    #[test]
    fn regression_cell_name_matches_exact_3x3_grid_mapping() {
        assert_eq!(cell_name(0), "Center");
        assert_eq!(cell_name(1), "Mid-Right");
        assert_eq!(cell_name(2), "Mid-Left");
        assert_eq!(cell_name(3), "Top-Center");
        assert_eq!(cell_name(4), "Top-Right");
        assert_eq!(cell_name(5), "Top-Left");
        assert_eq!(cell_name(6), "Bottom-Center");
        assert_eq!(cell_name(7), "Bottom-Right");
        assert_eq!(cell_name(8), "Bottom-Left");
    }

    fn entry_at(ts: NaiveDateTime, pct: i32, pos1: Option<i32>, audio: Option<i32>) -> StatsEntry {
        StatsEntry {
            timestamp: ts,
            short_name: "D2B".into(),
            percent: pct,
            no_matches: false,
            mode: 2,
            back: 2,
            ticks: 30,
            trials: 20,
            manual: false,
            session_number: 1,
            duration_sec: 60,
            pos1_pct: pos1,
            audio_pct: audio,
            color_pct: None,
            image_pct: None,
            audio2_pct: None,
        }
    }

    #[test]
    fn regression_rollover_hour_unifies_training_day_streak_and_daily_series() {
        let rollover = 4;
        let now = Local::now().naive_local();
        let bucket = training_day(now, rollover);
        // Boundary of the training-day bucket.
        let d = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        assert_eq!(training_day(d.and_hms_opt(3, 59, 59).unwrap(), rollover), d - Duration::days(1));
        assert_eq!(training_day(d.and_hms_opt(4, 0, 0).unwrap(), rollover), d);

        // Pre-rollover session on calendar `bucket` at 02:00 belongs to training day `bucket - 1`.
        // Only training days {bucket-1, bucket-2} are active; calendar-day impl would see 3 days.
        let mut store = StatsStore {
            rollover_hour: rollover,
            ..Default::default()
        };
        store.full_history.push(entry_at(
            bucket.and_hms_opt(2, 0, 0).unwrap(),
            70,
            Some(50),
            Some(80),
        ));
        store.full_history.push(entry_at(
            (bucket - Duration::days(1)).and_hms_opt(12, 0, 0).unwrap(),
            70,
            Some(50),
            Some(80),
        ));
        store.full_history.push(entry_at(
            (bucket - Duration::days(2)).and_hms_opt(12, 0, 0).unwrap(),
            70,
            Some(50),
            Some(80),
        ));
        assert_eq!(store.current_streak_days(), 2, "streak must bucket by ROLLOVER_HOUR");
    }

    #[test]
    fn regression_daily_series_days_limit_is_inclusive() {
        // rollover=0 makes training_day == calendar date, isolating the cutoff off-by-one
        // from any wall-clock hour dependence.
        let today = Local::now().date_naive();
        let mut store = StatsStore {
            rollover_hour: 0,
            ..Default::default()
        };
        for back in 0..8 {
            store.full_history.push(entry_at(
                (today - Duration::days(back)).and_hms_opt(12, 0, 0).unwrap(),
                75,
                Some(70),
                Some(70),
            ));
        }
        let reg = ModeRegistry::build();
        let pts = store.daily_series(None, SessionKind::Standard, Some(7), &reg);
        assert_eq!(pts.len(), 7, "7d range must include exactly 7 calendar days");
        assert_eq!(pts[0].date, today - Duration::days(6));
        assert_eq!(pts[6].date, today);
    }

    #[test]
    fn regression_post_session_highlights_visual_not_masked_by_audio() {
        let cfg = AppConfig {
            raw: default_config_values("default"),
            chance_of_interference: 0.2,
        };
        let reg = ModeRegistry::build();
        let audio = AudioEngine::new(false);
        let res = ResourcePaths::default();
        let sess = GameSession::start(2, 3, 30, 20, false, 5, &cfg, &reg, &res, &audio);

        let now = Local::now().naive_local();
        let mut store = StatsStore::default();
        // Two identical prior rows: prior_slice drops the last, leaving one baseline.
        for _ in 0..2 {
            store.full_history.push(entry_at(now, 60, Some(50), Some(80)));
        }
        let mut cat = BTreeMap::new();
        cat.insert(Modality::Audio, 80); // diff 0 -> no audio hint, but branch is entered
        cat.insert(Modality::Position1, 80); // diff +30 -> must emit Visual hint
        let outcome = SessionOutcome {
            percent: 60,
            no_matches: false,
            category_percents: cat,
            total_tp: 8,
            total_fp: 1,
            total_fn: 1,
            lure_exposed: 0,
            lure_fooled: 0,
            median_rt_ms: None,
            new_back: 3,
            new_progress: 0,
            headline: String::new(),
            detail: String::new(),
            tone: crate::engine::BannerTone::Neutral,
            play_applause: false,
            music_tier: None,
        };
        let msg = store.build_post_session_highlights(2, &outcome, &sess, 80, 5);
        assert!(msg.contains("Visual +30%"), "Visual hint must not be masked by Audio branch: {}", msg);
    }

    #[test]
    fn regression_clear_today_is_in_memory_only_like_python() {
        let mut store = StatsStore::default();
        store.full_history.push(entry_at(Local::now().naive_local(), 75, None, None));
        store.records.push(SessionJsonRecord {
            version: 2,
            timestamp: Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
            user: "default".into(),
            mode_id: 2,
            mode_short: "D2B".into(),
            back: 2,
            manual: false,
            session_number: 1,
            jaeggi_scoring: false,
            ticks: 30,
            trials_total: 20,
            duration_sec: 60,
            lure_chance: 0.125,
            percent: 75,
            no_matches: false,
            tp: 8,
            fp: 1,
            fn_count: 1,
            lure_exposed: 0,
            lure_fooled: 0,
            median_rt_ms: None,
            category_pct: BTreeMap::new(),
            trials: Vec::new(),
            source: None,
        });
        store.sessions_today = 1;
        store.sessions_24h = 1;
        store.today_history.push(entry_at(Local::now().naive_local(), 75, None, None));

        store.clear_today();
        assert_eq!(store.sessions_today, 0);
        assert_eq!(store.sessions_24h, 0);
        assert!(store.today_history.is_empty());
        assert_eq!(store.full_history.len(), 1, "clear matches Python Stats.clear(): in-memory only");
        assert_eq!(store.records.len(), 1, "sessions.jsonl records must not be deleted");
    }

    fn detailed_record_at(ts: NaiveDateTime) -> SessionJsonRecord {
        let raw = format!(
            r#"{{"timestamp":"{}","trials":[{{"t":1,"pos":1,"aud":5}}]}}"#,
            ts.format("%Y-%m-%dT%H:%M:%S")
        );
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn regression_rollover_hour_unifies_heatmap_and_detailed_records() {
        let rollover = 4;
        let now = Local::now().naive_local();
        let today = training_day(now, rollover);
        let mut store = StatsStore {
            rollover_hour: rollover,
            ..Default::default()
        };

        // 02:00 on calendar `today` belongs to training day `today - 1` under rollover=4.
        let early = today.and_hms_opt(2, 0, 0).unwrap();
        // 7d inclusive window is [today - 6, today]; edge is inside, outside is one day too old.
        let edge = (today - Duration::days(6)).and_hms_opt(12, 0, 0).unwrap();
        let outside = (today - Duration::days(7)).and_hms_opt(12, 0, 0).unwrap();

        for ts in [early, edge, outside] {
            store.full_history.push(entry_at(ts, 70, None, None));
            store.records.push(detailed_record_at(ts));
        }

        let hm = store.activity_heatmap(2);
        let count_on = |d: NaiveDate| hm.iter().find(|(x, _)| *x == d).map(|(_, c)| *c).unwrap_or(0);
        assert_eq!(count_on(today - Duration::days(1)), 1, "02:00 session must bucket to prior training day");
        assert_eq!(count_on(today), 0, "02:00 session must not land on today's training day");

        let filtered = store.filter_detailed_records(None, SessionKind::Standard, Some(7));
        assert_eq!(
            filtered.len(),
            2,
            "7d detailed records must use training_day + inclusive cutoff (early + edge, not outside)"
        );
    }

    #[test]
    fn d_prime_matches_log_linear_reference_values() {
        // 5 hits, 1 miss, 1 false alarm, 13 correct rejections -> d' ≈ 2.07
        let dp = d_prime(5, 1, 1, 13);
        assert!(
            (dp - 2.07).abs() < 0.02,
            "expected d' ≈ 2.07, got {}",
            dp
        );
        // Chance performance (equal hit and FA rates) -> d' = 0
        let zero = d_prime(5, 5, 5, 5);
        assert!(zero.abs() < 1e-4, "expected d' ≈ 0, got {}", zero);
        // Perfect rates must remain finite
        let perf = d_prime(6, 0, 0, 14);
        assert!(perf.is_finite() && perf > 2.5, "expected finite high d', got {}", perf);
    }

    #[test]
    fn rolling_median_computes_trailing_window() {
        let vals = [10.0, 90.0, 50.0, 70.0, 30.0];
        let rm = rolling_median(&vals, 3);
        assert_eq!(rm, vec![10.0, 50.0, 50.0, 70.0, 50.0]);
    }

    #[test]
    fn standard_and_manual_are_separated_in_series_records_and_milestones() {
        let now = Local::now().naive_local();
        let mut store = StatsStore::default();
        let mk_rec = |offset_min: i64, back: u32, pct: i32, manual: bool, ticks: i32| {
            let ts = (now - Duration::minutes(offset_min))
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string();
            SessionJsonRecord {
                version: 2,
                timestamp: ts,
                user: "default".into(),
                mode_id: 2,
                mode_short: format!("D{}B", back),
                back,
                manual,
                session_number: if manual { 0 } else { 1 },
                jaeggi_scoring: false,
                ticks,
                trials_total: 24,
                duration_sec: 60,
                lure_chance: 0.125,
                percent: pct,
                no_matches: false,
                tp: 8,
                fp: 1,
                fn_count: 1,
                lure_exposed: 0,
                lure_fooled: 0,
                median_rt_ms: Some(700),
                category_pct: BTreeMap::from([("position1".into(), pct), ("audio".into(), pct)]),
                trials: Vec::new(),
                source: None,
            }
        };
        store.records.push(mk_rec(30, 2, 70, false, 30));
        store.records.push(mk_rec(20, 2, 85, false, 30));
        store.records.push(mk_rec(10, 5, 95, true, 15));
        store.rebuild_derived();

        let reg = ModeRegistry::build();
        let std_daily = store.daily_series(Some(2), SessionKind::Standard, Some(7), &reg);
        assert_eq!(std_daily.len(), 1);
        assert_eq!(std_daily[0].max_back, 2, "Manual 5-back must not leak into Standard daily series");

        let man_daily = store.daily_series(Some(2), SessionKind::Manual, Some(7), &reg);
        assert_eq!(man_daily.len(), 1);
        assert_eq!(man_daily[0].max_back, 5);

        let all_sessions = store.session_series(Some(2), SessionKind::All, Some(7), None);
        assert_eq!(all_sessions.len(), 3);

        let std_recs = store.personal_records(Some(2), SessionKind::Standard);
        assert_eq!(std_recs.len(), 1);
        assert_eq!(std_recs[0].best_pct, Some(85));

        let man_recs = store.personal_records(Some(2), SessionKind::Manual);
        assert_eq!(man_recs.len(), 1);
        assert_eq!(man_recs[0].best_pct, Some(95));
        assert_eq!(man_recs[0].key.ticks, 15);

        let ms = store.milestones(Some(2), 80, 90);
        assert_eq!(ms.len(), 1, "Manual 5-back must not create a Standard milestone");
        assert_eq!(ms[0].back, 2);
        assert_eq!(ms[0].sessions, 2);
        assert!(ms[0].pass_ts.is_some());

        let times = store.time_by_mode(Some(7));
        assert_eq!(times.len(), 1);
        assert_eq!(times[0].standard_secs, 120);
        assert_eq!(times[0].manual_secs, 60);
    }

    #[test]
    fn export_and_import_jsonl_deduplicates_cleanly() {
        let mut store = StatsStore::default();
        let ts = Local::now().naive_local();
        store.records.push(detailed_record_at(ts));
        store.rebuild_derived();

        let csv = store.sessions_csv();
        assert!(csv.lines().count() == 2);
        assert!(csv.contains("pos_dprime"));
        let backup = store.backup_jsonl();
        assert_eq!(backup.lines().count(), 1);

        let tmp = std::env::temp_dir().join(format!(
            "bw_import_test_{}.jsonl",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);
        let mut store2 = StatsStore::default();
        let (a1, s1) = store2.import_jsonl(&tmp, &backup).unwrap();
        assert_eq!((a1, s1), (1, 0));
        let (a2, s2) = store2.import_jsonl(&tmp, &backup).unwrap();
        assert_eq!((a2, s2), (0, 1));
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn rolling_iqr_and_external_import_json_csv() {
        let iqr = rolling_iqr(&[40.0, 60.0, 80.0, 100.0], 4);
        assert_eq!(iqr.len(), 4);
        let (p25, p75) = iqr[3];
        assert!((p25 - 55.0).abs() < 1e-3 && (p75 - 85.0).abs() < 1e-3);

        let tmp = std::env::temp_dir().join(format!(
            "bw_ext_import_test_{}.jsonl",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);
        let mut store = StatsStore::default();

        // iqmaxxing-style JSON backup
        let ext_json = r#"{"sessions":[
            {"timestamp":"2026-12-20T10:00:00","game":"Dual N-Back","n":3,"position":85,"audio":75,"trials":20,"pace":3.0},
            {"timestamp":"2026-12-21T11:30:00","game":"Quad N-Back","n":2,"score":0.82,"manual":true}
        ]}"#;
        let (a1, s1) = store.import_any(&tmp, "iqmaxxing.json", ext_json, "default").unwrap();
        assert_eq!((a1, s1), (2, 0));
        assert_eq!(store.records[0].back, 3);
        assert_eq!(store.records[0].percent, 80);
        assert_eq!(store.records[1].mode_id, 11);
        assert!(store.records[1].manual);

        // External CSV + duplicate of first JSON row
        let ext_csv = "timestamp,game,n,score,position,audio,trials,pace\n\
2026-12-20T10:00:00,dual,3,80,85,75,20,3.0\n\
2026-12-22T09:15:00,dual,3,90,90,90,20,2.5\n";
        let (a2, s2) = store.import_any(&tmp, "history.csv", ext_csv, "default").unwrap();
        assert_eq!((a2, s2), (1, 1));
        assert_eq!(store.records.len(), 3);
        let _ = fs::remove_file(&tmp);
    }
}
