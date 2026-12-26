use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};

use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone)]
pub enum ScoringGuideMsg {
    Close,
}

pub struct ScoringGuideData {
    pub jaeggi_scoring: bool,
    pub jaeggi_mode: bool,
    pub adv_th: i32,
    pub flb_th: i32,
    pub flb_sessions: u32,
    pub lure_chance: f32,
}

pub fn view<'a>(d: &ScoringGuideData, pal: Palette) -> Element<'a, ScoringGuideMsg> {
    let header = row![
        column![
            text("Scoring & Rules Guide").size(20).color(pal.text),
            text("How Brain Workshop calculates accuracy, N-Back progression, and Jaeggi 2008 rules.")
                .size(12)
                .color(pal.text_muted),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        button(text("x").size(14))
            .padding([6, 11])
            .style(theme::ghost_btn_style(pal, 6.0))
            .on_press(ScoringGuideMsg::Close),
    ]
    .align_y(Alignment::Center);

    let active_name = if d.jaeggi_mode {
        "Jaeggi (2008) Protocol Mode"
    } else if d.jaeggi_scoring {
        "Jaeggi Scoring Formula"
    } else {
        "Brain Workshop Standard Formula"
    };
    let lure_pct = (d.lure_chance * 100.0).round() as i32;
    let active_banner = container(
        column![
            text(format!("Currently Active:  {}", active_name))
                .size(14)
                .color(pal.accent),
            text(format!(
                "Advance >= {}%   ·   Fallback < {}% ({} strike{})   ·   Lures: {}%",
                d.adv_th,
                d.flb_th,
                if d.jaeggi_mode { 1 } else { d.flb_sessions },
                if d.jaeggi_mode || d.flb_sessions == 1 { "" } else { "s" },
                lure_pct,
            ))
            .size(12)
            .color(pal.text_secondary),
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .padding([10, 14])
    .style(theme::active_card_style(pal, 8.0));

    // Side-by-side formula cards
    let std_card = container(
        column![
            row![
                text("Brain Workshop Standard").size(14).color(pal.text),
                Space::with_width(Length::Fill),
                text(if !d.jaeggi_scoring { "ACTIVE" } else { "DEFAULT" })
                    .size(10.5)
                    .color(if !d.jaeggi_scoring { pal.ok } else { pal.text_muted }),
            ],
            container(text("Score  =  TP / (TP + FP + FN)").size(13).color(pal.accent))
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::subtle_card_style(pal, 6.0)),
            text("• TP (Hit): Pressed on a true match\n• FN (Miss): Forgot to press on a match\n• FP (False Alarm): Pressed on a non-match\n• TN (Correct Rejection): Not rewarded with free points")
                .size(11.8)
                .color(pal.text_secondary),
            text("Example: 6 matches -> 5 hits, 1 miss, 1 false alarm:\n5 / (5 + 1 + 1) = 71%")
                .size(11.5)
                .color(pal.text_muted),
            text("0-Match Rule: If 0 matches occur and you make 0 errors, you score 100% (N-Back held; no fallback penalty). 0-match channels stay N/A on Visual/Audio charts.")
                .size(11.5)
                .color(pal.ok),
        ]
        .spacing(8),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::selectable_card_style(pal, !d.jaeggi_scoring, 8.0));

    let jaeggi_card = container(
        column![
            row![
                text("Jaeggi (2008) Protocol").size(14).color(pal.text),
                Space::with_width(Length::Fill),
                text(if d.jaeggi_scoring { "ACTIVE" } else { "OPTIONAL" })
                    .size(10.5)
                    .color(if d.jaeggi_scoring { pal.ok } else { pal.text_muted }),
            ],
            container(
                text("Score  =  min( (TP + TN) / All Trials )")
                    .size(13)
                    .color(pal.accent)
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(theme::subtle_card_style(pal, 6.0)),
            text("• Counts correct non-responses (TN) as correct\n• Scores Position and Audio separately\n• Session score = the LOWER of the two channels\n• Forces exact 4 visual + 4 audio + 2 dual matches")
                .size(11.8)
                .color(pal.text_secondary),
            text("Example: 20 scored trials, 18 correct on Visual (90%), 17 on Audio (85%) -> Session Score = 85%")
                .size(11.5)
                .color(pal.text_muted),
            text("Thresholds are stricter (90% / 75%) because TN raises baseline accuracy.")
                .size(11.5)
                .color(pal.text_muted),
        ]
        .spacing(8),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::selectable_card_style(pal, d.jaeggi_scoring, 8.0));

    let rules_card = container(
        column![
            text("PROGRESSION, MANUAL MODE & LURES")
                .size(10.5)
                .color(pal.text_muted),
            text("• Standard vs Manual: Standard enforces adaptive level-up/fallback and charts official progression. Manual lets you freely adjust N, trials, and speed (F1-F6) for custom drills.")
                .size(12)
                .color(pal.text_secondary),
            text("• Adaptive Staircase: Scoring >= Advance threshold raises N by +1. Scoring < Fallback threshold adds a strike; hitting the strike limit drops N by -1.")
                .size(12)
                .color(pal.text_secondary),
            text("• Lures (Interference): Deliberate near-miss distractors at N-1 / N+1 train executive control rather than passive familiarity, and work in both Standard and Manual modes.")
                .size(12)
                .color(pal.text_secondary),
            text("• Unified Session Log: Every session saves to sessions.jsonl (per-trial replay, RT distribution, 3x3 error hotspots, and lure resistance), with automatic lossless import from legacy stats.txt.")
                .size(12)
                .color(pal.text_secondary),
        ]
        .spacing(6),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::card_style(pal, 8.0));

    let footer = row![
        text("Tip: Adjust thresholds anytime in Settings (O) -> Rules & Scoring")
            .size(11.5)
            .color(pal.text_muted),
        Space::with_width(Length::Fill),
        button(text("Got it (Esc)").size(13))
            .padding([8, 18])
            .style(theme::primary_btn_style(pal, 8.0))
            .on_press(ScoringGuideMsg::Close),
    ]
    .align_y(Alignment::Center);

    let body = column![
        row![std_card, jaeggi_card].spacing(12),
        rules_card,
    ]
    .spacing(12);

    let card = container(
        column![
            header,
            active_banner,
            scrollable(container(body).padding(iced::Padding {
                top: 0.0,
                right: 10.0,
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
