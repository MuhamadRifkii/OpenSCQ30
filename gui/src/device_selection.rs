use std::sync::Arc;

use cosmic::{
    Element, Task, Theme,
    iced::{Alignment, Background, Color, Length, Point, Rectangle, Size},
    theme, widget,
};
use macaddr::MacAddr6;
use openscq30_i18n::Translate;
use openscq30_lib::{OpenSCQ30Session, storage::PairedDevice};

use crate::{
    fl, handle_soft_error, icons,
    soundcore::{artwork, battery, helpers::BatterySummary},
    theme::{
        SOUNDCORE_GREEN, SoundcorePalette, accent_cta_button_style, card_button_style,
        desktop_page, pill_button_style, secondary_text, soundcore_card,
        transparent_row_button_style,
    },
    utils::coalesce_result,
};

pub struct DeviceSelectionModel {
    paired_devices: Vec<PairedDevice>,
}

#[derive(Debug, Clone)]
pub enum Message {
    ConnectToDevice(usize),
    CancelConnect,
    RemoveDevice(usize),
    AddDevice,
    OpenSettings,
    OpenAbout,
    SetPairedDevices(Vec<PairedDevice>),
    Warning(String),
}

pub enum Action {
    ConnectToDevice(PairedDevice),
    CancelConnect,
    RemoveDevice(PairedDevice),
    AddDevice,
    OpenSettings,
    OpenAbout,
    None,
    Warning(String),
}

impl DeviceSelectionModel {
    pub fn new(session: Arc<OpenSCQ30Session>) -> (Self, Task<Message>) {
        let model = Self {
            paired_devices: Vec::new(),
        };
        (model, Self::refresh_paired_devices(session))
    }

    pub fn refresh_paired_devices(session: Arc<OpenSCQ30Session>) -> Task<Message> {
        Task::future(async move {
            Ok(Message::SetPairedDevices(
                session
                    .paired_devices()
                    .await
                    .map_err(handle_soft_error!())?,
            ))
        })
        .map(coalesce_result)
    }

    pub fn view_with_status<'a>(
        &'a self,
        active_mac: Option<MacAddr6>,
        active_battery: Option<BatterySummary>,
        connecting_mac: Option<MacAddr6>,
        inline_app_controls: bool,
    ) -> Element<'a, Message> {
        widget::responsive(move |size: Size| {
            let add_btn = widget::button::custom(
                widget::row![
                    icons::tinted_on_accent(icons::add(), 16),
                    widget::text::body(fl!("add-device"))
                        .size(13.5)
                        .font(cosmic::font::semibold()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .class(accent_cta_button_style())
            .padding([10, 18])
            .on_press(Message::AddDevice);

            let mut trailing = widget::row::with_capacity(3).spacing(8).align_y(Alignment::Center);
            if inline_app_controls {
                trailing = trailing
                    .push(widget::tooltip(
                        widget::button::custom(icons::tinted_secondary(icons::settings(), 18))
                            .class(pill_button_style(false, false))
                            .padding([9, 10])
                            .on_press(Message::OpenSettings),
                        widget::text::caption(fl!("settings")),
                        widget::tooltip::Position::Bottom,
                    ))
                    .push(widget::tooltip(
                        widget::button::custom(icons::tinted_secondary(icons::help(), 18))
                            .class(pill_button_style(false, false))
                            .padding([9, 10])
                            .on_press(Message::OpenAbout),
                        widget::text::caption(fl!("about")),
                        widget::tooltip::Position::Bottom,
                    ));
            }
            trailing = trailing.push(add_btn);

            let header = widget::row![
                widget::column![
                    widget::text::title2(fl!("my-devices")).font(cosmic::font::bold()),
                    secondary_text(
                        fl!("paired-devices-count", count = self.paired_devices.len()),
                        12.5,
                    ),
                ]
                .spacing(2)
                .width(Length::Fill),
                trailing,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill);

            let mut col = widget::column::with_capacity(3)
                .push(header)
                .spacing(18);

            if self.paired_devices.is_empty() {
                col = col.push(soundcore_card(
                    widget::column![
                        artwork::earbuds_artwork(136.0),
                        widget::text::title4(fl!("no-paired-devices"))
                            .font(cosmic::font::semibold()),
                        secondary_text(fl!("add-device-prompt"), 13.0),
                    ]
                    .spacing(10)
                    .align_x(Alignment::Center)
                    .padding([24, 16])
                    .width(Length::Fill),
                ));
            } else {
                let columns = if size.width >= 1040.0 {
                    3
                } else if size.width >= 680.0 {
                    2
                } else {
                    1
                };
                let mut grid = widget::column::with_capacity(
                    self.paired_devices.len().div_ceil(columns),
                )
                .spacing(14);

                for (chunk_idx, chunk) in self.paired_devices.chunks(columns).enumerate() {
                    let mut row = widget::row::with_capacity(columns).spacing(14);
                    for (offset, device) in chunk.iter().enumerate() {
                        let index = chunk_idx * columns + offset;
                        let is_connected = active_mac == Some(device.mac_address);
                        let is_connecting = connecting_mac == Some(device.mac_address);
                        let card_battery = is_connected.then_some(active_battery).flatten();
                        row = row.push(
                            widget::container(device_card(
                                index,
                                device,
                                is_connected,
                                is_connecting,
                                card_battery,
                            ))
                            .width(Length::Fill),
                        );
                    }
                    for _ in chunk.len()..columns {
                        row = row.push(widget::space().width(Length::Fill));
                    }
                    grid = grid.push(row);
                }
                col = col.push(grid);
            }

            desktop_page(col.padding([4, 0]))
        })
        .into()
    }

    #[must_use]
    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::ConnectToDevice(index) => {
                if let Some(device) = self.paired_devices.get(index).copied() {
                    return Action::ConnectToDevice(device);
                }
            }
            Message::CancelConnect => return Action::CancelConnect,
            Message::RemoveDevice(index) => {
                if let Some(device) = self.paired_devices.get(index).copied() {
                    return Action::RemoveDevice(device);
                }
            }
            Message::AddDevice => return Action::AddDevice,
            Message::OpenSettings => return Action::OpenSettings,
            Message::OpenAbout => return Action::OpenAbout,
            Message::SetPairedDevices(paired_devices) => self.paired_devices = paired_devices,
            Message::Warning(message) => return Action::Warning(message),
        }
        Action::None
    }
}

fn device_card<'a>(
    index: usize,
    device: &PairedDevice,
    is_connected: bool,
    is_connecting: bool,
    battery_summary: Option<BatterySummary>,
) -> Element<'a, Message> {
    let status_row: Element<'a, Message> = if is_connecting {
        widget::row![
            widget::progress_bar::indeterminate_circular().size(15.0),
            widget::text::caption(fl!("connecting"))
                .size(12.5)
                .width(Length::Fill),
            widget::button::custom(widget::text::caption(fl!("cancel")).size(11))
                .class(pill_button_style(false, false))
                .padding([4, 10])
                .on_press(Message::CancelConnect),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if is_connected {
        widget::row![
            widget::canvas(StatusDotCanvas { active: true })
                .width(8)
                .height(8),
            widget::text::body(fl!("connected"))
                .size(12.5)
                .class(theme::Text::Custom(|theme| {
                    let p = SoundcorePalette::from_theme(theme);
                    cosmic::iced::widget::text::Style {
                        color: Some(p.text_secondary),
                        ..Default::default()
                    }
                }))
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        widget::row![
            widget::canvas(StatusDotCanvas { active: false })
                .width(8)
                .height(8),
            secondary_text(fl!("not-connected"), 12.5).width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };

    let mut title_line = widget::row::with_capacity(2)
        .push(
            widget::text::title4(device.model.translate())
                .font(cosmic::font::bold())
                .width(Length::Fill),
        )
        .spacing(8)
        .align_y(Alignment::Center);

    if device.is_demo {
        title_line = title_line.push(
            widget::container(
                widget::text::caption(fl!("demo-mode"))
                    .size(10)
                    .font(cosmic::font::semibold()),
            )
            .padding([2, 6])
            .class(theme::Container::custom(|theme| {
                let p = SoundcorePalette::from_theme(theme);
                widget::container::Style {
                    background: Some(Background::Color(p.surface_pill)),
                    border: cosmic::iced::Border {
                        radius: 6.0.into(),
                        ..Default::default()
                    },
                    text_color: Some(p.text_secondary),
                    ..Default::default()
                }
            })),
        );
    }

    let mut card_content = widget::column![
        widget::row![
            artwork::compact_device_artwork(Some(device.model), 56.0),
            widget::column![
                title_line,
                status_row,
                secondary_text(device.mac_address.to_string(), 11.0),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ]
    .spacing(10)
    .width(Length::Fill);

    if is_connected
        && let Some(ref summary) = battery_summary
        && summary.has_any()
    {
        card_content = card_content.push(battery::compact_battery_strip(summary));
    }

    let main_btn = widget::button::custom(card_content)
        .class(card_button_style(18.0))
        .padding([16, 16])
        .width(Length::Fill)
        .on_press(Message::ConnectToDevice(index));

    let remove_btn = widget::tooltip(
        widget::button::custom(icons::tinted_secondary(icons::close(), 15))
            .class(transparent_row_button_style(10.0))
            .padding([7, 7])
            .on_press(Message::RemoveDevice(index)),
        widget::text::caption(fl!("remove")),
        widget::tooltip::Position::Top,
    );

    widget::row![main_btn, remove_btn]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

struct StatusDotCanvas {
    active: bool,
}

impl<M> widget::canvas::Program<M, Theme, cosmic::Renderer> for StatusDotCanvas {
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
        let color = if self.active {
            SOUNDCORE_GREEN
        } else {
            Color::from_rgb(0.45, 0.48, 0.54)
        };
        frame.fill(&widget::canvas::Path::circle(center, radius), color);
        vec![frame.into_geometry()]
    }
}
