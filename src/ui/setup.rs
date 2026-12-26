use std::collections::BTreeSet;

use iced::widget::image::Handle;
use iced::widget::{button, column, container, row, scrollable, text, Image, Space};
use iced::{Alignment, Element, Length};

use crate::config::{key_code_label, AppConfig, FeedbackStyle, ResourcePaths, SquareMaterial, ThemePreset};
use crate::modes::{ClassicPreset, Modality, ModeRegistry, ModeSelection};
use crate::ui::game_canvas::view_mini_grid_preview;
use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupTab {
    Mode,
    Visual,
    Audio,
}

impl SetupTab {
    pub const ALL: [(SetupTab, &'static str); 3] = [
        (SetupTab::Mode, "Mode (C)"),
        (SetupTab::Visual, "Visual (I)"),
        (SetupTab::Audio, "Audio (S)"),
    ];

    pub fn next(self) -> Self {
        match self {
            SetupTab::Mode => SetupTab::Visual,
            SetupTab::Visual => SetupTab::Audio,
            SetupTab::Audio => SetupTab::Mode,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SetupMsg {
    SetTab(SetupTab),
    ApplyPreset(ClassicPreset),
    ToggleCustomDrawer,
    ToggleModality(&'static str),
    SetMulti(u8),
    SetMultiMode(String),
    ToggleVariable,
    SetLure(f32),
    StepLure(i32),
    SetTheme(ThemePreset),
    SetSquareMaterial(SquareMaterial),
    ToggleAnimate,
    ToggleGridlines,
    ToggleCrosshairs,
    ToggleFeedback,
    SetFeedbackStyle(FeedbackStyle),
    ToggleFocusLeadIn,
    ToggleHideText,
    ToggleImagePack(String),
    StepSfxVol(i32),
    StepMusicVol(i32),
    ToggleMusic,
    ToggleApplause,
    SetChannelPan(u8, String),
    ToggleSoundSet(u8, String),
    PreviewSound(String),
    Apply,
    Cancel,
}

pub const LURE_STEPS: &[f32] = &[
    0.0, 0.05, 0.1, 0.125, 0.15, 0.2, 0.25, 0.3, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0,
];
pub const LURE_QUICK: &[f32] = &[0.0, 0.125, 0.25, 0.375, 0.5, 0.75];

#[derive(Debug, Clone)]
pub struct SetupDialogState {
    pub active_tab: SetupTab,
    pub sel: ModeSelection,
    pub variable_nback: bool,
    pub multi_mode: String,
    pub custom_open: bool,
    pub lure_chance: f32,

    // Visual
    pub theme_preset: ThemePreset,
    pub square_material: SquareMaterial,
    pub animate_squares: bool,
    pub gridlines: bool,
    pub crosshairs: bool,
    pub show_feedback: bool,
    pub feedback_style: FeedbackStyle,
    pub focus_lead_in: bool,
    pub hide_text: bool,
    pub image_packs_all: Vec<String>,
    pub image_selected: BTreeSet<String>,

    // Audio
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub use_music: bool,
    pub use_applause: bool,
    pub sound_sets_all: Vec<String>,
    pub sound1_selected: BTreeSet<String>,
    pub sound2_selected: BTreeSet<String>,
    pub chan1: String,
    pub chan2: String,
    pub last_preview: String,
}

impl SetupDialogState {
    pub fn from_app(
        initial_tab: SetupTab,
        mode_id: u32,
        cfg: &AppConfig,
        modes: &ModeRegistry,
        res: &ResourcePaths,
    ) -> Self {
        let sel = modes.decompose_mode_id(mode_id);
        let custom_open = sel.matching_preset().is_none();

        let image_packs_all = res.sprite_pack_names();
        let mut image_selected: BTreeSet<String> = cfg
            .get_str_list("IMAGE_SETS")
            .iter()
            .filter(|s| image_packs_all.contains(s))
            .cloned()
            .collect();
        if image_selected.is_empty() {
            if let Some(first) = image_packs_all.first() {
                image_selected.insert(first.clone());
            }
        }

        let sound_sets_all = res.sound_set_names();
        let mut sound1_selected: BTreeSet<String> = cfg
            .get_str_list("AUDIO1_SETS")
            .iter()
            .filter(|s| sound_sets_all.contains(s))
            .cloned()
            .collect();
        if sound1_selected.is_empty() {
            if let Some(first) = sound_sets_all.first() {
                sound1_selected.insert(first.clone());
            }
        }

        let mut sound2_selected: BTreeSet<String> = cfg
            .get_str_list("AUDIO2_SETS")
            .iter()
            .filter(|s| sound_sets_all.contains(s))
            .cloned()
            .collect();
        if sound2_selected.is_empty() {
            if let Some(first) = sound_sets_all.first() {
                sound2_selected.insert(first.clone());
            }
        }

        Self {
            active_tab: initial_tab,
            sel,
            variable_nback: cfg.get_int("VARIABLE_NBACK") != 0,
            multi_mode: if cfg.get_str("MULTI_MODE") == "image" {
                "image".into()
            } else {
                "color".into()
            },
            custom_open,
            lure_chance: cfg.chance_of_interference.clamp(0.0, 1.0),
            theme_preset: cfg.ui_theme(),
            square_material: cfg.square_material(),
            animate_squares: cfg.get_bool("ANIMATE_SQUARES"),
            gridlines: cfg.get_bool("GRIDLINES"),
            crosshairs: cfg.get_bool("CROSSHAIRS"),
            show_feedback: cfg.show_feedback(),
            feedback_style: cfg.feedback_style(),
            focus_lead_in: cfg.get_bool("FOCUS_LEAD_IN"),
            hide_text: cfg.get_bool("HIDE_TEXT"),
            image_packs_all,
            image_selected,
            sfx_volume: cfg.get_float("SFX_VOLUME").clamp(0.0, 1.0),
            music_volume: cfg.get_float("MUSIC_VOLUME").clamp(0.0, 1.0),
            use_music: cfg.get_bool("USE_MUSIC"),
            use_applause: cfg.get_bool("USE_APPLAUSE"),
            sound_sets_all,
            sound1_selected,
            sound2_selected,
            chan1: cfg.get_str("CHANNEL_AUDIO1").to_string(),
            chan2: cfg.get_str("CHANNEL_AUDIO2").to_string(),
            last_preview: String::new(),
        }
    }

    pub fn resolved_mode_id(&self, modes: &ModeRegistry) -> Option<u32> {
        modes.resolve_mode_id(&self.sel)
    }

    pub fn step_lure(&mut self, dir: i32) {
        let mut nearest = 0usize;
        let mut best_d = f32::MAX;
        for (i, &v) in LURE_STEPS.iter().enumerate() {
            let d = (v - self.lure_chance).abs();
            if d < best_d {
                best_d = d;
                nearest = i;
            }
        }
        let len = LURE_STEPS.len() as i32;
        let next = ((nearest as i32) + dir).rem_euclid(len) as usize;
        self.lure_chance = LURE_STEPS[next];
    }
}

pub fn view<'a>(
    st: &'a SetupDialogState,
    cfg: &'a AppConfig,
    modes: &'a ModeRegistry,
    res: &'a ResourcePaths,
    pack_thumbs: &'a [(String, Vec<Handle>)],
    shaded_sample: Option<Handle>,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    let resolved = st.resolved_mode_id(modes);

    // Header + 3 tabs pill bar
    let mut tabs_row = row![].spacing(4);
    for (tid, lbl) in SetupTab::ALL {
        tabs_row = tabs_row.push(
            button(text(lbl).size(12.5))
                .padding([7, 14])
                .style(theme::chip_btn_style(pal, st.active_tab == tid, 6.0))
                .on_press(SetupMsg::SetTab(tid)),
        );
    }

    let header = row![
        column![
            text("Training Setup").size(20).color(pal.text),
            text("Configure mode, visuals, and audio in one place.")
                .size(12)
                .color(pal.text_muted),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        container(tabs_row)
            .padding(3)
            .style(theme::subtle_card_style(pal, 8.0)),
        button(text("x").size(14))
            .padding([6, 11])
            .style(theme::ghost_btn_style(pal, 6.0))
            .on_press(SetupMsg::Cancel),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // Live mode summary banner
    let lure_pct = st.lure_chance * 100.0;
    let lure_s = if (lure_pct - lure_pct.round()).abs() < 0.05 {
        format!("{}%", lure_pct.round() as i32)
    } else {
        format!("{:.1}%", lure_pct)
    };
    let banner = if let Some(mid) = resolved {
        let info = modes.get(mid);
        let title = if st.variable_nback {
            format!("{} Variable N-Back", info.long_name)
        } else {
            format!("{} N-Back", info.long_name)
        };
        let key_desc: Vec<String> = info
            .modalities
            .iter()
            .map(|&m| {
                if let Some(kn) = m.key_name() {
                    format!("{} {}", key_code_label(cfg.get_int(kn)), m.short_label(info.flags.multi))
                } else {
                    "0-9 Math".into()
                }
            })
            .collect();
        let sub = format!("Keys: {}   |   Lures: {}", key_desc.join(" · "), lure_s);
        container(
            column![
                text(title).size(15).color(pal.text),
                text(sub).size(12).color(pal.text_secondary),
            ]
            .spacing(2),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::active_card_style(pal, 8.0))
    } else {
        container(
            column![
                text("Invalid modality combination").size(15).color(pal.danger),
                text("Choose a preset below or adjust Custom modalities.")
                    .size(12)
                    .color(pal.text_secondary),
            ]
            .spacing(2),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::banner_style(pal.danger_soft, pal.danger))
    };

    // Active tab body
    let tab_body: Element<'a, SetupMsg> = match st.active_tab {
        SetupTab::Mode => view_mode_tab(st, pal),
        SetupTab::Visual => view_visual_tab(st, modes, res, pack_thumbs, shaded_sample, pal),
        SetupTab::Audio => view_audio_tab(st, modes, pal),
    };

    // Footer
    let apply_btn = button(text("Apply (Enter)").size(13))
        .padding([9, 20])
        .style(theme::primary_btn_style(pal, 8.0));
    let apply_elem: Element<'a, SetupMsg> = if resolved.is_some() {
        apply_btn.on_press(SetupMsg::Apply).into()
    } else {
        apply_btn.into()
    };

    let footer_hint = if !st.last_preview.is_empty() && st.active_tab == SetupTab::Audio {
        format!("Playing preview: {}", st.last_preview)
    } else {
        "Tab: Switch tab  ·  Changes apply immediately & save to config.ini".to_string()
    };

    let footer = row![
        text(footer_hint).size(11.5).color(pal.text_muted),
        Space::with_width(Length::Fill),
        button(text("Cancel (Esc)").size(13))
            .padding([9, 18])
            .style(theme::secondary_btn_style(pal, 8.0))
            .on_press(SetupMsg::Cancel),
        apply_elem,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let card = container(
        column![
            header,
            banner,
            scrollable(container(tab_body).padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 4.0,
                left: 0.0,
            }))
            .height(Length::Fill),
            footer,
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .max_width(780.0)
    .max_height(640.0)
    .height(Length::Fill)
    .padding(22)
    .style(theme::modal_card_style(pal));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(16)
        .style(theme::bg_style(pal))
        .into()
}

fn view_mode_tab<'a>(st: &'a SetupDialogState, pal: Palette) -> Element<'a, SetupMsg> {
    let cur_preset = st.sel.matching_preset();

    let mut presets_row = row![].spacing(8);
    for p in ClassicPreset::ALL {
        let active = cur_preset == Some(p);
        presets_row = presets_row.push(
            button(
                column![
                    text(p.title()).size(13.5).color(if active { pal.accent } else { pal.text }),
                    text(p.subtitle()).size(11).color(pal.text_muted),
                ]
                .spacing(3),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::soft_active_btn_style(pal, active, 8.0))
            .on_press(SetupMsg::ApplyPreset(p)),
        );
    }

    // Lures card + Self-Paced / Variable N toggles
    let lure_pct = st.lure_chance * 100.0;
    let lure_s = if (lure_pct - lure_pct.round()).abs() < 0.05 {
        format!("{}%", lure_pct.round() as i32)
    } else {
        format!("{:.1}%", lure_pct)
    };
    let mut lure_pills = row![].spacing(4);
    for &lv in LURE_QUICK {
        let active = (lv - st.lure_chance).abs() < 0.005;
        let lbl = if (lv * 100.0 - (lv * 100.0).round()).abs() < 0.05 {
            format!("{}%", (lv * 100.0).round() as i32)
        } else {
            format!("{:.1}%", lv * 100.0)
        };
        lure_pills = lure_pills.push(
            button(container(text(lbl).size(11.5)).center_x(Length::Fill))
                .width(Length::Fill)
                .padding([6, 4])
                .style(theme::chip_btn_style(pal, active, 6.0))
                .on_press(SetupMsg::SetLure(lv)),
        );
    }
    lure_pills = lure_pills
        .push(
            button(text("<").size(12))
                .padding([6, 9])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SetupMsg::StepLure(-1)),
        )
        .push(
            button(text(">").size(12))
                .padding([6, 9])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SetupMsg::StepLure(1)),
        );

    let lures_card = container(
        column![
            row![
                text(format!("Lures (Interference): {}", lure_s))
                    .size(13)
                    .color(pal.text),
                Space::with_width(Length::Fill),
                text("Near-miss distractors at N+/-1")
                    .size(11)
                    .color(pal.text_muted),
            ]
            .align_y(Alignment::Center),
            lure_pills,
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Length::FillPortion(64))
    .style(theme::card_style(pal, 8.0));

    let toggles_col = column![
        mini_toggle("Self-Paced", st.sel.selfpaced, SetupMsg::ToggleModality("selfpaced"), pal),
        mini_toggle("Variable N", st.variable_nback, SetupMsg::ToggleVariable, pal),
    ]
    .spacing(8)
    .width(Length::FillPortion(36));

    let diff_row = row![lures_card, toggles_col]
        .spacing(10)
        .align_y(Alignment::Center);

    // Collapsible Custom Drawer (all 220 modes)
    let arrow = if st.custom_open { "v" } else { ">" };
    let drawer_btn = button(
        row![
            text(format!(
                "{}  Custom Modalities & Modifiers  (All 220 modes: Crab / Combination / 2x-4x)",
                arrow
            ))
            .size(12.5)
            .color(pal.text),
            Space::with_width(Length::Fill),
            text(if st.custom_open { "Hide" } else { "Expand" })
                .size(12)
                .color(pal.accent),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::subtle_btn_style(pal, 8.0))
    .on_press(SetupMsg::ToggleCustomDrawer);

    let mut col = column![
        text("CLASSIC PRESETS").size(10.5).color(pal.text_muted),
        presets_row,
        text("TRAINING DIFFICULTY").size(10.5).color(pal.text_muted),
        diff_row,
        drawer_btn,
    ]
    .spacing(10);

    if st.custom_open {
        let row1 = row![
            mod_card("Position", "3x3 grid", st.sel.position, SetupMsg::ToggleModality("position"), pal),
            mod_card("Color", "Square color", st.sel.color, SetupMsg::ToggleModality("color"), pal),
            mod_card("Image", "Sprite shape", st.sel.image, SetupMsg::ToggleModality("image"), pal),
        ]
        .spacing(8);
        let row2 = row![
            mod_card("Audio 1", "Primary voice", st.sel.audio, SetupMsg::ToggleModality("audio"), pal),
            mod_card("Audio 2", "Dual audio", st.sel.audio2, SetupMsg::ToggleModality("audio2"), pal),
            mod_card("Arithmetic", "Mental math", st.sel.arithmetic, SetupMsg::ToggleModality("arithmetic"), pal),
        ]
        .spacing(8);

        let mut multi_row = row![text("Stimuli:").size(12).color(pal.text_muted)].spacing(4).align_y(Alignment::Center);
        for n in 1..=4u8 {
            multi_row = multi_row.push(
                button(text(format!("{}x", n)).size(12))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.sel.multi == n, 6.0))
                    .on_press(SetupMsg::SetMulti(n)),
            );
        }

        let by_row = row![
            text("By:").size(12).color(pal.text_muted),
            button(text("Color").size(12))
                .padding([5, 10])
                .style(theme::chip_btn_style(pal, st.multi_mode == "color", 6.0))
                .on_press(SetupMsg::SetMultiMode("color".into())),
            button(text("Image").size(12))
                .padding([5, 10])
                .style(theme::chip_btn_style(pal, st.multi_mode == "image", 6.0))
                .on_press(SetupMsg::SetMultiMode("image".into())),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let modifiers_row = row![
            button(text("Crab Mode").size(12))
                .padding([6, 12])
                .style(theme::soft_active_btn_style(pal, st.sel.crab, 6.0))
                .on_press(SetupMsg::ToggleModality("crab")),
            button(text("Combination").size(12))
                .padding([6, 12])
                .style(theme::soft_active_btn_style(pal, st.sel.combination, 6.0))
                .on_press(SetupMsg::ToggleModality("combination")),
            Space::with_width(Length::Fill),
            multi_row,
            by_row,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        col = col.push(row1).push(row2).push(modifiers_row);
    } else {
        col = col.push(
            text("Tip: Click any preset above for instant setup, or expand Custom to combine any of the 220 modes.")
                .size(11.5)
                .color(pal.text_muted),
        );
    }

    col.into()
}

fn view_visual_tab<'a>(
    st: &'a SetupDialogState,
    modes: &'a ModeRegistry,
    res: &'a ResourcePaths,
    pack_thumbs: &'a [(String, Vec<Handle>)],
    shaded_sample: Option<Handle>,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    let cur_mods = st
        .resolved_mode_id(modes)
        .map(|id| modes.get(id).modalities.clone())
        .unwrap_or_default();
    let uses_grid = cur_mods.iter().any(|m| {
        matches!(
            m,
            Modality::Position1 | Modality::Color | Modality::Image | Modality::VisVis | Modality::Vis1
        )
    });
    let uses_images = cur_mods.contains(&Modality::Image)
        || (st.sel.multi > 1 && st.multi_mode == "image");

    let appearance_card = container(
        column![
            row![
                text("GRID & SQUARE APPEARANCE").size(11).color(if uses_grid { pal.ok } else { pal.text_muted }),
                text(if uses_grid { "·  ACTIVE" } else { "·  AUDIO-ONLY MODE" })
                    .size(11)
                    .color(pal.text_muted),
            ]
            .spacing(6),
            row![
                text("Theme:").size(12).color(pal.text_secondary),
                button(text("Light").size(11.5))
                    .padding([5, 9])
                    .style(theme::chip_btn_style(pal, st.theme_preset == ThemePreset::Light, 6.0))
                    .on_press(SetupMsg::SetTheme(ThemePreset::Light)),
                button(text("Paper").size(11.5))
                    .padding([5, 9])
                    .style(theme::chip_btn_style(pal, st.theme_preset == ThemePreset::Paper, 6.0))
                    .on_press(SetupMsg::SetTheme(ThemePreset::Paper)),
                button(text("Matcha").size(11.5))
                    .padding([5, 9])
                    .style(theme::chip_btn_style(pal, st.theme_preset == ThemePreset::Matcha, 6.0))
                    .on_press(SetupMsg::SetTheme(ThemePreset::Matcha)),
                button(text("Ocean").size(11.5))
                    .padding([5, 9])
                    .style(theme::chip_btn_style(pal, st.theme_preset == ThemePreset::Ocean, 6.0))
                    .on_press(SetupMsg::SetTheme(ThemePreset::Ocean)),
                button(text("Dark").size(11.5))
                    .padding([5, 9])
                    .style(theme::chip_btn_style(pal, st.theme_preset == ThemePreset::Dark, 6.0))
                    .on_press(SetupMsg::SetTheme(ThemePreset::Dark)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                text("Material:").size(12).color(pal.text_secondary),
                button(text("Soft Ceramic").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.square_material == SquareMaterial::Ceramic, 6.0))
                    .on_press(SetupMsg::SetSquareMaterial(SquareMaterial::Ceramic)),
                button(text("Focus Dot").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.square_material == SquareMaterial::FocusDot, 6.0))
                    .on_press(SetupMsg::SetSquareMaterial(SquareMaterial::FocusDot)),
                button(text("Legacy Shaded").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.square_material == SquareMaterial::Shaded, 6.0))
                    .on_press(SetupMsg::SetSquareMaterial(SquareMaterial::Shaded)),
                button(text("Crisp Classic").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.square_material == SquareMaterial::Classic, 6.0))
                    .on_press(SetupMsg::SetSquareMaterial(SquareMaterial::Classic)),
                Space::with_width(Length::Fill),
                mini_toggle("Animate", st.animate_squares, SetupMsg::ToggleAnimate, pal),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                mini_toggle("Gridlines", st.gridlines, SetupMsg::ToggleGridlines, pal),
                mini_toggle("Crosshair", st.crosshairs, SetupMsg::ToggleCrosshairs, pal),
                mini_toggle("Focus Lead-in", st.focus_lead_in, SetupMsg::ToggleFocusLeadIn, pal),
                mini_toggle("Zen HUD (F8)", st.hide_text, SetupMsg::ToggleHideText, pal),
            ]
            .spacing(8),
            row![
                text("Feedback:").size(12).color(pal.text_muted),
                button(text("Classic").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.show_feedback && st.feedback_style == FeedbackStyle::Classic, 6.0))
                    .on_press(SetupMsg::SetFeedbackStyle(FeedbackStyle::Classic)),
                button(text("Silent Confirm").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.show_feedback && st.feedback_style == FeedbackStyle::Silent, 6.0))
                    .on_press(SetupMsg::SetFeedbackStyle(FeedbackStyle::Silent)),
                button(text("Edge Glow").size(11.5))
                    .padding([5, 10])
                    .style(theme::chip_btn_style(pal, st.show_feedback && st.feedback_style == FeedbackStyle::Edge, 6.0))
                    .on_press(SetupMsg::SetFeedbackStyle(FeedbackStyle::Edge)),
                mini_toggle("Enabled", st.show_feedback, SetupMsg::ToggleFeedback, pal),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::active_card_style(pal, 8.0));

    let preview_pal = theme::palette_for(st.theme_preset);
    let preview_card = container(
        column![
            text("LIVE PREVIEW").size(10.5).color(pal.text_muted),
            view_mini_grid_preview(
                preview_pal,
                st.square_material,
                st.gridlines,
                st.crosshairs,
                shaded_sample,
            ),
            text(st.theme_preset.label()).size(10.5).color(pal.text_muted),
        ]
        .align_x(Alignment::Center)
        .spacing(7),
    )
    .padding(10)
    .width(Length::Fixed(132.0))
    .align_x(Alignment::Center)
    .style(theme::card_style(pal, 8.0));

    // Image Sprite Packs (2-column grid with real 4-sprite thumbnails!)
    let mut packs_col = column![].spacing(8);
    for pair in pack_thumbs.chunks(2) {
        let mut r = row![].spacing(10);
        for (pack_name, handles) in pair {
            let checked = st.image_selected.contains(pack_name);
            let count = res.sprites.get(pack_name).map(|v| v.len()).unwrap_or(0);
            let title = pack_name
                .replace('-', " ")
                .split_whitespace()
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(first) => format!("{}{}", first.to_ascii_uppercase(), c.as_str()),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");

            let mut thumbs_row = row![].spacing(6);
            for h in handles {
                thumbs_row = thumbs_row.push(
                    container(Image::new(h.clone()).width(Length::Fixed(34.0)).height(Length::Fixed(34.0)))
                        .padding(4)
                        .style(theme::subtle_card_style(pal, 6.0)),
                );
            }

            let card_btn = button(
                column![
                    row![
                        text(title)
                            .size(13)
                            .color(if checked && uses_images { pal.accent } else { pal.text }),
                        Space::with_width(Length::Fill),
                        text(format!("{} sprites", count)).size(11).color(pal.text_muted),
                        container(text(if checked { "v" } else { " " }).size(11).color(pal.accent_text))
                            .width(Length::Fixed(18.0))
                            .height(Length::Fixed(18.0))
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center)
                            .style(move |_| container::Style {
                                background: Some(iced::Background::Color(if checked {
                                    pal.accent
                                } else {
                                    pal.surface_subtle
                                })),
                                border: iced::Border {
                                    color: if checked { pal.accent } else { pal.border },
                                    width: 1.0,
                                    radius: 4.0.into(),
                                },
                                ..Default::default()
                            }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    thumbs_row,
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(10)
            .style(theme::soft_active_btn_style(pal, checked && uses_images, 8.0))
            .on_press(SetupMsg::ToggleImagePack(pack_name.clone()));

            r = r.push(card_btn);
        }
        if pair.len() == 1 {
            r = r.push(Space::with_width(Length::Fill));
        }
        packs_col = packs_col.push(r);
    }

    column![
        row![appearance_card, preview_card].spacing(10),
        row![
            text("IMAGE SPRITE PACKS").size(11).color(if uses_images { pal.ok } else { pal.text_muted }),
            text(if uses_images {
                "·  ACTIVE IN CURRENT MODE"
            } else {
                "·  NOT USED IN THIS MODE (PRE-CONFIGURE)"
            })
            .size(11)
            .color(pal.text_muted),
        ]
        .spacing(6),
        packs_col,
    ]
    .spacing(12)
    .into()
}

fn view_audio_tab<'a>(
    st: &'a SetupDialogState,
    modes: &'a ModeRegistry,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    let cur_mods = st
        .resolved_mode_id(modes)
        .map(|id| modes.get(id).modalities.clone())
        .unwrap_or_default();
    let uses_a1 = cur_mods.contains(&Modality::Audio);
    let uses_a2 = cur_mods.contains(&Modality::Audio2);

    let vol_bar = container(
        row![
            vol_stepper("SFX Vol", st.sfx_volume, SetupMsg::StepSfxVol(-1), SetupMsg::StepSfxVol(1), pal),
            mini_toggle("Music", st.use_music, SetupMsg::ToggleMusic, pal),
            vol_stepper("Music Vol", st.music_volume, SetupMsg::StepMusicVol(-1), SetupMsg::StepMusicVol(1), pal),
            mini_toggle("Applause", st.use_applause, SetupMsg::ToggleApplause, pal),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(10)
    .width(Length::Fill)
    .style(theme::card_style(pal, 8.0));

    let ch1 = channel_column(
        1,
        "AUDIO CHANNEL 1",
        if uses_a1 { "ACTIVE" } else { "NOT USED" },
        uses_a1,
        &st.chan1,
        &st.sound_sets_all,
        &st.sound1_selected,
        pal,
    );
    let ch2 = channel_column(
        2,
        "AUDIO CHANNEL 2",
        if uses_a2 { "ACTIVE" } else { "DUAL AUDIO ONLY" },
        uses_a2,
        &st.chan2,
        &st.sound_sets_all,
        &st.sound2_selected,
        pal,
    );

    column![
        text("VOLUME & REWARD AUDIO").size(10.5).color(pal.text_muted),
        vol_bar,
        row![ch1, ch2].spacing(14),
    ]
    .spacing(10)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn channel_column<'a>(
    ch_num: u8,
    title: &'static str,
    badge: &'static str,
    active: bool,
    pan: &'a str,
    sets: &'a [String],
    selected: &'a BTreeSet<String>,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    let header = row![
        text(title).size(11.5).color(if active { pal.text } else { pal.text_muted }),
        Space::with_width(Length::Fill),
        text(badge).size(10.5).color(if active { pal.ok } else { pal.text_muted }),
    ];

    let mut pan_row = row![text("Pan:").size(11.5).color(pal.text_muted)]
        .spacing(4)
        .align_y(Alignment::Center);
    for (val, lbl) in [("left", "Left"), ("center", "Center"), ("right", "Right")] {
        pan_row = pan_row.push(
            button(container(text(lbl).size(11.5)).center_x(Length::Fill))
                .width(Length::Fill)
                .padding([5, 4])
                .style(theme::chip_btn_style(pal, pan == val, 6.0))
                .on_press(SetupMsg::SetChannelPan(ch_num, val.into())),
        );
    }

    let mut list = column![].spacing(5);
    for sname in sets {
        let checked = selected.contains(sname);
        let disp = sname
            .replace('-', " ")
            .split_whitespace()
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), c.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        let r = row![
            button(
                row![
                    container(text(if checked { "v" } else { " " }).size(10.5).color(pal.accent_text))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(move |_| container::Style {
                            background: Some(iced::Background::Color(if checked {
                                pal.accent
                            } else {
                                pal.surface_subtle
                            })),
                            border: iced::Border {
                                color: if checked { pal.accent } else { pal.border },
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        }),
                    text(disp)
                        .size(12.5)
                        .color(if checked { pal.text } else { pal.text_secondary }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(theme::soft_active_btn_style(pal, checked, 6.0))
            .on_press(SetupMsg::ToggleSoundSet(ch_num, sname.clone())),
            button(text("Play").size(11.5))
                .padding([7, 12])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SetupMsg::PreviewSound(sname.clone())),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        list = list.push(r);
    }

    column![header, pan_row, list]
        .spacing(8)
        .width(Length::Fill)
        .into()
}

fn mini_toggle<'a>(
    label: &'static str,
    on: bool,
    msg: SetupMsg,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    button(
        row![
            text(label).size(12).color(if on { pal.accent } else { pal.text }),
            Space::with_width(Length::Fill),
            text(if on { "ON" } else { "OFF" })
                .size(11)
                .color(if on { pal.accent } else { pal.text_muted }),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([7, 10])
    .style(theme::soft_active_btn_style(pal, on, 6.0))
    .on_press(msg)
    .into()
}

fn mod_card<'a>(
    title: &'static str,
    sub: &'static str,
    on: bool,
    msg: SetupMsg,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    button(
        row![
            text(title).size(12.5).color(if on { pal.accent } else { pal.text }),
            Space::with_width(Length::Fill),
            text(sub).size(11).color(pal.text_muted),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::soft_active_btn_style(pal, on, 6.0))
    .on_press(msg)
    .into()
}

fn vol_stepper<'a>(
    label: &'static str,
    vol: f32,
    dec: SetupMsg,
    inc: SetupMsg,
    pal: Palette,
) -> Element<'a, SetupMsg> {
    row![
        text(label).size(11.5).color(pal.text_secondary),
        button(text("-").size(12))
            .padding([4, 8])
            .style(theme::subtle_btn_style(pal, 5.0))
            .on_press(dec),
        container(text(format!("{}%", (vol * 100.0).round() as i32)).size(11.5).color(pal.text))
            .width(Length::Fixed(44.0))
            .align_x(Alignment::Center)
            .padding([4, 2])
            .style(theme::subtle_card_style(pal, 5.0)),
        button(text("+").size(12))
            .padding([4, 8])
            .style(theme::subtle_btn_style(pal, 5.0))
            .on_press(inc),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}
