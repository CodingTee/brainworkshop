use iced::widget::image::Handle;
use iced::widget::{column, container, row, text, Image, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::config::SquareMaterial;
use crate::engine::PeripheralFeedback;
use crate::ui::theme::{self, rgba_u8, Palette};

/// Subtle luminous rim highlight color for Soft Ceramic tiles.
fn ceramic_rim_color(col: Color) -> Color {
    Color::from_rgba(
        (col.r + (1.0 - col.r) * 0.34).clamp(0.0, 1.0),
        (col.g + (1.0 - col.g) * 0.34).clamp(0.0, 1.0),
        (col.b + (1.0 - col.b) * 0.34).clamp(0.0, 1.0),
        (col.a * 0.85).clamp(0.0, 1.0),
    )
}

#[derive(Debug, Clone)]
pub struct DrawableStimulus {
    pub position: i32,
    pub color: [u8; 4],
    pub text: Option<String>,
    pub image: Option<Handle>,
}

pub struct GameFieldData<'a> {
    pub dark: bool,
    pub pal: Palette,
    pub gridlines: bool,
    pub crosshairs: bool,
    pub field_expand: bool,
    pub square_material: SquareMaterial,
    pub old_style_squares: bool,
    pub sharp_corners: bool,
    pub animate: bool,
    pub age_sec: f32,
    pub items: &'a [DrawableStimulus],
    pub variable_n: u32,
    pub paused: bool,
    pub hide_text: bool,
    pub fallback_slots: u32,
    pub fallback_progress: u32,
    pub show_lead_in: bool,
    pub focus_lead_in: bool,
    pub lead_in_progress: f32,
    pub lead_in_text: String,
    pub edge_feedback: PeripheralFeedback,
    pub trial_progress: f32,
    pub win_width: f32,
    pub win_height: f32,
}

/// Exact spatial mapping matching original Brain Workshop (`pos=0` center, `1..=8` outer cells).
/// Returns `(row 0..3 top-to-bottom, col 0..3 left-to-right)`.
fn position_to_row_col(pos: i32) -> (usize, usize) {
    let col_off = ((pos + 1).rem_euclid(3)) - 1; // -1, 0, +1
    let row_pyglet = (((pos.div_euclid(3)) + 1).rem_euclid(3)) - 1; // -1 bottom, 0 mid, +1 top
    let col = (col_off + 1) as usize;
    let row = (1 - row_pyglet) as usize;
    (row, col)
}

fn geometric_crosshair<'a, M: 'a>(size: f32, thickness: f32, col: Color) -> Element<'a, M> {
    let r = (thickness * 0.5).max(1.0);
    let h_bar = container(Space::new(Length::Fixed(size), Length::Fixed(thickness))).style(move |_| {
        container::Style {
            background: Some(Background::Color(col)),
            border: Border {
                radius: r.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    let v_bar = container(Space::new(Length::Fixed(thickness), Length::Fixed(size))).style(move |_| {
        container::Style {
            background: Some(Background::Color(col)),
            border: Border {
                radius: r.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });
    iced::widget::Stack::new()
        .push(
            container(h_bar)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .push(
            container(v_bar)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

/// Compute responsive in-game cell size so the 3x3 board scales smoothly with the window
/// (from compact 800x600 windows up to 1080p/2K/4K fullscreen) without colliding with HUD bars.
pub fn responsive_cell_size(win_width: f32, win_height: f32, hide_text: bool, field_expand: bool) -> f32 {
    let v_reserve = if hide_text { 96.0 } else { 156.0 };
    let avail = (win_width - 72.0).min(win_height - v_reserve).max(240.0);
    let ratio = if field_expand { 0.94 } else { 0.84 };
    ((avail * ratio) / 3.0).clamp(80.0, 280.0)
}

pub fn view_game_field<'a, M: 'a>(d: GameFieldData<'a>) -> Element<'a, M> {
    let pal = d.pal;
    let is_focus_dot = d.square_material == SquareMaterial::FocusDot;
    let raw_cell_sz: f32 = responsive_cell_size(d.win_width, d.win_height, d.hide_text, d.field_expand);
    let slot_gap: f32 = if is_focus_dot {
        (raw_cell_sz * 0.06).clamp(6.0, 12.0)
    } else {
        0.0
    };
    let cell_sz: f32 = (raw_cell_sz - slot_gap * 2.0 / 3.0).max(72.0);
    let board_content_w: f32 = cell_sz * 3.0 + slot_gap * 2.0;
    let cross_sz = (cell_sz * 0.14).clamp(14.0, 32.0);
    let cross_thick = (cell_sz * 0.016).clamp(2.0, 3.5);
    let grid_col = pal.border;

    let (anim_scale, anim_alpha) = if d.animate {
        let s = (1.0 + d.age_sec / 8.0).clamp(1.0, 1.08);
        let a = if d.age_sec > 0.4 {
            (1.0 - (d.age_sec - 0.4) / 0.1).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (s, a)
    } else {
        (1.0, 1.0)
    };

    // Map active stimuli to 3x3 cells
    let mut grid_items: [[Option<&DrawableStimulus>; 3]; 3] = [[None; 3]; 3];
    for it in d.items {
        let (r, c) = position_to_row_col(it.position);
        grid_items[r][c] = Some(it);
    }

    let mut grid_col_widget = column![].spacing(slot_gap);
    for r in 0..3usize {
        let mut grid_row_widget = row![].spacing(slot_gap);
        for c in 0..3usize {
            let cell_content: Element<'a, M> = if let Some(item) = grid_items[r][c] {
                let mut col = rgba_u8(item.color);
                col.a *= anim_alpha;
                let base_sz = cell_sz * if d.old_style_squares || d.animate { 0.80 } else { 0.86 };
                let sz = (base_sz * anim_scale).min(cell_sz - 6.0);

                if let Some(ref txt) = item.text {
                    text(txt.clone()).size((cell_sz * 0.42).clamp(28.0, 64.0)).color(col).into()
                } else if let Some(ref handle) = item.image {
                    Image::new(handle.clone())
                        .width(Length::Fixed(sz))
                        .height(Length::Fixed(sz))
                        .opacity(anim_alpha)
                        .into()
                } else if d.square_material == SquareMaterial::FocusDot {
                    let dot_sz = (cell_sz * 0.44 * anim_scale).clamp(24.0, cell_sz * 0.60);
                    container(Space::new(Length::Fixed(dot_sz), Length::Fixed(dot_sz)))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(col)),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: (dot_sz * 0.5).into(),
                            },
                            ..Default::default()
                        })
                        .into()
                } else if d.square_material == SquareMaterial::Ceramic {
                    let radius = (sz * 0.16).clamp(8.0, 20.0);
                    let rim = ceramic_rim_color(col);
                    container(Space::new(Length::Fixed(sz), Length::Fixed(sz)))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(col)),
                            border: Border {
                                color: rim,
                                width: 2.0,
                                radius: radius.into(),
                            },
                            ..Default::default()
                        })
                        .into()
                } else {
                    let radius = if d.old_style_squares && d.sharp_corners {
                        0.0
                    } else {
                        (sz * 0.12).clamp(4.0, 14.0)
                    };
                    container(Space::new(Length::Fixed(sz), Length::Fixed(sz)))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(col)),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: radius.into(),
                            },
                            ..Default::default()
                        })
                        .into()
                }
            } else if r == 1 && c == 1 {
                if d.show_lead_in && d.focus_lead_in {
                    // Calm breathing halo smoothly contracting onto the exact geometric center '+'
                    let p = d.lead_in_progress.clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - p).powi(2);
                    let ring_max = (cell_sz * 0.62).clamp(52.0, 148.0);
                    let ring_min = (cell_sz * 0.28).clamp(26.0, 68.0);
                    let ring_sz = ring_max - (ring_max - ring_min) * eased;
                    let ring_alpha = (0.28 + 0.55 * eased).clamp(0.0, 0.85);
                    let fill_alpha = (0.06 + 0.08 * eased).clamp(0.0, 0.16);
                    let ring_border = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, ring_alpha);
                    let ring_fill = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, fill_alpha);

                    let halo = container(Space::new(Length::Fixed(ring_sz), Length::Fixed(ring_sz)))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(ring_fill)),
                            border: Border {
                                color: ring_border,
                                width: 2.0,
                                radius: (ring_sz * 0.5).into(),
                            },
                            ..Default::default()
                        });

                    iced::widget::Stack::new()
                        .push(
                            container(halo)
                                .width(Length::Fixed(cell_sz))
                                .height(Length::Fixed(cell_sz))
                                .align_x(Alignment::Center)
                                .align_y(Alignment::Center),
                        )
                        .push(
                            container(geometric_crosshair(cross_sz, cross_thick, pal.accent))
                                .width(Length::Fixed(cell_sz))
                                .height(Length::Fixed(cell_sz))
                                .align_x(Alignment::Center)
                                .align_y(Alignment::Center),
                        )
                        .width(Length::Fixed(cell_sz))
                        .height(Length::Fixed(cell_sz))
                        .into()
                } else if d.variable_n > 0 {
                    text(d.variable_n.to_string())
                        .size((cell_sz * 0.30).clamp(26.0, 68.0))
                        .color(pal.accent)
                        .into()
                } else if d.crosshairs {
                    // Crisp pixel-exact geometric '+' fixation crosshair
                    geometric_crosshair(cross_sz, cross_thick, grid_col)
                } else {
                    Space::new(Length::Shrink, Length::Shrink).into()
                }
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            };

            let is_center = r == 1 && c == 1;
            let cell_box = if is_focus_dot {
                let slot_bg = if is_center { None } else { Some(Background::Color(pal.surface_subtle)) };
                let slot_border_c = if is_center {
                    Color::TRANSPARENT
                } else {
                    Color::from_rgba(pal.border.r, pal.border.g, pal.border.b, 0.55)
                };
                let slot_border_w = if is_center { 0.0 } else { 1.0 };
                container(cell_content)
                    .width(Length::Fixed(cell_sz))
                    .height(Length::Fixed(cell_sz))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: slot_bg,
                        border: Border {
                            color: slot_border_c,
                            width: slot_border_w,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    })
            } else {
                let cell_border_w = if d.gridlines { 1.0 } else { 0.0 };
                container(cell_content)
                    .width(Length::Fixed(cell_sz))
                    .height(Length::Fixed(cell_sz))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: None,
                        border: Border {
                            color: grid_col,
                            width: cell_border_w,
                            radius: 0.0.into(),
                        },
                        ..Default::default()
                    })
            };
            grid_row_widget = grid_row_widget.push(cell_box);
        }
        grid_col_widget = grid_col_widget.push(grid_row_widget);
    }

    let show_outer_grid = !is_focus_dot && d.gridlines;
    let board_inner = container(grid_col_widget).style(move |_| container::Style {
        background: None,
        border: Border {
            color: if show_outer_grid { grid_col } else { Color::TRANSPARENT },
            width: if show_outer_grid { 1.0 } else { 0.0 },
            radius: 0.0.into(),
        },
        ..Default::default()
    });

    // Subtle Peripheral Edge Glow frame (constant 4px border so zero layout shift)
    let edge_col = match d.edge_feedback {
        PeripheralFeedback::None => Color::TRANSPARENT,
        PeripheralFeedback::Hit => Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.78),
        PeripheralFeedback::FalseAlarm => Color::from_rgba(pal.danger.r, pal.danger.g, pal.danger.b, 0.78),
        PeripheralFeedback::Miss => Color::from_rgba(pal.warn.r, pal.warn.g, pal.warn.b, 0.65),
    };
    let board = container(board_inner)
        .padding(4)
        .style(move |_| container::Style {
            background: None,
            border: Border {
                color: edge_col,
                width: 3.5,
                radius: 12.0.into(),
            },
            ..Default::default()
        });

    // Quiet 2.5px session progress bar beneath the board (zero verbal/numeric clutter; visible in Zen mode too).
    // Paired with a symmetric top spacer so the 3x3 board & breathing halo stay at exact window center.
    let prog = d.trial_progress.clamp(0.0, 1.0);
    let fill_w = (board_content_w * prog).clamp(0.0, board_content_w);
    let track_col = Color::from_rgba(pal.border.r, pal.border.g, pal.border.b, 0.45);
    let fill_col = Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.62);
    let progress_bar = container(
        row![
            container(Space::new(Length::Fixed(fill_w), Length::Fixed(2.5))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(fill_col)),
                    border: Border {
                        radius: 2.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
            Space::with_width(Length::Fill),
        ]
        .width(Length::Fixed(board_content_w)),
    )
    .width(Length::Fixed(board_content_w))
    .height(Length::Fixed(2.5))
    .style(move |_| container::Style {
        background: Some(Background::Color(track_col)),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let board_with_progress = column![
        Space::with_height(Length::Fixed(10.5)),
        board,
        Space::with_height(Length::Fixed(8.0)),
        progress_bar,
    ]
    .align_x(Alignment::Center);

    // Optional top-left fallback strike dots
    let mut top_row = row![].spacing(6).align_y(Alignment::Center);
    if !d.hide_text && d.fallback_slots > 0 {
        for i in 0..d.fallback_slots {
            let filled = i < d.fallback_progress;
            let dot_col = if filled {
                pal.danger
            } else if d.dark {
                Color::from_rgb(0.24, 0.28, 0.36)
            } else {
                Color::from_rgb(0.76, 0.80, 0.86)
            };
            top_row = top_row.push(
                container(Space::new(Length::Fixed(12.0), Length::Fixed(12.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(dot_col)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }),
            );
        }
    }

    // Center the board on its own so the breathing halo sits at the true center
    // and transient hints never shift the grid when they appear or disappear.
    let centered_board = container(board_with_progress)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    let mut layers = iced::widget::Stack::new().push(centered_board);

    // Fallback strike dots pinned top-left below the top HUD bar (no layout space taken)
    if !d.hide_text && d.fallback_slots > 0 {
        layers = layers.push(
            container(top_row)
                .padding([52, 24])
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Start)
                .align_y(Alignment::Start),
        );
    }

    // Lead-in / PAUSED hint floats below the top HUD bar without pushing the board
    let hint: Option<Element<'a, M>> = if d.paused {
        Some(
            container(text("PAUSED  (Press P to Resume)").size(15).color(pal.accent))
                .padding([8, 20])
                .style(theme::active_card_style(pal, 8.0))
                .into(),
        )
    } else if d.show_lead_in && !d.hide_text {
        Some(text(d.lead_in_text).size(13).color(pal.text_muted).into())
    } else {
        None
    };
    if let Some(hint) = hint {
        layers = layers.push(
            container(hint)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Start)
                .padding([56, 0]),
        );
    }

    layers.width(Length::Fill).height(Length::Fill).into()
}

/// Live 3x3 native mini-preview for `Training Setup -> Visual` tab (zero Canvas quirks!).
pub fn view_mini_grid_preview<'a, M: 'a>(
    pal: Palette,
    square_material: SquareMaterial,
    gridlines: bool,
    crosshairs: bool,
    shaded_sample: Option<Handle>,
) -> Element<'a, M> {
    let cell: f32 = 28.0;
    let border_c = pal.border;
    let mut rows = column![].spacing(0);
    for r in 0..3usize {
        let mut cols = row![].spacing(0);
        for c in 0..3usize {
            let inner: Element<'a, M> = if r == 0 && c == 0 {
                match square_material {
                    SquareMaterial::Shaded => {
                        if let Some(ref h) = shaded_sample {
                            Image::new(h.clone())
                                .width(Length::Fixed(22.0))
                                .height(Length::Fixed(22.0))
                                .into()
                        } else {
                            container(Space::new(Length::Fixed(20.0), Length::Fixed(20.0)))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(pal.stimulus_primary)),
                                    border: Border {
                                        radius: 4.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                })
                                .into()
                        }
                    }
                    SquareMaterial::Ceramic => {
                        let rim = ceramic_rim_color(pal.stimulus_primary);
                        container(Space::new(Length::Fixed(20.0), Length::Fixed(20.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.stimulus_primary)),
                                border: Border {
                                    color: rim,
                                    width: 1.5,
                                    radius: 5.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                    SquareMaterial::FocusDot => {
                        container(Space::new(Length::Fixed(13.0), Length::Fixed(13.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.text)),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                    SquareMaterial::Classic => {
                        container(Space::new(Length::Fixed(20.0), Length::Fixed(20.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.stimulus_primary)),
                                border: Border {
                                    radius: 0.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                }
            } else if r == 1 && c == 1 && crosshairs {
                text("+").size(13).color(pal.text_muted).into()
            } else {
                Space::new(Length::Shrink, Length::Shrink).into()
            };

            let bw = if gridlines { 0.8 } else { 0.0 };
            cols = cols.push(
                container(inner)
                    .width(Length::Fixed(cell))
                    .height(Length::Fixed(cell))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(pal.stage_bg)),
                        border: Border {
                            color: border_c,
                            width: bw,
                            radius: 0.0.into(),
                        },
                        ..Default::default()
                    }),
            );
        }
        rows = rows.push(cols);
    }

    container(rows)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.stage_bg)),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Sculptural 132x132 3x3 N-Back Hero Emblem for the Dashboard gallery centerpiece.
/// Reflects the player's real SquareMaterial, Atmosphere Theme, Gridlines, and Crosshair.
pub fn view_hero_emblem<'a, M: 'a>(
    pal: Palette,
    square_material: SquareMaterial,
    gridlines: bool,
    crosshairs: bool,
    shaded_sample: Option<Handle>,
) -> Element<'a, M> {
    let cell: f32 = 38.0;
    let gap: f32 = 5.0;
    let idle_bg = pal.surface_subtle;
    let echo_bg = Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, if pal.dark { 0.22 } else { 0.16 });
    let echo_border = Color::from_rgba(pal.ok.r, pal.ok.g, pal.ok.b, 0.42);
    let cell_border = if gridlines {
        pal.hairline
    } else {
        Color::TRANSPARENT
    };

    let mut rows = column![].spacing(gap);
    for r in 0..3usize {
        let mut cols = row![].spacing(gap);
        for c in 0..3usize {
            let tile: Element<'a, M> = if r == 0 && c == 0 {
                // Active primary visual stimulus tile reflecting real material & theme!
                let inner: Element<'a, M> = match square_material {
                    SquareMaterial::Shaded => {
                        if let Some(ref h) = shaded_sample {
                            Image::new(h.clone())
                                .width(Length::Fixed(30.0))
                                .height(Length::Fixed(30.0))
                                .into()
                        } else {
                            container(Space::new(Length::Fixed(28.0), Length::Fixed(28.0)))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(pal.stimulus_primary)),
                                    border: Border {
                                        radius: 6.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                })
                                .into()
                        }
                    }
                    SquareMaterial::Ceramic => {
                        let rim = ceramic_rim_color(pal.stimulus_primary);
                        container(Space::new(Length::Fixed(28.0), Length::Fixed(28.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.stimulus_primary)),
                                border: Border {
                                    color: rim,
                                    width: 2.0,
                                    radius: 7.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                    SquareMaterial::FocusDot => {
                        container(Space::new(Length::Fixed(18.0), Length::Fixed(18.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.text)),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                    SquareMaterial::Classic => {
                        container(Space::new(Length::Fixed(28.0), Length::Fixed(28.0)))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(pal.stimulus_primary)),
                                border: Border {
                                    radius: 0.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into()
                    }
                };
                container(inner)
                    .width(Length::Fixed(cell))
                    .height(Length::Fixed(cell))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(pal.surface_active)),
                        border: Border {
                            color: Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.35),
                            width: 1.2,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    })
                    .into()
            } else if r == 2 && c == 2 {
                // Subtle N-Back memory echo tile (emerald whisper)
                container(
                    container(Space::new(Length::Fixed(14.0), Length::Fixed(14.0))).style(
                        move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                pal.ok.r, pal.ok.g, pal.ok.b, 0.75,
                            ))),
                            border: Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    ),
                )
                .width(Length::Fixed(cell))
                .height(Length::Fixed(cell))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(echo_bg)),
                    border: Border {
                        color: echo_border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                })
                .into()
            } else {
                let inner: Element<'a, M> = if r == 1 && c == 1 && crosshairs {
                    text("+").size(16).color(pal.text_muted).into()
                } else {
                    Space::new(Length::Shrink, Length::Shrink).into()
                };
                container(inner)
                    .width(Length::Fixed(cell))
                    .height(Length::Fixed(cell))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(idle_bg)),
                        border: Border {
                            color: cell_border,
                            width: if gridlines { 1.0 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    })
                    .into()
            };
            cols = cols.push(tile);
        }
        rows = rows.push(cols);
    }

    container(rows)
        .padding(8)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.surface)),
            border: Border {
                color: pal.hairline,
                width: 1.0,
                radius: 16.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Native Saccadic eye movement exercise screen.
pub fn view_saccadic<'a, M: 'a>(pal: Palette, on_right: bool, remaining: u32) -> Element<'a, M> {
    let dot = container(Space::new(Length::Fixed(28.0), Length::Fixed(28.0))).style(move |_| {
        container::Style {
            background: Some(Background::Color(pal.accent)),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });

    let stage = if on_right {
        row![Space::with_width(Length::Fill), dot]
    } else {
        row![dot, Space::with_width(Length::Fill)]
    }
    .padding([0, 72])
    .width(Length::Fill)
    .align_y(Alignment::Center);

    column![
        container(stage)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill),
        container(
            text(format!(
                "Saccadic Eye Exercise  ·  {} left  ·  Esc / E / Space to exit",
                remaining
            ))
            .size(12.5)
            .color(pal.text_muted),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([16, 0]),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::responsive_cell_size;

    #[test]
    fn regression_responsive_cell_size_scales_and_fits_hud() {
        // At the 800x600 minimum window, both normal and expanded boards fit with HUD margins.
        let norm_600 = responsive_cell_size(800.0, 600.0, false, false);
        let exp_600 = responsive_cell_size(800.0, 600.0, false, true);
        assert!(3.0 * norm_600 + 15.0 + 110.0 <= 600.0, "normal board+HUD must fit 600px: {norm_600}");
        assert!(3.0 * exp_600 + 15.0 + 110.0 <= 600.0, "expanded board+HUD must fit 600px: {exp_600}");
        assert!(exp_600 > norm_600);

        // Fullscreen 1920x1080 scales up comfortably beyond the old 142/164 cap.
        let norm_1080 = responsive_cell_size(1920.0, 1080.0, false, false);
        let exp_1080 = responsive_cell_size(1920.0, 1080.0, true, true);
        assert!(norm_1080 > 220.0, "1080p normal cell should scale up generously, got {norm_1080}");
        assert!(exp_1080 <= 280.0 && exp_1080 >= norm_1080);

        // Degenerate dimensions never collapse below the safe floor.
        assert_eq!(responsive_cell_size(0.0, 0.0, false, false), 80.0);
    }
}
