use std::collections::HashMap;

use cosmic::{
    Element, Theme,
    iced::{Alignment, Background, Border, Color, Length, Point, Rectangle},
    theme, widget,
};
use openscq30_lib::{DeviceModel, settings::SettingId};

use crate::{
    device_settings::{Message as DeviceMessage, SettingUiState},
    fl, icons,
    soundcore::{
        SoundcoreMessage, SoundcoreRoute, artwork, battery,
        helpers::{extract_battery_summary, get_toggle, has_any_control, has_setting, has_sound_effects},
    },
    theme::{
        SOUNDCORE_CORAL, SOUNDCORE_GREEN, SoundcorePalette, elevated_card_style, pill_button_style,
        secondary_text, sidebar_button_style, sidebar_container_style, soundcore_divider,
    },
};

#[derive(Clone, Copy)]
pub struct NavItem {
    pub route: SoundcoreRoute,
    pub label: fn() -> String,
    pub icon: fn() -> widget::icon::Handle,
}

pub fn available_nav_items(
    settings: &HashMap<SettingId, SettingUiState>,
    has_quick_presets: bool,
) -> Vec<NavItem> {
    let mut items = vec![NavItem {
        route: SoundcoreRoute::Dashboard,
        label: || fl!("overview"),
        icon: icons::dashboard,
    }];

    if has_sound_effects(settings) {
        items.push(NavItem {
            route: SoundcoreRoute::SoundEffects,
            label: || fl!("sound-and-eq"),
            icon: icons::graphic_eq,
        });
    }

    if has_any_control(settings) {
        items.push(NavItem {
            route: SoundcoreRoute::Controls,
            label: || fl!("controls"),
            icon: icons::noise_control,
        });
    }

    if has_quick_presets {
        items.push(NavItem {
            route: SoundcoreRoute::QuickPresets,
            label: || fl!("quick-presets"),
            icon: icons::bolt,
        });
    }

    if has_setting(settings, SettingId::DualConnections) {
        items.push(NavItem {
            route: SoundcoreRoute::DualConnections,
            label: || fl!("dual-connections"),
            icon: icons::bluetooth,
        });
    }

    if has_setting(settings, SettingId::LimitHighVolume) {
        items.push(NavItem {
            route: SoundcoreRoute::SafeVolume,
            label: || fl!("safe-volume"),
            icon: icons::shield,
        });
    }

    items.push(NavItem {
        route: SoundcoreRoute::MoreSettings,
        label: || fl!("more-settings"),
        icon: icons::tune,
    });

    items
}

pub fn desktop_sidebar<'a>(
    device_model: DeviceModel,
    device_name: &'a str,
    settings: &'a HashMap<SettingId, SettingUiState>,
    active_route: SoundcoreRoute,
    has_quick_presets: bool,
    inline_app_controls: bool,
) -> Element<'a, DeviceMessage> {
    let battery_summary = extract_battery_summary(settings);
    let ldac_enabled = get_toggle(settings, SettingId::Ldac).unwrap_or(false);

    let mut device_info = widget::column![
        widget::row![
            artwork::compact_device_artwork(Some(device_model), 42.0),
            widget::column![
                widget::text::body(device_name)
                    .size(14)
                    .font(cosmic::font::semibold()),
                widget::row![
                    widget::canvas(ConnectedDot).width(7).height(7),
                    secondary_text(fl!("connected"), 11.5),
                    ldac_enabled.then(|| {
                        widget::container(
                            widget::text::caption("LDAC")
                                .size(9)
                                .font(cosmic::font::bold()),
                        )
                        .padding([2, 5])
                        .class(theme::Container::custom(|theme| {
                            let p = SoundcorePalette::from_theme(theme);
                            widget::container::Style {
                                background: Some(Background::Color(Color { a: 0.18, ..p.accent })),
                                border: Border {
                                    color: Color { a: 0.4, ..p.accent },
                                    width: 1.0,
                                    radius: 4.0.into(),
                                },
                                text_color: Some(p.accent),
                                ..Default::default()
                            }
                        }))
                    }),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if battery_summary.has_any() {
        device_info = device_info
            .push(soundcore_divider())
            .push(battery::compact_battery_strip(&battery_summary));
    }

    let device_card = widget::container(device_info)
        .padding([12, 12])
        .width(Length::Fill)
        .class(theme::Container::custom(elevated_card_style));

    let items = available_nav_items(settings, has_quick_presets);
    let normalized_route = match active_route {
        SoundcoreRoute::CustomEqualizer => SoundcoreRoute::SoundEffects,
        other => other,
    };

    let mut nav_col = widget::column::with_capacity(items.len()).spacing(4);
    for item in items {
        let selected = normalized_route == item.route;
        let icon = if selected {
            icons::tinted_accent((item.icon)(), 18)
        } else {
            icons::tinted_secondary((item.icon)(), 18)
        };
        let label = widget::text::body((item.label)())
            .size(13.5)
            .font(if selected {
                cosmic::font::semibold()
            } else {
                cosmic::font::default()
            })
            .width(Length::Fill);

        nav_col = nav_col.push(
            widget::button::custom(
                widget::row![icon, label]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            )
            .class(sidebar_button_style(selected))
            .padding([10, 12])
            .width(Length::Fill)
            .on_press(DeviceMessage::Soundcore(SoundcoreMessage::Navigate(
                item.route,
            ))),
        );
    }

    let mut bottom_actions = widget::column::with_capacity(6)
        .push(soundcore_divider())
        .push(
            widget::button::custom(
                widget::row![
                    icons::tinted_secondary(icons::tune(), 16),
                    widget::text::body(fl!("all-settings-classic"))
                        .size(12.5)
                        .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .class(sidebar_button_style(false))
            .padding([8, 12])
            .width(Length::Fill)
            .on_press(DeviceMessage::Soundcore(SoundcoreMessage::Navigate(
                SoundcoreRoute::ClassicView,
            ))),
        )
        .push(
            widget::button::custom(
                widget::row![
                    icons::tinted_secondary(icons::swap_horiz(), 16),
                    widget::text::body(fl!("switch-device"))
                        .size(12.5)
                        .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .class(sidebar_button_style(false))
            .padding([8, 12])
            .width(Length::Fill)
            .on_press(DeviceMessage::SwitchDevice),
        )
        .spacing(4);

    if inline_app_controls {
        bottom_actions = bottom_actions.push(
            widget::row![
                widget::button::custom(
                    widget::row![
                        icons::tinted_secondary(icons::settings(), 15),
                        widget::text::body(fl!("settings")).size(12.5),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .class(sidebar_button_style(false))
                .padding([8, 10])
                .width(Length::Fill)
                .on_press(DeviceMessage::OpenSettings),
                widget::button::custom(
                    widget::row![
                        icons::tinted_secondary(icons::help(), 15),
                        widget::text::body(fl!("about")).size(12.5),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .class(sidebar_button_style(false))
                .padding([8, 10])
                .width(Length::Fill)
                .on_press(DeviceMessage::OpenAbout),
            ]
            .spacing(4)
            .width(Length::Fill),
        );
    }

    bottom_actions = bottom_actions.push(
        widget::button::custom(
            widget::row![
                widget::text::body(fl!("disconnect"))
                    .size(12.5)
                    .font(cosmic::font::semibold())
                    .class(theme::Text::Custom(|_| {
                        cosmic::iced::widget::text::Style {
                            color: Some(SOUNDCORE_CORAL),
                            ..Default::default()
                        }
                    }))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .class(sidebar_button_style(false))
        .padding([8, 12])
        .width(Length::Fill)
        .on_press(DeviceMessage::Disconnect),
    );

    let sidebar_col = widget::column![
        device_card,
        widget::scrollable(nav_col).height(Length::Fill),
        bottom_actions,
    ]
    .spacing(12)
    .height(Length::Fill);

    widget::container(sidebar_col)
        .width(Length::Fixed(248.0))
        .height(Length::Fill)
        .padding([12, 12])
        .class(theme::Container::custom(sidebar_container_style))
        .into()
}

pub fn compact_top_nav<'a>(
    settings: &'a HashMap<SettingId, SettingUiState>,
    active_route: SoundcoreRoute,
    has_quick_presets: bool,
    inline_app_controls: bool,
) -> Element<'a, DeviceMessage> {
    let items = available_nav_items(settings, has_quick_presets);
    let normalized_route = match active_route {
        SoundcoreRoute::CustomEqualizer => SoundcoreRoute::SoundEffects,
        other => other,
    };

    let buttons: Vec<Element<'a, DeviceMessage>> = items
        .into_iter()
        .map(|item| {
            let selected = normalized_route == item.route;
            let icon = if selected {
                icons::tinted_on_accent((item.icon)(), 15)
            } else {
                icons::tinted_secondary((item.icon)(), 15)
            };
            widget::button::custom(
                widget::row![icon, widget::text::body((item.label)()).size(12.5)]
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .class(pill_button_style(selected, false))
            .padding([7, 12])
            .on_press(DeviceMessage::Soundcore(SoundcoreMessage::Navigate(
                item.route,
            )))
            .into()
        })
        .collect();

    let scroll_tabs = widget::scrollable(widget::row::with_children(buttons).spacing(8))
        .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
            cosmic::iced::widget::scrollable::Scrollbar::hidden(),
        ))
        .width(Length::Fill);

    let bar_content: Element<'a, DeviceMessage> = if inline_app_controls {
        widget::row![
            widget::tooltip(
                widget::button::custom(icons::tinted_primary(icons::arrow_back(), 16))
                    .class(pill_button_style(false, false))
                    .padding([7, 9])
                    .on_press(DeviceMessage::SwitchDevice),
                widget::text::caption(fl!("switch-device")),
                widget::tooltip::Position::Bottom,
            ),
            scroll_tabs,
            widget::tooltip(
                widget::button::custom(icons::tinted_secondary(icons::settings(), 16))
                    .class(pill_button_style(false, false))
                    .padding([7, 9])
                    .on_press(DeviceMessage::OpenSettings),
                widget::text::caption(fl!("settings")),
                widget::tooltip::Position::Bottom,
            ),
            widget::tooltip(
                widget::button::custom(icons::tinted_secondary(icons::help(), 16))
                    .class(pill_button_style(false, false))
                    .padding([7, 9])
                    .on_press(DeviceMessage::OpenAbout),
                widget::text::caption(fl!("about")),
                widget::tooltip::Position::Bottom,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    } else {
        scroll_tabs.into()
    };

    widget::container(bar_content)
        .width(Length::Fill)
        .padding([8, 12])
        .class(theme::Container::custom(sidebar_container_style))
        .into()
}

struct ConnectedDot;

impl<M> widget::canvas::Program<M, Theme, cosmic::Renderer> for ConnectedDot {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: cosmic::iced::core::mouse::Cursor,
    ) -> Vec<widget::canvas::Geometry<cosmic::Renderer>> {
        let mut frame = widget::canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = bounds.width.min(bounds.height) / 2.0;
        frame.fill(
            &widget::canvas::Path::circle(center, radius),
            SOUNDCORE_GREEN,
        );
        vec![frame.into_geometry()]
    }
}
