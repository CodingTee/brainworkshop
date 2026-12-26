use iced::widget::{button, column, container, image, row, scrollable, text, Space, Stack};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::modes::{Modality, ModeRegistry};
use crate::stats::{
    cell_name, format_hours, median_f32, rolling_iqr, rolling_median, ConfigKey, DailyPoint,
    ErrorHotspots, RtDistribution, SessionJsonRecord, SessionKind, SessionPoint, StatsStore,
};
use crate::ui::hover::HoverScrubber;
use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartView {
    Level,
    Sessions,
    Modalities,
    Diagnostics,
    Replay,
    Records,
}

impl ChartView {
    pub fn next(self) -> Self {
        match self {
            ChartView::Level => ChartView::Sessions,
            ChartView::Sessions => ChartView::Modalities,
            ChartView::Modalities => ChartView::Diagnostics,
            ChartView::Diagnostics => ChartView::Replay,
            ChartView::Replay => ChartView::Records,
            ChartView::Records => ChartView::Level,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateRange {
    Days7,
    Days30,
    Days90,
    All,
}

impl DateRange {
    pub const ALL: [DateRange; 4] = [
        DateRange::Days7,
        DateRange::Days30,
        DateRange::Days90,
        DateRange::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DateRange::Days7 => "7d",
            DateRange::Days30 => "30d",
            DateRange::Days90 => "90d",
            DateRange::All => "All",
        }
    }

    pub fn limit(self) -> Option<usize> {
        match self {
            DateRange::Days7 => Some(7),
            DateRange::Days30 => Some(30),
            DateRange::Days90 => Some(90),
            DateRange::All => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum GraphMsg {
    SetView(ChartView),
    SetMode(Option<u32>),
    SetRange(DateRange),
    SetKind(SessionKind),
    SetConfig(Option<ConfigKey>),
    HoverPoint(Option<usize>),
    SelectReplaySession(usize),
    SelectReplayTrial(usize),
    StepReplayTrial(i32),
    ExportSessionsCsv,
    ExportTrialsCsv,
    ExportBackup,
    ImportBackups,
    OpenDataFolder,
    CopyTodayLog,
    Close,
}

#[derive(Debug, Clone)]
pub struct GraphState {
    pub chart_view: ChartView,
    pub mode_filter: Option<u32>,
    pub range: DateRange,
    /// Standard / Manual / All. Trend analytics default to the session type currently in use.
    pub kind: SessionKind,
    /// Optional configuration filter for the per-session chart (especially useful for Manual play).
    pub config_filter: Option<ConfigKey>,
    pub hover_idx: Option<usize>,
    pub replay_session_idx: usize,
    pub replay_trial_idx: usize,
    /// Result line from the last export / import / copy action.
    pub status: Option<String>,
}

impl GraphState {
    pub fn new(initial_mode: u32, manual: bool) -> Self {
        Self {
            chart_view: if manual { ChartView::Sessions } else { ChartView::Level },
            mode_filter: Some(initial_mode),
            range: DateRange::Days30,
            kind: if manual { SessionKind::Manual } else { SessionKind::Standard },
            config_filter: None,
            hover_idx: None,
            replay_session_idx: 0,
            replay_trial_idx: 0,
            status: None,
        }
    }
}

/// Thresholds needed by the analytics views.
#[derive(Debug, Clone, Copy)]
pub struct GraphThresholds {
    /// Effective advance threshold for the active scoring (dashed line on % charts).
    pub adv_th: i32,
    /// Effective fallback threshold.
    pub flb_th: i32,
    /// Advance threshold for normal scoring (first-pass milestones).
    pub adv_std: i32,
    /// Advance threshold for Jaeggi scoring (first-pass milestones).
    pub adv_jaeggi: i32,
}

const COL_AUDIO_LIGHT: Color = Color::from_rgb(217.0 / 255.0, 119.0 / 255.0, 6.0 / 255.0);
const COL_AUDIO_DARK: Color = Color::from_rgb(251.0 / 255.0, 191.0 / 255.0, 36.0 / 255.0);
const COL_COLOR_MOD: Color = Color::from_rgb(16.0 / 255.0, 185.0 / 255.0, 129.0 / 255.0);
const COL_IMAGE_MOD: Color = Color::from_rgb(139.0 / 255.0, 92.0 / 255.0, 246.0 / 255.0);
const COL_AUDIO2_MOD: Color = Color::from_rgb(236.0 / 255.0, 72.0 / 255.0, 153.0 / 255.0);

/// Horizontal plot padding of the rasterized charts as a fraction of their width.
const PLOT_PAD_FRAC: f32 = 32.0 / 1960.0;
/// Rolling median window for the per-session chart (one session is a noisy reading).
const MEDIAN_WINDOW: usize = 10;

pub fn view<'a>(
    state: &'a GraphState,
    stats: &'a StatsStore,
    modes: &'a ModeRegistry,
    th: GraphThresholds,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    let adv_th = th.adv_th;
    let flb_th = th.flb_th;
    let points = stats.daily_series(state.mode_filter, state.kind, state.range.limit(), modes);
    let series = stats.session_series(
        state.mode_filter,
        state.kind,
        state.range.limit(),
        state.config_filter.as_ref(),
    );
    let total_sessions: u32 = points.iter().map(|p| p.sessions).sum();
    let peak_back: u32 = points.iter().map(|p| p.max_back).max().unwrap_or(0);
    let streak = stats.current_streak_days();

    let vis_vals: Vec<f32> = points.iter().filter_map(|p| p.avg_visual_pct).collect();
    let aud_vals: Vec<f32> = points.iter().filter_map(|p| p.avg_audio_pct).collect();
    let vis_avg = if vis_vals.is_empty() {
        None
    } else {
        Some(vis_vals.iter().sum::<f32>() / vis_vals.len() as f32)
    };
    let aud_avg = if aud_vals.is_empty() {
        None
    } else {
        Some(aud_vals.iter().sum::<f32>() / aud_vals.len() as f32)
    };

    let mean = |v: Vec<f32>| -> Option<f32> {
        if v.is_empty() {
            None
        } else {
            Some(v.iter().sum::<f32>() / v.len() as f32)
        }
    };
    let d_pos_avg = mean(series.iter().filter_map(|p| p.d_pos).collect());
    let d_aud_avg = mean(series.iter().filter_map(|p| p.d_aud).collect());
    let scored: Vec<f32> = series
        .iter()
        .filter(|p| !p.no_matches)
        .map(|p| p.percent as f32)
        .collect();
    let median10 = median_f32(&scored[scored.len().saturating_sub(MEDIAN_WINDOW)..]);

    let audio_col = pal.channel_audio;
    let visual_col = pal.channel_visual;

    // Header with 6-view switcher
    let tab = |label: &'static str, v: ChartView| {
        button(text(label).size(12))
            .padding([6, 11])
            .style(theme::chip_btn_style(pal, state.chart_view == v, 6.0))
            .on_press(GraphMsg::SetView(v))
    };
    let view_tabs = container(
        row![
            tab("Daily", ChartView::Level),
            tab("Per Session", ChartView::Sessions),
            tab("Visual vs Audio", ChartView::Modalities),
            tab("Diagnostics", ChartView::Diagnostics),
            tab("Trial Replay", ChartView::Replay),
            tab("Records & Data", ChartView::Records),
        ]
        .spacing(4),
    )
    .padding(3)
    .style(theme::subtle_card_style(pal, 8.0));

    let header = container(
        row![
            column![
                text("Progress & Analytics").size(19).color(pal.text),
                text("Per-session trends, d′, records, RT distribution, error hotspots & trial replay.")
                    .size(11.5)
                    .color(pal.text_muted),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            view_tabs,
            button(text("Close (Esc)").size(12.5))
                .padding([7, 14])
                .style(theme::secondary_btn_style(pal, 6.0))
                .on_press(GraphMsg::Close),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([12, 22])
    .width(Length::Fill)
    .style(theme::surface_bar_style(pal));

    // Mode filter pills + Session-type pills + Range pills
    let mut mode_pills = row![button(text("All Modes").size(12))
        .padding([6, 12])
        .style(theme::chip_btn_style(pal, state.mode_filter.is_none(), 6.0))
        .on_press(GraphMsg::SetMode(None))]
    .spacing(6);

    let mut rec_modes = stats.recorded_modes();
    if let Some(m) = state.mode_filter {
        if !rec_modes.contains(&m) {
            rec_modes.insert(0, m);
        }
    }
    for m in rec_modes {
        let lbl = modes.get(m).short_name.clone();
        mode_pills = mode_pills.push(
            button(text(format!("{}NB", lbl)).size(12))
                .padding([6, 12])
                .style(theme::chip_btn_style(pal, state.mode_filter == Some(m), 6.0))
                .on_press(GraphMsg::SetMode(Some(m))),
        );
    }

    let mut kind_pills = row![].spacing(4);
    for k in SessionKind::ALL {
        kind_pills = kind_pills.push(
            button(text(k.label()).size(12))
                .padding([6, 12])
                .style(theme::chip_btn_style(pal, state.kind == k, 6.0))
                .on_press(GraphMsg::SetKind(k)),
        );
    }

    let mut range_pills = row![].spacing(4);
    for r in DateRange::ALL {
        range_pills = range_pills.push(
            button(text(r.label()).size(12))
                .padding([6, 12])
                .style(theme::chip_btn_style(pal, state.range == r, 6.0))
                .on_press(GraphMsg::SetRange(r)),
        );
    }

    let filter_bar = row![
        scrollable(mode_pills)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Length::Fill),
        container(kind_pills)
            .padding(2)
            .style(theme::subtle_card_style(pal, 8.0)),
        range_pills,
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    // KPI Summary Cards
    let fmt_d = |v: Option<f32>| v.map(|x| format!("{:.2}", x)).unwrap_or_else(|| "-".into());
    let kpis = row![
        kpi_card("SESSIONS", total_sessions.to_string(), pal.text, pal),
        kpi_card(
            "PEAK N-BACK",
            if peak_back > 0 { format!("{}-Back", peak_back) } else { "-".into() },
            pal.text,
            pal,
        ),
        kpi_card(
            "LAST-10 MEDIAN",
            median10.map(|v| format!("{:.0}%", v)).unwrap_or_else(|| "-".into()),
            pal.accent,
            pal,
        ),
        kpi_card(
            "VISUAL AVG",
            vis_avg.map(|v| format!("{:.0}%", v)).unwrap_or_else(|| "-".into()),
            visual_col,
            pal,
        ),
        kpi_card(
            "AUDIO AVG",
            aud_avg.map(|v| format!("{:.0}%", v)).unwrap_or_else(|| "-".into()),
            audio_col,
            pal,
        ),
        kpi_card(
            "d′ POS / AUD",
            format!("{} / {}", fmt_d(d_pos_avg), fmt_d(d_aud_avg)),
            pal.text,
            pal,
        ),
        kpi_card(
            "STREAK",
            format!("{} day{}", streak, if streak == 1 { "" } else { "s" }),
            if streak > 0 { pal.ok } else { pal.text_muted },
            pal,
        ),
    ]
    .spacing(10)
    .width(Length::Fill);

    let body: Element<'a, GraphMsg> = match state.chart_view {
        ChartView::Level | ChartView::Modalities => {
            let has_color = points.iter().any(|p| p.avg_color_pct.is_some());
            let has_image = points.iter().any(|p| p.avg_image_pct.is_some());
            let has_audio2 = points.iter().any(|p| p.avg_audio2_pct.is_some());
            let hover = state.hover_idx.filter(|&i| i < points.len());

            let legend_row: Element<'a, GraphMsg> = match state.chart_view {
                ChartView::Level => row![
                    text("N-BACK PROGRESSION (DAILY)").size(11).color(pal.text_muted),
                    Space::with_width(Length::Fill),
                    legend_dot(pal.accent, "Daily Avg N", pal),
                    legend_dot(pal.chart_max, "Daily Max N", pal),
                    legend_dot(
                        Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.30),
                        "Session Volume",
                        pal
                    ),
                ]
                .spacing(14)
                .align_y(Alignment::Center)
                .into(),
                _ => {
                    let mut lr = row![
                        text("SENSORY ACCURACY BREAKDOWN (0-100%)")
                            .size(11)
                            .color(pal.text_muted),
                        Space::with_width(Length::Fill),
                        legend_dot(visual_col, "Visual (Position)", pal),
                        legend_dot(audio_col, "Audio", pal),
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center);
                    if has_color {
                        lr = lr.push(legend_dot(COL_COLOR_MOD, "Color", pal));
                    }
                    if has_image {
                        lr = lr.push(legend_dot(COL_IMAGE_MOD, "Image", pal));
                    }
                    if has_audio2 {
                        lr = lr.push(legend_dot(COL_AUDIO2_MOD, "Audio 2", pal));
                    }
                    lr.into()
                }
            };

            let hover_text = hover.map(|i| daily_readout(state.chart_view, &points[i]));
            let chart_content =
                build_chart_card(state.chart_view, points, hover, pal, audio_col, adv_th, flb_th);

            let (insight_lbl, insight_text) = match hover_text {
                Some(ht) => ("HOVERED DAY", ht),
                None => ("INSIGHTS", build_insights_summary(vis_avg, aud_avg, stats)),
            };
            let insight_card = container(
                row![
                    text(insight_lbl).size(10.5).color(pal.accent),
                    text(insight_text).size(12).color(pal.text_secondary),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::subtle_card_style(pal, 8.0));

            let mut col = column![filter_bar, kpis, legend_row, chart_content, insight_card]
                .spacing(10)
                .padding([14, 22])
                .width(Length::Fill)
                .height(Length::Fill);

            if state.chart_view == ChartView::Level {
                col = col.push(view_activity_heatmap(stats, pal));
            }
            col.into()
        }
        ChartView::Sessions => {
            let mut col = column![filter_bar, kpis]
                .spacing(10)
                .padding([14, 22])
                .width(Length::Fill)
                .height(Length::Fill);
            if state.kind != SessionKind::Standard {
                col = col.push(view_config_pills(state, stats, pal));
            }
            col = col.push(view_session_charts(&series, state.hover_idx, pal, adv_th, flb_th));
            col.into()
        }
        ChartView::Diagnostics => {
            let rt_dist = stats.rt_distribution(state.mode_filter, state.kind, state.range.limit());
            let hotspots = stats.error_hotspots(state.mode_filter, state.kind, state.range.limit());
            column![
                filter_bar,
                view_diagnostics_panel(&rt_dist, &hotspots, pal),
            ]
            .spacing(12)
            .padding([14, 22])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
        ChartView::Replay => {
            let sessions = stats.replayable_sessions(state.mode_filter);
            column![
                filter_bar,
                view_replay_panel(&sessions, state, modes, pal),
            ]
            .spacing(10)
            .padding([14, 22])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
        ChartView::Records => column![filter_bar, view_records_panel(state, stats, modes, th, pal)]
            .spacing(10)
            .padding([14, 22])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    };

    container(column![header, body].width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::bg_style(pal))
        .into()
}

fn daily_readout(view: ChartView, pt: &DailyPoint) -> String {
    let mut s = format!(
        "{}  ·  {} session{}",
        pt.date.format("%Y-%m-%d"),
        pt.sessions,
        if pt.sessions == 1 { "" } else { "s" }
    );
    match view {
        ChartView::Level => {
            s.push_str(&format!(
                "  ·  Avg {:.2}-Back  ·  Max {}-Back  ·  Avg Score {:.0}%",
                pt.avg_back, pt.max_back, pt.avg_percent
            ));
        }
        _ => {
            if let Some(v) = pt.avg_visual_pct {
                s.push_str(&format!("  ·  Visual {:.0}%", v));
            }
            if let Some(a) = pt.avg_audio_pct {
                s.push_str(&format!("  ·  Audio {:.0}%", a));
            }
            if let Some(c) = pt.avg_color_pct {
                s.push_str(&format!("  ·  Color {:.0}%", c));
            }
            if let Some(im) = pt.avg_image_pct {
                s.push_str(&format!("  ·  Image {:.0}%", im));
            }
            if let Some(a2) = pt.avg_audio2_pct {
                s.push_str(&format!("  ·  Audio 2 {:.0}%", a2));
            }
        }
    }
    s
}

// ============================================================================
// Per-Session view: score per run + rolling median + per-stream dots, N-level strip,
// hover read-out of individual values.
// ============================================================================

fn view_config_pills<'a>(state: &'a GraphState, stats: &'a StatsStore, pal: Palette) -> Element<'a, GraphMsg> {
    let configs = stats.personal_records(state.mode_filter, state.kind);
    let mut pills = row![button(text("All configurations").size(11.5))
        .padding([5, 10])
        .style(theme::chip_btn_style(pal, state.config_filter.is_none(), 6.0))
        .on_press(GraphMsg::SetConfig(None))]
    .spacing(6);
    for c in configs.into_iter().take(16) {
        let selected = state.config_filter.as_ref() == Some(&c.key);
        let mut lbl = c.key.short_label();
        if c.key.manual && state.kind == SessionKind::All {
            lbl = format!("M · {}", lbl);
        }
        pills = pills.push(
            button(text(format!("{}  ({})", lbl, c.sessions)).size(11.5))
                .padding([5, 10])
                .style(theme::chip_btn_style(pal, selected, 6.0))
                .on_press(GraphMsg::SetConfig(Some(c.key))),
        );
    }
    row![
        text("CONFIG").size(10.5).color(pal.text_muted),
        scrollable(pills)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

fn session_readout(pts: &[SessionPoint], median: &[f32], idx: usize) -> String {
    let p = &pts[idx];
    let mut s = format!(
        "#{}  ·  {}  ·  {}-Back  ·  Score {}%",
        idx + 1,
        p.ts.format("%Y-%m-%d %H:%M"),
        p.back,
        p.percent
    );
    if p.no_matches {
        s.push_str(" (no matches)");
    }
    if let Some(v) = p.pos_pct {
        s.push_str(&format!("  ·  Position {}%", v));
        if let Some(d) = p.d_pos {
            s.push_str(&format!(" (d′ {:.2})", d));
        }
    }
    if let Some(v) = p.aud_pct {
        s.push_str(&format!("  ·  Audio {}%", v));
        if let Some(d) = p.d_aud {
            s.push_str(&format!(" (d′ {:.2})", d));
        }
    }
    if let Some(v) = p.col_pct {
        s.push_str(&format!("  ·  Color {}%", v));
        if let Some(d) = p.d_col {
            s.push_str(&format!(" (d′ {:.2})", d));
        }
    }
    if let Some(v) = p.img_pct {
        s.push_str(&format!("  ·  Image {}%", v));
        if let Some(d) = p.d_img {
            s.push_str(&format!(" (d′ {:.2})", d));
        }
    }
    if let Some(v) = p.aud2_pct {
        s.push_str(&format!("  ·  Audio 2 {}%", v));
        if let Some(d) = p.d_aud2 {
            s.push_str(&format!(" (d′ {:.2})", d));
        }
    }
    if let Some(m) = median.get(idx) {
        s.push_str(&format!("  ·  Median({}) {:.0}%", MEDIAN_WINDOW, m));
    }
    s.push_str(&format!("  ·  {:.1}s · {} trials", p.key.ticks as f32 / 10.0, p.key.trials));
    if p.manual {
        s.push_str("  ·  Manual");
    }
    s
}

fn x_axis_labels<'a>(dates: Vec<String>, pal: Palette) -> Element<'a, GraphMsg> {
    let n_pts = dates.len();
    let mut x_row = row![].width(Length::Fill).align_y(Alignment::Center);
    if n_pts == 0 {
        return x_row.into();
    }
    let label_step = (n_pts / 7).max(1);
    let mut shown: Vec<usize> = (0..n_pts)
        .filter(|&i| i % label_step == 0 || i == n_pts - 1)
        .collect();
    if shown.len() > 2 {
        let len = shown.len();
        if shown[len - 1] - shown[len - 2] < label_step.div_ceil(2) {
            shown.remove(len - 2);
        }
    }
    if shown.len() == 1 {
        x_row = x_row
            .push(Space::with_width(Length::Fill))
            .push(text(dates[shown[0]].clone()).size(11).color(pal.text_muted))
            .push(Space::with_width(Length::Fill));
    } else {
        for (pos, &idx) in shown.iter().enumerate() {
            if pos > 0 {
                x_row = x_row.push(Space::with_width(Length::Fill));
            }
            x_row = x_row.push(text(dates[idx].clone()).size(11).color(pal.text_muted));
        }
    }
    x_row.into()
}

fn y_axis_labels<'a>(labels: Vec<String>, pal: Palette) -> Element<'a, GraphMsg> {
    let mut y_col = column![]
        .height(Length::Fill)
        .width(Length::Fixed(38.0))
        .align_x(Alignment::End);
    for (idx, lbl) in labels.into_iter().enumerate() {
        if idx > 0 {
            y_col = y_col.push(Space::with_height(Length::Fill));
        }
        y_col = y_col.push(text(lbl).size(11).color(pal.text_muted));
    }
    y_col.into()
}

/// Rasterized plot with a hover scrubber stacked on top.
fn hover_plot<'a>(
    pw: u32,
    ph: u32,
    rgba: Vec<u8>,
    count: usize,
    hover: Option<usize>,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    let img = image::Image::new(image::Handle::from_rgba(pw, ph, rgba))
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Fill);
    let guide = Color::from_rgba(pal.text.r, pal.text.g, pal.text.b, 0.45);
    Stack::new()
        .push(img)
        .push(HoverScrubber::new(count, PLOT_PAD_FRAC, hover, guide, GraphMsg::HoverPoint))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_session_charts<'a>(
    pts: &[SessionPoint],
    hover: Option<usize>,
    pal: Palette,
    adv_th: i32,
    flb_th: i32,
) -> Element<'a, GraphMsg> {
    if pts.is_empty() {
        return container(
            container(
                text("No sessions recorded for this mode, session type & range.")
                    .size(13.5)
                    .color(pal.text_muted),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(theme::card_style(pal, 10.0))
        .into();
    }

    let n = pts.len();
    let hover = hover.filter(|&i| i < n);
    let scores: Vec<f32> = pts.iter().map(|p| p.percent as f32).collect();
    let median = rolling_median(&scores, MEDIAN_WINDOW);
    let iqr = rolling_iqr(&scores, MEDIAN_WINDOW);
    let readout_idx = hover.unwrap_or(n - 1);
    let readout = session_readout(pts, &median, readout_idx);

    let legend = row![
        text(if hover.is_some() { "HOVERED SESSION" } else { "LATEST SESSION" })
            .size(10.5)
            .color(pal.accent),
        text(readout).size(12).color(pal.text_secondary),
        Space::with_width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let has_col = pts.iter().any(|p| p.col_pct.is_some());
    let has_img = pts.iter().any(|p| p.img_pct.is_some());
    let has_aud2 = pts.iter().any(|p| p.aud2_pct.is_some());
    let mut key_row = row![
        text("SCORE PER SESSION (0-100%)").size(11).color(pal.text_muted),
        Space::with_width(Length::Fill),
        legend_dot(pal.accent, "Session score", pal),
        legend_dot(pal.chart_max, "Rolling median (10)", pal),
        legend_dot(
            Color::from_rgba(pal.chart_max.r, pal.chart_max.g, pal.chart_max.b, 0.28),
            "IQR (P25-P75)",
            pal
        ),
        legend_dot(pal.channel_visual, "Position", pal),
        legend_dot(pal.channel_audio, "Audio", pal),
    ]
    .spacing(14)
    .align_y(Alignment::Center);
    if has_col {
        key_row = key_row.push(legend_dot(COL_COLOR_MOD, "Color", pal));
    }
    if has_img {
        key_row = key_row.push(legend_dot(COL_IMAGE_MOD, "Image", pal));
    }
    if has_aud2 {
        key_row = key_row.push(legend_dot(COL_AUDIO2_MOD, "Audio 2", pal));
    }

    let dates: Vec<String> = pts.iter().map(|p| p.ts.format("%m/%d").to_string()).collect();

    // Score chart
    let (pw, ph, scale) = (1960u32, 640u32, 2.0_f32);
    let rgba = render_session_plot_rgba(pw, ph, scale, pts, &median, &iqr, pal, adv_th, flb_th);
    let score_upper = row![
        y_axis_labels(
            vec!["100%".into(), "75%".into(), "50%".into(), "25%".into(), "0%".into()],
            pal
        ),
        hover_plot(pw, ph, rgba, n, hover, pal),
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill);

    let score_card = container(
        column![
            key_row,
            score_upper,
            row![Space::with_width(Length::Fixed(46.0)), x_axis_labels(dates, pal)]
                .width(Length::Fill)
                .padding([0, 4]),
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding([12, 18])
    .width(Length::Fill)
    .height(Length::FillPortion(3))
    .style(theme::card_style(pal, 10.0));

    // N-level strip
    let max_b = pts.iter().map(|p| p.back).max().unwrap_or(1);
    let step = (((max_b + 1) as f32) / 4.0).ceil().max(1.0) as u32;
    let top = step * 4;
    let n_labels: Vec<String> = (0..=4).rev().map(|i| format!("{}", i * step)).collect();
    let (spw, sph) = (1960u32, 300u32);
    let strip_rgba = render_n_strip_rgba(spw, sph, scale, pts, top as f32, pal);
    let strip_card = container(
        column![
            row![
                text("N-BACK LEVEL PER SESSION").size(11).color(pal.text_muted),
                Space::with_width(Length::Fill),
                legend_dot(pal.accent, "Standard", pal),
                legend_dot(pal.violet, "Manual", pal),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
            row![y_axis_labels(n_labels, pal), hover_plot(spw, sph, strip_rgba, n, hover, pal)]
                .spacing(8)
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding([12, 18])
    .width(Length::Fill)
    .height(Length::FillPortion(1))
    .style(theme::card_style(pal, 10.0));

    let hint = text(
        "Hover a chart to read any session. One session is a noisy reading: judge progress by the rolling median.",
    )
    .size(11)
    .color(pal.text_muted);

    column![
        container(legend)
            .padding([9, 14])
            .width(Length::Fill)
            .style(theme::subtle_card_style(pal, 8.0)),
        score_card,
        strip_card,
        hint,
    ]
    .spacing(10)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn render_session_plot_rgba(
    pw: u32,
    ph: u32,
    scale: f32,
    pts: &[SessionPoint],
    median: &[f32],
    iqr: &[(f32, f32)],
    pal: Palette,
    adv_th: i32,
    flb_th: i32,
) -> Vec<u8> {
    let mut buf = PixelBuf::new(pw, ph);
    let w = pw as f32;
    let h = ph as f32;
    let pad_l = 16.0 * scale;
    let pad_r = 16.0 * scale;
    let pad_t = 7.0 * scale;
    let pad_b = 7.0 * scale;
    let cw = (w - pad_l - pad_r).max(20.0);
    let ch = (h - pad_t - pad_b).max(20.0);
    let y_for = |pct: f32| -> f32 { pad_t + ch * (1.0 - (pct / 100.0).clamp(0.0, 1.0)) };
    let n = pts.len();
    let x_for = |idx: usize| -> f32 {
        if n <= 1 {
            pad_l + cw * 0.5
        } else {
            pad_l + cw * (idx as f32 / (n - 1) as f32)
        }
    };

    for pct in [0, 25, 50, 75, 100] {
        buf.draw_hline(pad_l, pad_l + cw, y_for(pct as f32), 1.0 * scale, pal.hairline);
    }
    if (1..=100).contains(&adv_th) {
        buf.draw_dashed_hline(
            pad_l,
            pad_l + cw,
            y_for(adv_th as f32),
            1.2 * scale,
            6.0 * scale,
            5.0 * scale,
            Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.48),
        );
    }
    if (1..=100).contains(&flb_th) {
        buf.draw_dashed_hline(
            pad_l,
            pad_l + cw,
            y_for(flb_th as f32),
            1.2 * scale,
            6.0 * scale,
            5.0 * scale,
            Color::from_rgba(pal.danger.r, pal.danger.g, pal.danger.b, 0.38),
        );
    }

    // Shaded P25-P75 interquartile volatility band behind the lines
    let band_col = Color::from_rgba(pal.chart_max.r, pal.chart_max.g, pal.chart_max.b, 0.14);
    for i in 1..iqr.len().min(n) {
        let x0 = x_for(i - 1);
        let x1 = x_for(i);
        let y0_top = y_for(iqr[i - 1].1);
        let y0_bot = y_for(iqr[i - 1].0);
        let y1_top = y_for(iqr[i].1);
        let y1_bot = y_for(iqr[i].0);
        let span = (x1 - x0).max(1.0);
        let ix0 = x0.floor() as i32;
        let ix1 = x1.ceil() as i32;
        for ix in ix0..ix1 {
            let t = ((ix as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let yt = y0_top + (y1_top - y0_top) * t;
            let yb = y0_bot + (y1_bot - y0_bot) * t;
            if yb > yt {
                buf.fill_rect(ix as f32, yt, 1.0, yb - yt, band_col);
            }
        }
    }

    let dense = n > 120;
    let dot_r = if dense { 1.8 } else if n > 50 { 2.4 } else { 3.0 } * scale;
    let vis_c = Color::from_rgba(pal.channel_visual.r, pal.channel_visual.g, pal.channel_visual.b, 0.50);
    let aud_c = Color::from_rgba(pal.channel_audio.r, pal.channel_audio.g, pal.channel_audio.b, 0.50);
    let col_c = Color::from_rgba(COL_COLOR_MOD.r, COL_COLOR_MOD.g, COL_COLOR_MOD.b, 0.55);
    let img_c = Color::from_rgba(COL_IMAGE_MOD.r, COL_IMAGE_MOD.g, COL_IMAGE_MOD.b, 0.55);
    let aud2_c = Color::from_rgba(COL_AUDIO2_MOD.r, COL_AUDIO2_MOD.g, COL_AUDIO2_MOD.b, 0.55);
    for (i, p) in pts.iter().enumerate() {
        let x = x_for(i);
        if let Some(v) = p.pos_pct {
            buf.fill_circle(x - dot_r * 0.6, y_for(v as f32), dot_r, vis_c);
        }
        if let Some(a) = p.aud_pct {
            buf.fill_circle(x + dot_r * 0.6, y_for(a as f32), dot_r, aud_c);
        }
        if let Some(c) = p.col_pct {
            buf.fill_circle(x - dot_r * 0.3, y_for(c as f32), dot_r, col_c);
        }
        if let Some(im) = p.img_pct {
            buf.fill_circle(x + dot_r * 0.3, y_for(im as f32), dot_r, img_c);
        }
        if let Some(a2) = p.aud2_pct {
            buf.fill_circle(x, y_for(a2 as f32), dot_r, aud2_c);
        }
    }

    let score_line = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.45);
    for i in 1..n {
        buf.draw_segment(
            x_for(i - 1),
            y_for(pts[i - 1].percent as f32),
            x_for(i),
            y_for(pts[i].percent as f32),
            1.4 * scale,
            score_line,
        );
    }
    for i in 1..median.len().min(n) {
        buf.draw_segment(
            x_for(i - 1),
            y_for(median[i - 1]),
            x_for(i),
            y_for(median[i]),
            3.0 * scale,
            pal.chart_max,
        );
    }

    let marker_r = if dense { 2.2 } else { 3.6 } * scale;
    for (i, p) in pts.iter().enumerate() {
        let x = x_for(i);
        let y = y_for(p.percent as f32);
        let col = if p.no_matches {
            pal.text_muted
        } else if p.percent >= adv_th {
            pal.ok
        } else if p.percent < flb_th {
            pal.danger
        } else {
            pal.accent
        };
        buf.fill_circle(x, y, marker_r + 1.2 * scale, pal.surface);
        buf.fill_circle(x, y, marker_r, col);
    }
    buf.data
}

fn render_n_strip_rgba(pw: u32, ph: u32, scale: f32, pts: &[SessionPoint], top: f32, pal: Palette) -> Vec<u8> {
    let mut buf = PixelBuf::new(pw, ph);
    let w = pw as f32;
    let h = ph as f32;
    let pad_l = 16.0 * scale;
    let pad_r = 16.0 * scale;
    let pad_t = 7.0 * scale;
    let pad_b = 7.0 * scale;
    let cw = (w - pad_l - pad_r).max(20.0);
    let ch = (h - pad_t - pad_b).max(20.0);
    let top = top.max(1.0);
    let y_for = |v: f32| -> f32 { pad_t + ch * (1.0 - (v / top).clamp(0.0, 1.0)) };
    let n = pts.len();
    let x_for = |idx: usize| -> f32 {
        if n <= 1 {
            pad_l + cw * 0.5
        } else {
            pad_l + cw * (idx as f32 / (n - 1) as f32)
        }
    };

    for i in 0..=4 {
        buf.draw_hline(pad_l, pad_l + cw, y_for(top * i as f32 / 4.0), 1.0 * scale, pal.hairline);
    }

    let area = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.12);
    for i in 0..n.saturating_sub(1) {
        let x0 = x_for(i);
        let x1 = x_for(i + 1);
        let y = y_for(pts[i].back as f32);
        buf.fill_rect(x0, y, x1 - x0, pad_t + ch - y, area);
        buf.draw_segment(x0, y, x1, y, 2.2 * scale, pal.accent);
        let y_next = y_for(pts[i + 1].back as f32);
        if (y_next - y).abs() > 0.5 {
            buf.draw_segment(x1, y, x1, y_next, 2.2 * scale, pal.accent);
        }
    }
    let r = if n > 120 { 1.8 } else { 3.0 } * scale;
    for (i, p) in pts.iter().enumerate() {
        let col = if p.manual { pal.violet } else { pal.accent };
        let x = x_for(i);
        let y = y_for(p.back as f32);
        buf.fill_circle(x, y, r + 1.0 * scale, pal.surface);
        buf.fill_circle(x, y, r, col);
    }
    buf.data
}

// ============================================================================
// Records & Data view: personal bests per configuration, first-pass milestones,
// time trained, export / import.
// ============================================================================

fn table_cell<'a>(s: String, portion: u16, col: Color) -> Element<'a, GraphMsg> {
    container(text(s).size(12).color(col))
        .width(Length::FillPortion(portion))
        .into()
}

fn table_head<'a>(cols: &[(&'static str, u16)], pal: Palette) -> Element<'a, GraphMsg> {
    let mut r = row![].spacing(8);
    for &(label, portion) in cols {
        r = r.push(
            container(text(label).size(10).color(pal.text_muted)).width(Length::FillPortion(portion)),
        );
    }
    r.into()
}

fn section_card<'a>(
    title: String,
    subtitle: &'static str,
    content: Element<'a, GraphMsg>,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    container(
        column![
            row![
                text(title).size(11).color(pal.accent),
                Space::with_width(Length::Fill),
                text(subtitle).size(10.5).color(pal.text_muted),
            ]
            .align_y(Alignment::Center),
            content,
        ]
        .spacing(10),
    )
    .padding([12, 16])
    .width(Length::Fill)
    .style(theme::card_style(pal, 10.0))
    .into()
}

fn view_records_panel<'a>(
    state: &'a GraphState,
    stats: &'a StatsStore,
    modes: &'a ModeRegistry,
    th: GraphThresholds,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    // ---- Personal bests per configuration ----
    let recs = stats.personal_records(state.mode_filter, state.kind);
    let best_cols = [
        ("CONFIGURATION", 5u16),
        ("TYPE", 1),
        ("SESSIONS", 1),
        ("BEST", 1),
        ("MEDIAN (LAST 10)", 2),
        ("TIME", 1),
        ("LAST PLAYED", 2),
    ];
    let mut best_rows = column![table_head(&best_cols, pal)].spacing(6);
    if recs.is_empty() {
        best_rows = best_rows.push(text("No sessions for this filter yet.").size(12).color(pal.text_muted));
    }
    for r in recs.iter().take(40) {
        let best = r
            .best_pct
            .map(|b| format!("{}%", b))
            .unwrap_or_else(|| "-".into());
        let best_col = match r.best_pct {
            Some(b) if b >= th.adv_th => pal.ok,
            Some(_) => pal.text,
            None => pal.text_muted,
        };
        best_rows = best_rows.push(
            row![
                table_cell(r.key.label(modes), 5, pal.text),
                table_cell(
                    if r.key.manual { "Manual".into() } else { "Standard".into() },
                    1,
                    if r.key.manual { pal.violet } else { pal.text_secondary }
                ),
                table_cell(r.sessions.to_string(), 1, pal.text_secondary),
                table_cell(best, 1, best_col),
                table_cell(
                    r.median_last10.map(|m| format!("{:.0}%", m)).unwrap_or_else(|| "-".into()),
                    2,
                    pal.accent
                ),
                table_cell(format_hours(r.total_secs), 1, pal.text_secondary),
                table_cell(r.last_ts.format("%Y-%m-%d %H:%M").to_string(), 2, pal.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    let bests = section_card(
        format!("PERSONAL BESTS BY CONFIGURATION · {}", state.kind.label().to_uppercase()),
        "Sessions only compete with sessions of the same mode, N, pace & length",
        best_rows.into(),
        pal,
    );

    // ---- First-pass milestones (Standard only) ----
    let ms = stats.milestones(state.mode_filter, th.adv_std, th.adv_jaeggi);
    let ms_cols = [
        ("LEVEL", 3u16),
        ("FIRST PLAYED", 2),
        ("FIRST PASSED", 2),
        ("SESSIONS", 1),
        ("DAYS", 1),
    ];
    let mut ms_rows = column![table_head(&ms_cols, pal)].spacing(6);
    if ms.is_empty() {
        ms_rows = ms_rows.push(text("No Standard sessions yet.").size(12).color(pal.text_muted));
    }
    for m in &ms {
        let (passed, pcol) = match m.pass_ts {
            Some(ts) => (ts.format("%Y-%m-%d").to_string(), pal.ok),
            None => ("not yet".into(), pal.text_muted),
        };
        ms_rows = ms_rows.push(
            row![
                table_cell(
                    format!("{}NB {}-Back", modes.get(m.mode_id).short_name, m.back),
                    3,
                    pal.text
                ),
                table_cell(m.first_ts.format("%Y-%m-%d").to_string(), 2, pal.text_secondary),
                table_cell(passed, 2, pcol),
                table_cell(
                    if m.pass_ts.is_some() {
                        m.sessions.to_string()
                    } else {
                        format!("{} so far", m.sessions)
                    },
                    1,
                    pal.text_secondary
                ),
                table_cell(
                    m.days_to_pass.map(|d| d.to_string()).unwrap_or_else(|| "-".into()),
                    1,
                    pal.text_secondary
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    let milestones = section_card(
        "FIRST-PASS MILESTONES · STANDARD".into(),
        "Pass = a session at or above the advance threshold at that N",
        ms_rows.into(),
        pal,
    );

    // ---- Time trained ----
    let times = stats.time_by_mode(state.range.limit());
    let t_cols = [("MODE", 2u16), ("SESSIONS", 1), ("STANDARD", 1), ("MANUAL", 1), ("TOTAL", 1)];
    let mut t_rows = column![table_head(&t_cols, pal)].spacing(6);
    let (mut tot_s, mut tot_std, mut tot_man) = (0u32, 0u64, 0u64);
    for t in &times {
        tot_s += t.sessions;
        tot_std += t.standard_secs;
        tot_man += t.manual_secs;
        t_rows = t_rows.push(
            row![
                table_cell(format!("{}NB", modes.get(t.mode_id).short_name), 2, pal.text),
                table_cell(t.sessions.to_string(), 1, pal.text_secondary),
                table_cell(format_hours(t.standard_secs), 1, pal.text_secondary),
                table_cell(format_hours(t.manual_secs), 1, pal.violet),
                table_cell(format_hours(t.standard_secs + t.manual_secs), 1, pal.text),
            ]
            .spacing(8),
        );
    }
    t_rows = t_rows.push(
        row![
            table_cell("Total".into(), 2, pal.accent),
            table_cell(tot_s.to_string(), 1, pal.accent),
            table_cell(format_hours(tot_std), 1, pal.accent),
            table_cell(format_hours(tot_man), 1, pal.accent),
            table_cell(format_hours(tot_std + tot_man), 1, pal.accent),
        ]
        .spacing(8),
    );
    let time_card = section_card(
        format!("TIME TRAINED · {}", state.range.label().to_uppercase()),
        "All session types",
        t_rows.into(),
        pal,
    );

    // ---- Data: export / import / copy ----
    let act = |label: &'static str, msg: GraphMsg| {
        button(text(label).size(12))
            .padding([7, 12])
            .style(theme::secondary_btn_style(pal, 6.0))
            .on_press(msg)
    };
    let mut data_col = column![
        row![
            act("Copy today's log", GraphMsg::CopyTodayLog),
            act("Export sessions CSV", GraphMsg::ExportSessionsCsv),
            act("Export trials CSV", GraphMsg::ExportTrialsCsv),
        ]
        .spacing(8),
        row![
            act("Export full backup", GraphMsg::ExportBackup),
            act("Import backups", GraphMsg::ImportBackups),
            act("Open data folder", GraphMsg::OpenDataFolder),
        ]
        .spacing(8),
        text("Exports go to the exports folder. To import, put .jsonl, .json (e.g. iqmaxxing) or .csv files in the import folder, then press Import backups. Sessions you already have are skipped.")
            .size(11)
            .color(pal.text_muted),
    ]
    .spacing(8);
    if let Some(s) = &state.status {
        data_col = data_col.push(text(s.clone()).size(12).color(pal.ok));
    }
    let data_card = section_card("DATA".into(), "Exports include all sessions", data_col.into(), pal);

    scrollable(
        column![
            bests,
            row![
                column![milestones].width(Length::FillPortion(3)),
                column![time_card, data_card].spacing(10).width(Length::FillPortion(2)),
            ]
            .spacing(10),
        ]
        .spacing(10)
        .padding([0, 6]),
    )
    .height(Length::Fill)
    .into()
}

fn build_chart_card<'a>(
    chart_view: ChartView,
    points: Vec<DailyPoint>,
    hover: Option<usize>,
    pal: Palette,
    audio_col: Color,
    adv_th: i32,
    flb_th: i32,
) -> Element<'a, GraphMsg> {
    let has_mod_data = points.iter().any(|p| {
        p.avg_visual_pct.is_some()
            || p.avg_audio_pct.is_some()
            || p.avg_color_pct.is_some()
            || p.avg_image_pct.is_some()
            || p.avg_audio2_pct.is_some()
    });

    if points.is_empty() || (chart_view == ChartView::Modalities && !has_mod_data) {
        let msg = if chart_view == ChartView::Level {
            "No recorded sessions yet for this mode & range."
        } else {
            "No Visual / Audio modality breakdown data yet for this mode & range."
        };
        return container(
            container(text(msg).size(13.5).color(pal.text_muted))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(theme::card_style(pal, 10.0))
        .into();
    }

    // Compute Y-axis tick labels (top -> bottom)
    let (y_labels, max_n, y_steps): (Vec<String>, f32, usize) = match chart_view {
        ChartView::Level => {
            let max_n = points
                .iter()
                .map(|p| p.max_back as f32)
                .fold(3.0_f32, f32::max)
                .ceil()
                + 0.5;
            let steps = (max_n.ceil() as usize).clamp(3, 6);
            let mut lbls = Vec::with_capacity(steps + 1);
            for i in (0..=steps).rev() {
                let val = (i as f32 / steps as f32) * max_n;
                lbls.push(format!("{:.1}", val));
            }
            (lbls, max_n, steps)
        }
        _ => (
            vec!["100%".into(), "75%".into(), "50%".into(), "25%".into(), "0%".into()],
            100.0,
            4,
        ),
    };

    let mut y_col = column![].height(Length::Fill).width(Length::Fixed(38.0)).align_x(Alignment::End);
    for (idx, lbl) in y_labels.into_iter().enumerate() {
        if idx > 0 {
            y_col = y_col.push(Space::with_height(Length::Fill));
        }
        y_col = y_col.push(text(lbl).size(11).color(pal.text_muted));
    }

    // X-axis date labels (evenly distributed matching plot x_for)
    let n_pts = points.len();
    let label_step = (n_pts / 7).max(1);
    let mut shown_indices: Vec<usize> = (0..n_pts)
        .filter(|&i| i % label_step == 0 || i == n_pts - 1)
        .collect();
    // Avoid crowding the last two labels
    if shown_indices.len() >= 2 {
        let len = shown_indices.len();
        if shown_indices[len - 1] - shown_indices[len - 2] < label_step.div_ceil(2) && len > 2 {
            shown_indices.remove(len - 2);
        }
    }
    let mut x_row = row![].width(Length::Fill).align_y(Alignment::Center);
    if shown_indices.len() == 1 {
        x_row = x_row
            .push(Space::with_width(Length::Fill))
            .push(
                text(points[shown_indices[0]].date.format("%m/%d").to_string())
                    .size(11)
                    .color(pal.text_muted),
            )
            .push(Space::with_width(Length::Fill));
    } else {
        for (pos, &idx) in shown_indices.iter().enumerate() {
            if pos > 0 {
                x_row = x_row.push(Space::with_width(Length::Fill));
            }
            x_row = x_row.push(
                text(points[idx].date.format("%m/%d").to_string())
                    .size(11)
                    .color(pal.text_muted),
            );
        }
    }

    // 2x HiDPI rasterized plot matching exact Level (~3.8:1) and Modalities (~2.5:1) aspect ratios
    let (pw, ph, scale) = match chart_view {
        ChartView::Level => (1960u32, 510u32, 2.0_f32),
        _ => (1960u32, 780u32, 2.0_f32),
    };
    let rgba = match chart_view {
        ChartView::Level => render_level_plot_rgba(pw, ph, scale, &points, max_n, y_steps, pal),
        _ => render_modality_plot_rgba(pw, ph, scale, &points, pal, audio_col, adv_th, flb_th),
    };
    let plot_area: Element<'a, GraphMsg> = hover_plot(pw, ph, rgba, n_pts, hover, pal);

    let upper = row![y_col, plot_area]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill);

    let lower = row![Space::with_width(Length::Fixed(46.0)), x_row]
        .width(Length::Fill)
        .padding([0, 4]);

    container(
        column![upper, lower]
            .spacing(6)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .padding([14, 18])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::card_style(pal, 10.0))
    .into()
}

// ============================================================================
// Pure-Rust HiDPI Anti-Aliased Chart Rasterizer (100% immune to iced_tiny_skia
// Canvas DPI translation & horizontal stroke culling bugs)
// ============================================================================

struct PixelBuf {
    w: usize,
    h: usize,
    data: Vec<u8>,
}

impl PixelBuf {
    fn new(w: u32, h: u32) -> Self {
        let w = w.max(1) as usize;
        let h = h.max(1) as usize;
        Self {
            w,
            h,
            data: vec![0u8; w * h * 4],
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: Color, cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let sa = (col.a * cov).clamp(0.0, 1.0);
        if sa <= 0.001 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 4;
        let dr = self.data[idx] as f32 / 255.0;
        let dg = self.data[idx + 1] as f32 / 255.0;
        let db = self.data[idx + 2] as f32 / 255.0;
        let da = self.data[idx + 3] as f32 / 255.0;

        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0001 {
            return;
        }
        let out_r = (col.r * sa + dr * da * (1.0 - sa)) / out_a;
        let out_g = (col.g * sa + dg * da * (1.0 - sa)) / out_a;
        let out_b = (col.b * sa + db * da * (1.0 - sa)) / out_a;

        self.data[idx] = (out_r.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.data[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.data[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.data[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    fn fill_rect(&mut self, x0: f32, y0: f32, w: f32, h: f32, col: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let x1 = x0 + w;
        let y1 = y0 + h;
        let ix0 = x0.floor().max(0.0) as i32;
        let iy0 = y0.floor().max(0.0) as i32;
        let ix1 = x1.ceil().min(self.w as f32) as i32;
        let iy1 = y1.ceil().min(self.h as f32) as i32;
        for y in iy0..iy1 {
            let cy = ((y + 1) as f32).min(y1) - (y as f32).max(y0);
            if cy <= 0.0 {
                continue;
            }
            for x in ix0..ix1 {
                let cx = ((x + 1) as f32).min(x1) - (x as f32).max(x0);
                if cx > 0.0 {
                    self.blend_px(x, y, col, cx * cy);
                }
            }
        }
    }

    fn draw_hline(&mut self, x0: f32, x1: f32, y: f32, thickness: f32, col: Color) {
        self.fill_rect(x0, y - thickness * 0.5, x1 - x0, thickness, col);
    }

    fn draw_dashed_hline(
        &mut self,
        x0: f32,
        x1: f32,
        y: f32,
        thickness: f32,
        dash: f32,
        gap: f32,
        col: Color,
    ) {
        let mut x = x0;
        let step = (dash + gap).max(2.0);
        while x < x1 {
            let seg_end = (x + dash).min(x1);
            self.fill_rect(x, y - thickness * 0.5, seg_end - x, thickness, col);
            x += step;
        }
    }

    /// SDF anti-aliased capsule segment (handles horizontal, vertical, diagonal, and zero-length).
    fn draw_segment(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Color) {
        let r = width * 0.5;
        let pad = r + 1.5;
        let min_x = (x0.min(x1) - pad).floor().max(0.0) as i32;
        let max_x = (x0.max(x1) + pad).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (y0.min(y1) - pad).floor().max(0.0) as i32;
        let max_y = (y0.max(y1) + pad).ceil().min((self.h - 1) as f32) as i32;

        let dx = x1 - x0;
        let dy = y1 - y0;
        let len_sq = dx * dx + dy * dy;

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let t = if len_sq > 1e-6 {
                    (((px - x0) * dx + (py - y0) * dy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = x0 + t * dx;
                let cy = y0 + t * dy;
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, col: Color) {
        let pad = radius + 1.5;
        let min_x = (cx - pad).floor().max(0.0) as i32;
        let max_x = (cx + pad).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (cy - pad).floor().max(0.0) as i32;
        let max_y = (cy + pad).ceil().min((self.h - 1) as f32) as i32;

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }
}

fn render_level_plot_rgba(
    pw: u32,
    ph: u32,
    scale: f32,
    points: &[DailyPoint],
    max_n: f32,
    steps: usize,
    pal: Palette,
) -> Vec<u8> {
    let mut buf = PixelBuf::new(pw, ph);
    let w = pw as f32;
    let h = ph as f32;

    // Align top & bottom gridlines with the vertical centers of the 11px Y-axis labels
    let pad_l = 16.0 * scale;
    let pad_r = 16.0 * scale;
    let pad_t = 7.0 * scale;
    let pad_b = 7.0 * scale;
    let cw = (w - pad_l - pad_r).max(20.0);
    let ch = (h - pad_t - pad_b).max(20.0);

    // Horizontal gridlines
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let y = pad_t + ch * (1.0 - frac);
        buf.draw_hline(pad_l, pad_l + cw, y, 1.0 * scale, pal.hairline);
    }

    let n_pts = points.len();
    let x_for = |idx: usize| -> f32 {
        if n_pts <= 1 {
            pad_l + cw * 0.5
        } else {
            pad_l + cw * (idx as f32 / (n_pts - 1) as f32)
        }
    };
    let y_for = |n_val: f32| -> f32 { pad_t + ch * (1.0 - (n_val / max_n).clamp(0.0, 1.0)) };

    // Session volume bars
    let max_sess = points.iter().map(|p| p.sessions).max().unwrap_or(1).max(1) as f32;
    let bar_w = (cw / (n_pts.max(4) as f32) * 0.28).clamp(5.0 * scale, 22.0 * scale);
    let bar_col = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.16);
    for (i, pt) in points.iter().enumerate() {
        let bx = x_for(i) - bar_w * 0.5;
        let bh = (pt.sessions as f32 / max_sess) * (ch * 0.25);
        let by = pad_t + ch - bh;
        buf.fill_rect(bx, by, bar_w, bh, bar_col);
    }

    // Lines: Daily Max N (distinct chart_max) & Daily Avg N (accent)
    let max_col = Color::from_rgba(pal.chart_max.r, pal.chart_max.g, pal.chart_max.b, 0.85);
    if n_pts >= 2 {
        for i in 0..(n_pts - 1) {
            buf.draw_segment(
                x_for(i),
                y_for(points[i].max_back as f32),
                x_for(i + 1),
                y_for(points[i + 1].max_back as f32),
                2.0 * scale,
                max_col,
            );
            buf.draw_segment(
                x_for(i),
                y_for(points[i].avg_back),
                x_for(i + 1),
                y_for(points[i + 1].avg_back),
                2.6 * scale,
                pal.accent,
            );
        }
    }

    // Crisp ringed markers (outer chart_max dot when max == avg so both are visible)
    for (i, pt) in points.iter().enumerate() {
        let x = x_for(i);
        let ym = y_for(pt.max_back as f32);
        let ya = y_for(pt.avg_back);

        if (ym - ya).abs() < 1.5 * scale {
            buf.fill_circle(x, ym, 5.5 * scale, pal.surface);
            buf.fill_circle(x, ym, 4.7 * scale, pal.chart_max);
            buf.fill_circle(x, ya, 3.1 * scale, pal.accent);
        } else {
            buf.fill_circle(x, ym, 4.4 * scale, pal.surface);
            buf.fill_circle(x, ym, 3.3 * scale, pal.chart_max);
            buf.fill_circle(x, ya, 5.0 * scale, pal.surface);
            buf.fill_circle(x, ya, 3.8 * scale, pal.accent);
        }
    }

    buf.data
}

#[allow(clippy::too_many_arguments)]
fn render_modality_plot_rgba(
    pw: u32,
    ph: u32,
    scale: f32,
    points: &[DailyPoint],
    pal: Palette,
    audio_col: Color,
    adv_th: i32,
    flb_th: i32,
) -> Vec<u8> {
    let mut buf = PixelBuf::new(pw, ph);
    let w = pw as f32;
    let h = ph as f32;

    let pad_l = 16.0 * scale;
    let pad_r = 16.0 * scale;
    let pad_t = 7.0 * scale;
    let pad_b = 7.0 * scale;
    let cw = (w - pad_l - pad_r).max(20.0);
    let ch = (h - pad_t - pad_b).max(20.0);

    let y_for = |pct: f32| -> f32 { pad_t + ch * (1.0 - (pct / 100.0).clamp(0.0, 1.0)) };

    // 0%, 25%, 50%, 75%, 100% gridlines
    for pct in [0, 25, 50, 75, 100] {
        buf.draw_hline(pad_l, pad_l + cw, y_for(pct as f32), 1.0 * scale, pal.hairline);
    }

    // Dashed Advance & Fallback threshold bands
    if (1..=100).contains(&adv_th) {
        buf.draw_dashed_hline(
            pad_l,
            pad_l + cw,
            y_for(adv_th as f32),
            1.2 * scale,
            6.0 * scale,
            5.0 * scale,
            Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.48),
        );
    }
    if (1..=100).contains(&flb_th) {
        buf.draw_dashed_hline(
            pad_l,
            pad_l + cw,
            y_for(flb_th as f32),
            1.2 * scale,
            6.0 * scale,
            5.0 * scale,
            Color::from_rgba(pal.danger.r, pal.danger.g, pal.danger.b, 0.38),
        );
    }

    let n_pts = points.len();
    let x_for = |idx: usize| -> f32 {
        if n_pts <= 1 {
            pad_l + cw * 0.5
        } else {
            pad_l + cw * (idx as f32 / (n_pts - 1) as f32)
        }
    };

    let draw_series = |buf: &mut PixelBuf, pts: &[(usize, f32)], col: Color, lw: f32| {
        for pair in pts.windows(2) {
            buf.draw_segment(
                x_for(pair[0].0),
                y_for(pair[0].1),
                x_for(pair[1].0),
                y_for(pair[1].1),
                lw * scale,
                col,
            );
        }
        for &(idx, val) in pts {
            let x = x_for(idx);
            let y = y_for(val);
            buf.fill_circle(x, y, 5.0 * scale, pal.surface);
            buf.fill_circle(x, y, 3.8 * scale, col);
        }
    };

    let vis_pts: Vec<(usize, f32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.avg_visual_pct.map(|v| (i, v)))
        .collect();
    let aud_pts: Vec<(usize, f32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.avg_audio_pct.map(|v| (i, v)))
        .collect();
    let col_pts: Vec<(usize, f32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.avg_color_pct.map(|v| (i, v)))
        .collect();
    let img_pts: Vec<(usize, f32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.avg_image_pct.map(|v| (i, v)))
        .collect();
    let aud2_pts: Vec<(usize, f32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.avg_audio2_pct.map(|v| (i, v)))
        .collect();

    draw_series(&mut buf, &aud2_pts, COL_AUDIO2_MOD, 2.0);
    draw_series(&mut buf, &col_pts, COL_COLOR_MOD, 2.0);
    draw_series(&mut buf, &img_pts, COL_IMAGE_MOD, 2.0);
    draw_series(&mut buf, &aud_pts, audio_col, 2.4);
    draw_series(&mut buf, &vis_pts, pal.channel_visual, 2.6);

    buf.data
}

fn build_insights_summary(
    vis_avg: Option<f32>,
    aud_avg: Option<f32>,
    stats: &StatsStore,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    match (vis_avg, aud_avg) {
        (Some(v), Some(a)) => {
            let diff = v - a;
            if diff >= 6.0 {
                parts.push(format!(
                    "Visual ({:.0}%) leads Audio ({:.0}%) by {:.0}% — focus on auditory updating",
                    v, a, diff
                ));
            } else if diff <= -6.0 {
                parts.push(format!(
                    "Audio ({:.0}%) leads Visual ({:.0}%) by {:.0}% — focus on spatial tracking",
                    a, v, -diff
                ));
            } else {
                parts.push(format!(
                    "Visual ({:.0}%) and Audio ({:.0}%) are well-balanced",
                    v, a
                ));
            }
        }
        (Some(v), None) => parts.push(format!("Visual accuracy average: {:.0}%", v)),
        (None, Some(a)) => parts.push(format!("Audio accuracy average: {:.0}%", a)),
        (None, None) => parts.push("Complete a few sessions to unlock modality balance insights.".into()),
    }

    let ins = &stats.jsonl_insights;
    if ins.sessions_logged > 0 {
        parts.push(format!("Errors: {} FP / {} Miss", ins.total_fp, ins.total_fn));
        if ins.lure_exposed > 0 {
            let resist = 100.0 * (1.0 - (ins.lure_fooled as f64 / ins.lure_exposed as f64));
            parts.push(format!("Lure resistance: {:.0}%", resist.clamp(0.0, 100.0)));
        }
        if let Some(rt) = ins.median_rt_ms {
            parts.push(format!("Median RT: {} ms", rt));
        }
    }
    parts.join("   ·   ")
}

fn view_activity_heatmap<'a>(stats: &'a StatsStore, pal: Palette) -> Element<'a, GraphMsg> {
    let grid = stats.activity_heatmap(16);
    let mut cols_row = row![].spacing(3);
    for week_chunk in grid.chunks(7) {
        let mut col = column![].spacing(3);
        for &(_d, cnt) in week_chunk {
            let cell_col = if cnt == 0 {
                pal.surface_subtle
            } else if cnt <= 2 {
                Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.35)
            } else if cnt <= 5 {
                Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.68)
            } else {
                pal.ok
            };
            col = col.push(
                container(Space::new(Length::Fixed(10.0), Length::Fixed(10.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(cell_col)),
                        border: Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }),
            );
        }
        cols_row = cols_row.push(col);
    }

    container(
        row![
            column![
                text("CONSISTENCY (16 WEEKS)").size(10.5).color(pal.text_muted),
                text(format!("{} total sessions logged", stats.full_history.len()))
                    .size(11.5)
                    .color(pal.text_secondary),
            ]
            .spacing(3),
            Space::with_width(Length::Fill),
            cols_row,
        ]
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(theme::card_style(pal, 8.0))
    .into()
}

fn kpi_card<'a>(
    label: &'static str,
    value: String,
    val_col: Color,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    container(
        column![
            text(label).size(10).color(pal.text_muted),
            text(value).size(19).color(val_col),
        ]
        .spacing(3),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(theme::card_style(pal, 8.0))
    .into()
}

fn legend_dot<'a>(col: Color, label: &'static str, pal: Palette) -> Element<'a, GraphMsg> {
    row![
        container(Space::new(Length::Fixed(9.0), Length::Fixed(9.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(col)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }),
        text(label).size(11.5).color(pal.text_secondary),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
    .into()
}

// ============================================================================
// Tab 3: Deep Diagnostics (Reaction Time Distribution + 3x3 Spatial Error Hotspots)
// ============================================================================

fn pos_to_grid_rc(pos: i32) -> (usize, usize) {
    let col_off = ((pos + 1).rem_euclid(3)) - 1;
    let row_pyglet = (((pos.div_euclid(3)) + 1).rem_euclid(3)) - 1;
    ((1 - row_pyglet) as usize, (col_off + 1) as usize)
}

fn view_diagnostics_panel<'a>(
    rt: &RtDistribution,
    hs: &ErrorHotspots,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    // ---- Left Card: Reaction Time Distribution ----
    let rt_metrics = row![
        mini_stat_pill(
            "FAST (P10)",
            rt.p10_ms.map(|v| format!("{} ms", v)).unwrap_or_else(|| "-".into()),
            pal.ok,
            pal
        ),
        mini_stat_pill(
            "MEDIAN (P50)",
            rt.p50_ms.map(|v| format!("{} ms", v)).unwrap_or_else(|| "-".into()),
            pal.accent,
            pal
        ),
        mini_stat_pill(
            "TAIL (P90)",
            rt.p90_ms.map(|v| format!("{} ms", v)).unwrap_or_else(|| "-".into()),
            pal.text,
            pal
        ),
    ]
    .spacing(8)
    .width(Length::Fill);

    let channel_rt_row = row![
        text("Visual avg RT:").size(11.5).color(pal.text_muted),
        text(
            rt.visual_avg_ms
                .map(|v| format!("{} ms", v))
                .unwrap_or_else(|| "-".into())
        )
        .size(12.5)
        .color(pal.channel_visual),
        Space::with_width(Length::Fixed(14.0)),
        text("Audio avg RT:").size(11.5).color(pal.text_muted),
        text(
            rt.audio_avg_ms
                .map(|v| format!("{} ms", v))
                .unwrap_or_else(|| "-".into())
        )
        .size(12.5)
        .color(pal.channel_audio),
        Space::with_width(Length::Fill),
        text(format!("{} responses", rt.total_samples))
            .size(11)
            .color(pal.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let max_cnt = rt.buckets.iter().map(|b| b.count).max().unwrap_or(1).max(1);
    let hist_body: Element<'a, GraphMsg> = if rt.total_samples == 0 {
        container(
            text("Complete a session in this mode to unlock Reaction Time distribution.")
                .size(12.5)
                .color(pal.text_muted),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        let mut bars = column![].spacing(8).width(Length::Fill);
        for b in &rt.buckets {
            let pct = ((b.count as f32 / max_cnt as f32) * 100.0).round() as u16;
            let bar_col = pal.accent;
            let track_col = pal.surface_subtle;
            let mut bar_inner = row![].width(Length::Fill).height(Length::Fixed(14.0));
            if pct > 0 {
                bar_inner = bar_inner.push(
                    container(Space::new(Length::Fill, Length::Fixed(14.0)))
                        .width(Length::FillPortion(pct))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(bar_col)),
                            border: Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                );
            }
            if pct < 100 {
                bar_inner = bar_inner.push(Space::new(
                    Length::FillPortion(100 - pct),
                    Length::Fixed(14.0),
                ));
            }
            let track = container(bar_inner)
                .width(Length::Fill)
                .height(Length::Fixed(14.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(track_col)),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

            bars = bars.push(
                row![
                    text(b.label)
                        .size(11)
                        .color(pal.text_secondary)
                        .width(Length::Fixed(66.0)),
                    track,
                    text(b.count.to_string())
                        .size(11)
                        .color(pal.text_muted)
                        .width(Length::Fixed(30.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        bars.into()
    };

    let rt_card = container(
        column![
            text("REACTION TIME DISTRIBUTION").size(10.5).color(pal.text_muted),
            rt_metrics,
            channel_rt_row,
            container(hist_body)
                .padding([8, 0])
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(10)
        .height(Length::Fill),
    )
    .padding(16)
    .width(Length::FillPortion(50))
    .height(Length::Fill)
    .style(theme::card_style(pal, 10.0));

    // ---- Right Card: 3x3 Spatial Error Hotspot Heatmap ----
    let mut rc_to_pos = [[0i32; 3]; 3];
    for pos in 1..=8i32 {
        let (r, c) = pos_to_grid_rc(pos);
        rc_to_pos[r][c] = pos;
    }

    let max_err_rate = (1..=8)
        .map(|p| hs.cells[p].error_rate())
        .fold(0.15_f32, f32::max);

    let mut grid_rows = column![].spacing(6);
    for r in 0..3usize {
        let mut grid_row = row![].spacing(6);
        for c in 0..3usize {
            let pos = rc_to_pos[r][c];
            let cell_box: Element<'a, GraphMsg> = if pos == 0 {
                container(text("+").size(20).color(pal.text_muted))
                    .width(Length::Fixed(78.0))
                    .height(Length::Fixed(68.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::subtle_card_style(pal, 8.0))
                    .into()
            } else {
                let st = hs.cells[pos as usize];
                let rate = st.error_rate();
                let intensity = (rate / max_err_rate).clamp(0.0, 1.0);
                let cell_bg = if st.errors() == 0 {
                    if st.exposures > 0 {
                        Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.14)
                    } else {
                        pal.surface_subtle
                    }
                } else {
                    Color::from_rgba(
                        pal.danger.r,
                        pal.danger.g,
                        pal.danger.b,
                        0.12 + 0.42 * intensity,
                    )
                };
                let cell_border = if st.errors() > 0 && intensity >= 0.65 {
                    pal.danger
                } else {
                    pal.hairline
                };
                let rate_txt = if st.exposures == 0 {
                    "-".to_string()
                } else {
                    format!("{:.0}%", rate * 100.0)
                };
                let sub_txt = if st.exposures == 0 {
                    "0 trials".to_string()
                } else {
                    format!("{}FP · {}M", st.fp, st.fn_miss)
                };
                let val_col = if st.errors() > 0 && intensity >= 0.55 {
                    pal.accent_text
                } else if st.exposures > 0 && st.errors() == 0 {
                    pal.ok
                } else {
                    pal.text
                };
                let sub_col = if st.errors() > 0 && intensity >= 0.55 {
                    pal.accent_text
                } else {
                    pal.text_muted
                };

                container(
                    column![
                        text(rate_txt).size(15).color(val_col),
                        text(sub_txt).size(9.5).color(sub_col),
                    ]
                    .align_x(Alignment::Center)
                    .spacing(2),
                )
                .width(Length::Fixed(78.0))
                .height(Length::Fixed(68.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(cell_bg)),
                    border: Border {
                        color: cell_border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                })
                .into()
            };
            grid_row = grid_row.push(cell_box);
        }
        grid_rows = grid_rows.push(grid_row);
    }

    let lure_txt = if hs.lure_exposed > 0 {
        let resist = 100.0 * (1.0 - hs.lure_fooled as f32 / hs.lure_exposed as f32);
        format!(
            "Lure resist {:.0}% ({}/{} trapped)",
            resist.clamp(0.0, 100.0),
            hs.lure_fooled,
            hs.lure_exposed
        )
    } else {
        "No lure traps recorded yet".into()
    };

    let diag_note = if hs.trials_analyzed == 0 {
        "Play a session to populate your 3x3 spatial error heatmap.".into()
    } else if let Some((pos, rate)) = hs.worst_cell {
        format!(
            "Hotspot: {} cell ({:.0}% error rate)  ·  {} trials across {} sessions",
            cell_name(pos),
            rate * 100.0,
            hs.trials_analyzed,
            hs.sessions_analyzed
        )
    } else {
        format!(
            "Zero spatial errors across {} scored trials — clean visual tracking!",
            hs.trials_analyzed
        )
    };

    let err_summary = row![
        text(format!("Pos: {} FP / {} Miss", hs.pos_fp, hs.pos_fn))
            .size(11.5)
            .color(pal.channel_visual),
        Space::with_width(Length::Fixed(12.0)),
        text(format!("Aud: {} FP / {} Miss", hs.aud_fp, hs.aud_fn))
            .size(11.5)
            .color(pal.channel_audio),
        Space::with_width(Length::Fill),
        text(lure_txt).size(11.5).color(pal.violet),
    ]
    .align_y(Alignment::Center);

    let hotspot_card = container(
        column![
            row![
                text("3x3 SPATIAL ERROR HOTSPOTS").size(10.5).color(pal.text_muted),
                Space::with_width(Length::Fill),
                text("Error % = (FP + Miss) / exposures")
                    .size(10.5)
                    .color(pal.text_muted),
            ]
            .align_y(Alignment::Center),
            container(grid_rows)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
            err_summary,
            text(diag_note).size(11.5).color(pal.text_secondary),
        ]
        .spacing(10)
        .height(Length::Fill),
    )
    .padding(16)
    .width(Length::FillPortion(50))
    .height(Length::Fill)
    .style(theme::card_style(pal, 10.0));

    row![rt_card, hotspot_card]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn mini_stat_pill<'a>(
    label: &'static str,
    val: String,
    val_col: Color,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    container(
        column![
            text(label).size(9.5).color(pal.text_muted),
            text(val).size(15).color(val_col),
        ]
        .spacing(2),
    )
    .padding([8, 10])
    .width(Length::Fill)
    .style(theme::subtle_card_style(pal, 8.0))
    .into()
}

// ============================================================================
// Tab 4: Interactive Trial-by-Trial Session Replay
// ============================================================================

fn view_replay_panel<'a>(
    sessions: &[&'a SessionJsonRecord],
    state: &'a GraphState,
    modes: &'a ModeRegistry,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    if sessions.is_empty() {
        return container(
            column![
                text("No per-trial session logs yet for this mode.")
                    .size(14.5)
                    .color(pal.text),
                text("Complete any session and its full trial sequence will appear here in sessions.jsonl for step-by-step replay.")
                    .size(12)
                    .color(pal.text_muted),
            ]
            .align_x(Alignment::Center)
            .spacing(6),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::card_style(pal, 10.0))
        .into();
    }

    let sel_s = state.replay_session_idx.min(sessions.len() - 1);
    let rec = sessions[sel_s];
    let n_trials = rec.trials.len();
    let sel_t = state.replay_trial_idx.min(n_trials.saturating_sub(1));
    let back = rec.back.max(1) as usize;

    // 1. Session Picker Strip
    let mut sess_pills = row![].spacing(6);
    for (idx, s) in sessions.iter().enumerate() {
        let short_ts = s
            .parsed_timestamp()
            .map(|dt| dt.format("%m/%d %H:%M").to_string())
            .unwrap_or_else(|| s.timestamp.clone());
        let pct_s = if s.percent < 0 {
            "N/A".into()
        } else {
            format!("{}%", s.percent)
        };
        let lbl = if s.manual {
            format!("[M] {} · {} · {}", s.mode_short, pct_s, short_ts)
        } else {
            format!("{} · {} · {}", s.mode_short, pct_s, short_ts)
        };
        sess_pills = sess_pills.push(
            button(text(lbl).size(11.5))
                .padding([5, 10])
                .style(theme::chip_btn_style(pal, idx == sel_s, 6.0))
                .on_press(GraphMsg::SelectReplaySession(idx)),
        );
    }
    let session_bar = scrollable(sess_pills)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill);

    // 2. Color-Coded Clickable Trial Timeline Strip
    let mut timeline = row![].spacing(4);
    for (i, tr) in rec.trials.iter().enumerate() {
        let matches = rec.trial_matches_at(i);
        let is_warmup = i < back;
        let has_err = !is_warmup
            && (matches.iter().any(|m| !tr.pressed.contains(m))
                || tr.pressed.iter().any(|p| !matches.contains(p)));
        let has_hit = !is_warmup && matches.iter().any(|m| tr.pressed.contains(m));
        let is_lure = !tr.lures.is_empty();
        let selected = i == sel_t;

        let (bg, fg) = if is_warmup {
            (pal.surface_subtle, pal.text_muted)
        } else if has_err {
            (pal.danger_soft, pal.danger)
        } else if has_hit {
            (pal.ok_soft, pal.ok)
        } else if is_lure {
            (pal.violet_soft, pal.violet)
        } else {
            (pal.surface_subtle, pal.text_secondary)
        };
        let bcol = if selected { pal.accent } else { pal.hairline };

        timeline = timeline.push(
            button(
                container(text(format!("{}", i + 1)).size(11).color(fg))
                    .width(Length::Fixed(24.0))
                    .align_x(Alignment::Center),
            )
            .padding([4, 2])
            .style(move |_, _| button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    color: bcol,
                    width: if selected { 2.0 } else { 1.0 },
                    radius: 5.0.into(),
                },
                ..Default::default()
            })
            .on_press(GraphMsg::SelectReplayTrial(i)),
        );
    }
    let timeline_bar = scrollable(timeline)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill);

    // 3. Side-by-Side 3x3 Spatial Comparison (Trial t - N vs Trial t)
    let cur_tr = &rec.trials[sel_t];
    let ref_tr = if sel_t >= back {
        Some(&rec.trials[sel_t - back])
    } else {
        None
    };
    let matches = rec.trial_matches_at(sel_t);

    let ref_pos = ref_tr.map(|t| t.pos).unwrap_or(-1);
    let ref_aud_txt = ref_tr
        .map(|t| {
            if !t.aud_label.is_empty() {
                format!("Audio: {}", t.aud_label)
            } else if t.aud > 0 {
                format!("Audio: #{}", t.aud)
            } else {
                "No audio".into()
            }
        })
        .unwrap_or_else(|| "Warmup (no N-back target yet)".into());

    let cur_aud_txt = if !cur_tr.aud_label.is_empty() {
        format!("Audio: {}", cur_tr.aud_label)
    } else if cur_tr.aud > 0 {
        format!("Audio: #{}", cur_tr.aud)
    } else {
        "No audio".into()
    };

    let pos_is_match = matches.iter().any(|m| m == "position1");
    let pos_pressed = cur_tr.pressed.iter().any(|m| m == "position1");
    let pos_lure = cur_tr.lures.iter().any(|m| m == "position1");
    let pos_rt = cur_tr.rt_ms.get("position1").copied();

    let aud_is_match = matches.iter().any(|m| m == "audio");
    let aud_pressed = cur_tr.pressed.iter().any(|m| m == "audio");
    let aud_lure = cur_tr.lures.iter().any(|m| m == "audio");
    let aud_rt = cur_tr.rt_ms.get("audio").copied();

    let cur_tile_col = if sel_t < back {
        pal.accent
    } else if pos_is_match && pos_pressed {
        pal.ok
    } else if pos_is_match != pos_pressed {
        pal.danger
    } else {
        pal.channel_visual
    };

    let left_board = container(
        column![
            text(if let Some(rt) = ref_tr {
                format!("N-BACK TARGET  ·  TRIAL #{}", rt.t)
            } else {
                format!("WARMUP  ·  FIRST {} TRIALS", back)
            })
            .size(10.5)
            .color(pal.text_muted),
            replay_mini_board(ref_pos, pal.text_muted, pal),
            text(ref_aud_txt).size(12.5).color(pal.text_secondary),
        ]
        .align_x(Alignment::Center)
        .spacing(8),
    )
    .padding(14)
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .style(theme::subtle_card_style(pal, 10.0));

    let right_board = container(
        column![
            text(format!("CURRENT STIMULUS  ·  TRIAL #{} / {}", cur_tr.t, n_trials))
                .size(10.5)
                .color(pal.accent),
            replay_mini_board(cur_tr.pos, cur_tile_col, pal),
            text(cur_aud_txt).size(12.5).color(pal.text),
        ]
        .align_x(Alignment::Center)
        .spacing(8),
    )
    .padding(14)
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .style(theme::card_style(pal, 10.0));

    let step_controls = column![
        text(format!("{}-Back", back)).size(14).color(pal.text),
        text(if sel_t < back { "Warmup" } else { "Compare" })
            .size(11)
            .color(pal.text_muted),
        Space::with_height(Length::Fixed(8.0)),
        button(text("< Prev").size(12))
            .padding([6, 14])
            .style(theme::secondary_btn_style(pal, 6.0))
            .on_press(GraphMsg::StepReplayTrial(-1)),
        button(text("Next >").size(12))
            .padding([6, 14])
            .style(theme::secondary_btn_style(pal, 6.0))
            .on_press(GraphMsg::StepReplayTrial(1)),
        text("Arrow keys").size(10).color(pal.text_muted),
    ]
    .align_x(Alignment::Center)
    .spacing(6)
    .width(Length::Fixed(104.0));

    let mode_mods = &modes.get(rec.mode_id).modalities;
    let has_mod = |m: Modality, key: &str| {
        mode_mods.contains(&m)
            || rec.category_pct.contains_key(key)
            || matches.iter().any(|x| x == key)
            || cur_tr.pressed.iter().any(|x| x == key)
    };
    let mut verdict_items: Vec<Element<'a, GraphMsg>> = Vec::new();
    let channels: [(Modality, &'static str, &'static str, Color); 5] = [
        (Modality::Position1, "position1", "POSITION", pal.channel_visual),
        (Modality::Audio, "audio", "AUDIO", pal.channel_audio),
        (Modality::Color, "color", "COLOR", COL_COLOR_MOD),
        (Modality::Image, "image", "IMAGE", COL_IMAGE_MOD),
        (Modality::Audio2, "audio2", "AUDIO 2", COL_AUDIO2_MOD),
    ];
    for (m, key, label, col) in channels {
        if has_mod(m, key) {
            verdict_items.push(trial_verdict_card(
                label,
                col,
                sel_t < back,
                matches.iter().any(|x| x == key),
                cur_tr.pressed.iter().any(|x| x == key),
                cur_tr.lures.iter().any(|x| x == key),
                cur_tr.rt_ms.get(key).copied(),
                pal,
            ));
        }
    }
    if verdict_items.is_empty() {
        verdict_items.push(trial_verdict_card(
            "POSITION",
            pal.channel_visual,
            sel_t < back,
            pos_is_match,
            pos_pressed,
            pos_lure,
            pos_rt,
            pal,
        ));
        verdict_items.push(trial_verdict_card(
            "AUDIO",
            pal.channel_audio,
            sel_t < back,
            aud_is_match,
            aud_pressed,
            aud_lure,
            aud_rt,
            pal,
        ));
    }
    let verdicts = row(verdict_items).spacing(10).width(Length::Fill);

    let stage_card = container(
        column![
            row![
                text("TRIAL TIMELINE (Click any trial — Green = Hit · Red = Error · Purple = Lure)")
                    .size(10.5)
                    .color(pal.text_muted),
                Space::with_width(Length::Fill),
                text(format!(
                    "TP {} · FP {} · Miss {}",
                    rec.tp, rec.fp, rec.fn_count
                ))
                .size(11)
                .color(pal.text_secondary),
            ]
            .align_y(Alignment::Center),
            timeline_bar,
            row![left_board, step_controls, right_board]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            verdicts,
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::card_style(pal, 10.0));

    column![session_bar, stage_card]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn replay_mini_board<'a>(active_pos: i32, tile_col: Color, pal: Palette) -> Element<'a, GraphMsg> {
    let active_rc = if (1..=8).contains(&active_pos) {
        Some(pos_to_grid_rc(active_pos))
    } else {
        None
    };
    let mut rows = column![].spacing(4);
    for r in 0..3usize {
        let mut cols = row![].spacing(4);
        for c in 0..3usize {
            let is_active = active_rc == Some((r, c));
            let cell_bg = if is_active { tile_col } else { pal.surface_subtle };
            let inner: Element<'a, GraphMsg> = if r == 1 && c == 1 {
                text("+").size(15).color(pal.text_muted).into()
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            };
            cols = cols.push(
                container(inner)
                    .width(Length::Fixed(42.0))
                    .height(Length::Fixed(42.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(cell_bg)),
                        border: Border {
                            color: pal.hairline,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    }),
            );
        }
        rows = rows.push(cols);
    }
    container(rows).padding(4).into()
}

#[allow(clippy::too_many_arguments)]
fn trial_verdict_card<'a>(
    channel: &'static str,
    ch_col: Color,
    is_warmup: bool,
    is_match: bool,
    pressed: bool,
    is_lure: bool,
    rt_ms: Option<u32>,
    pal: Palette,
) -> Element<'a, GraphMsg> {
    let (verdict, v_col, bg) = if is_warmup {
        ("Warmup (no match check)", pal.text_muted, pal.surface_subtle)
    } else {
        match (is_match, pressed) {
            (true, true) => ("HIT — Correct Match", pal.ok, pal.ok_soft),
            (true, false) => ("MISSED — Failed to Press", pal.danger, pal.danger_soft),
            (false, true) => (
                if is_lure {
                    "FALSE ALARM — Lure Trap!"
                } else {
                    "FALSE ALARM — Wrong Press"
                },
                pal.danger,
                pal.danger_soft,
            ),
            (false, false) => (
                if is_lure {
                    "LURE AVOIDED — Clean Rejection"
                } else {
                    "QUIET — Correct Rejection"
                },
                pal.text_secondary,
                pal.surface_subtle,
            ),
        }
    };

    let rt_txt = rt_ms
        .map(|ms| format!("RT: {} ms", ms))
        .unwrap_or_else(|| if pressed { "Pressed".into() } else { "No press".into() });

    container(
        row![
            column![
                row![
                    text(channel).size(10.5).color(ch_col),
                    if is_lure {
                        text("·  LURE TRAP").size(10).color(pal.violet)
                    } else {
                        text("").size(10).color(pal.text_muted)
                    },
                ]
                .spacing(6),
                text(verdict).size(12.5).color(v_col),
            ]
            .spacing(2)
            .width(Length::Fill),
            text(rt_txt).size(11.5).color(pal.text_secondary),
        ]
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .width(Length::Fill)
    .style(theme::pill_style(bg, pal.hairline, 8.0))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn regression_level_chart_draws_horizontal_segments_and_all_bars() {
        let pal = theme::palette(false);
        let d = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        let pts = vec![
            DailyPoint {
                date: d(19),
                avg_back: 2.0,
                max_back: 2,
                avg_percent: 80.0,
                sessions: 3,
                avg_visual_pct: Some(85.0),
                avg_audio_pct: Some(70.0),
                avg_color_pct: None,
                avg_image_pct: None,
                avg_audio2_pct: None,
            },
            DailyPoint {
                date: d(20),
                avg_back: 2.0,
                max_back: 2,
                avg_percent: 82.0,
                sessions: 3,
                avg_visual_pct: Some(88.0),
                avg_audio_pct: Some(72.0),
                avg_color_pct: None,
                avg_image_pct: None,
                avg_audio2_pct: None,
            },
            DailyPoint {
                date: d(21),
                avg_back: 3.0,
                max_back: 3,
                avg_percent: 85.0,
                sessions: 3,
                avg_visual_pct: Some(86.0),
                avg_audio_pct: Some(74.0),
                avg_color_pct: None,
                avg_image_pct: None,
                avg_audio2_pct: None,
            },
        ];

        let pw = 600u32;
        let ph = 300u32;
        let scale = 2.0_f32;
        let max_n = 3.5_f32;
        let rgba = render_level_plot_rgba(pw, ph, scale, &pts, max_n, 4, pal);

        // Midpoint between day 1 (N=2.0) and day 2 (N=2.0) — horizontal segment!
        let pad_l = 16.0 * scale;
        let pad_r = 16.0 * scale;
        let pad_t = 7.0 * scale;
        let pad_b = 7.0 * scale;
        let cw = pw as f32 - pad_l - pad_r;
        let ch = ph as f32 - pad_t - pad_b;
        let mid_x = (pad_l + cw * 0.25).round() as usize;
        let mid_y = (pad_t + ch * (1.0 - 2.0 / max_n)).round() as usize;
        let idx = (mid_y * pw as usize + mid_x) * 4;
        assert!(
            rgba[idx + 3] > 200 && rgba[idx + 2] > 180,
            "Horizontal N-Back segment midpoint must render opaque accent blue, got RGBA={:?}",
            &rgba[idx..idx + 4]
        );

        // Last volume bar at day 3 (x = pad_l + cw) must also render non-transparent pixels
        let last_x = (pad_l + cw).round() as usize;
        let bar_y = (pad_t + ch - 10.0).round() as usize;
        let bidx = (bar_y * pw as usize + last_x) * 4;
        assert!(
            rgba[bidx + 3] > 20,
            "Last day's session volume bar must render, got RGBA={:?}",
            &rgba[bidx..bidx + 4]
        );
    }
}
