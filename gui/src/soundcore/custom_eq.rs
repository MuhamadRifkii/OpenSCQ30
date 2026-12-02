use std::collections::HashMap;

use cosmic::{
    Element,
    iced::{self, Alignment, Background, Border, Color, Length},
    theme, widget,
};
use openscq30_lib::settings::{SettingId, Value};

use crate::{
    device_settings::{Message as DeviceMessage, SettingUiState},
    fl, icons,
    soundcore::{
        SoundcoreMessage,
        helpers::{
            active_eq_values, get_equalizer, get_import_string, get_info, get_modifiable_select,
            get_preset_eq, has_setting,
        },
        sound_effects::eq_curve_canvas,
    },
    theme::{
        SoundcorePalette, accent_cta_button_style, eq_fader_slider_style, pill_button_style,
        secondary_text, soundcore_card, soundcore_divider,
    },
};

pub fn studio_panel<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
    eq_import_export_open: bool,
) -> Element<'a, DeviceMessage> {
    let mut col = widget::column::with_capacity(4).spacing(14);

    let is_custom_active = get_preset_eq(settings, SettingId::PresetEqualizerProfile)
        .is_none_or(|(_, _, _, selected)| selected.is_none());

    let eq_read_only = get_equalizer(settings, SettingId::VolumeAdjustments)
        .is_none_or(|(_, read_only, _)| read_only)
        || !is_custom_active;

    let (active_spec, active_values) = active_eq_values(settings);

    let header_bar: Element<'a, DeviceMessage> = if !is_custom_active {
        widget::row![
            widget::column![
                widget::text::title4(fl!("custom-eq")).font(cosmic::font::semibold()),
                secondary_text(fl!("custom-eq-inactive-hint"), 12.0),
            ]
            .spacing(2)
            .width(Length::Fill),
            widget::button::custom(
                widget::text::body(fl!("customize-eq"))
                    .size(13)
                    .font(cosmic::font::semibold()),
            )
            .class(accent_cta_button_style())
            .padding([8, 16])
            .on_press(DeviceMessage::Soundcore(SoundcoreMessage::ActivateCustomEq)),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    } else {
        widget::row![
            widget::container(
                widget::row![
                    icons::tinted_accent(icons::check(), 15),
                    crate::theme::accent_text(fl!("custom-eq-active"), 13.0),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .class(theme::Container::custom(|theme| {
                let p = SoundcorePalette::from_theme(theme);
                widget::container::Style {
                    background: Some(Background::Color(Color {
                        a: 0.14,
                        ..p.accent
                    })),
                    border: Border {
                        color: Color {
                            a: 0.35,
                            ..p.accent
                        },
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                }
            })),
            widget::space().width(Length::Fill),
            (!eq_read_only).then(|| {
                widget::button::custom(widget::text::body(fl!("flat-reset")).size(12.5))
                    .class(pill_button_style(false, false))
                    .padding([7, 12])
                    .on_press(DeviceMessage::Soundcore(
                        SoundcoreMessage::ResetCustomEqFlat,
                    ))
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    };

    let mut eq_card_col = widget::column::with_capacity(4)
        .push(header_bar)
        .spacing(14);

    if let Some(eq_spec) = active_spec {
        eq_card_col = eq_card_col.push(eq_curve_canvas(
            active_values.clone(),
            eq_spec.min,
            eq_spec.max,
            168.0,
        ));

        eq_card_col = eq_card_col.push(soundcore_divider());

        let mut faders = widget::row::with_capacity(eq_spec.band_hz.len()).spacing(6);
        for (i, hz) in eq_spec.band_hz.iter().copied().enumerate() {
            let val = active_values
                .get(i)
                .copied()
                .unwrap_or((eq_spec.min + eq_spec.max) / 2);
            let db_str = format_db(val, eq_spec.fraction_digits);
            let hz_str = format_hz(hz);

            let db_label: Element<'a, DeviceMessage> = if !eq_read_only && val != 0 {
                crate::theme::accent_text(db_str.clone(), 11.5).into()
            } else {
                secondary_text(db_str.clone(), 11.5).into()
            };

            let slider = widget::vertical_slider(eq_spec.min..=eq_spec.max, val, move |new_val| {
                if eq_read_only {
                    DeviceMessage::None
                } else {
                    DeviceMessage::SetEqualizerBand(SettingId::VolumeAdjustments, i as u8, new_val)
                }
            })
            .default(0i16)
            .step(1i16)
            .width(24.0)
            .height(Length::Fixed(170.0))
            .class(eq_fader_slider_style(eq_read_only));

            let fader_with_tooltip = widget::tooltip(
                slider,
                widget::text::caption(format!("{hz} Hz: {db_str} dB")),
                widget::tooltip::Position::Top,
            );

            let band_col =
                widget::column![db_label, fader_with_tooltip, secondary_text(hz_str, 11.5),]
                    .spacing(8)
                    .align_x(Alignment::Center)
                    .width(Length::Fill);

            faders = faders.push(band_col);
        }

        eq_card_col = eq_card_col.push(
            widget::container(faders)
                .padding([4, 4])
                .width(Length::Fill),
        );
    } else if let Some((eq_spec, read_only, values)) =
        get_equalizer(settings, SettingId::VolumeAdjustments)
    {
        eq_card_col = eq_card_col.push(eq_curve_canvas(
            values.to_vec(),
            eq_spec.min,
            eq_spec.max,
            168.0,
        ));
        let _ = read_only;
    }

    col = col.push(soundcore_card(eq_card_col));

    if eq_import_export_open && let Some(io_card) = import_export_card(settings) {
        col = col.push(io_card);
    }

    col.into()
}

pub fn custom_profiles_card<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
    eq_import_export_open: bool,
) -> Option<Element<'a, DeviceMessage>> {
    let has_profiles = get_modifiable_select(settings, SettingId::CustomEqualizerProfile).is_some();
    let has_io = has_setting(settings, SettingId::ExportCustomEqualizerProfiles)
        || get_info(settings, SettingId::ExportCustomEqualizerProfilesOutput).is_some()
        || get_import_string(settings, SettingId::ImportCustomEqualizerProfiles).is_some();

    if !has_profiles && !has_io {
        return None;
    }

    let mut col = widget::column::with_capacity(4).spacing(12);

    if let Some((select, selected_value)) =
        get_modifiable_select(settings, SettingId::CustomEqualizerProfile)
    {
        let selected_idx =
            selected_value.and_then(|val| select.options.iter().position(|opt| opt == val));
        let has_selected = selected_value.is_some();

        let dropdown = widget::dropdown(&select.localized_options, selected_idx, |idx| {
            DeviceMessage::Soundcore(SoundcoreMessage::SelectCustomEqProfile(idx))
        })
        .width(Length::Fill);

        let add_btn = widget::tooltip(
            widget::button::custom(icons::tinted_primary(icons::add(), 18))
                .class(pill_button_style(false, false))
                .padding([8, 10])
                .on_press(DeviceMessage::ShowModifiableSelectAddDialog(
                    SettingId::CustomEqualizerProfile,
                )),
            widget::text::caption(fl!("create")),
            widget::tooltip::Position::Top,
        );

        let mut remove_btn = widget::button::custom(icons::tinted_primary(icons::remove(), 18))
            .class(pill_button_style(false, false))
            .padding([8, 10]);
        if has_selected {
            remove_btn = remove_btn.on_press(DeviceMessage::ShowModifiableSelectRemoveDialog(
                SettingId::CustomEqualizerProfile,
            ));
        }

        col = col.push(
            widget::column![
                widget::text::title4(fl!("saved-custom-profiles")).font(cosmic::font::semibold()),
                widget::row![dropdown, add_btn, remove_btn]
                    .spacing(8)
                    .align_y(Alignment::Center),
            ]
            .spacing(10),
        );
    }

    if has_io {
        col = col.push(
            widget::button::custom(
                widget::row![
                    icons::tinted_secondary(icons::copy(), 15),
                    widget::text::body(fl!("import-export-eq"))
                        .size(13)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .class(pill_button_style(eq_import_export_open, false))
            .padding([8, 12])
            .width(Length::Fill)
            .on_press(DeviceMessage::Soundcore(
                SoundcoreMessage::ToggleEqImportExport,
            )),
        );
    }

    Some(soundcore_card(col).into())
}

fn import_export_card<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
) -> Option<Element<'a, DeviceMessage>> {
    let mut rows: Vec<Element<'a, DeviceMessage>> = Vec::new();

    if let Some(export_json) = get_info(settings, SettingId::ExportCustomEqualizerProfilesOutput) {
        let json_owned = export_json.to_string();
        rows.push(
            widget::column![
                widget::row![
                    widget::text::body(fl!("export-custom-equalizer-profiles"))
                        .size(14)
                        .width(Length::Fill),
                    widget::button::custom(
                        widget::row![
                            icons::tinted_primary(icons::copy(), 16),
                            widget::text::body(fl!("copy")).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .class(pill_button_style(false, false))
                    .padding([6, 12])
                    .on_press(DeviceMessage::CopyToClipboard(json_owned)),
                ]
                .align_y(Alignment::Center),
                secondary_text(export_json, 12.0),
            ]
            .spacing(8)
            .into(),
        );
    } else if has_setting(settings, SettingId::ExportCustomEqualizerProfiles) {
        rows.push(
            widget::row![
                widget::text::body(fl!("export-custom-equalizer-profiles"))
                    .size(14)
                    .width(Length::Fill),
                widget::button::custom(widget::text::body(fl!("export")).size(13))
                    .class(pill_button_style(false, false))
                    .padding([8, 14])
                    .on_press(DeviceMessage::SetSetting(
                        SettingId::ExportCustomEqualizerProfiles,
                        Value::Bool(false),
                    )),
            ]
            .align_y(Alignment::Center)
            .into(),
        );
    }

    if let Some((import_text, _)) =
        get_import_string(settings, SettingId::ImportCustomEqualizerProfiles)
    {
        let text_owned = import_text.to_string();
        rows.push(
            widget::column![
                widget::text::body(fl!("import-custom-equalizer-profiles")).size(14),
                widget::row![
                    widget::text_input("JSON", import_text)
                        .on_input(|s| {
                            DeviceMessage::SetImportString(
                                SettingId::ImportCustomEqualizerProfiles,
                                s,
                            )
                        })
                        .width(Length::Fill),
                    widget::button::custom(widget::text::body(fl!("import")).size(13))
                        .class(pill_button_style(false, false))
                        .padding([8, 14])
                        .on_press(DeviceMessage::AskConfirmImportString(
                            SettingId::ImportCustomEqualizerProfiles,
                            text_owned,
                        )),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(10)
            .into(),
        );
    }

    if rows.is_empty() {
        return None;
    }

    let mut col = widget::column::with_capacity(rows.len() * 2).spacing(12);
    for (idx, item) in rows.into_iter().enumerate() {
        if idx > 0 {
            col = col.push(soundcore_divider());
        }
        col = col.push(item);
    }
    Some(soundcore_card(col).into())
}

fn format_db(raw: i16, fraction_digits: i16) -> String {
    let digits = u32::try_from(fraction_digits).unwrap_or(0);
    let divisor = 10i16.pow(digits).max(1);
    let sign = if raw > 0 {
        "+"
    } else if raw < 0 {
        "-"
    } else {
        ""
    };
    let int_part = (raw / divisor).abs();
    if digits == 0 {
        format!("{sign}{int_part}")
    } else {
        let frac_part = (raw % divisor).abs();
        format!("{sign}{int_part}.{frac_part}")
    }
}

fn format_hz(hz: u16) -> String {
    if hz >= 1000 {
        if hz.is_multiple_of(1000) {
            format!("{}k", hz / 1000)
        } else {
            format!("{:.1}k", f32::from(hz) / 1000.0)
        }
    } else {
        hz.to_string()
    }
}

#[allow(dead_code)]
pub fn view<'a>(settings: &'a HashMap<SettingId, SettingUiState>) -> Element<'a, DeviceMessage> {
    let _ = iced::alignment::Horizontal::Center;
    studio_panel(settings, true)
}
