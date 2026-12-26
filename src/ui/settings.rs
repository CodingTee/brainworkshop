use std::collections::BTreeMap;

use iced::widget::{button, column, container, row, scrollable, slider, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::config::{
    build_setting_specs, default_config_values, format_setting_display, ConfigValue, KeyPreset,
    ResourcePaths, SettingKind, SettingSpec, ADVANCED_TABS, CONTROLS_AUDIO_KEYS, ESSENTIAL_TABS,
    QUICK_KEYS, RULES_SCORING_KEYS,
};
use crate::modes::ModeRegistry;
use crate::ui::theme::{self, rgba_u8, Palette};

#[derive(Debug, Clone)]
pub enum SettingsMsg {
    SelectTab(String),
    ToggleAdvanced,
    SearchChanged(String),
    ClearSearch,
    SelectKey(String),
    ToggleBool(String),
    StepInt(String, i32),
    StepFloat(String, i32),
    CycleChoice(String, i32),
    StepGameMode(String, i32),
    StartKeyCapture(String),
    CancelKeyCapture,
    ApplyKeyPreset(KeyPreset),
    CustomizeKeys,
    ToggleColorExpand(String),
    SetColorChannel(String, usize, u8),
    ToggleMultiSetItem(String, String),
    AddVisualColor(String, i32),
    PopVisualColor(String),
    EditText(String, String),
    ResetItem,
    ResetAll,
    SaveAndApply,
    Cancel,
}

#[derive(Debug, Clone)]
pub struct SettingsScreenState {
    pub specs: Vec<SettingSpec>,
    pub defaults: BTreeMap<String, ConfigValue>,
    pub saved: BTreeMap<String, ConfigValue>,
    pub values: BTreeMap<String, ConfigValue>,
    pub active_tab: String,
    pub advanced_open: bool,
    pub search: String,
    pub selected_key: String,
    pub capturing_key: Option<String>,
    pub expanded_key: Option<String>,
    pub confirm_reset_all: bool,
    pub status: String,
    pub config_filename: String,
    pub avail_sounds: Vec<String>,
    pub avail_sprites: Vec<String>,
}

impl SettingsScreenState {
    pub fn new(
        user: &str,
        config_filename: String,
        current: &BTreeMap<String, ConfigValue>,
        res: &ResourcePaths,
    ) -> Self {
        let specs = build_setting_specs();
        let defaults = default_config_values(user);
        Self {
            specs,
            defaults,
            saved: current.clone(),
            values: current.clone(),
            active_tab: "Quick".into(),
            advanced_open: false,
            search: String::new(),
            selected_key: "BLACK_BACKGROUND".into(),
            capturing_key: None,
            expanded_key: None,
            confirm_reset_all: false,
            status: String::new(),
            config_filename,
            avail_sounds: res.sound_set_names(),
            avail_sprites: res.sprite_pack_names(),
        }
    }

    pub fn filtered_specs(&self) -> Vec<&SettingSpec> {
        let q = self.search.trim().to_ascii_lowercase();
        if !q.is_empty() {
            return self
                .specs
                .iter()
                .filter(|s| {
                    s.key.to_ascii_lowercase().contains(&q)
                        || s.label.to_ascii_lowercase().contains(&q)
                        || s.desc.to_ascii_lowercase().contains(&q)
                        || s.category.to_ascii_lowercase().contains(&q)
                })
                .collect();
        }
        let curated: Option<&[&str]> = match self.active_tab.as_str() {
            "Quick" => Some(QUICK_KEYS),
            "Rules & Scoring" => Some(RULES_SCORING_KEYS),
            "Controls & Audio" => Some(CONTROLS_AUDIO_KEYS),
            _ => None,
        };
        if let Some(keys) = curated {
            return keys
                .iter()
                .filter_map(|k| self.specs.iter().find(|s| s.key == *k))
                .collect();
        }
        self.specs
            .iter()
            .filter(|s| s.category == self.active_tab)
            .collect()
    }

    pub fn is_modified(&self, key: &str) -> bool {
        self.values.get(key) != self.saved.get(key)
    }

    pub fn modified_count(&self) -> usize {
        self.specs.iter().filter(|s| self.is_modified(s.key)).count()
    }

    pub fn tab_count(&self, tab: &str) -> usize {
        match tab {
            "Quick" => QUICK_KEYS.len(),
            "Rules & Scoring" => RULES_SCORING_KEYS.len(),
            "Controls & Audio" => CONTROLS_AUDIO_KEYS.len(),
            other => self.specs.iter().filter(|s| s.category == other).count(),
        }
    }

    pub fn tab_modified(&self, tab: &str) -> bool {
        match tab {
            "Quick" => QUICK_KEYS.iter().any(|k| self.is_modified(k)),
            "Rules & Scoring" => RULES_SCORING_KEYS.iter().any(|k| self.is_modified(k)),
            "Controls & Audio" => CONTROLS_AUDIO_KEYS.iter().any(|k| self.is_modified(k)),
            other => self
                .specs
                .iter()
                .filter(|s| s.category == other)
                .any(|s| self.is_modified(s.key)),
        }
    }

    pub fn advanced_modified(&self) -> bool {
        ADVANCED_TABS.iter().any(|c| self.tab_modified(c))
    }

    pub fn apply_captured_key(&mut self, code: i32) {
        if let Some(k) = self.capturing_key.take() {
            self.values.insert(k.clone(), ConfigValue::Int(code));
            self.status = format!("Updated {} to key code {}", k, code);
        }
    }

    pub fn handle_msg(&mut self, msg: SettingsMsg, modes: &ModeRegistry) {
        match msg {
            SettingsMsg::SelectTab(t) => {
                self.active_tab = t;
                self.search.clear();
                self.confirm_reset_all = false;
                if let Some(first) = self.filtered_specs().first() {
                    self.selected_key = first.key.into();
                }
            }
            SettingsMsg::ToggleAdvanced => {
                self.advanced_open = !self.advanced_open;
                if !self.advanced_open && ADVANCED_TABS.contains(&self.active_tab.as_str()) {
                    self.active_tab = "Quick".into();
                }
            }
            SettingsMsg::SearchChanged(q) => {
                self.search = q;
            }
            SettingsMsg::ClearSearch => {
                self.search.clear();
            }
            SettingsMsg::SelectKey(k) => {
                self.selected_key = k;
                self.confirm_reset_all = false;
            }
            SettingsMsg::ToggleBool(k) => {
                self.selected_key = k.clone();
                let cur = self.values.get(&k).map(|v| v.as_bool()).unwrap_or(false);
                self.values.insert(k, ConfigValue::Bool(!cur));
            }
            SettingsMsg::StepInt(k, dir) => {
                self.selected_key = k.clone();
                if let Some(spec) = self.specs.iter().find(|s| s.key == k) {
                    if let SettingKind::Int { min, max, step } = spec.kind {
                        let cur = self.values.get(&k).map(|v| v.as_int()).unwrap_or(min);
                        let next = (cur + dir * step).clamp(min, max);
                        self.values.insert(k, ConfigValue::Int(next));
                    }
                }
            }
            SettingsMsg::StepFloat(k, dir) => {
                self.selected_key = k.clone();
                if let Some(spec) = self.specs.iter().find(|s| s.key == k) {
                    if let SettingKind::Float {
                        min_x1000,
                        max_x1000,
                        step_x1000,
                    } = spec.kind
                    {
                        let cur = self.values.get(&k).map(|v| v.as_float()).unwrap_or(0.0);
                        let cur_m = (cur * 1000.0).round() as i32;
                        let next_m = (cur_m + dir * step_x1000).clamp(min_x1000, max_x1000);
                        self.values
                            .insert(k, ConfigValue::Float(next_m as f32 / 1000.0));
                    }
                }
            }
            SettingsMsg::CycleChoice(k, dir) => {
                self.selected_key = k.clone();
                if let Some(spec) = self.specs.iter().find(|s| s.key == k) {
                    if !spec.choices.is_empty() {
                        let cur_str = match self.values.get(&k) {
                            Some(ConfigValue::Int(i)) => i.to_string(),
                            Some(ConfigValue::Str(s)) => s.clone(),
                            _ => String::new(),
                        };
                        let idx = spec
                            .choices
                            .iter()
                            .position(|(v, _)| *v == cur_str)
                            .unwrap_or(0);
                        let len = spec.choices.len() as i32;
                        let next_i = ((idx as i32) + dir).rem_euclid(len) as usize;
                        let next_raw = spec.choices[next_i].0;
                        let new_val = match self.defaults.get(&k) {
                            Some(ConfigValue::Int(_)) => {
                                ConfigValue::Int(next_raw.parse().unwrap_or(0))
                            }
                            _ => ConfigValue::Str(next_raw.to_string()),
                        };
                        self.values.insert(k, new_val);
                    }
                }
            }
            SettingsMsg::StepGameMode(k, dir) => {
                self.selected_key = k.clone();
                let ids = modes.ordered_ids();
                let cur = self.values.get(&k).map(|v| v.as_int() as u32).unwrap_or(2);
                let idx = ids.iter().position(|&id| id == cur).unwrap_or(0);
                let next_i = ((idx as i32) + dir).rem_euclid(ids.len() as i32) as usize;
                self.values.insert(k, ConfigValue::Int(ids[next_i] as i32));
            }
            SettingsMsg::StartKeyCapture(k) => {
                self.selected_key = k.clone();
                self.capturing_key = Some(k);
            }
            SettingsMsg::CancelKeyCapture => {
                self.capturing_key = None;
            }
            SettingsMsg::ApplyKeyPreset(preset) => {
                preset.apply_to(&mut self.values);
                self.capturing_key = None;
                self.selected_key = "KEY_POSITION1".into();
                self.status = format!("Applied {} key preset (click Save & Apply).", preset.label());
            }
            SettingsMsg::CustomizeKeys => {
                self.search.clear();
                self.advanced_open = true;
                self.active_tab = "Keys".into();
                self.selected_key = "KEY_POSITION1".into();
                self.capturing_key = Some("KEY_POSITION1".into());
                self.status = "Custom keys: press a key for Position, or click any key row below to rebind.".into();
            }
            SettingsMsg::ToggleColorExpand(k) => {
                self.selected_key = k.clone();
                if self.expanded_key.as_deref() == Some(k.as_str()) {
                    self.expanded_key = None;
                } else {
                    self.expanded_key = Some(k);
                }
            }
            SettingsMsg::SetColorChannel(k, ch, val) => {
                let mut rgba = self
                    .values
                    .get(&k)
                    .map(|v| v.as_color())
                    .unwrap_or([0, 0, 255, 255]);
                if ch < 4 {
                    rgba[ch] = val;
                }
                self.values.insert(k, ConfigValue::Color(rgba));
            }
            SettingsMsg::ToggleMultiSetItem(k, item) => {
                self.selected_key = k.clone();
                let mut list = self
                    .values
                    .get(&k)
                    .map(|v| v.as_str_list().to_vec())
                    .unwrap_or_default();
                if let Some(pos) = list.iter().position(|x| x == &item) {
                    if list.len() > 1 {
                        list.remove(pos);
                    }
                } else {
                    list.push(item);
                }
                self.values.insert(k, ConfigValue::StrList(list));
            }
            SettingsMsg::AddVisualColor(k, cid) => {
                let mut list = self
                    .values
                    .get(&k)
                    .map(|v| v.as_int_list().to_vec())
                    .unwrap_or_default();
                if list.len() < 8 {
                    list.push(cid.clamp(1, 8));
                    self.values.insert(k, ConfigValue::IntList(list));
                }
            }
            SettingsMsg::PopVisualColor(k) => {
                let mut list = self
                    .values
                    .get(&k)
                    .map(|v| v.as_int_list().to_vec())
                    .unwrap_or_default();
                if list.len() > 1 {
                    list.pop();
                    self.values.insert(k, ConfigValue::IntList(list));
                }
            }
            SettingsMsg::EditText(k, val) => {
                self.selected_key = k.clone();
                match self.defaults.get(&k) {
                    Some(ConfigValue::Str(_)) => {
                        self.values.insert(k, ConfigValue::Str(val));
                    }
                    Some(ConfigValue::StrList(_)) => {
                        let items: Vec<String> = val
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        self.values.insert(k, ConfigValue::StrList(items));
                    }
                    _ => {}
                }
            }
            SettingsMsg::ResetItem => {
                if let Some(def) = self.defaults.get(&self.selected_key).cloned() {
                    self.values.insert(self.selected_key.clone(), def);
                    self.status = format!("Reset {} to default.", self.selected_key);
                }
            }
            SettingsMsg::ResetAll => {
                if !self.confirm_reset_all {
                    self.confirm_reset_all = true;
                    self.status = format!(
                        "Click 'Confirm Reset All?' again to reset all {} settings.",
                        self.defaults.len()
                    );
                } else {
                    self.values = self.defaults.clone();
                    self.confirm_reset_all = false;
                    self.status = format!(
                        "All {} settings reset to defaults (click Save & Apply).",
                        self.defaults.len()
                    );
                }
            }
            SettingsMsg::SaveAndApply | SettingsMsg::Cancel => {}
        }
    }
}

pub fn view<'a>(
    st: &'a SettingsScreenState,
    modes: &'a ModeRegistry,
    pal: Palette,
) -> Element<'a, SettingsMsg> {
    let mod_n = st.modified_count();
    let sub = if mod_n > 0 {
        format!(
            "{}  ({} options)   ·   {} unsaved",
            st.config_filename,
            st.specs.len(),
            mod_n
        )
    } else {
        format!("{}  ({} options)", st.config_filename, st.specs.len())
    };

    let mut search_bar = row![
        text_input(&format!("Search all {} settings... (/)", st.specs.len()), &st.search)
            .on_input(SettingsMsg::SearchChanged)
            .padding([7, 12])
            .size(13)
            .style(theme::search_input_style(pal))
            .width(Length::Fixed(280.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !st.search.is_empty() {
        search_bar = search_bar.push(
            button(text("x").size(12))
                .padding([6, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::ClearSearch),
        );
    }

    let header = container(
        row![
            column![
                text("Settings").size(20).color(pal.text),
                text(sub)
                    .size(11.5)
                    .color(if mod_n > 0 { pal.warn } else { pal.text_muted }),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            search_bar,
        ]
        .align_y(Alignment::Center),
    )
    .padding([12, 20])
    .width(Length::Fill)
    .style(theme::surface_bar_style(pal));

    // ---- 2-Tier Left Sidebar ----
    let searching = !st.search.trim().is_empty();
    let mut sb_col = column![text("ESSENTIALS").size(10.5).color(pal.text_muted)].spacing(4);

    let make_tab_btn = |tab: &'static str, indent: u16| -> Element<'a, SettingsMsg> {
        let active = !searching && st.active_tab == tab;
        let disp = if tab == "Quick" { "Quick Settings" } else { tab };
        let cnt = st.tab_count(tab);
        let modified = st.tab_modified(tab);
        let mut r = row![].spacing(6).align_y(Alignment::Center);
        if modified {
            r = r.push(text("•").size(14).color(if active { pal.accent_text } else { pal.warn }));
        }
        r = r
            .push(text(disp).size(12.5).color(if active { pal.accent_text } else { pal.text }))
            .push(Space::with_width(Length::Fill))
            .push(
                text(cnt.to_string())
                    .size(11)
                    .color(if active { pal.accent_text } else { pal.text_muted }),
            );
        container(
            button(r)
                .width(Length::Fill)
                .padding([7, 10])
                .style(theme::chip_btn_style(pal, active, 6.0))
                .on_press(SettingsMsg::SelectTab(tab.to_string())),
        )
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: indent as f32,
        })
        .into()
    };

    for &t in ESSENTIAL_TABS {
        sb_col = sb_col.push(make_tab_btn(t, 0));
    }

    sb_col = sb_col.push(
        container(Space::new(Length::Fill, Length::Fixed(1.0)))
            .padding([6, 0])
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(pal.hairline)),
                ..Default::default()
            }),
    );

    let adv_arrow = if st.advanced_open { "v" } else { ">" };
    let mut adv_row = row![
        text(format!("{} Advanced (All {})", adv_arrow, st.specs.len()))
            .size(12)
            .color(if st.advanced_open { pal.text } else { pal.text_muted }),
        Space::with_width(Length::Fill),
    ]
    .align_y(Alignment::Center);
    if !st.advanced_open && st.advanced_modified() {
        adv_row = adv_row.push(text("•").size(14).color(pal.warn));
    }
    sb_col = sb_col.push(
        button(adv_row)
            .width(Length::Fill)
            .padding([7, 8])
            .style(theme::ghost_btn_style(pal, 6.0))
            .on_press(SettingsMsg::ToggleAdvanced),
    );

    if st.advanced_open {
        for &cat in ADVANCED_TABS {
            sb_col = sb_col.push(make_tab_btn(cat, 8));
        }
    }

    let sidebar = container(
        column![
            scrollable(sb_col).height(Length::Fill),
            text(format!("Search always scans all {} keys", st.specs.len()))
                .size(10.5)
                .color(pal.text_muted),
        ]
        .spacing(8)
        .height(Length::Fill),
    )
    .width(Length::Fixed(224.0))
    .height(Length::Fill)
    .padding(12)
    .style(theme::subtle_card_style(pal, 0.0));

    // ---- Main Settings List ----
    let specs = st.filtered_specs();
    let mut list_col = column![].spacing(6).padding([12, 16]);

    // One-click Keybinding Presets banner on Controls & Audio, Keys, or Quick tabs
    if !searching && matches!(st.active_tab.as_str(), "Controls & Audio" | "Keys" | "Quick") {
        let active_preset = KeyPreset::detect(&st.values);
        let mut preset_row = row![].spacing(8).align_y(Alignment::Center);
        for preset in KeyPreset::ALL {
            let is_active = active_preset == Some(preset);
            preset_row = preset_row.push(
                button(text(preset.label()).size(12))
                    .padding([6, 12])
                    .style(theme::chip_btn_style(pal, is_active, 6.0))
                    .on_press(SettingsMsg::ApplyKeyPreset(preset)),
            );
        }
        preset_row = preset_row.push(
            button(text("Custom").size(12))
                .padding([6, 12])
                .style(theme::chip_btn_style(pal, active_preset.is_none(), 6.0))
                .on_press(SettingsMsg::CustomizeKeys),
        );
        let desc_txt = active_preset
            .map(|p| p.description())
            .unwrap_or("Custom keybinding — click any preset above to switch between two-hand and one-hand layouts.");
        let preset_card = container(
            column![
                row![
                    text("KEYBINDING PRESETS").size(10.5).color(pal.accent),
                    Space::with_width(Length::Fill),
                    text(if active_preset.is_some() { "Preset active" } else { "Custom keys" })
                        .size(11)
                        .color(pal.text_muted),
                ]
                .align_y(Alignment::Center),
                preset_row,
                text(desc_txt).size(11.5).color(pal.text_secondary),
            ]
            .spacing(7),
        )
        .padding([10, 14])
        .width(Length::Fill)
        .style(theme::active_card_style(pal, 8.0));
        list_col = list_col.push(preset_card);
    }

    if specs.is_empty() {
        list_col = list_col.push(
            container(text("No matching settings found.").size(14).color(pal.text_muted))
                .width(Length::Fill)
                .padding(40)
                .center_x(Length::Fill),
        );
    } else {
        for spec in specs {
            list_col = list_col.push(setting_row(spec, st, modes, pal));
        }
    }

    let main_list = scrollable(list_col)
        .width(Length::Fill)
        .height(Length::Fill);

    // ---- Info Bar ----
    let info_text = if !st.status.is_empty() {
        st.status.clone()
    } else if let Some(spec) = st.specs.iter().find(|s| s.key == st.selected_key) {
        let def_str = st
            .defaults
            .get(spec.key)
            .map(|d| format_setting_display(spec, d, modes))
            .unwrap_or_default();
        format!("{}   [Default: {}]", spec.desc, def_str)
    } else {
        "Click any setting to inspect or adjust.".into()
    };

    let info_bar = container(text(info_text).size(12).color(pal.text_secondary))
        .padding([8, 20])
        .width(Length::Fill)
        .style(theme::subtle_card_style(pal, 0.0));

    // ---- Footer ----
    let footer = container(
        row![
            button(text("Reset Item").size(12.5))
                .padding([8, 14])
                .style(theme::secondary_btn_style(pal, 6.0))
                .on_press(SettingsMsg::ResetItem),
            button(
                text(if st.confirm_reset_all {
                    "Confirm Reset All?"
                } else {
                    "Reset All Defaults"
                })
                .size(12.5),
            )
            .padding([8, 14])
            .style(theme::confirm_danger_btn_style(pal, st.confirm_reset_all, 6.0))
            .on_press(SettingsMsg::ResetAll),
            Space::with_width(Length::Fill),
            button(text("Cancel (Esc)").size(12.5))
                .padding([8, 16])
                .style(theme::secondary_btn_style(pal, 6.0))
                .on_press(SettingsMsg::Cancel),
            button(text("Save & Apply").size(13))
                .padding([8, 20])
                .style(theme::primary_btn_style(pal, 6.0))
                .on_press(SettingsMsg::SaveAndApply),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([12, 20])
    .width(Length::Fill)
    .style(theme::surface_bar_style(pal));

    container(
        column![
            header,
            row![sidebar, main_list].width(Length::Fill).height(Length::Fill),
            info_bar,
            footer,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::bg_style(pal))
    .into()
}

fn setting_row<'a>(
    spec: &'a SettingSpec,
    st: &'a SettingsScreenState,
    modes: &'a ModeRegistry,
    pal: Palette,
) -> Element<'a, SettingsMsg> {
    let val = st
        .values
        .get(spec.key)
        .or_else(|| st.defaults.get(spec.key))
        .unwrap();
    let is_sel = st.selected_key == spec.key;
    let is_mod = st.is_modified(spec.key);
    let key_owned = spec.key.to_string();

    let label_col = button(
        column![
            row![
                text(spec.label)
                    .size(13)
                    .color(if is_sel { pal.accent } else { pal.text }),
                if is_mod {
                    text("•").size(14).color(pal.warn)
                } else {
                    text("").size(10)
                }
            ]
            .spacing(6),
            text(spec.key).size(10.5).color(pal.text_muted),
        ]
        .spacing(2),
    )
    .padding([2, 4])
    .width(Length::Fill)
    .style(theme::ghost_btn_style(pal, 4.0))
    .on_press(SettingsMsg::SelectKey(key_owned.clone()));

    let control: Element<'a, SettingsMsg> = match spec.kind {
        SettingKind::Bool => {
            let on = val.as_bool();
            button(
                container(text(if on { "ON" } else { "OFF" }).size(12))
                    .width(Length::Fixed(64.0))
                    .align_x(Alignment::Center),
            )
            .padding([6, 8])
            .style(theme::chip_btn_style(pal, on, 6.0))
            .on_press(SettingsMsg::ToggleBool(key_owned.clone()))
            .into()
        }
        SettingKind::Int { .. } => row![
            button(text("-").size(13))
                .padding([5, 11])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepInt(key_owned.clone(), -1)),
            container(text(val.as_int().to_string()).size(12.5).color(pal.text))
                .width(Length::Fixed(86.0))
                .align_x(Alignment::Center)
                .padding([5, 6])
                .style(theme::subtle_card_style(pal, 6.0)),
            button(text("+").size(13))
                .padding([5, 11])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepInt(key_owned.clone(), 1)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into(),
        SettingKind::Float { .. } => row![
            button(text("-").size(13))
                .padding([5, 11])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepFloat(key_owned.clone(), -1)),
            container(text(format_setting_display(spec, val, modes)).size(12.5).color(pal.text))
                .width(Length::Fixed(86.0))
                .align_x(Alignment::Center)
                .padding([5, 6])
                .style(theme::subtle_card_style(pal, 6.0)),
            button(text("+").size(13))
                .padding([5, 11])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepFloat(key_owned.clone(), 1)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into(),
        SettingKind::Choice => row![
            button(text("<").size(12))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::CycleChoice(key_owned.clone(), -1)),
            container(text(format_setting_display(spec, val, modes)).size(12.5).color(pal.text))
                .width(Length::Fixed(116.0))
                .align_x(Alignment::Center)
                .padding([5, 6])
                .style(theme::subtle_card_style(pal, 6.0)),
            button(text(">").size(12))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::CycleChoice(key_owned.clone(), 1)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into(),
        SettingKind::GameMode => row![
            button(text("<").size(12))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepGameMode(key_owned.clone(), -1)),
            container(text(format_setting_display(spec, val, modes)).size(12).color(pal.text))
                .width(Length::Fixed(166.0))
                .align_x(Alignment::Center)
                .padding([5, 6])
                .style(theme::subtle_card_style(pal, 6.0)),
            button(text(">").size(12))
                .padding([5, 10])
                .style(theme::subtle_btn_style(pal, 6.0))
                .on_press(SettingsMsg::StepGameMode(key_owned.clone(), 1)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into(),
        SettingKind::Key => {
            let capturing = st.capturing_key.as_deref() == Some(spec.key);
            let lbl = if capturing {
                "Press any key... (Esc cancel)".to_string()
            } else {
                format_setting_display(spec, val, modes)
            };
            button(text(lbl).size(12))
                .padding([6, 12])
                .style(theme::chip_btn_style(pal, capturing, 6.0))
                .on_press(if capturing {
                    SettingsMsg::CancelKeyCapture
                } else {
                    SettingsMsg::StartKeyCapture(key_owned.clone())
                })
                .into()
        }
        SettingKind::Color => {
            let rgba = val.as_color();
            let expanded = st.expanded_key.as_deref() == Some(spec.key);
            row![
                container(Space::new(Length::Fixed(22.0), Length::Fixed(22.0)))
                    .style(theme::color_swatch_style(rgba_u8(rgba), pal.border)),
                button(text(if expanded { "Hide RGBA" } else { "Edit Color" }).size(12))
                    .padding([5, 12])
                    .style(theme::soft_active_btn_style(pal, expanded, 6.0))
                    .on_press(SettingsMsg::ToggleColorExpand(key_owned.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        }
        SettingKind::ColorList | SettingKind::MultiSound | SettingKind::MultiSprite => {
            let expanded = st.expanded_key.as_deref() == Some(spec.key);
            button(
                text(format!(
                    "{}  {}",
                    format_setting_display(spec, val, modes),
                    if expanded { "v" } else { ">" }
                ))
                .size(12),
            )
            .padding([5, 12])
            .style(theme::soft_active_btn_style(pal, expanded, 6.0))
            .on_press(SettingsMsg::ToggleColorExpand(key_owned.clone()))
            .into()
        }
        SettingKind::Str { .. } => text_input("", val.as_str())
            .on_input(move |s| SettingsMsg::EditText(key_owned.clone(), s))
            .padding([5, 10])
            .size(12.5)
            .style(theme::search_input_style(pal))
            .width(Length::Fixed(180.0))
            .into(),
        SettingKind::StrList => {
            let joined = val.as_str_list().join(", ");
            text_input("comma-separated...", &joined)
                .on_input(move |s| SettingsMsg::EditText(key_owned.clone(), s))
                .padding([5, 10])
                .size(12)
                .style(theme::search_input_style(pal))
                .width(Length::Fixed(240.0))
                .into()
        }
    };

    let mut row_body = column![
        row![label_col, control]
            .spacing(12)
            .align_y(Alignment::Center),
    ]
    .spacing(8);

    // Inline expanded editor for Color / MultiSet / ColorList
    if st.expanded_key.as_deref() == Some(spec.key) {
        let k = spec.key.to_string();
        match spec.kind {
            SettingKind::Color => {
                let rgba = val.as_color();
                let mut sliders = column![].spacing(4);
                for (ci, cname) in [(0usize, "R"), (1, "G"), (2, "B"), (3, "A")] {
                    let kc = k.clone();
                    sliders = sliders.push(
                        row![
                            text(cname).size(11.5).color(pal.text_muted).width(Length::Fixed(16.0)),
                            slider(0..=255, rgba[ci], move |v| {
                                SettingsMsg::SetColorChannel(kc.clone(), ci, v)
                            })
                            .width(Length::Fill),
                            text(rgba[ci].to_string())
                                .size(11.5)
                                .color(pal.text)
                                .width(Length::Fixed(32.0)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                }
                row_body = row_body.push(
                    container(sliders)
                        .padding([8, 12])
                        .style(theme::subtle_card_style(pal, 6.0)),
                );
            }
            SettingKind::MultiSound | SettingKind::MultiSprite => {
                let pool = if matches!(spec.kind, SettingKind::MultiSound) {
                    &st.avail_sounds
                } else {
                    &st.avail_sprites
                };
                let selected = val.as_str_list();
                let mut chips = row![].spacing(6);
                for item in pool {
                    let on = selected.iter().any(|x| x == item);
                    chips = chips.push(
                        button(text(item).size(11.5))
                            .padding([5, 10])
                            .style(theme::chip_btn_style(pal, on, 6.0))
                            .on_press(SettingsMsg::ToggleMultiSetItem(k.clone(), item.clone())),
                    );
                }
                row_body = row_body.push(
                    container(
                        scrollable(chips).direction(scrollable::Direction::Horizontal(
                            scrollable::Scrollbar::new().width(4).scroller_width(4),
                        )),
                    )
                    .padding([8, 10])
                    .width(Length::Fill)
                    .style(theme::subtle_card_style(pal, 6.0)),
                );
            }
            SettingKind::ColorList => {
                let mut add_row = row![text("Add ID:").size(11.5).color(pal.text_muted)]
                    .spacing(4)
                    .align_y(Alignment::Center);
                for cid in 1..=8 {
                    add_row = add_row.push(
                        button(text(cid.to_string()).size(11.5))
                            .padding([4, 9])
                            .style(theme::subtle_btn_style(pal, 5.0))
                            .on_press(SettingsMsg::AddVisualColor(k.clone(), cid)),
                    );
                }
                add_row = add_row.push(Space::with_width(Length::Fill)).push(
                    button(text("Remove Last").size(11.5))
                        .padding([4, 10])
                        .style(theme::danger_btn_style(pal, 5.0))
                        .on_press(SettingsMsg::PopVisualColor(k.clone())),
                );
                row_body = row_body.push(
                    container(add_row)
                        .padding([8, 10])
                        .width(Length::Fill)
                        .style(theme::subtle_card_style(pal, 6.0)),
                );
            }
            _ => {}
        }
    }

    container(row_body)
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::selectable_card_style(pal, is_sel, 8.0))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_reset_all_status_uses_dynamic_setting_count() {
        let res = ResourcePaths::default();
        let mut st = SettingsScreenState::new("test", "config.ini".into(), &BTreeMap::new(), &res);
        let n = st.defaults.len();
        assert_eq!(n, st.specs.len());
        let modes = ModeRegistry::build();

        st.handle_msg(SettingsMsg::ResetAll, &modes);
        assert!(
            st.status.contains(&format!("all {} settings", n)),
            "confirm prompt must use dynamic count, got: {}",
            st.status
        );
        assert!(!st.status.contains("108"), "stale count in: {}", st.status);

        st.handle_msg(SettingsMsg::ResetAll, &modes);
        assert!(
            st.status.contains(&format!("All {} settings", n)),
            "done prompt must use dynamic count, got: {}",
            st.status
        );
        assert!(!st.status.contains("108"), "stale count in: {}", st.status);
    }
}
