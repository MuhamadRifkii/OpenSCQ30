use std::{collections::HashMap, sync::Arc};

use cosmic::{
    Apply, Element, Task,
    iced::{Alignment, Background, Border, Length, Size, alignment, keyboard},
    theme,
    widget::{self, menu::KeyBind},
};
use itertools::Itertools;
use openscq30_i18n::Translate;
use openscq30_lib::{
    DeviceModel, OpenSCQ30Session, connection::ConnectionDescriptor, storage::PairedDevice,
};
use strum::IntoEnumIterator;
use tracing::error;

use crate::{
    fl, icons,
    soundcore::artwork::{self, DeviceFormFactor, device_form_factor},
    theme::{
        SoundcorePalette, card_button_style, desktop_page, pill_button_style, secondary_text,
        soundcore_card, transparent_row_button_style,
    },
};

pub struct AddDeviceModel {
    stage: Stage,
    session: Arc<OpenSCQ30Session>,
    key_binds: HashMap<KeyBind, KeyBindAction>,
}

enum Stage {
    ModelSelection(ModelSelectionModel),
    SelectDevice(SelectDeviceModel),
    Error(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelFilter {
    #[default]
    All,
    Headphones,
    Earbuds,
    Speakers,
}

impl ModelFilter {
    fn matches(self, model: DeviceModel) -> bool {
        match self {
            Self::All => true,
            Self::Headphones => device_form_factor(model) == DeviceFormFactor::OverEar,
            Self::Earbuds => device_form_factor(model) == DeviceFormFactor::Earbuds,
            Self::Speakers => device_form_factor(model) == DeviceFormFactor::Speaker,
        }
    }
}

struct ModelSelectionModel {
    search_query: String,
    filter: ModelFilter,
    search_widget_id: widget::Id,
    device_models_localized_lowercase: Vec<String>,
    device_models_lowercase: Vec<String>,
}

struct SelectDeviceModel {
    search_query: String,
    search_widget_id: widget::Id,
    devices: Option<Vec<ConnectionDescriptor>>,
    device_model: DeviceModel,
    is_demo_mode: bool,
}

#[derive(Clone, Debug)]
#[allow(clippy::enum_variant_names)]
pub enum Message {
    SetDeviceModelSearchQuery(String),
    SetModelFilter(ModelFilter),
    SelectModel(DeviceModel, bool),
    BackToModels,
    BackToDevices,
    OpenSettings,
    OpenAbout,
    SelectDevice(usize, bool),
    SetDeviceList(Vec<ConnectionDescriptor>, bool),
    SetDeviceNameSearchQuery(String),
    SetErrorMessage(String),
}

pub enum Action {
    None,
    Back,
    OpenSettings,
    OpenAbout,
    Task(Task<Message>),
    AddDevice(PairedDevice),
    FocusTextInput(cosmic::widget::Id),
}

impl AddDeviceModel {
    pub fn new(session: Arc<OpenSCQ30Session>) -> Self {
        Self {
            session,
            stage: Stage::ModelSelection(ModelSelectionModel {
                search_query: String::new(),
                filter: ModelFilter::All,
                search_widget_id: widget::Id::unique(),
                device_models_localized_lowercase: DeviceModel::iter()
                    .map(|model| model.translate().to_lowercase())
                    .collect(),
                device_models_lowercase: DeviceModel::iter()
                    .map(|model| <&'static str>::from(model).to_lowercase())
                    .collect(),
            }),
            key_binds: key_binds(),
        }
    }

    pub fn view(&self, inline_app_controls: bool) -> Element<'_, Message> {
        match &self.stage {
            Stage::ModelSelection(ui_model) => {
                Self::device_model_selection(ui_model, inline_app_controls)
            }
            Stage::SelectDevice(ui_model) => Self::select_device(ui_model, inline_app_controls),
            Stage::Error(message) => Self::error(message, inline_app_controls),
        }
    }

    fn device_model_selection(
        ui_model: &ModelSelectionModel,
        inline_app_controls: bool,
    ) -> Element<'_, Message> {
        widget::responsive(move |size: Size| {
            let search_query_lowercase = ui_model.search_query.to_lowercase();

            let filter_row = widget::row![
                filter_chip(fl!("filter-all"), ModelFilter::All, ui_model.filter),
                filter_chip(
                    fl!("filter-headphones"),
                    ModelFilter::Headphones,
                    ui_model.filter,
                ),
                filter_chip(
                    fl!("filter-earbuds"),
                    ModelFilter::Earbuds,
                    ui_model.filter,
                ),
                filter_chip(
                    fl!("filter-speakers"),
                    ModelFilter::Speakers,
                    ui_model.filter,
                ),
            ]
            .spacing(8);

            let top_controls = soundcore_card(
                widget::column![
                    widget::search_input(fl!("device-model"), &ui_model.search_query)
                        .id(ui_model.search_widget_id.clone())
                        .on_input(Message::SetDeviceModelSearchQuery),
                    filter_row,
                ]
                .spacing(12),
            );

            let models: Vec<DeviceModel> = DeviceModel::iter()
                .zip(&ui_model.device_models_lowercase)
                .zip(&ui_model.device_models_localized_lowercase)
                .map(|tuple| (tuple.0.0, tuple.0.1, tuple.1))
                .filter(|(device_model, _, _)| ui_model.filter.matches(*device_model))
                .filter_map(|(device_model, model_name, localized_name)| {
                    let maybe_index = localized_name.find(&search_query_lowercase);
                    // Only search by model name if the search query is long enough to prevent including,
                    // for example, all a30* devices when someone searches "30" to find "Soundcore Q30"
                    if maybe_index.is_some()
                        || (search_query_lowercase.len() >= 4
                            && model_name.contains(&search_query_lowercase))
                    {
                        Some((device_model, maybe_index.unwrap_or(usize::MAX)))
                    } else {
                        None
                    }
                })
                .sorted_by(|(_, left), (_, right)| left.cmp(right))
                .map(|(device_model, _)| device_model)
                .collect();

            let columns = if size.width >= 960.0 {
                3
            } else if size.width >= 600.0 {
                2
            } else {
                1
            };

            let mut grid = widget::column::with_capacity(models.len().div_ceil(columns)).spacing(10);
            for chunk in models.chunks(columns) {
                let mut row = widget::row::with_capacity(columns).spacing(10);
                for &device_model in chunk {
                    let btn = widget::button::custom(
                        widget::row![
                            artwork::compact_device_artwork(Some(device_model), 34.0),
                            widget::text::body(device_model.translate())
                                .size(13.5)
                                .width(Length::Fill),
                            icons::chevron_right_tinted(16),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .class(card_button_style(14.0))
                    .padding([12, 14])
                    .width(Length::Fill)
                    .on_press(Message::SelectModel(device_model, false));
                    row = row.push(btn);
                }
                for _ in chunk.len()..columns {
                    row = row.push(widget::space().width(Length::Fill));
                }
                grid = grid.push(row);
            }

            let mut header = widget::row::with_capacity(4)
                .push_maybe(inline_app_controls.then(|| {
                    widget::tooltip(
                        widget::button::custom(icons::tinted_primary(icons::arrow_back(), 18))
                            .class(transparent_row_button_style(14.0))
                            .padding([8, 10])
                            .on_press(Message::BackToDevices),
                        widget::text::caption(fl!("back")),
                        widget::tooltip::Position::Bottom,
                    )
                }))
                .push(
                    widget::text::title2(fl!("select-device-model"))
                        .font(cosmic::font::bold())
                        .width(Length::Fill),
                )
                .spacing(10)
                .align_y(Alignment::Center);

            if inline_app_controls {
                header = header.push(inline_settings_about_row());
            }

            desktop_page(
                widget::column![header, top_controls, grid]
                    .spacing(14)
                    .padding([4, 0]),
            )
        })
        .into()
    }

    fn select_device(
        ui_model: &SelectDeviceModel,
        inline_app_controls: bool,
    ) -> Element<'_, Message> {
        widget::responsive(move |size: Size| {
            let mut header = widget::row![
                widget::tooltip(
                    widget::button::custom(icons::tinted_primary(icons::arrow_back(), 18))
                        .class(transparent_row_button_style(14.0))
                        .padding([8, 10])
                        .on_press(Message::BackToModels),
                    widget::text::caption(fl!("select-device-model")),
                    widget::tooltip::Position::Bottom,
                ),
                artwork::compact_device_artwork(Some(ui_model.device_model), 38.0),
                widget::text::title2(fl!(
                    "select-your",
                    name = ui_model.device_model.translate()
                ))
                .font(cosmic::font::bold())
                .width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            if inline_app_controls {
                header = header.push(inline_settings_about_row());
            }

            let search_input = widget::search_input(fl!("device-name"), &ui_model.search_query)
                .id(ui_model.search_widget_id.clone())
                .on_input(Message::SetDeviceNameSearchQuery);

            let demo_toggle = widget::toggler(ui_model.is_demo_mode)
                .label(fl!("demo-mode"))
                .spacing(6)
                .on_toggle(|enabled| Message::SelectModel(ui_model.device_model, enabled));

            let refresh = widget::button::custom(
                widget::row![
                    icons::tinted_primary(icons::refresh(), 16),
                    widget::text::body(fl!("refresh")).size(13),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .class(pill_button_style(false, false))
            .padding([8, 14])
            .on_press(Message::SelectModel(
                ui_model.device_model,
                ui_model.is_demo_mode,
            ));

            let toolbar: Element<'_, Message> = if size.width < 560.0 {
                soundcore_card(
                    widget::column![
                        search_input,
                        widget::row![
                            demo_toggle.apply(widget::container).width(Length::Fill),
                            refresh,
                        ]
                        .spacing(8)
                        .align_y(alignment::Vertical::Center),
                    ]
                    .spacing(10),
                )
                .into()
            } else {
                soundcore_card(
                    widget::row![search_input.width(Length::Fill), demo_toggle, refresh]
                        .align_y(alignment::Vertical::Center)
                        .spacing(14),
                )
                .into()
            };

            let list_content: Element<'_, Message> = if let Some(devices) = &ui_model.devices {
                let rows: Vec<Element<'_, Message>> = devices
                    .iter()
                    .enumerate()
                    .filter(|(_, device)| {
                        device
                            .name
                            .to_lowercase()
                            .contains(&ui_model.search_query.to_lowercase())
                    })
                    .map(|(index, device)| {
                        let mac_badge = widget::container(
                            widget::text::monotext(device.mac_address.to_string()).size(12),
                        )
                        .padding([4, 8])
                        .class(theme::Container::custom(|theme| {
                            let p = SoundcorePalette::from_theme(theme);
                            widget::container::Style {
                                background: Some(Background::Color(p.surface_pill)),
                                border: Border {
                                    radius: 8.0.into(),
                                    ..Default::default()
                                },
                                text_color: Some(p.text_secondary),
                                ..Default::default()
                            }
                        }));

                        widget::button::custom(
                            widget::row![
                                icons::tinted_accent(icons::bluetooth(), 18),
                                widget::text::body(&device.name)
                                    .size(14.5)
                                    .font(cosmic::font::semibold())
                                    .width(Length::Fill),
                                mac_badge,
                                icons::chevron_right_tinted(16),
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center)
                            .width(Length::Fill),
                        )
                        .name(&device.name)
                        .class(card_button_style(16.0))
                        .padding([14, 16])
                        .width(Length::Fill)
                        .on_press(Message::SelectDevice(index, ui_model.is_demo_mode))
                        .into()
                    })
                    .collect();

                if rows.is_empty() {
                    soundcore_card(secondary_text(fl!("not-available"), 13.0)).into()
                } else {
                    widget::column::with_children(rows).spacing(10).into()
                }
            } else {
                Self::loading()
            };

            desktop_page(
                widget::column![header, toolbar, list_content]
                    .spacing(14)
                    .padding([4, 0]),
            )
        })
        .into()
    }

    fn loading() -> Element<'static, Message> {
        soundcore_card(
            widget::container(widget::progress_bar::indeterminate_circular())
                .padding([24, 0])
                .center_x(Length::Fill),
        )
        .into()
    }

    fn error(message: &str, inline_app_controls: bool) -> Element<'_, Message> {
        let mut header = widget::row::with_capacity(3)
            .push_maybe(inline_app_controls.then(|| {
                widget::button::custom(icons::tinted_primary(icons::arrow_back(), 18))
                    .class(transparent_row_button_style(14.0))
                    .padding([8, 10])
                    .on_press(Message::BackToDevices)
            }))
            .push(
                widget::text::title2(fl!("error-loading-devices"))
                    .font(cosmic::font::bold())
                    .width(Length::Fill),
            )
            .spacing(10)
            .align_y(Alignment::Center);
        if inline_app_controls {
            header = header.push(inline_settings_about_row());
        }
        desktop_page(soundcore_card(
            widget::column![header, widget::text::monotext(message)].spacing(10),
        ))
    }

    #[must_use]
    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::BackToDevices => return Action::Back,
            Message::OpenSettings => return Action::OpenSettings,
            Message::OpenAbout => return Action::OpenAbout,
            Message::SetDeviceModelSearchQuery(query) => {
                if let Stage::ModelSelection(ref mut ui_model) = self.stage {
                    ui_model.search_query = query;
                }
            }
            Message::SetModelFilter(filter) => {
                if let Stage::ModelSelection(ref mut ui_model) = self.stage {
                    ui_model.filter = filter;
                }
            }
            Message::BackToModels => {
                self.stage = Stage::ModelSelection(ModelSelectionModel {
                    search_query: String::new(),
                    filter: ModelFilter::All,
                    search_widget_id: widget::Id::unique(),
                    device_models_localized_lowercase: DeviceModel::iter()
                        .map(|model| model.translate().to_lowercase())
                        .collect(),
                    device_models_lowercase: DeviceModel::iter()
                        .map(|model| <&'static str>::from(model).to_lowercase())
                        .collect(),
                });
            }
            Message::SelectModel(device_model, is_demo_mode) => {
                if let Stage::SelectDevice(ref mut ui_model) = self.stage {
                    ui_model.device_model = device_model;
                    ui_model.is_demo_mode = is_demo_mode;
                    ui_model.devices = None;
                } else {
                    self.stage = Stage::SelectDevice(SelectDeviceModel {
                        search_query: String::new(),
                        search_widget_id: widget::Id::unique(),
                        devices: None,
                        device_model,
                        is_demo_mode,
                    });
                }
                let session = self.session.clone();
                return Action::Task(Task::perform(
                    async move {
                        if is_demo_mode {
                            session.list_demo_devices(device_model).await
                        } else {
                            session.list_devices(device_model).await
                        }
                    },
                    move |result| match result {
                        Ok(devices) => Message::SetDeviceList(devices, is_demo_mode),
                        Err(err) => {
                            error!("{} fetching devices: {err:?}", device_model);
                            Message::SetErrorMessage(format!("{err}"))
                        }
                    },
                ));
            }
            Message::SetDeviceList(devices, is_demo_mode) => {
                if let Stage::SelectDevice(ref mut ui_model) = self.stage {
                    ui_model.devices = Some(devices);
                    ui_model.is_demo_mode = is_demo_mode;
                }
            }
            Message::SetDeviceNameSearchQuery(query) => {
                if let Stage::SelectDevice(ref mut ui_model) = self.stage {
                    ui_model.search_query = query;
                }
            }
            Message::SetErrorMessage(message) => self.stage = Stage::Error(message),
            Message::SelectDevice(index, is_demo) => {
                if let Stage::SelectDevice(ui_model) = &self.stage
                    && let Some(devices) = &ui_model.devices
                {
                    let descriptor = devices[index].clone();
                    return Action::AddDevice(PairedDevice {
                        mac_address: descriptor.mac_address,
                        model: ui_model.device_model,
                        is_demo,
                    });
                }
            }
        }
        Action::None
    }

    #[must_use]
    pub fn on_key_pressed(
        &mut self,
        modifiers: keyboard::Modifiers,
        key: &keyboard::Key,
        physical_key: &keyboard::key::Physical,
    ) -> Action {
        let action = self
            .key_binds
            .iter()
            .find(|(bind, _)| bind.matches(modifiers, key, Some(physical_key)))
            .map(|(_, action)| action)
            .copied();
        if let Some(action) = action {
            self.handle_key_bind_action(action)
        } else {
            Action::None
        }
    }

    fn handle_key_bind_action(&mut self, action: KeyBindAction) -> Action {
        match action {
            KeyBindAction::Find => match &self.stage {
                Stage::ModelSelection(model_selection) => {
                    Action::FocusTextInput(model_selection.search_widget_id.clone())
                }
                Stage::SelectDevice(select_device) => {
                    Action::FocusTextInput(select_device.search_widget_id.clone())
                }
                _ => Action::None,
            },
        }
    }
}

fn inline_settings_about_row<'a>() -> Element<'a, Message> {
    widget::row![
        widget::tooltip(
            widget::button::custom(icons::tinted_secondary(icons::settings(), 18))
                .class(pill_button_style(false, false))
                .padding([8, 10])
                .on_press(Message::OpenSettings),
            widget::text::caption(fl!("settings")),
            widget::tooltip::Position::Bottom,
        ),
        widget::tooltip(
            widget::button::custom(icons::tinted_secondary(icons::help(), 18))
                .class(pill_button_style(false, false))
                .padding([8, 10])
                .on_press(Message::OpenAbout),
            widget::text::caption(fl!("about")),
            widget::tooltip::Position::Bottom,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn filter_chip<'a>(
    label: String,
    filter: ModelFilter,
    active: ModelFilter,
) -> Element<'a, Message> {
    let selected = filter == active;
    widget::button::custom(widget::text::body(label).size(12.5))
        .class(pill_button_style(selected, false))
        .padding([7, 14])
        .on_press(Message::SetModelFilter(filter))
        .into()
}

#[derive(Clone, Copy)]
enum KeyBindAction {
    Find,
}

fn key_binds() -> HashMap<KeyBind, KeyBindAction> {
    let mut key_binds = HashMap::new();

    key_binds.insert(
        KeyBind {
            modifiers: vec![cosmic::widget::menu::key_bind::Modifier::Ctrl],
            key: keyboard::Key::Character("f".into()),
        },
        KeyBindAction::Find,
    );

    key_binds
}
