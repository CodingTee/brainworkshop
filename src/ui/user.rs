use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone)]
pub enum UserMsg {
    Select(String),
    NewNameChanged(String),
    CreateNew,
    Close,
}

#[derive(Debug, Clone)]
pub struct UserDialogState {
    pub users: Vec<String>,
    pub current_user: String,
    pub new_name: String,
    pub error: String,
}

impl UserDialogState {
    pub fn new(users: Vec<String>, current_user: String) -> Self {
        Self {
            users,
            current_user,
            new_name: String::new(),
            error: String::new(),
        }
    }
}

pub fn view<'a>(state: &'a UserDialogState, pal: Palette) -> Element<'a, UserMsg> {
    let header = row![
        column![
            text("User Profile").size(18).color(pal.text),
            text("Each profile keeps its own config.ini and sessions.jsonl.")
                .size(12)
                .color(pal.text_muted),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        button(text("x").size(14))
            .padding([4, 10])
            .style(theme::ghost_btn_style(pal, 6.0))
            .on_press(UserMsg::Close),
    ]
    .align_y(Alignment::Center);

    let mut list = column![].spacing(6);
    for u in &state.users {
        let active = u.eq_ignore_ascii_case(&state.current_user);
        let badge = if active { "ACTIVE" } else { "Switch" };
        list = list.push(
            button(
                row![
                    text(u).size(14).color(if active { pal.accent } else { pal.text }),
                    Space::with_width(Length::Fill),
                    text(badge)
                        .size(11)
                        .color(if active { pal.accent } else { pal.text_muted }),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(theme::soft_active_btn_style(pal, active, 8.0))
            .on_press(UserMsg::Select(u.clone())),
        );
    }

    let create_row = row![
        text_input("New profile name (letters/numbers)...", &state.new_name)
            .on_input(UserMsg::NewNameChanged)
            .on_submit(UserMsg::CreateNew)
            .padding([8, 12])
            .size(13)
            .style(theme::search_input_style(pal))
            .width(Length::Fill),
        button(text("Create").size(13))
            .padding([8, 16])
            .style(theme::primary_btn_style(pal, 6.0))
            .on_press(UserMsg::CreateNew),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut content = column![
        header,
        scrollable(list).height(Length::Fixed(210.0)),
        text("CREATE NEW PROFILE").size(11).color(pal.text_muted),
        create_row,
    ]
    .spacing(12);

    if !state.error.is_empty() {
        content = content.push(text(&state.error).size(12).color(pal.danger));
    }

    content = content.push(
        row![
            Space::with_width(Length::Fill),
            button(text("Close (Esc)").size(13))
                .padding([8, 16])
                .style(theme::secondary_btn_style(pal, 6.0))
                .on_press(UserMsg::Close),
        ]
        .padding([6, 0]),
    );

    let card = container(content)
        .width(Length::Fixed(460.0))
        .padding(22)
        .style(theme::modal_card_style(pal));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::bg_style(pal))
        .into()
}
