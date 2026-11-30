use std::{borrow::Cow, collections::HashMap};

use cosmic::{
    Element,
    iced::{Alignment, Background, Border, Color, Length},
    theme, widget,
};
use openscq30_lib::settings::{SettingId, Value};

use crate::{
    device_settings::{Message as DeviceMessage, SettingUiState},
    fl, icons,
    soundcore::{
        SoundcoreMessage,
        helpers::{get_multi_select_with_remove, get_toggle, has_setting},
    },
    theme::{
        SOUNDCORE_CORAL, SoundcorePalette, accent_cta_button_style, accent_text, desktop_page,
        secondary_text, soundcore_card, soundcore_divider, soundcore_grouped_card,
        transparent_row_button_style,
    },
};

pub fn view<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
    manage_history: bool,
    pairing_notice: bool,
    content_width: f32,
) -> Element<'a, DeviceMessage> {
    let header = widget::text::title2(fl!("dual-connections")).font(cosmic::font::bold());

    let dual_enabled = get_toggle(settings, SettingId::DualConnections).unwrap_or(false);
    let main_toggle_card: Element<'a, DeviceMessage> = soundcore_card(
        widget::column![
            widget::row![
                widget::text::title4(fl!("dual-connections"))
                    .font(cosmic::font::semibold())
                    .width(Length::Fill),
                widget::toggler(dual_enabled).on_toggle(|enabled| {
                    DeviceMessage::SetSetting(
                        SettingId::DualConnections,
                        Value::Bool(enabled),
                    )
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            secondary_text(fl!("dual-connections-description"), 13.0),
        ]
        .spacing(8),
    )
    .into();

    let mut left_col_items: Vec<Element<'a, DeviceMessage>> = vec![main_toggle_card];
    let mut right_col_items: Vec<Element<'a, DeviceMessage>> = Vec::new();

    if let Some((select, active_macs)) =
        get_multi_select_with_remove(settings, SettingId::DualConnectionsDevices)
    {
        let mut current_devices: Vec<(Cow<'static, str>, String)> = Vec::new();
        let mut history_devices: Vec<(Cow<'static, str>, String)> = Vec::new();

        for (idx, mac) in select.options.iter().enumerate() {
            let name = select
                .localized_options
                .get(idx)
                .cloned()
                .unwrap_or_else(|| mac.to_string());
            if active_macs.iter().any(|active| active == mac) {
                current_devices.push((mac.clone(), name));
            } else {
                history_devices.push((mac.clone(), name));
            }
        }

        if !current_devices.is_empty() {
            let mut cur_col = widget::column::with_capacity(current_devices.len() * 2 + 1).push(
                widget::container(secondary_text(fl!("current-connected-devices"), 12.5))
                    .padding([12, 16, 4, 16]),
            );
            for (idx, (mac, name)) in current_devices.iter().enumerate() {
                if idx > 0 {
                    cur_col = cur_col.push(soundcore_divider());
                }
                let next_values: Vec<Cow<'static, str>> = active_macs
                    .iter()
                    .filter(|m| *m != mac)
                    .cloned()
                    .collect();

                cur_col = cur_col.push(
                    widget::container(
                        widget::row![
                            icons::tinted_accent(icons::graphic_eq(), 18),
                            widget::text::body(name.clone())
                                .size(14.5)
                                .width(Length::Fill),
                            widget::toggler(true).on_toggle(move |_| {
                                DeviceMessage::SetSetting(
                                    SettingId::DualConnectionsDevices,
                                    Value::StringVec(next_values.clone()),
                                )
                            }),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .padding([12, 16]),
                );
            }
            left_col_items.push(soundcore_grouped_card(cur_col).into());
        }

        if !history_devices.is_empty() {
            let manage_label = if manage_history {
                fl!("done")
            } else {
                fl!("manage")
            };
            let hist_header = widget::container(
                widget::row![
                    secondary_text(fl!("history"), 12.5).width(Length::Fill),
                    widget::button::custom(accent_text(manage_label, 12.5))
                        .class(transparent_row_button_style(10.0))
                        .padding([4, 8])
                        .on_press(DeviceMessage::Soundcore(
                            SoundcoreMessage::ToggleManageDualHistory,
                        )),
                ]
                .align_y(Alignment::Center),
            )
            .padding([10, 16, 4, 16]);

            let mut hist_col = widget::column::with_capacity(history_devices.len() * 2 + 1)
                .push(hist_header);
            for (idx, (mac, name)) in history_devices.iter().enumerate() {
                if idx > 0 {
                    hist_col = hist_col.push(soundcore_divider());
                }
                let mac_owned = mac.to_string();
                let name_owned = name.clone();
                let mut next_values = active_macs.to_vec();
                next_values.push(mac.clone());

                let trailing: Element<'a, DeviceMessage> = if manage_history {
                    widget::button::custom(
                        widget::text::body(fl!("remove")).size(13).class(theme::Text::Custom(
                            |_| cosmic::iced::widget::text::Style {
                                color: Some(SOUNDCORE_CORAL),
                                ..Default::default()
                            },
                        )),
                    )
                    .class(transparent_row_button_style(10.0))
                    .padding([6, 10])
                    .on_press(DeviceMessage::Soundcore(
                        SoundcoreMessage::AskRemoveDualDevice(mac_owned, name_owned),
                    ))
                    .into()
                } else {
                    widget::toggler(false)
                        .on_toggle(move |_| {
                            DeviceMessage::SetSetting(
                                SettingId::DualConnectionsDevices,
                                Value::StringVec(next_values.clone()),
                            )
                        })
                        .into()
                };

                hist_col = hist_col.push(
                    widget::container(
                        widget::row![
                            widget::text::body(name.clone())
                                .size(14.5)
                                .width(Length::Fill),
                            trailing,
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .padding([12, 16]),
                );
            }
            right_col_items.push(soundcore_grouped_card(hist_col).into());
        }
    }

    if pairing_notice {
        right_col_items.push(
            widget::container(
                widget::row![
                    icons::tinted_accent(icons::bluetooth(), 18),
                    widget::text::body(fl!("pairing-mode-notice")).size(13),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 14])
            .width(Length::Fill)
            .class(theme::Container::custom(|theme| {
                let p = SoundcorePalette::from_theme(theme);
                widget::container::Style {
                    background: Some(Background::Color(Color { a: 0.14, ..p.accent })),
                    border: Border {
                        color: Color { a: 0.35, ..p.accent },
                        width: 1.0,
                        radius: 14.0.into(),
                    },
                    text_color: Some(p.text_primary),
                    ..Default::default()
                }
            }))
            .into(),
        );
    }

    if has_setting(settings, SettingId::DualConnectionsConnectNewDevice) {
        right_col_items.push(
            widget::button::custom(
                widget::container(
                    widget::row![
                        icons::tinted_on_accent(icons::bluetooth(), 18),
                        widget::text::body(fl!("connect-new-device"))
                            .size(14.5)
                            .font(cosmic::font::semibold()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .center_x(Length::Fill),
            )
            .class(accent_cta_button_style())
            .padding([13, 20])
            .width(Length::Fill)
            .on_press(DeviceMessage::Soundcore(
                SoundcoreMessage::RequestConnectNewDevice,
            ))
            .into(),
        );
    }

    let body: Element<'a, DeviceMessage> = if content_width >= 780.0 && !right_col_items.is_empty()
    {
        widget::row![
            widget::column::with_children(left_col_items)
                .spacing(14)
                .width(Length::Fill),
            widget::column::with_children(right_col_items)
                .spacing(14)
                .width(Length::Fill),
        ]
        .spacing(16)
        .align_y(Alignment::Start)
        .width(Length::Fill)
        .into()
    } else {
        let mut all = Vec::with_capacity(left_col_items.len() + right_col_items.len());
        all.extend(left_col_items);
        all.extend(right_col_items);
        widget::column::with_children(all)
            .spacing(14)
            .width(Length::Fill)
            .into()
    };

    desktop_page(
        widget::column![header, body]
            .spacing(14)
            .padding([4, 0]),
    )
}
