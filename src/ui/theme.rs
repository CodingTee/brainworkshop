use iced::gradient::Linear;
use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Gradient, Radians, Shadow, Theme};

use crate::config::ThemePreset;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub preset: ThemePreset,
    pub dark: bool,
    pub bg: Color,
    pub stage_bg: Color,
    pub sidebar_bg: Color,
    pub glow_top: Color,
    pub surface: Color,
    pub surface_subtle: Color,
    pub surface_hover: Color,
    pub surface_active: Color,
    pub hairline: Color,
    pub border: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_text: Color,
    pub stimulus_primary: Color,
    pub channel_visual: Color,
    pub channel_audio: Color,
    pub chart_max: Color,
    pub ok: Color,
    pub ok_soft: Color,
    pub warn: Color,
    pub warn_soft: Color,
    pub violet: Color,
    pub violet_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub btn: Color,
    pub btn_hover: Color,
    pub input_bg: Color,
    pub toggle_off: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub fn rgba_u8(c: [u8; 4]) -> Color {
    Color::from_rgba(
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    )
}

pub fn palette(dark: bool) -> Palette {
    palette_for(if dark { ThemePreset::Dark } else { ThemePreset::Light })
}

/// Curated 5-theme atmosphere palette library (every preset calibrated for high stimulus contrast).
pub fn palette_for(preset: ThemePreset) -> Palette {
    match preset {
        ThemePreset::Light => Palette {
            preset,
            dark: false,
            bg: rgb(245, 247, 251),
            stage_bg: Color::WHITE,
            sidebar_bg: rgb(246, 248, 251),
            glow_top: rgb(238, 244, 255),
            surface: Color::WHITE,
            surface_subtle: rgb(241, 245, 249),
            surface_hover: rgb(232, 238, 247),
            surface_active: rgb(236, 243, 255),
            hairline: rgb(226, 232, 240),
            border: rgb(203, 213, 225),
            text: rgb(15, 23, 42),
            text_secondary: rgb(71, 85, 105),
            text_muted: rgb(116, 130, 150),
            accent: rgb(37, 99, 235),
            accent_hover: rgb(29, 78, 216),
            accent_text: Color::WHITE,
            stimulus_primary: rgb(37, 99, 235),
            channel_visual: rgb(37, 99, 235),
            channel_audio: rgb(194, 104, 10),
            chart_max: rgb(16, 148, 92),
            ok: rgb(16, 148, 92),
            ok_soft: rgb(232, 249, 241),
            warn: rgb(194, 104, 10),
            warn_soft: rgb(254, 243, 226),
            violet: rgb(124, 58, 237),
            violet_soft: rgb(243, 238, 255),
            danger: rgb(220, 38, 38),
            danger_soft: rgb(254, 242, 242),
            btn: rgb(243, 246, 250),
            btn_hover: rgb(230, 236, 246),
            input_bg: Color::WHITE,
            toggle_off: rgb(192, 202, 216),
        },
        ThemePreset::Dark => Palette {
            preset,
            dark: true,
            bg: rgb(11, 15, 23),
            stage_bg: rgb(11, 15, 23),
            sidebar_bg: rgb(15, 20, 31),
            glow_top: rgb(18, 28, 48),
            surface: rgb(20, 26, 38),
            surface_subtle: rgb(26, 33, 48),
            surface_hover: rgb(33, 43, 62),
            surface_active: rgb(28, 46, 78),
            hairline: rgb(36, 45, 64),
            border: rgb(52, 65, 90),
            text: rgb(243, 246, 251),
            text_secondary: rgb(164, 177, 198),
            text_muted: rgb(112, 126, 149),
            accent: rgb(59, 130, 246),
            accent_hover: rgb(96, 165, 250),
            accent_text: Color::WHITE,
            stimulus_primary: rgb(59, 130, 246),
            channel_visual: rgb(59, 130, 246),
            channel_audio: rgb(251, 191, 36),
            chart_max: rgb(52, 211, 153),
            ok: rgb(52, 211, 153),
            ok_soft: rgb(16, 46, 38),
            warn: rgb(251, 191, 36),
            warn_soft: rgb(56, 40, 14),
            violet: rgb(167, 139, 250),
            violet_soft: rgb(42, 30, 68),
            danger: rgb(248, 113, 113),
            danger_soft: rgb(56, 22, 28),
            btn: rgb(28, 36, 52),
            btn_hover: rgb(39, 50, 72),
            input_bg: rgb(15, 20, 30),
            toggle_off: rgb(62, 74, 98),
        },
        // Warm Paper — Kindle / fine-press study desk: warm parchment + charcoal ink + terracotta
        ThemePreset::Paper => Palette {
            preset,
            dark: false,
            bg: rgb(241, 235, 223),
            stage_bg: rgb(248, 244, 235),
            sidebar_bg: rgb(238, 231, 217),
            glow_top: rgb(244, 229, 206),
            surface: rgb(253, 250, 244),
            surface_subtle: rgb(236, 229, 215),
            surface_hover: rgb(228, 219, 202),
            surface_active: rgb(249, 233, 225),
            hairline: rgb(221, 211, 195),
            border: rgb(196, 183, 164),
            text: rgb(38, 32, 26),
            text_secondary: rgb(94, 82, 70),
            text_muted: rgb(138, 124, 108),
            accent: rgb(194, 89, 52),
            accent_hover: rgb(168, 72, 39),
            accent_text: Color::WHITE,
            stimulus_primary: rgb(174, 70, 34),
            // Fountain-pen indigo blue (Visual) vs vintage honey amber (Audio) — 170° separation on parchment!
            channel_visual: rgb(43, 95, 143),
            channel_audio: rgb(184, 122, 20),
            chart_max: rgb(36, 122, 84),
            ok: rgb(36, 122, 84),
            ok_soft: rgb(226, 242, 232),
            warn: rgb(184, 122, 20),
            warn_soft: rgb(250, 236, 210),
            violet: rgb(125, 78, 152),
            violet_soft: rgb(240, 231, 246),
            // Cool ruby crimson — unmistakably distinct from warm burnt-orange terracotta accent
            danger: rgb(200, 30, 69),
            danger_soft: rgb(252, 230, 236),
            btn: rgb(238, 231, 217),
            btn_hover: rgb(226, 217, 200),
            input_bg: rgb(253, 250, 244),
            toggle_off: rgb(190, 178, 160),
        },
        // Matcha Zen — misty botanical sanctuary: sage mist + pine needle ink + calm emerald
        ThemePreset::Matcha => Palette {
            preset,
            dark: false,
            bg: rgb(232, 241, 236),
            stage_bg: rgb(244, 249, 246),
            sidebar_bg: rgb(230, 240, 234),
            glow_top: rgb(219, 237, 227),
            surface: rgb(251, 254, 252),
            surface_subtle: rgb(228, 239, 232),
            surface_hover: rgb(215, 231, 221),
            surface_active: rgb(220, 242, 231),
            hairline: rgb(206, 224, 213),
            border: rgb(176, 201, 187),
            text: rgb(22, 41, 32),
            text_secondary: rgb(69, 98, 84),
            text_muted: rgb(110, 138, 124),
            accent: rgb(30, 122, 86),
            accent_hover: rgb(22, 100, 70),
            accent_text: Color::WHITE,
            stimulus_primary: rgb(30, 122, 86),
            // Deep indigo (Visual) vs ochre gold (Audio) & plum (Max N) so nothing collides with Pine accent
            channel_visual: rgb(43, 94, 167),
            channel_audio: rgb(184, 114, 18),
            chart_max: rgb(109, 78, 166),
            ok: rgb(22, 138, 92),
            ok_soft: rgb(218, 245, 232),
            warn: rgb(184, 114, 18),
            warn_soft: rgb(251, 240, 216),
            violet: rgb(108, 82, 168),
            violet_soft: rgb(236, 232, 248),
            danger: rgb(198, 52, 58),
            danger_soft: rgb(252, 234, 235),
            btn: rgb(229, 240, 233),
            btn_hover: rgb(214, 230, 220),
            input_bg: rgb(251, 254, 252),
            toggle_off: rgb(172, 196, 182),
        },
        // Deep Ocean — calm abyssal observatory: deep navy + crisp luminous cyan + warm amber
        ThemePreset::Ocean => Palette {
            preset,
            dark: true,
            bg: rgb(11, 24, 37),
            stage_bg: rgb(11, 24, 37),
            sidebar_bg: rgb(15, 32, 49),
            glow_top: rgb(18, 49, 72),
            surface: rgb(19, 39, 59),
            surface_subtle: rgb(24, 48, 72),
            surface_hover: rgb(32, 62, 92),
            surface_active: rgb(20, 68, 92),
            hairline: rgb(32, 60, 86),
            border: rgb(48, 82, 114),
            text: rgb(232, 244, 252),
            text_secondary: rgb(150, 182, 208),
            text_muted: rgb(100, 134, 162),
            accent: rgb(34, 184, 207),
            accent_hover: rgb(56, 204, 224),
            accent_text: rgb(8, 22, 34),
            stimulus_primary: rgb(34, 184, 207),
            channel_visual: rgb(34, 184, 207),
            channel_audio: rgb(245, 159, 0),
            chart_max: rgb(177, 151, 252),
            ok: rgb(56, 217, 169),
            ok_soft: rgb(16, 56, 52),
            warn: rgb(250, 176, 5),
            warn_soft: rgb(58, 46, 18),
            violet: rgb(177, 151, 252),
            violet_soft: rgb(42, 36, 76),
            danger: rgb(255, 107, 107),
            danger_soft: rgb(62, 26, 36),
            btn: rgb(25, 50, 74),
            btn_hover: rgb(34, 66, 96),
            input_bg: rgb(13, 29, 44),
            toggle_off: rgb(54, 84, 112),
        },
    }
}

/// Preview swatch `(background, accent)` colors for the compact 5-theme selector.
pub fn theme_swatch_colors(preset: ThemePreset) -> (Color, Color) {
    let p = palette_for(preset);
    (p.stage_bg, p.accent)
}

pub fn iced_theme_for(preset: ThemePreset) -> Theme {
    let p = palette_for(preset);
    Theme::custom(
        preset.label().to_string(),
        iced::theme::Palette {
            background: p.bg,
            text: p.text,
            primary: p.accent,
            success: p.ok,
            danger: p.danger,
        },
    )
}

/// Subtle top ambient glow strictly for the Dashboard gallery (NEVER used during active gameplay).
pub fn dashboard_stage_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let grad = Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, p.glow_top)
            .add_stop(0.42, p.stage_bg)
            .add_stop(1.0, p.stage_bg);
        container::Style {
            background: Some(Background::Gradient(Gradient::Linear(grad))),
            text_color: Some(p.text),
            ..Default::default()
        }
    }
}

/// Pure flat distraction-free background for active gameplay (same color family as Dashboard, zero glow/noise).
pub fn game_stage_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.stage_bg)),
        text_color: Some(p.text),
        ..Default::default()
    }
}

// --- Reusable Container Styles ---

pub fn bg_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg)),
        text_color: Some(p.text),
        ..Default::default()
    }
}

pub fn surface_bar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        text_color: Some(p.text),
        border: Border {
            color: p.hairline,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        text_color: Some(p.text),
        border: Border {
            color: p.hairline,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn subtle_card_style(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_subtle)),
        text_color: Some(p.text),
        border: Border {
            color: p.hairline,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn active_card_style(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_active)),
        text_color: Some(p.text),
        border: Border {
            color: p.accent,
            width: 1.5,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn selectable_card_style(
    p: Palette,
    active: bool,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        if active {
            container::Style {
                background: Some(Background::Color(p.surface_active)),
                text_color: Some(p.text),
                border: Border {
                    color: p.accent,
                    width: 1.5,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(Background::Color(p.surface)),
                text_color: Some(p.text),
                border: Border {
                    color: p.hairline,
                    width: 1.0,
                    radius: radius.into(),
                },
                shadow: Shadow::default(),
            }
        }
    }
}

pub fn modal_card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        text_color: Some(p.text),
        border: Border {
            color: p.border,
            width: 1.5,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn banner_style(bg: Color, border_col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn color_swatch_style(col: Color, border_col: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(col)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_style(bg: Color, border_col: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn feature_card_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c) = match status {
            button::Status::Hovered | button::Status::Pressed => (p.surface_active, p.accent),
            button::Status::Disabled => (p.surface_subtle, p.hairline),
            button::Status::Active => (p.surface, p.hairline),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn sidebar_nav_style(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_c, txt) = if active {
            (Some(Background::Color(p.surface)), p.hairline, p.text)
        } else if hovered {
            (Some(Background::Color(p.surface_hover)), Color::TRANSPARENT, p.text)
        } else {
            (None, Color::TRANSPARENT, p.text_secondary)
        };
        button::Style {
            background: bg,
            text_color: txt,
            border: Border {
                color: border_c,
                width: if active { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

// --- Reusable Button Styles ---

pub fn primary_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.accent_hover,
            button::Status::Disabled => p.toggle_off,
            button::Status::Active => p.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.accent_text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn secondary_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c) = match status {
            button::Status::Hovered | button::Status::Pressed => (p.surface_hover, p.border),
            _ => (p.surface, p.hairline),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c) = match status {
            button::Status::Hovered | button::Status::Pressed => (p.btn_hover, p.border),
            _ => (p.btn, p.hairline),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn chip_btn_style(
    p: Palette,
    active: bool,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => p.accent_hover,
                _ => p.accent,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.accent_text,
                border: Border {
                    color: p.accent,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        } else {
            let (bg, border_c) = match status {
                button::Status::Hovered | button::Status::Pressed => (p.surface_hover, p.border),
                _ => (p.surface_subtle, p.hairline),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.text_secondary,
                border: Border {
                    color: border_c,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn soft_active_btn_style(
    p: Palette,
    active: bool,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if active {
            button::Style {
                background: Some(Background::Color(p.surface_active)),
                text_color: p.accent,
                border: Border {
                    color: p.accent,
                    width: 1.5,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        } else {
            let (bg, border_c) = match status {
                button::Status::Hovered | button::Status::Pressed => (p.surface_hover, p.border),
                _ => (p.surface, p.hairline),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.text,
                border: Border {
                    color: border_c,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn ghost_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => Some(Background::Color(p.surface_hover)),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.text_secondary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_btn_style(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    confirm_danger_btn_style(p, true, radius)
}

pub fn confirm_danger_btn_style(
    p: Palette,
    danger: bool,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        if danger {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => p.danger,
                _ => p.danger_soft,
            };
            let fg = match status {
                button::Status::Hovered | button::Status::Pressed => Color::WHITE,
                _ => p.danger,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    color: p.danger,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        } else {
            let (bg, border_c) = match status {
                button::Status::Hovered | button::Status::Pressed => (p.surface_hover, p.border),
                _ => (p.surface, p.hairline),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.text,
                border: Border {
                    color: border_c,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn search_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_c = match status {
            text_input::Status::Focused => p.accent,
            text_input::Status::Hovered => p.border,
            _ => p.hairline,
        };
        text_input::Style {
            background: Background::Color(p.input_bg),
            border: Border {
                color: border_c,
                width: if matches!(status, text_input::Status::Focused) { 1.5 } else { 1.0 },
                radius: 6.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text,
            selection: p.surface_active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel_luminance(c: Color) -> f32 {
        let ch = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }

    fn contrast_ratio(a: Color, b: Color) -> f32 {
        let la = rel_luminance(a);
        let lb = rel_luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn hue_deg(c: Color) -> f32 {
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let d = max - min;
        if d < 1e-4 {
            return 0.0;
        }
        let h = if (max - c.r).abs() < 1e-5 {
            ((c.g - c.b) / d) % 6.0
        } else if (max - c.g).abs() < 1e-5 {
            (c.b - c.r) / d + 2.0
        } else {
            (c.r - c.g) / d + 4.0
        };
        let deg = h * 60.0;
        if deg < 0.0 { deg + 360.0 } else { deg }
    }

    fn hue_diff(a: Color, b: Color) -> f32 {
        let d = (hue_deg(a) - hue_deg(b)).abs();
        d.min(360.0 - d)
    }

    #[test]
    fn regression_all_five_themes_have_high_text_and_stimulus_contrast() {
        for preset in ThemePreset::ALL {
            let p = palette_for(preset);
            let txt_cr = contrast_ratio(p.stage_bg, p.text);
            let stim_cr = contrast_ratio(p.stage_bg, p.stimulus_primary);
            assert!(
                txt_cr >= 7.0,
                "Theme {:?} text contrast too low: {:.2}",
                preset,
                txt_cr
            );
            assert!(
                stim_cr >= 3.5,
                "Theme {:?} stimulus square contrast too low: {:.2}",
                preset,
                stim_cr
            );
            // Semantic channels must be unmistakably distinct in hue across every theme
            let vis_aud_hue = hue_diff(p.channel_visual, p.channel_audio);
            assert!(
                vis_aud_hue >= 90.0,
                "Theme {:?} Visual vs Audio hue separation too small: {:.1} deg",
                preset,
                vis_aud_hue
            );
            let avg_max_hue = hue_diff(p.accent, p.chart_max);
            assert!(
                avg_max_hue >= 50.0,
                "Theme {:?} Avg N vs Max N hue separation too small: {:.1} deg",
                preset,
                avg_max_hue
            );
            let vis_cr = contrast_ratio(p.stage_bg, p.channel_visual);
            let aud_cr = contrast_ratio(p.stage_bg, p.channel_audio);
            assert!(
                vis_cr >= 3.2 && aud_cr >= 3.0,
                "Theme {:?} channel contrast too low: vis={:.2}, aud={:.2}",
                preset,
                vis_cr,
                aud_cr
            );
        }
    }
}
