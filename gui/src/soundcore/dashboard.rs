use std::{borrow::Cow, collections::HashMap};

use cosmic::{
    Element,
    iced::{self, Alignment, Background, Border, Color, Length},
    theme, widget,
};
use openscq30_lib::{
    DeviceModel,
    settings::{SettingId, Value},
    storage::QuickPreset,
};

use crate::{
    device_settings::{
        Message as DeviceMessage, SettingUiState, quick_presets::Message as QpMessage,
    },
    fl, icons,
    soundcore::{
        SoundcoreMessage, SoundcoreRoute, artwork, battery,
        helpers::{
            active_eq_values, current_eq_label, extract_battery_summary, get_bool_info,
            get_i32_range, get_info, get_select, get_toggle, has_any_control, has_sound_effects,
            localized_select_value,
        },
        sound_effects::eq_curve_canvas,
    },
    theme::{
        SoundcorePalette, desktop_page, nav_row, pill_button_style, secondary_text, soundcore_card,
        soundcore_divider, soundcore_grouped_card, transparent_row_button_style,
    },
};

pub fn view<'a>(
    device_model: DeviceModel,
    device_name: &'a str,
    settings: &'a HashMap<SettingId, SettingUiState>,
    quick_presets: &'a [QuickPreset],
    has_quick_presets: bool,
    content_width: f32,
) -> Element<'a, DeviceMessage> {
    let mut left_cards: Vec<Element<'a, DeviceMessage>> = Vec::new();
    left_cards.push(hero_card(device_model, device_name, settings));

    if has_sound_effects(settings) {
        left_cards.push(active_sound_card(settings));
    }

    if has_quick_presets {
        left_cards.push(quick_presets_shortcut_card(quick_presets));
    }

    let mut right_cards: Vec<Element<'a, DeviceMessage>> = Vec::new();
    if let Some(ambient) = ambient_sound_card(settings) {
        right_cards.push(ambient);
    }
    if let Some(toggles) = quick_toggles_card(settings, content_width >= 820.0) {
        right_cards.push(toggles);
    }
    if has_any_control(settings) {
        right_cards.push(
            soundcore_grouped_card(nav_row(
                fl!("controls"),
                Some(Cow::Owned(fl!("customize-touch-controls"))),
                None,
                Some(icons::tinted_primary(icons::noise_control(), 22)),
                DeviceMessage::Soundcore(SoundcoreMessage::Navigate(SoundcoreRoute::Controls)),
            ))
            .into(),
        );
    }

    let body: Element<'a, DeviceMessage> = if content_width >= 760.0 {
        let left_col = widget::column::with_children(left_cards)
            .spacing(14)
            .width(Length::Fixed(332.0));
        let right_col = widget::column::with_children(right_cards)
            .spacing(14)
            .width(Length::Fill);
        widget::row![left_col, right_col]
            .spacing(16)
            .align_y(Alignment::Start)
            .width(Length::Fill)
            .into()
    } else {
        let mut all = Vec::with_capacity(left_cards.len() + right_cards.len());
        all.extend(left_cards);
        all.extend(right_cards);
        widget::column::with_children(all)
            .spacing(14)
            .width(Length::Fill)
            .into()
    };

    desktop_page(
        widget::column![
            widget::text::title2(fl!("overview")).font(cosmic::font::bold()),
            body,
        ]
        .spacing(14)
        .padding([4, 0]),
    )
}

fn hero_card<'a>(
    device_model: DeviceModel,
    device_name: &'a str,
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Element<'a, DeviceMessage> {
    let battery_summary = extract_battery_summary(settings);
    let ldac_enabled = get_toggle(settings, SettingId::Ldac).unwrap_or(false);
    let dolby_enabled = get_toggle(settings, SettingId::DolbyAudio).unwrap_or(false);

    let mut badges = widget::row::with_capacity(2).spacing(6);
    if ldac_enabled {
        badges = badges.push(codec_badge("LDAC"));
    }
    if dolby_enabled {
        badges = badges.push(codec_badge("Dolby"));
    }

    let mut content = widget::column::with_capacity(4)
        .push(artwork::device_artwork(Some(device_model), 176.0))
        .push(
            widget::text::title3(device_name)
                .font(cosmic::font::bold())
                .align_x(iced::alignment::Horizontal::Center),
        )
        .spacing(10)
        .align_x(Alignment::Center)
        .width(Length::Fill);

    if ldac_enabled || dolby_enabled {
        content = content.push(badges);
    }

    if battery_summary.has_any() {
        content = content
            .push(soundcore_divider())
            .push(battery::hero_battery_cards(&battery_summary));
    }

    soundcore_card(content).into()
}

fn codec_badge<'a, M: 'a>(label: &'static str) -> Element<'a, M> {
    widget::container(
        widget::text::caption(label)
            .size(10)
            .font(cosmic::font::bold()),
    )
    .padding([3, 8])
    .class(theme::Container::custom(|theme| {
        let p = SoundcorePalette::from_theme(theme);
        widget::container::Style {
            background: Some(Background::Color(Color {
                a: 0.16,
                ..p.accent
            })),
            border: Border {
                color: Color {
                    a: 0.45,
                    ..p.accent
                },
                width: 1.0,
                radius: 6.0.into(),
            },
            text_color: Some(p.accent),
            ..Default::default()
        }
    }))
    .into()
}

fn active_sound_card<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Element<'a, DeviceMessage> {
    let eq_label = current_eq_label(settings);
    let (eq_spec, values) = active_eq_values(settings);
    let (min_val, max_val) = eq_spec.map_or((-60, 60), |s| (s.min, s.max));

    let mut col = widget::column::with_capacity(3).spacing(10);
    col = col.push(
        widget::button::custom(
            widget::row![
                icons::tinted_primary(icons::graphic_eq(), 20),
                widget::column![
                    widget::text::title4(fl!("sound-and-eq")).font(cosmic::font::semibold()),
                    crate::theme::accent_text(eq_label, 12.0),
                ]
                .spacing(2)
                .width(Length::Fill),
                icons::chevron_right_tinted(18),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .class(transparent_row_button_style(12.0))
        .padding([4, 4])
        .width(Length::Fill)
        .on_press(DeviceMessage::Soundcore(SoundcoreMessage::Navigate(
            SoundcoreRoute::SoundEffects,
        ))),
    );

    if !values.is_empty() {
        col = col.push(eq_curve_canvas(values, min_val, max_val, 84.0));
    }

    soundcore_card(col).into()
}

fn quick_presets_shortcut_card<'a>(quick_presets: &'a [QuickPreset]) -> Element<'a, DeviceMessage> {
    let header = widget::button::custom(
        widget::row![
            icons::tinted_primary(icons::bolt(), 20),
            widget::column![
                widget::text::title4(fl!("quick-presets")).font(cosmic::font::semibold()),
                secondary_text(fl!("quick-presets-subtitle"), 12.0),
            ]
            .spacing(2)
            .width(Length::Fill),
            icons::chevron_right_tinted(18),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .class(transparent_row_button_style(12.0))
    .padding([4, 4])
    .width(Length::Fill)
    .on_press(DeviceMessage::Soundcore(SoundcoreMessage::Navigate(
        SoundcoreRoute::QuickPresets,
    )));

    let mut col = widget::column::with_capacity(3).push(header).spacing(10);

    if quick_presets.is_empty() {
        col = col.push(secondary_text(fl!("no-quick-presets-hint"), 12.0));
    } else {
        let mut grid = widget::column::with_capacity(2).spacing(8);
        for (chunk_idx, chunk) in quick_presets
            .iter()
            .take(4)
            .collect::<Vec<_>>()
            .chunks(2)
            .enumerate()
        {
            let mut row = widget::row::with_capacity(2).spacing(8);
            for (offset, preset) in chunk.iter().enumerate() {
                let idx = chunk_idx * 2 + offset;
                row = row.push(
                    widget::button::custom(
                        widget::text::body(&preset.name)
                            .size(12.5)
                            .align_x(iced::alignment::Horizontal::Center)
                            .width(Length::Fill),
                    )
                    .class(pill_button_style(false, false))
                    .padding([8, 10])
                    .width(Length::Fill)
                    .on_press(DeviceMessage::QuickPresets(
                        QpMessage::ActivateQuickPreset(idx),
                    )),
                );
            }
            if chunk.len() == 1 {
                row = row.push(widget::space().width(Length::Fill));
            }
            grid = grid.push(row);
        }
        col = col.push(grid);
    }

    soundcore_card(col).into()
}

fn ambient_sound_card<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Option<Element<'a, DeviceMessage>> {
    let (select, current_mode) = get_select(settings, SettingId::AmbientSoundMode)?;

    let mut mode_tiles = widget::row::with_capacity(select.options.len()).spacing(10);
    for (idx, opt) in select.options.iter().enumerate() {
        let label = select
            .localized_options
            .get(idx)
            .map(String::as_str)
            .unwrap_or(opt.as_ref());
        let selected = opt == current_mode;
        let icon_handle = match opt.as_ref() {
            "Normal" => icons::person(),
            "Transparency" => icons::speaker(),
            _ => icons::noise_control(),
        };

        let tile_content = widget::column![
            if selected {
                icons::tinted_on_accent(icon_handle, 22)
            } else {
                icons::tinted_primary(icon_handle, 22)
            },
            widget::text::body(label)
                .size(13)
                .font(if selected {
                    cosmic::font::semibold()
                } else {
                    cosmic::font::default()
                })
                .align_x(iced::alignment::Horizontal::Center),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        mode_tiles = mode_tiles.push(
            widget::button::custom(tile_content)
                .class(pill_button_style(selected, false))
                .padding([12, 10])
                .width(Length::Fill)
                .on_press(DeviceMessage::SetSetting(
                    SettingId::AmbientSoundMode,
                    Value::String(opt.clone()),
                )),
        );
    }

    let mut body = widget::column::with_capacity(6)
        .push(
            widget::row![
                icons::tinted_primary(icons::noise_control(), 20),
                widget::text::title4(fl!("ambient-sound")).font(cosmic::font::semibold()),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .push(mode_tiles)
        .spacing(16);

    if current_mode.as_ref() == "NoiseCanceling" {
        if let Some(anc_sub) = noise_canceling_controls(settings) {
            body = body.push(soundcore_divider()).push(anc_sub);
        }
    } else if current_mode.as_ref() == "Transparency" {
        if let Some(trans_sub) = transparency_controls(settings) {
            body = body.push(soundcore_divider()).push(trans_sub);
        }
    }

    if current_mode.as_ref() != "Normal"
        && let Some(wind_enabled) = get_toggle(settings, SettingId::WindNoiseSuppression)
    {
        let wind_detected = get_bool_info(settings, SettingId::WindNoiseDetected);
        let label_col = widget::column::with_capacity(2)
            .push(widget::text::body(fl!("wind-noise-reduction")).size(14))
            .push_maybe(
                wind_detected.then(|| crate::theme::accent_text(fl!("wind-detected"), 12.0)),
            )
            .spacing(2)
            .width(Length::Fill);

        let wind_row = widget::row![
            label_col,
            widget::toggler(wind_enabled).on_toggle(|enabled| {
                DeviceMessage::SetSetting(SettingId::WindNoiseSuppression, Value::Bool(enabled))
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        body = body.push(soundcore_divider()).push(wind_row);
    }

    Some(soundcore_card(body).into())
}

fn noise_canceling_controls<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Option<Element<'a, DeviceMessage>> {
    let mut col = widget::column::with_capacity(4).spacing(12);
    let mut has_any = false;

    if let Some((select, mode)) = get_select(settings, SettingId::NoiseCancelingMode) {
        has_any = true;
        let mut pills = widget::row::with_capacity(select.options.len()).spacing(8);
        for (idx, opt) in select.options.iter().enumerate() {
            let label = select
                .localized_options
                .get(idx)
                .map(String::as_str)
                .unwrap_or(opt.as_ref());
            let selected = opt == mode;
            pills = pills.push(
                widget::button::custom(
                    widget::text::body(label)
                        .size(13)
                        .align_x(iced::alignment::Horizontal::Center)
                        .width(Length::Fill),
                )
                .class(pill_button_style(selected, false))
                .padding([8, 12])
                .width(Length::Fill)
                .on_press(DeviceMessage::SetSetting(
                    SettingId::NoiseCancelingMode,
                    Value::String(opt.clone()),
                )),
            );
        }
        col = col.push(pills);

        if mode.as_ref() == "Manual" {
            if let Some((range, level)) = get_i32_range(settings, SettingId::ManualNoiseCanceling) {
                col = col.push(level_selector(
                    fl!("anc-level"),
                    SettingId::ManualNoiseCanceling,
                    range,
                    level,
                ));
            }
        } else if mode.as_ref() == "MultiScene" {
            if let Some((scene_select, current_scene)) =
                get_select(settings, SettingId::MultiSceneNoiseCanceling)
            {
                let mut scene_row =
                    widget::row::with_capacity(scene_select.options.len()).spacing(8);
                for (idx, opt) in scene_select.options.iter().enumerate() {
                    let label = scene_select
                        .localized_options
                        .get(idx)
                        .map(String::as_str)
                        .unwrap_or(opt.as_ref());
                    let selected = opt == current_scene;
                    scene_row = scene_row.push(
                        widget::button::custom(
                            widget::text::body(label)
                                .size(12)
                                .align_x(iced::alignment::Horizontal::Center)
                                .width(Length::Fill),
                        )
                        .class(pill_button_style(selected, false))
                        .padding([8, 10])
                        .width(Length::Fill)
                        .on_press(DeviceMessage::SetSetting(
                            SettingId::MultiSceneNoiseCanceling,
                            Value::String(opt.clone()),
                        )),
                    );
                }
                col = col.push(scene_row);
            }
        } else if mode.as_ref() == "Adaptive" {
            if let Some(adaptive_strength) = get_info(settings, SettingId::AdaptiveNoiseCanceling) {
                col = col.push(
                    widget::row![
                        widget::text::body(fl!("adaptive-strength"))
                            .size(13)
                            .width(Length::Fill),
                        crate::theme::accent_text(adaptive_strength, 13.0),
                    ]
                    .align_y(Alignment::Center),
                );
            }
            if let Some(realtime) = get_toggle(settings, SettingId::RealTimeAdaptiveNoiseCanceling)
            {
                col = col.push(
                    widget::row![
                        widget::text::body(fl!("realtime-adaptive-anc"))
                            .size(13)
                            .width(Length::Fill),
                        widget::toggler(realtime).on_toggle(|v| {
                            DeviceMessage::SetSetting(
                                SettingId::RealTimeAdaptiveNoiseCanceling,
                                Value::Bool(v),
                            )
                        }),
                    ]
                    .align_y(Alignment::Center),
                );
            }
            if let Some((range, sens)) =
                get_i32_range(settings, SettingId::AdaptiveNoiseCancelingSensitivityLevel)
            {
                col = col.push(level_selector(
                    fl!("adaptive-sensitivity"),
                    SettingId::AdaptiveNoiseCancelingSensitivityLevel,
                    range,
                    sens,
                ));
            }
        } else if let Some(val) = localized_select_value(select, Some(mode)) {
            col = col.push(secondary_text(val, 13.0));
        }
    } else if let Some((range, custom_level)) =
        get_i32_range(settings, SettingId::ManualNoiseCanceling)
    {
        has_any = true;
        col = col.push(level_selector(
            fl!("anc-level"),
            SettingId::ManualNoiseCanceling,
            range,
            custom_level,
        ));
    }

    has_any.then(|| col.into())
}

fn level_selector<'a>(
    label: String,
    setting_id: SettingId,
    range: &openscq30_lib::settings::Range<i32>,
    current: i32,
) -> Element<'a, DeviceMessage> {
    let start = *range.range.start();
    let end = *range.range.end();
    let step = range.step.max(1);
    let mut buttons = widget::row::with_capacity(5).spacing(8);
    let mut v = start;
    while v <= end {
        let selected = v == current;
        buttons = buttons.push(
            widget::button::custom(
                widget::text::body(v.to_string())
                    .size(13)
                    .align_x(iced::alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .class(pill_button_style(selected, false))
            .padding([8, 0])
            .width(Length::Fill)
            .on_press(DeviceMessage::SetSetting(setting_id, Value::I32(v))),
        );
        v += step;
    }

    widget::column![
        widget::row![
            secondary_text(label, 12.0).width(Length::Fill),
            crate::theme::accent_text(format!("{current}/{end}"), 12.0),
        ]
        .align_y(Alignment::Center),
        buttons,
    ]
    .spacing(8)
    .into()
}

fn transparency_controls<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Option<Element<'a, DeviceMessage>> {
    let (select, current) = get_select(settings, SettingId::TransparencyMode)?;
    let mut row = widget::row::with_capacity(select.options.len()).spacing(8);
    for (idx, opt) in select.options.iter().enumerate() {
        let label = select
            .localized_options
            .get(idx)
            .map(String::as_str)
            .unwrap_or(opt.as_ref());
        let selected = opt == current;
        row = row.push(
            widget::button::custom(
                widget::text::body(label)
                    .size(13)
                    .align_x(iced::alignment::Horizontal::Center)
                    .width(Length::Fill),
            )
            .class(pill_button_style(selected, false))
            .padding([8, 12])
            .width(Length::Fill)
            .on_press(DeviceMessage::SetSetting(
                SettingId::TransparencyMode,
                Value::String(opt.clone()),
            )),
        );
    }
    Some(row.into())
}

fn quick_toggles_card<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
    two_columns: bool,
) -> Option<Element<'a, DeviceMessage>> {
    let mut items: Vec<Element<'a, DeviceMessage>> = Vec::new();

    if let Some(touch_lock) = get_toggle(settings, SettingId::TouchLock) {
        items.push(toggle_tile(
            fl!("touch-lock"),
            Some(fl!("touch-lock-subtitle")),
            touch_lock,
            SettingId::TouchLock,
        ));
    }

    if let Some(gaming_mode) = get_toggle(settings, SettingId::GamingMode) {
        items.push(toggle_tile(
            fl!("gaming-mode"),
            Some(fl!("gaming-mode-subtitle")),
            gaming_mode,
            SettingId::GamingMode,
        ));
    }

    for id in [SettingId::WearingDetection, SettingId::Ldac] {
        if let Some(val) = get_toggle(settings, id)
            && let Some(ui) = settings.get(&id)
        {
            items.push(toggle_tile(ui.translated_name.clone(), None, val, id));
        }
    }

    if items.is_empty() {
        return None;
    }

    if two_columns && items.len() > 1 {
        let mut grid = widget::column::with_capacity(items.len().div_ceil(2)).spacing(10);
        let mut iter = items.into_iter();
        while let Some(first) = iter.next() {
            let row = if let Some(second) = iter.next() {
                widget::row![
                    soundcore_card(first).width(Length::Fill),
                    soundcore_card(second).width(Length::Fill),
                ]
                .spacing(12)
            } else {
                widget::row![soundcore_card(first).width(Length::Fill)]
            };
            grid = grid.push(row);
        }
        Some(grid.into())
    } else {
        let mut col = widget::column::with_capacity(items.len() * 2).spacing(12);
        for (idx, item) in items.into_iter().enumerate() {
            if idx > 0 {
                col = col.push(soundcore_divider());
            }
            col = col.push(item);
        }
        Some(soundcore_card(col).into())
    }
}

fn toggle_tile<'a>(
    title: String,
    subtitle: Option<String>,
    checked: bool,
    setting_id: SettingId,
) -> Element<'a, DeviceMessage> {
    let mut text_col = widget::column::with_capacity(2)
        .push(widget::text::body(title).size(14.5))
        .spacing(2)
        .width(Length::Fill);
    if let Some(sub) = subtitle {
        text_col = text_col.push(secondary_text(sub, 12.0));
    }
    widget::row![
        text_col,
        widget::toggler(checked)
            .on_toggle(move |v| { DeviceMessage::SetSetting(setting_id, Value::Bool(v)) }),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
