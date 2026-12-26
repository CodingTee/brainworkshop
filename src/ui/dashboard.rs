use iced::widget::image::Handle;
use iced::widget::{button, column, container, row, text, Image, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::config::{FeedbackStyle, SquareMaterial, ThemePreset, APP_VERSION};
use crate::engine::BannerTone;
use crate::modes::ModeRegistry;
use crate::stats::{format_duration, SessionKind, StatsStore};
use crate::ui::game_canvas::view_hero_emblem;
use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone)]
pub enum DashboardMsg {
    StartSession,
    OpenSetupMode,
    OpenSetupSensory,
    OpenProgress,
    OpenProgressModalities,
    OpenScoringGuide,
    OpenSettings,
    OpenSettingsControls,
    OpenUser,
    SetTheme(ThemePreset),
    ToggleHelp,
    SetManual(bool),
    TogglePractice,
    ReplayLastSession,
    AdjustBack(i32),
    AdjustTrials(i32),
    AdjustTicks(i32),
    AdjustDailyGoal(i32),
    CycleFeedbackStyle,
    ToggleFocusLeadIn,
    ToggleZenMode,
    DismissBanner,
    OpenUrl(&'static str),
    StartSaccadic,
    ClearTodayStats,
}

#[derive(Debug, Clone)]
pub struct SessionBanner {
    pub headline: String,
    pub detail: String,
    pub micro_insight: String,
    pub tone: BannerTone,
    pub can_replay: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalityTint {
    Visual,
    Audio,
    Color,
    Image,
    Neutral,
}

#[derive(Debug, Clone)]
pub struct ModalityChip {
    pub key: String,
    pub label: String,
    pub tint: ModalityTint,
}

pub struct DashboardViewData<'a> {
    pub user: &'a str,
    pub dark: bool,
    pub jaeggi_mode: bool,
    pub ui_forced: bool,
    pub ui_forced_extra: bool,
    pub manual: bool,
    pub practice_next: bool,
    pub variable_nback: bool,
    pub crab: bool,
    pub selfpaced: bool,
    pub mode_id: u32,
    pub mode_title: String,
    pub sensory_summary: String,
    pub setup_subtitle: String,
    pub key_summary: String,
    pub modality_chips: Vec<ModalityChip>,
    pub app_icon: Option<Handle>,
    pub theme_preset: ThemePreset,
    pub square_material: SquareMaterial,
    pub gridlines: bool,
    pub crosshairs: bool,
    pub shaded_sample: Option<Handle>,
    pub back: u32,
    pub ticks_per_trial: i32,
    pub base_trials: u32,
    pub total_trials: u32,
    pub lure_chance: f32,
    pub next_session_num: i32,
    pub fallback_slots: u32,
    pub fallback_progress: u32,
    pub threshold_advance: i32,
    pub threshold_fallback: i32,
    pub daily_goal: u32,
    pub feedback_style: FeedbackStyle,
    pub focus_lead_in: bool,
    pub zen_mode: bool,
    pub has_morse: bool,
    pub fullscreen: bool,
    pub help_open: bool,
    pub notice: &'a str,
    pub banner: Option<&'a SessionBanner>,
    pub stats: &'a StatsStore,
    pub modes: &'a ModeRegistry,
    pub win_width: f32,
}

/// Compute responsive sidebar width: compact `212px` on small windows, expanding smoothly up to `296px` when maximized.
pub fn responsive_sidebar_width(win_width: f32) -> f32 {
    (win_width * 0.195).clamp(212.0, 296.0)
}

pub fn view<'a>(d: &DashboardViewData<'a>, pal: Palette) -> Element<'a, DashboardMsg> {
    let sb_w = responsive_sidebar_width(d.win_width);
    // Smooth 0.0 (compact <= 960px) -> 1.0 (maximized >= 1520px) scale factor
    let big = ((d.win_width - 960.0) / 560.0).clamp(0.0, 1.0);
    let nav_sz = 13.0 + 1.5 * big;
    let kv_sz = 12.0 + 1.5 * big;
    let brand_sz = 14.5 + 2.0 * big;
    let icon_sz = 26.0 + 6.0 * big;
    let swatch_sz = 22.0 + 4.5 * big;
    let sb_pad_v = (18.0 + 6.0 * big).round() as u16;
    let sb_pad_h = (12.0 + 6.0 * big).round() as u16;
    let sb_gap = 3.0 + 2.5 * big;
    let title_sz = 42.0 + 6.0 * big;
    let cta_w = 288.0 + 36.0 * big;
    let streak = d.stats.current_streak_days();
    let recent_series = d
        .stats
        .daily_series(Some(d.mode_id), SessionKind::Standard, Some(30), d.modes);
    let peak_back: u32 = recent_series.iter().map(|p| p.max_back).max().unwrap_or(0);
    let vis_vals: Vec<f32> = recent_series.iter().filter_map(|p| p.avg_visual_pct).collect();
    let aud_vals: Vec<f32> = recent_series.iter().filter_map(|p| p.avg_audio_pct).collect();
    let vis_avg = (!vis_vals.is_empty()).then(|| vis_vals.iter().sum::<f32>() / vis_vals.len() as f32);
    let aud_avg = (!aud_vals.is_empty()).then(|| aud_vals.iter().sum::<f32>() / aud_vals.len() as f32);
    let avg_n = d.stats.mode_recent_average(d.mode_id);
    let short_m = &d.modes.get(d.mode_id).short_name;

    // =========================================================================
    // 1. LEFT SLIM ARCHITECTURAL SIDEBAR (Calm, borderless-feel, Settings safely at bottom!)
    // =========================================================================
    let brand_icon: Element<'a, DashboardMsg> = if let Some(ref h) = d.app_icon {
        Image::new(h.clone())
            .width(Length::Fixed(icon_sz))
            .height(Length::Fixed(icon_sz))
            .into()
    } else {
        container(Space::new(Length::Fixed(icon_sz), Length::Fixed(icon_sz)))
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.accent)),
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    };

    let brand_header = row![
        brand_icon,
        column![
            text("Brain Workshop").size(brand_sz).color(pal.text),
            text(format!("v{}", APP_VERSION)).size(10.5 + 1.0 * big).color(pal.text_muted),
        ]
        .spacing(1),
    ]
    .spacing(10.0 + 2.0 * big)
    .align_y(Alignment::Center);

    let nav_train = sidebar_nav_item("Train", "", true, Some(pal.accent), nav_sz, pal)
        .on_press(DashboardMsg::DismissBanner);

    let nav_setup_btn = sidebar_nav_item("Setup", "C", false, None, nav_sz, pal);
    let nav_setup: Element<'a, DashboardMsg> = if d.jaeggi_mode {
        nav_setup_btn.into()
    } else {
        nav_setup_btn.on_press(DashboardMsg::OpenSetupMode).into()
    };

    let nav_analytics = sidebar_nav_item("Analytics", "G", false, None, nav_sz, pal)
        .on_press(DashboardMsg::OpenProgress);

    let nav_scoring = sidebar_nav_item("Scoring Guide", "H", false, None, nav_sz, pal)
        .on_press(DashboardMsg::OpenScoringGuide);

    let mut side_col = column![
        container(brand_header).padding([4, 6]),
        Space::with_height(Length::Fixed(10.0 + 4.0 * big)),
        nav_train,
        nav_setup,
        nav_analytics,
        nav_scoring,
    ]
    .spacing(sb_gap)
    .width(Length::Fill);

    // Compact session toggles inside sidebar (clean key-value rows, ZERO pill clutter!)
    if !d.jaeggi_mode {
        side_col = side_col
            .push(Space::with_height(Length::Fixed(10.0 + 4.0 * big)))
            .push(hairline_h(pal))
            .push(Space::with_height(Length::Fixed(8.0 + 2.0 * big)))
            .push(
                container(text("SESSION").size(10.0 + 1.0 * big).color(pal.text_muted))
                    .padding([0, 8]),
            )
            .push(sidebar_kv_toggle(
                "Protocol",
                if d.manual { "Manual" } else { "Standard" },
                d.manual,
                kv_sz,
                pal,
                Some(DashboardMsg::SetManual(!d.manual)),
            ))
            .push(sidebar_kv_toggle(
                "Practice",
                if d.practice_next { "Next (unsaved)" } else { "Off" },
                d.practice_next,
                kv_sz,
                pal,
                Some(DashboardMsg::TogglePractice),
            ))
            .push(sidebar_kv_toggle(
                "Feedback",
                d.feedback_style.short_label(),
                d.feedback_style != FeedbackStyle::Classic,
                kv_sz,
                pal,
                (!d.ui_forced).then_some(DashboardMsg::CycleFeedbackStyle),
            ))
            .push(sidebar_kv_toggle(
                "Lead-in",
                if d.focus_lead_in { "On" } else { "Off" },
                d.focus_lead_in,
                kv_sz,
                pal,
                (!d.ui_forced_extra).then_some(DashboardMsg::ToggleFocusLeadIn),
            ))
            .push(sidebar_kv_toggle(
                "Zen HUD",
                if d.zen_mode { "On" } else { "Off" },
                d.zen_mode,
                kv_sz,
                pal,
                (!d.ui_forced_extra).then_some(DashboardMsg::ToggleZenMode),
            ))
            .push(sidebar_kv_toggle(
                "Keys",
                &d.key_summary,
                false,
                kv_sz,
                pal,
                Some(DashboardMsg::OpenSettingsControls),
            ));
    }

    // 5-Dot Atmosphere Theme Swatch Bar (1-click instant switching across Light / Paper / Matcha / Ocean / Dark!)
    let mut theme_dots = row![].spacing(7.0 + 4.0 * big).align_y(Alignment::Center);
    let inner_dot_sz = 8.0 + 2.0 * big;
    for preset in ThemePreset::ALL {
        let (sw_bg, sw_acc) = theme::theme_swatch_colors(preset);
        let active = d.theme_preset == preset;
        let inner_dot = container(Space::new(Length::Fixed(inner_dot_sz), Length::Fixed(inner_dot_sz))).style(
            move |_| container::Style {
                background: Some(Background::Color(sw_acc)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let swatch_btn = button(
            container(inner_dot)
                .width(Length::Fixed(swatch_sz))
                .height(Length::Fixed(swatch_sz))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .style(move |_, status| {
            let h = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(sw_bg)),
                border: Border {
                    color: if active || h { pal.accent } else { pal.border },
                    width: if active { 2.0 } else { 1.0 },
                    radius: 999.0.into(),
                },
                ..Default::default()
            }
        });
        let swatch_elem: Element<'a, DashboardMsg> = if d.jaeggi_mode || d.ui_forced_extra {
            swatch_btn.into()
        } else {
            swatch_btn.on_press(DashboardMsg::SetTheme(preset)).into()
        };
        theme_dots = theme_dots.push(swatch_elem);
    }

    let theme_picker = container(
        column![
            row![
                text("THEME").size(9.5 + 1.0 * big).color(pal.text_muted),
                Space::with_width(Length::Fill),
                text(d.theme_preset.label()).size(10.5 + 1.0 * big).color(pal.text_secondary),
            ]
            .align_y(Alignment::Center),
            theme_dots,
        ]
        .spacing(6.0 + 2.0 * big),
    )
    .padding([4, 8]);

    // Utility links pinned safely to bottom (never near Windows titlebar!)
    side_col = side_col
        .push(Space::with_height(Length::Fill))
        .push(hairline_h(pal))
        .push(Space::with_height(Length::Fixed(6.0 + 2.0 * big)))
        .push(theme_picker)
        .push(Space::with_height(Length::Fixed(4.0 + 2.0 * big)))
        .push(
            sidebar_nav_item("Settings", "O", false, None, nav_sz, pal)
                .on_press(DashboardMsg::OpenSettings),
        )
        .push(
            sidebar_kv_toggle("Profile", d.user, false, kv_sz, pal, Some(DashboardMsg::OpenUser)),
        )
        .push(
            button(
                container(text("Help & Shortcuts ?").size(11.5 + 1.0 * big))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([6, 8])
            .width(Length::Fill)
            .style(theme::sidebar_nav_style(pal, d.help_open))
            .on_press(DashboardMsg::ToggleHelp),
        );

    let sidebar = container(side_col)
        .width(Length::Fixed(sb_w))
        .height(Length::Fill)
        .padding([sb_pad_v, sb_pad_h])
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.sidebar_bg)),
            text_color: Some(pal.text),
            ..Default::default()
        });

    let vert_divider = container(Space::new(Length::Fixed(1.0), Length::Fill)).style(move |_| {
        container::Style {
            background: Some(Background::Color(pal.hairline)),
            ..Default::default()
        }
    });

    // =========================================================================
    // 2. RIGHT MAIN STAGE (Pure Crisp White Gallery — One Unmistakable Centerpiece)
    // =========================================================================
    let sec_per = (d.ticks_per_trial as f32) * 0.1;
    let extra = d.total_trials.saturating_sub(d.base_trials);
    let trials_txt = if extra > 0 {
        format!("{} trials ({}+{})", d.total_trials, d.base_trials, extra)
    } else {
        format!("{} trials", d.total_trials)
    };
    let est_sec = ((d.total_trials as f32) * sec_per).round() as u64;
    let lure_pct = d.lure_chance * 100.0;
    let lure_txt = if (lure_pct - lure_pct.round()).abs() < 0.05 {
        format!("Lures {}%", lure_pct.round() as i32)
    } else {
        format!("Lures {:.1}%", lure_pct)
    };
    let proto_tag = if d.jaeggi_mode {
        "JAEGGI"
    } else if d.manual {
        "MANUAL"
    } else {
        "STANDARD"
    };
    let mut top_meta_parts = vec![
        proto_tag.to_string(),
        format!("{:.2}s", sec_per),
        trials_txt,
        format!("~{}", format_duration(est_sec)),
        lure_txt,
    ];
    if d.variable_nback {
        top_meta_parts.push("VARIABLE".into());
    }
    if d.crab {
        top_meta_parts.push("CRAB".into());
    }
    if d.selfpaced {
        top_meta_parts.push("SELF-PACED".into());
    }

    let top_meta_btn = button(
        text(top_meta_parts.join("   ·   "))
            .size(11.5)
            .color(pal.text_muted),
    )
    .padding([4, 6])
    .style(theme::ghost_btn_style(pal, 6.0));
    let top_meta_left: Element<'a, DashboardMsg> = if d.jaeggi_mode {
        top_meta_btn.into()
    } else {
        top_meta_btn.on_press(DashboardMsg::OpenSetupMode).into()
    };

    let goal = d.daily_goal.max(1);
    let done = d.stats.sessions_today;
    let goal_met = done >= goal;
    let streak_dot_col = if streak > 0 { pal.ok } else { pal.border };

    let top_meta_right = row![
        button(
            row![
                container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(streak_dot_col)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }),
                text(if streak > 0 {
                    format!("{}-day streak", streak)
                } else {
                    "No streak yet".into()
                })
                .size(11.5)
                .color(if streak > 0 { pal.ok } else { pal.text_muted }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(theme::ghost_btn_style(pal, 6.0))
        .on_press(DashboardMsg::OpenProgress),
        text("·").size(11.5).color(pal.border),
        text(if goal_met {
            format!("Goal met {}/{}", done, goal)
        } else {
            format!("Today {}/{}", done, goal)
        })
        .size(11.5)
        .color(if goal_met { pal.ok } else { pal.text_secondary }),
        button(text("-").size(11))
            .padding([1, 5])
            .style(theme::ghost_btn_style(pal, 4.0))
            .on_press(DashboardMsg::AdjustDailyGoal(-1)),
        button(text("+").size(11))
            .padding([1, 5])
            .style(theme::ghost_btn_style(pal, 4.0))
            .on_press(DashboardMsg::AdjustDailyGoal(1)),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let top_strip = container(
        row![top_meta_left, Space::with_width(Length::Fill), top_meta_right]
            .align_y(Alignment::Center),
    )
    .padding([16, 32])
    .width(Length::Fill);

    // ---- Center Gallery Hero (Unmistakable Single Focal Point!) ----
    let mut hero = column![].align_x(Alignment::Center).spacing(14);

    // Optional Post-Session Result Banner (only visible after completing a session)
    if let Some(bn) = d.banner {
        let (bg, border_c, head_c) = match bn.tone {
            BannerTone::Advance => (pal.ok_soft, pal.ok, pal.ok),
            BannerTone::Fallback => (pal.danger_soft, pal.danger, pal.danger),
            BannerTone::Neutral => (pal.surface_subtle, pal.border, pal.text),
        };
        let mut bn_col = column![
            text(&bn.headline).size(13.5).color(head_c),
            text(&bn.detail).size(11.5).color(pal.text_secondary),
        ]
        .spacing(2)
        .width(Length::Fill);
        if !bn.micro_insight.is_empty() {
            bn_col = bn_col.push(
                text(&bn.micro_insight)
                    .size(11.5)
                    .color(if bn.tone == BannerTone::Advance { pal.ok } else { pal.accent }),
            );
        }
        let mut bn_row = row![bn_col].spacing(8).align_y(Alignment::Center);
        if bn.can_replay {
            bn_row = bn_row.push(
                button(text("Replay").size(11.5))
                    .padding([4, 10])
                    .style(theme::secondary_btn_style(pal, 5.0))
                    .on_press(DashboardMsg::ReplayLastSession),
            );
        }
        bn_row = bn_row.push(
            button(text("x").size(12))
                .padding([2, 8])
                .style(theme::ghost_btn_style(pal, 4.0))
                .on_press(DashboardMsg::DismissBanner),
        );

        hero = hero.push(
            container(bn_row)
                .padding([9, 14])
                .max_width(480.0)
                .width(Length::Fill)
                .style(theme::banner_style(bg, border_c)),
        );
    }

    if !d.notice.is_empty() {
        hero = hero.push(text(d.notice).size(12).color(pal.warn));
    }

    // 1. Sculptural 132x132 3x3 N-Back Centerpiece Emblem
    let emblem_raw = view_hero_emblem(
        pal,
        d.square_material,
        d.gridlines,
        d.crosshairs,
        d.shaded_sample.clone(),
    );
    let emblem_btn = button(emblem_raw)
        .padding(0)
        .style(move |_, _| button::Style {
            background: None,
            border: Border::default(),
            ..Default::default()
        });
    let emblem: Element<'a, DashboardMsg> = if d.jaeggi_mode {
        emblem_btn.into()
    } else {
        emblem_btn.on_press(DashboardMsg::OpenSetupSensory).into()
    };
    hero = hero.push(emblem);

    // 2. Bold Editorial Mode Title + Clean Minimal Key Legend (NO rainbow pill soup!)
    let mut keys_line = row![].spacing(14).align_y(Alignment::Center);
    for (idx, chip) in d.modality_chips.iter().enumerate() {
        if idx > 0 {
            keys_line = keys_line.push(text("·").size(12).color(pal.border));
        }
        let dot_col = match chip.tint {
            ModalityTint::Visual => pal.channel_visual,
            ModalityTint::Audio => pal.channel_audio,
            ModalityTint::Color => pal.ok,
            ModalityTint::Image => pal.violet,
            ModalityTint::Neutral => pal.text_muted,
        };
        let mut item = row![
            container(Space::new(Length::Fixed(6.0), Length::Fixed(6.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(dot_col)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
            text(chip.label.clone()).size(12.5).color(pal.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if !chip.key.is_empty() {
            item = item.push(
                container(text(chip.key.clone()).size(11).color(pal.text))
                    .padding([1, 6])
                    .style(theme::pill_style(pal.surface_subtle, pal.hairline, 4.0)),
            );
        }
        keys_line = keys_line.push(item);
    }

    let keys_btn = button(keys_line)
        .padding([4, 10])
        .style(theme::ghost_btn_style(pal, 6.0))
        .on_press(DashboardMsg::OpenSettingsControls);

    hero = hero.push(
        column![
            text(d.mode_title.clone()).size(title_sz).color(pal.text),
            keys_btn,
        ]
        .align_x(Alignment::Center)
        .spacing(6),
    );

    // 3. ONE Unmistakable Primary CTA Button
    let cta_label = if d.practice_next {
        "Start Practice (Not Saved)".to_string()
    } else if d.manual {
        "Start Manual Session".to_string()
    } else {
        format!("Start Session #{}", d.next_session_num)
    };
    let space_hint = container(text("Space").size(11).color(pal.accent_text))
        .padding([3, 8])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
                width: 1.0,
                radius: 5.0.into(),
            },
            ..Default::default()
        });
    let cta = button(
        row![
            Space::with_width(Length::Fixed(46.0)),
            container(text(cta_label).size(15.5).color(pal.accent_text))
                .width(Length::Fill)
                .align_x(Alignment::Center),
            space_hint,
        ]
        .align_y(Alignment::Center)
        .width(Length::Fixed(cta_w)),
    )
    .padding([13, 18])
    .style(theme::primary_btn_style(pal, 12.0))
    .on_press(DashboardMsg::StartSession);
    hero = hero.push(container(cta).padding([6, 0]));

    // 4. Contextual Whisper-Quiet Sub-Control (Fallback Strikes OR Manual Steppers)
    if !d.jaeggi_mode {
        if d.manual {
            let steppers = row![
                manual_stepper(
                    "N-Back",
                    d.back.to_string(),
                    DashboardMsg::AdjustBack(-1),
                    DashboardMsg::AdjustBack(1),
                    pal,
                ),
                manual_stepper(
                    "Trials",
                    d.base_trials.to_string(),
                    DashboardMsg::AdjustTrials(-5),
                    DashboardMsg::AdjustTrials(5),
                    pal,
                ),
                manual_stepper(
                    "Speed",
                    format!("{:.1}s", sec_per),
                    DashboardMsg::AdjustTicks(-1),
                    DashboardMsg::AdjustTicks(1),
                    pal,
                ),
            ]
            .spacing(16)
            .align_y(Alignment::Center);
            hero = hero.push(steppers);
        } else {
            let mut dots_row = row![text("Fallback strikes").size(11.5).color(pal.text_muted)]
                .spacing(6)
                .align_y(Alignment::Center);
            for i in 0..d.fallback_slots {
                let filled = i < d.fallback_progress;
                dots_row = dots_row.push(
                    container(Space::new(Length::Fixed(9.0), Length::Fixed(9.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(if filled {
                                pal.danger
                            } else {
                                Color::TRANSPARENT
                            })),
                            border: Border {
                                color: if filled { pal.danger } else { pal.border },
                                width: 1.5,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        }
                    }),
                );
            }
            dots_row = dots_row
                .push(Space::with_width(Length::Fixed(8.0)))
                .push(
                    text(format!(
                        "Advance >= {}%  ·  Fallback < {}%",
                        d.threshold_advance, d.threshold_fallback
                    ))
                    .size(11.5)
                    .color(pal.text_muted),
                );
            hero = hero.push(dots_row);
        }
    }

    // Optional compact Help drawer (only when user clicks "Help ?")
    if d.help_open {
        let mut help_btns = row![
            button(text("Scoring Guide (H)").size(11.5))
                .padding([5, 10])
                .style(theme::soft_active_btn_style(pal, true, 6.0))
                .on_press(DashboardMsg::OpenScoringGuide),
            button(text("Tutorial").size(11.5))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(DashboardMsg::OpenUrl("http://brainworkshop.sourceforge.net/tutorial.html")),
            button(text("Website").size(11.5))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(DashboardMsg::OpenUrl("http://brainworkshop.sourceforge.net/")),
            button(text("Saccadic (E)").size(11.5))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(DashboardMsg::StartSaccadic),
            button(text("Clear Today").size(11.5))
                .padding([5, 10])
                .style(theme::danger_btn_style(pal, 6.0))
                .on_press(DashboardMsg::ClearTodayStats),
        ]
        .spacing(6);
        if d.has_morse {
            help_btns = help_btns.push(
                button(text("Morse").size(11.5))
                    .padding([5, 10])
                    .style(theme::subtle_btn_style(pal, 6.0))
                    .on_press(DashboardMsg::OpenUrl("https://en.wikipedia.org/wiki/Morse_code")),
            );
        }
        hero = hero.push(
            container(help_btns)
                .padding([8, 12])
                .style(theme::card_style(pal, 10.0)),
        );
    }

    let center_sanctuary = container(hero)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding([0, 32]);

    // =========================================================================
    // 3. BOTTOM QUIET 3-COLUMN TELEMETRY STRIP (Zero Boxes, High Editorial Signal)
    // =========================================================================
    let fill_pct = ((done.min(goal) as f32 / goal as f32) * 100.0).round() as u16;
    let fill_col = if goal_met { pal.ok } else { pal.accent };
    let track_col = pal.surface_subtle;
    let mut bar_row = row![].width(Length::Fill).height(Length::Fixed(4.0));
    if fill_pct > 0 {
        bar_row = bar_row.push(
            container(Space::new(Length::Fill, Length::Fixed(4.0)))
                .width(Length::FillPortion(fill_pct))
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill_col)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }
    if fill_pct < 100 {
        bar_row = bar_row.push(Space::new(
            Length::FillPortion(100 - fill_pct),
            Length::Fixed(4.0),
        ));
    }
    let mini_goal_bar = container(bar_row)
        .width(Length::Fixed(128.0))
        .height(Length::Fixed(4.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(track_col)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

    // Minimal 7-day dots (quiet horizontal rhythm)
    let heatmap = d.stats.activity_heatmap(2);
    let last7 = if heatmap.len() >= 7 {
        &heatmap[heatmap.len() - 7..]
    } else {
        &heatmap[..]
    };
    let mut mini_dots = row![].spacing(4).align_y(Alignment::Center);
    for (idx, &(_dt, cnt)) in last7.iter().enumerate() {
        let is_today = idx + 1 == last7.len();
        let dot_c = if cnt == 0 {
            pal.hairline
        } else if cnt <= 2 {
            Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.45)
        } else {
            pal.ok
        };
        let bcol = if is_today { pal.accent } else { Color::TRANSPARENT };
        mini_dots = mini_dots.push(
            container(Space::new(Length::Fixed(8.0), Length::Fixed(8.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(dot_c)),
                    border: Border {
                        color: bcol,
                        width: if is_today { 1.2 } else { 0.0 },
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                }
            }),
        );
    }

    let col_today = column![
        text("TODAY").size(10).color(pal.text_muted),
        row![
            text(format_duration(d.stats.time_today))
                .size(16)
                .color(pal.text),
            text(format!(
                "  ·  {} session{}",
                done,
                if done == 1 { "" } else { "s" }
            ))
            .size(12)
            .color(pal.text_muted),
        ]
        .align_y(Alignment::Center),
        row![mini_goal_bar, Space::with_width(Length::Fixed(10.0)), mini_dots]
            .align_y(Alignment::Center),
    ]
    .spacing(5)
    .width(Length::FillPortion(36));

    // Col 2: Sensory Balance & Peak (clickable -> Visual vs Audio analytics!)
    let balance_body: Element<'a, DashboardMsg> = match (vis_avg, aud_avg) {
        (Some(v), Some(a)) => row![
            text(format!("Vis {:.0}%", v)).size(15).color(pal.channel_visual),
            text("  /  ").size(12.5).color(pal.border),
            text(format!("Aud {:.0}%", a)).size(15).color(pal.channel_audio),
        ]
        .align_y(Alignment::Center)
        .into(),
        _ => text(format!("{}NB avg {:.2}", short_m, avg_n))
            .size(15)
            .color(pal.text)
            .into(),
    };
    let balance_sub = if peak_back > 0 {
        format!("Peak {}-Back  ·  {}NB avg {:.2}", peak_back, short_m, avg_n)
    } else {
        "Open Analytics (G) for charts".into()
    };

    let col_balance = button(
        column![
            text("SENSORY BALANCE (30D)").size(10).color(pal.text_muted),
            balance_body,
            text(balance_sub).size(11.5).color(pal.text_muted),
        ]
        .spacing(4),
    )
    .padding([4, 8])
    .width(Length::FillPortion(34))
    .style(theme::ghost_btn_style(pal, 8.0))
    .on_press(DashboardMsg::OpenProgressModalities);

    // Col 3: Latest Scores Today (crisp pure typography)
    let mut recent_rows = row![].spacing(12).align_y(Alignment::Center);
    let rlen = d.stats.today_history.len();
    if rlen == 0 {
        recent_rows = recent_rows.push(
            text("No sessions yet today")
                .size(12)
                .color(pal.text_muted),
        );
    } else {
        let start = rlen.saturating_sub(3);
        for entry in d.stats.today_history[start..].iter().rev() {
            let score_col = if entry.manual || entry.percent < 0 {
                pal.text_secondary
            } else if entry.percent >= d.threshold_advance {
                pal.ok
            } else if entry.percent < d.threshold_fallback {
                pal.danger
            } else {
                pal.text
            };
            let pct_txt = if entry.percent < 0 {
                "N/A".into()
            } else {
                format!("{}%", entry.percent)
            };
            recent_rows = recent_rows.push(
                column![
                    text(d.modes.short_name_with_back(entry.mode, entry.back))
                        .size(10.5)
                        .color(pal.text_muted),
                    text(pct_txt).size(14).color(score_col),
                ]
                .spacing(1),
            );
        }
    }

    let col_recent = column![
        text("RECENT TODAY").size(10).color(pal.text_muted),
        recent_rows,
    ]
    .spacing(5)
    .width(Length::FillPortion(30));

    let bottom_telemetry = container(
        row![col_today, col_balance, col_recent]
            .spacing(16)
            .align_y(Alignment::Center),
    )
    .padding([14, 32])
    .width(Length::Fill);

    let main_stage = container(
        column![top_strip, center_sanctuary, hairline_h(pal), bottom_telemetry]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::dashboard_stage_style(pal));

    row![sidebar, vert_divider, main_stage]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn hairline_h<'a>(pal: Palette) -> Element<'a, DashboardMsg> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.hairline)),
            ..Default::default()
        })
        .into()
}

fn sidebar_nav_item<'a>(
    label: &'static str,
    shortcut: &'static str,
    active: bool,
    dot: Option<Color>,
    font_sz: f32,
    pal: Palette,
) -> button::Button<'a, DashboardMsg> {
    let mut r = row![].spacing(8).align_y(Alignment::Center);
    if let Some(dc) = dot {
        r = r.push(
            container(Space::new(Length::Fixed(6.5), Length::Fixed(6.5))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(dc)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
        );
    }
    r = r
        .push(text(label).size(font_sz).color(if active { pal.text } else { pal.text_secondary }))
        .push(Space::with_width(Length::Fill));
    if !shortcut.is_empty() {
        r = r.push(text(shortcut).size((font_sz - 2.0).max(10.5)).color(pal.text_muted));
    }

    button(r)
        .padding([9, 11])
        .width(Length::Fill)
        .style(theme::sidebar_nav_style(pal, active))
}

fn sidebar_kv_toggle<'a>(
    label: &'static str,
    val: &str,
    highlight: bool,
    font_sz: f32,
    pal: Palette,
    msg: Option<DashboardMsg>,
) -> Element<'a, DashboardMsg> {
    let btn = button(
        row![
            text(label).size(font_sz).color(pal.text_secondary),
            Space::with_width(Length::Fill),
            text(val.to_string())
                .size((font_sz - 0.5).max(11.0))
                .color(if highlight { pal.accent } else { pal.text_muted }),
        ]
        .align_y(Alignment::Center),
    )
    .padding([7, 11])
    .width(Length::Fill)
    .style(theme::sidebar_nav_style(pal, false));
    match msg {
        Some(m) => btn.on_press(m).into(),
        None => btn.into(),
    }
}

fn manual_stepper<'a>(
    title: &'static str,
    val: String,
    dec: DashboardMsg,
    inc: DashboardMsg,
    pal: Palette,
) -> Element<'a, DashboardMsg> {
    column![
        text(title).size(10.5).color(pal.text_muted),
        row![
            button(text("-").size(12.5))
                .padding([4, 9])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(dec),
            container(text(val).size(12.5).color(pal.text))
                .width(Length::Fixed(58.0))
                .align_x(Alignment::Center)
                .padding([4, 4])
                .style(theme::card_style(pal, 6.0)),
            button(text("+").size(12.5))
                .padding([4, 9])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(inc),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    ]
    .align_x(Alignment::Center)
    .spacing(3)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_sidebar_scales_smoothly_when_window_enlarged() {
        assert_eq!(responsive_sidebar_width(900.0), 212.0);
        assert!(responsive_sidebar_width(1400.0) > 250.0);
        assert!(responsive_sidebar_width(1536.0) >= 290.0);
        assert_eq!(responsive_sidebar_width(2560.0), 296.0);
    }
}
