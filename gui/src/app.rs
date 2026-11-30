use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    iter,
    ops::Deref,
    path::PathBuf,
    str::FromStr,
    sync::Arc,
};

use cosmic::{
    Application, ApplicationExt, Task,
    app::{Core, context_drawer::ContextDrawer},
    iced::{event, keyboard},
    widget::{self, menu::KeyBind, nav_bar},
};
use i18n_embed::unic_langid::LanguageIdentifier;
use macaddr::MacAddr6;
use openscq30_i18n::Translate;
use openscq30_lib::{OpenSCQ30Session, device::OpenSCQ30Device, storage::PairedDevice};
use strum::VariantArray;
use tokio::{select, sync::Semaphore};

use crate::{
    add_device::{self, AddDeviceModel},
    config::{AppTheme, Config},
    device_selection::{self, DeviceSelectionModel},
    device_settings, fl,
    utils::coalesce_result,
};

pub struct AppModel {
    core: Core,
    screen: Screen,
    active_device: Option<ActiveDevice>,
    connecting: Option<ConnectingState>,
    dialog_page: Option<DialogPage>,
    session: Arc<OpenSCQ30Session>,
    warnings: VecDeque<String>,
    config: Config,
    config_dir: PathBuf,
    about: widget::about::About,
    context_drawer_screen: Option<ContextDrawerScreen>,
    available_language_names: Vec<Cow<'static, str>>,
    available_languages: Vec<Option<LanguageIdentifier>>,
    theme_names: Vec<String>,
    key_binds: HashMap<KeyBind, KeyBindAction>,
    toasts: widget::toaster::Toasts<Message>,
    pending_window_size: Option<(u32, u32)>,
}

struct ActiveDevice {
    paired_device: PairedDevice,
    model: device_settings::DeviceSettingsModel,
}

struct ConnectingState {
    mac_address: MacAddr6,
    canceled: Arc<Semaphore>,
}

#[derive(Clone, Copy)]
enum KeyBindAction {
    Settings,
    CloseDialog,
}

pub struct AppFlags {
    pub config: Config,
    pub config_dir: PathBuf,
}

enum ContextDrawerScreen {
    About,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Message {
    DeviceSelectionScreen(device_selection::Message),
    AddDeviceScreen(add_device::Message),
    DeviceSettingsScreen(device_settings::Message),
    CloseDialog,
    RemovePairedDevice(MacAddr6),
    BackToDeviceSelection,
    BackFromDeviceSettings,
    ActivateConnectToDeviceScreen(PairedDevice, DebugOpenSCQ30Device),
    CloseDialogAndRefreshPairedDevices,
    ActivateDeviceSelectionScreen,
    Warning(String),
    CloseWarning,
    CloseToast(widget::toaster::ToastId),
    SaveWindowSize,
    ToggleAbout,
    OpenUrl(String),
    CloseContextDrawer,
    ConnectToDeviceFailed(MacAddr6, String),
    ToggleSettings,
    None,
    SetPreferredLanguage(usize),
    SetTheme(usize),
    KeyPressed {
        modifiers: keyboard::Modifiers,
        key: keyboard::Key,
        physical_key: keyboard::key::Physical,
    },
}

impl From<device_selection::Message> for Message {
    fn from(message: device_selection::Message) -> Self {
        Self::DeviceSelectionScreen(message)
    }
}
impl From<add_device::Message> for Message {
    fn from(message: add_device::Message) -> Self {
        Self::AddDeviceScreen(message)
    }
}
impl From<device_settings::Message> for Message {
    fn from(message: device_settings::Message) -> Self {
        Self::DeviceSettingsScreen(message)
    }
}
#[derive(Clone)]
pub struct DebugOpenSCQ30Device(pub Arc<dyn OpenSCQ30Device + Send + Sync>);
impl std::fmt::Debug for DebugOpenSCQ30Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenSCQ30Device").finish()
    }
}
impl Deref for DebugOpenSCQ30Device {
    type Target = Arc<dyn OpenSCQ30Device + Send + Sync>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

enum DialogPage {
    RemoveDevice(PairedDevice),
}

#[allow(clippy::large_enum_variant)]
enum Screen {
    DeviceSelection(device_selection::DeviceSelectionModel),
    AddDevice(add_device::AddDeviceModel),
    DeviceSettings,
}

// This is a macro so that the file/line number of the tracing message matches the caller
#[macro_export]
macro_rules! handle_soft_error {
    () => {
        |err| {
            let err = ::anyhow::Error::from(err);
            ::tracing::warn!("soft_error: {err:?}");
            Message::Warning($crate::fl!("error-with-message", err = format!("{err:#}")))
        }
    };
}

impl Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = AppFlags;
    type Message = Message;

    const APP_ID: &'static str = "com.oppzippy.OpenSCQ30";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    #[allow(unused_mut)]
    fn init(mut core: Core, flags: Self::Flags) -> (Self, cosmic::app::Task<Self::Message>) {
        #[cfg(not(target_os = "linux"))]
        {
            core.window.show_headerbar = false;
            core.window.show_close = false;
            core.window.show_maximize = false;
            core.window.show_minimize = false;
            core.window.sharp_corners = true;
            core.window.border_padding = Some(0);
        }

        let about = widget::about::About::default()
            .name(fl!("openscq30"))
            .icon(crate::icons::openscq30())
            .version(env!("CARGO_PKG_VERSION"))
            .author(env!("CARGO_PKG_AUTHORS"))
            .license(env!("CARGO_PKG_LICENSE"))
            .links([(env!("CARGO_PKG_REPOSITORY"), env!("CARGO_PKG_REPOSITORY"))]);

        let session = Arc::new(
            futures::executor::block_on(OpenSCQ30Session::new(
                flags.config_dir.join("database.sqlite"),
            ))
            .expect("database is required to run"),
        );
        let (model, task) = DeviceSelectionModel::new(session.clone());
        let (available_languages, available_language_names) =
            iter::once((None, Cow::Owned(fl!("default"))))
                .chain(
                    crate::i18n::languages()
                        .map(|(identifier, name)| (Some(identifier), Cow::Owned(name))),
                )
                .collect::<(Vec<_>, Vec<_>)>();
        let mut app = Self {
            core,
            screen: Screen::DeviceSelection(model),
            active_device: None,
            connecting: None,
            dialog_page: None,
            session,
            warnings: VecDeque::with_capacity(5),
            config: flags.config,
            config_dir: flags.config_dir,
            about,
            context_drawer_screen: None,
            available_language_names,
            available_languages,
            theme_names: AppTheme::VARIANTS
                .iter()
                .map(|theme| theme.translate())
                .collect(),
            key_binds: key_binds(),
            toasts: widget::toaster::Toasts::new(Message::CloseToast),
            pending_window_size: None,
        };
        let command = app.update_title();
        let titlebar_cmd = app.apply_windows_titlebar_style();
        (
            app,
            cosmic::Task::batch([
                command,
                titlebar_cmd,
                task.map(Message::DeviceSelectionScreen).map(Into::into),
            ]),
        )
    }

    fn subscription(&self) -> cosmic::iced::Subscription<Self::Message> {
        let key_sub = event::listen_with(|event, status, _window_id| match event {
            event::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
                modifiers,
                key,
                physical_key,
                ..
            }) if matches!(status, cosmic::iced::event::Status::Ignored) => {
                Some(Message::KeyPressed {
                    modifiers,
                    key,
                    physical_key,
                })
            }
            _ => None,
        });

        let wave_active = matches!(self.screen, Screen::DeviceSettings)
            && self
                .active_device
                .as_ref()
                .is_some_and(|d| d.model.is_safe_volume_active());

        if wave_active {
            let wave_sub =
                cosmic::iced::time::every(std::time::Duration::from_millis(33)).map(|_| {
                    Message::DeviceSettingsScreen(device_settings::Message::Soundcore(
                        crate::soundcore::SoundcoreMessage::WaveTick,
                    ))
                });
            cosmic::iced::Subscription::batch([key_sub, wave_sub])
        } else {
            key_sub
        }
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        match self.screen {
            Screen::DeviceSettings => self
                .active_device
                .as_ref()
                .and_then(|d| d.model.nav_model()),
            _ => None,
        }
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> cosmic::app::Task<Self::Message> {
        if matches!(self.screen, Screen::DeviceSettings)
            && let Some(active) = &mut self.active_device
        {
            return active
                .model
                .on_nav_select(id)
                .map(Message::DeviceSettingsScreen)
                .map(Into::into);
        }
        Task::none()
    }

    fn header_start(&self) -> Vec<cosmic::Element<'_, Self::Message>> {
        match self.screen {
            Screen::DeviceSelection(_) => Vec::new(),
            Screen::AddDevice(_) => vec![
                widget::tooltip(
                    widget::button::icon(crate::icons::arrow_back())
                        .on_press(Message::BackToDeviceSelection),
                    widget::text::caption(fl!("back")),
                    widget::tooltip::Position::Bottom,
                )
                .into(),
            ],
            Screen::DeviceSettings => {
                let tooltip_text = if self
                    .active_device
                    .as_ref()
                    .is_some_and(|d| d.model.can_navigate_back())
                {
                    fl!("back")
                } else {
                    fl!("all-devices")
                };
                vec![
                    widget::tooltip(
                        widget::button::icon(crate::icons::arrow_back())
                            .on_press(Message::BackFromDeviceSettings),
                        widget::text::caption(tooltip_text),
                        widget::tooltip::Position::Bottom,
                    )
                    .into(),
                ]
            }
        }
    }

    fn header_end(&self) -> Vec<cosmic::Element<'_, Self::Message>> {
        vec![
            widget::tooltip(
                widget::button::icon(crate::icons::settings()).on_press(Message::ToggleSettings),
                widget::text::caption(fl!("settings")),
                widget::tooltip::Position::Bottom,
            )
            .into(),
            widget::tooltip(
                widget::button::icon(crate::icons::help()).on_press(Message::ToggleAbout),
                widget::text::caption(fl!("about")),
                widget::tooltip::Position::Bottom,
            )
            .into(),
        ]
    }

    fn on_window_resize(
        &mut self,
        id: cosmic::iced::window::Id,
        width: f32,
        height: f32,
    ) {
        if self
            .core
            .main_window_id()
            .is_some_and(|main_id| main_id == id)
            && !self.core.window.is_maximized
            && width >= 400.0
            && height >= 300.0
        {
            self.pending_window_size = Some((width.round() as u32, height.round() as u32));
        }
    }

    fn on_close_requested(&self, id: cosmic::iced::window::Id) -> Option<Self::Message> {
        if self
            .core
            .main_window_id()
            .is_some_and(|main_id| main_id == id)
        {
            Some(Message::SaveWindowSize)
        } else {
            None
        }
    }

    fn on_app_exit(&mut self) -> Option<Self::Message> {
        self.persist_window_size_sync();
        None
    }

    fn view(&self) -> cosmic::Element<'_, Self::Message> {
        let active_mac = self
            .active_device
            .as_ref()
            .map(|d| d.paired_device.mac_address);
        let active_battery = self.active_device.as_ref().map(|d| d.model.battery_summary());
        let connecting_mac = self.connecting.as_ref().map(|c| c.mac_address);
        let inline_app_controls = !self.core.window.show_headerbar;

        let body = widget::Column::with_capacity(2)
            .push_maybe(
                self.warnings.front().map(|message| {
                    crate::warning::warning(message).on_close(Message::CloseWarning)
                }),
            )
            .push(match &self.screen {
                Screen::DeviceSelection(device_selection_model) => device_selection_model
                    .view_with_status(
                        active_mac,
                        active_battery,
                        connecting_mac,
                        inline_app_controls,
                    )
                    .map(Message::DeviceSelectionScreen),
                Screen::AddDevice(add_device_model) => add_device_model
                    .view(inline_app_controls)
                    .map(Message::AddDeviceScreen),
                Screen::DeviceSettings => self
                    .active_device
                    .as_ref()
                    .map(|d| {
                        d.model
                            .view(inline_app_controls)
                            .map(Message::DeviceSettingsScreen)
                    })
                    .unwrap_or_else(|| widget::space().into()),
            });

        widget::toaster(&self.toasts, body)
    }

    fn dialog(&self) -> Option<cosmic::Element<'_, Self::Message>> {
        let dialog = match &self.screen {
            Screen::DeviceSelection(_device_selection_model) => None,
            Screen::AddDevice(_add_device_model) => None,
            Screen::DeviceSettings => self
                .active_device
                .as_ref()
                .and_then(|d| d.model.dialog())
                .map(|e| e.map(Message::DeviceSettingsScreen)),
        };
        if dialog.is_some() {
            return dialog;
        }
        let dialog_page = self.dialog_page.as_ref()?;
        Some(match dialog_page {
            DialogPage::RemoveDevice(device) => widget::dialog()
                .title(fl!("prompt-remove-device-title"))
                .body(fl!("prompt-remove-device", name = device.model.translate()))
                .icon(widget::icon::icon(crate::icons::info()).size(24))
                .primary_action(
                    widget::button::destructive(fl!("remove"))
                        .on_press(Message::RemovePairedDevice(device.mac_address)),
                )
                .secondary_action(
                    widget::button::text(fl!("cancel")).on_press(Message::CloseDialog),
                )
                .into(),
        })
    }

    fn context_drawer(&self) -> Option<ContextDrawer<'_, Self::Message>> {
        if let Some(context_drawer_screen) = &self.context_drawer_screen {
            match context_drawer_screen {
                ContextDrawerScreen::About => Some(cosmic::app::context_drawer::about(
                    &self.about,
                    |url| Message::OpenUrl(url.to_owned()),
                    Message::CloseContextDrawer,
                )),
                ContextDrawerScreen::Settings => Some(
                    cosmic::app::context_drawer::context_drawer(
                        widget::column![
                            widget::settings::item::builder(fl!("preferred-language"))
                                .flex_control(widget::dropdown(
                                    &self.available_language_names,
                                    Some(
                                        self.config
                                            .get()
                                            .preferred_language
                                            .as_ref()
                                            .and_then(|preferred_language| {
                                                LanguageIdentifier::from_str(preferred_language)
                                                    .ok()
                                            })
                                            .and_then(|preferred_language| {
                                                self.available_languages
                                                    .iter()
                                                    .skip(1)
                                                    .position(|l| {
                                                        l.as_ref() == Some(&preferred_language)
                                                    })
                                                    .map(|index| index + 1)
                                            })
                                            .unwrap_or_default(),
                                    ),
                                    Message::SetPreferredLanguage,
                                )),
                            widget::settings::item::builder(fl!("theme")).flex_control(
                                widget::dropdown(
                                    &self.theme_names,
                                    AppTheme::VARIANTS
                                        .iter()
                                        .position(|theme| *theme == self.config.get().theme),
                                    Message::SetTheme,
                                )
                            ),
                        ],
                        Message::CloseContextDrawer,
                    )
                    .title(fl!("settings")),
                ),
            }
        } else {
            match &self.screen {
                Screen::DeviceSelection(_device_selection_model) => None,
                Screen::AddDevice(_add_device_model) => None,
                Screen::DeviceSettings => self
                    .active_device
                    .as_ref()
                    .and_then(|d| d.model.context_drawer())
                    .map(|drawer| drawer.map(Message::DeviceSettingsScreen)),
            }
        }
    }

    fn update(&mut self, message: Self::Message) -> cosmic::app::Task<Self::Message> {
        match message {
            Message::None => (),
            Message::KeyPressed {
                modifiers,
                key,
                physical_key,
            } => {
                // workaround for mutable borrow of both self and self.screen in match
                enum ActionKind {
                    Global(KeyBindAction),
                    AddDevice(add_device::Action),
                    DeviceSettings(device_settings::Action),
                }
                let action = match &mut self.screen {
                    Screen::AddDevice(add_device) => Some(ActionKind::AddDevice(
                        add_device.on_key_pressed(modifiers, &key, &physical_key),
                    )),
                    Screen::DeviceSettings => self.active_device.as_mut().map(|d| {
                        ActionKind::DeviceSettings(d.model.on_key_pressed(
                            modifiers,
                            &key,
                            &physical_key,
                        ))
                    }),
                    _ => None,
                }
                .or_else(|| {
                    self.key_binds
                        .iter()
                        .find(|(key_bind, _)| {
                            key_bind.matches(modifiers, &key, Some(&physical_key))
                        })
                        .map(|(_, action)| ActionKind::Global(*action))
                });
                match action {
                    Some(ActionKind::Global(action)) => match action {
                        KeyBindAction::Settings => self.toggle_settings(),
                        KeyBindAction::CloseDialog => {
                            self.dialog_page = None;
                        }
                    },
                    Some(ActionKind::AddDevice(action)) => {
                        return self.handle_add_device_action(action);
                    }
                    Some(ActionKind::DeviceSettings(action)) => {
                        return self.handle_device_settings_action(action);
                    }
                    None => (),
                }
            }
            Message::DeviceSelectionScreen(message) => {
                if let Screen::DeviceSelection(ref mut screen) = self.screen {
                    match screen.update(message) {
                        device_selection::Action::ConnectToDevice(paired_device) => {
                            if self.active_device.as_ref().is_some_and(|d| {
                                d.paired_device.mac_address == paired_device.mac_address
                            }) {
                                self.screen = Screen::DeviceSettings;
                                self.sync_context_drawer();
                                return self.update_title();
                            }

                            if let Some(prev_conn) = self.connecting.take() {
                                prev_conn.canceled.close();
                            }

                            let cleanup_task = self
                                .active_device
                                .take()
                                .map(|mut d| {
                                    d.model
                                        .stop_background_monitoring()
                                        .map(Message::DeviceSettingsScreen)
                                        .map(Into::into)
                                })
                                .unwrap_or_else(Task::none);

                            let session = self.session.clone();
                            let canceled = Arc::new(Semaphore::new(0));
                            self.connecting = Some(ConnectingState {
                                mac_address: paired_device.mac_address,
                                canceled: canceled.clone(),
                            });

                            let connect_task = Task::future(async move {
                                let connect_result = select! {
                                    connect_result = session.connect(paired_device.mac_address) => connect_result,
                                    _ = canceled.acquire() => return Ok(Message::None.into()),
                                };

                                match connect_result {
                                    Ok(device) => Ok(Message::ActivateConnectToDeviceScreen(
                                        paired_device,
                                        DebugOpenSCQ30Device(device),
                                    )
                                    .into()),
                                    Err(err) => {
                                        let err = anyhow::Error::from(err);
                                        tracing::warn!("soft_error: {err:?}");
                                        Ok(Message::ConnectToDeviceFailed(
                                            paired_device.mac_address,
                                            fl!("error-with-message", err = format!("{err:#}")),
                                        )
                                        .into())
                                    }
                                }
                            })
                            .map(coalesce_result);

                            return Task::batch([cleanup_task, connect_task]);
                        }
                        device_selection::Action::CancelConnect => {
                            if let Some(conn) = self.connecting.take() {
                                conn.canceled.close();
                            }
                        }
                        device_selection::Action::RemoveDevice(device) => {
                            self.dialog_page = Some(DialogPage::RemoveDevice(device));
                        }
                        device_selection::Action::AddDevice => {
                            self.screen =
                                Screen::AddDevice(AddDeviceModel::new(self.session.clone()));
                        }
                        device_selection::Action::OpenSettings => self.toggle_settings(),
                        device_selection::Action::OpenAbout => self.toggle_about(),
                        device_selection::Action::None => (),
                        device_selection::Action::Warning(message) => {
                            return Task::done(Message::Warning(message).into());
                        }
                    }
                }
            }
            Message::AddDeviceScreen(message) => {
                if let Screen::AddDevice(ref mut screen) = self.screen {
                    let action = screen.update(message);
                    return self.handle_add_device_action(action);
                }
            }
            Message::ActivateDeviceSelectionScreen => {
                let (model, task) = DeviceSelectionModel::new(self.session.clone());
                self.screen = Screen::DeviceSelection(model);
                self.sync_context_drawer();
                return Task::batch([
                    self.update_title(),
                    task.map(Message::DeviceSelectionScreen).map(Into::into),
                ]);
            }
            Message::DeviceSettingsScreen(message) => {
                if let Some(ref mut active) = self.active_device {
                    let is_quick_preset_activated = matches!(
                        message,
                        device_settings::Message::QuickPresets(
                            device_settings::quick_presets::Message::ActivateQuickPreset(_)
                        )
                    );
                    let action = active.model.update(message);
                    self.sync_context_drawer();
                    let action_task = self.handle_device_settings_action(action);
                    if is_quick_preset_activated {
                        let toast_task = self
                            .toasts
                            .push(widget::toaster::Toast::new(fl!("quick-preset-applied")))
                            .map(Into::into);
                        return Task::batch([action_task, toast_task]);
                    }
                    return action_task;
                }
            }
            Message::CloseDialog => self.dialog_page = None,
            Message::RemovePairedDevice(mac_address) => {
                if self
                    .active_device
                    .as_ref()
                    .is_some_and(|d| d.paired_device.mac_address == mac_address)
                {
                    self.active_device = None;
                }
                if self
                    .connecting
                    .as_ref()
                    .is_some_and(|c| c.mac_address == mac_address)
                    && let Some(conn) = self.connecting.take()
                {
                    conn.canceled.close();
                }
                let database = self.session.clone();
                return Task::future(async move {
                    database
                        .unpair(mac_address)
                        .await
                        .map_err(handle_soft_error!())?;
                    Ok(Message::CloseDialogAndRefreshPairedDevices.into())
                })
                .map(coalesce_result);
            }
            Message::CloseDialogAndRefreshPairedDevices => {
                if let Screen::DeviceSelection(ref mut _screen) = self.screen {
                    self.dialog_page = None;
                    return device_selection::DeviceSelectionModel::refresh_paired_devices(
                        self.session.clone(),
                    )
                    .map(Message::from)
                    .map(Into::into);
                }
            }
            Message::BackToDeviceSelection => {
                let (model, task) = DeviceSelectionModel::new(self.session.clone());
                self.screen = Screen::DeviceSelection(model);
                self.sync_context_drawer();
                return Task::batch([
                    self.update_title(),
                    task.map(Message::DeviceSelectionScreen).map(Into::into),
                ]);
            }
            Message::BackFromDeviceSettings => {
                if let Some(ref mut active) = self.active_device
                    && active.model.can_navigate_back()
                {
                    let action = active.model.navigate_back();
                    self.sync_context_drawer();
                    return self.handle_device_settings_action(action);
                }
                let (model, task) = DeviceSelectionModel::new(self.session.clone());
                self.screen = Screen::DeviceSelection(model);
                self.sync_context_drawer();
                return Task::batch([
                    self.update_title(),
                    task.map(Message::DeviceSelectionScreen).map(Into::into),
                ]);
            }
            Message::ConnectToDeviceFailed(mac_address, message) => {
                if self
                    .connecting
                    .as_ref()
                    .is_some_and(|c| c.mac_address == mac_address)
                {
                    self.connecting = None;
                    return Task::done(Message::Warning(message).into());
                }
            }
            Message::ActivateConnectToDeviceScreen(paired_device, device) => {
                if self
                    .connecting
                    .as_ref()
                    .is_none_or(|c| c.mac_address != paired_device.mac_address)
                {
                    return Task::none();
                }
                self.connecting = None;
                let (model, task) = device_settings::DeviceSettingsModel::new(
                    device,
                    self.session.quick_preset_handler(),
                    self.config_dir.to_owned(),
                );
                self.active_device = Some(ActiveDevice {
                    paired_device,
                    model,
                });
                self.screen = Screen::DeviceSettings;
                self.sync_context_drawer();
                return Task::batch([
                    self.update_title(),
                    task.map(Message::DeviceSettingsScreen).map(Into::into),
                ]);
            }
            Message::Warning(message) => {
                // cap max number of warnings, since it's bad UX to have to close a million of them if something goes wrong and spams them
                if self.warnings.capacity() == self.warnings.len() {
                    self.warnings.pop_front();
                }
                self.warnings.push_back(message);
            }
            Message::CloseWarning => {
                self.warnings.pop_front();
            }
            Message::CloseToast(id) => {
                self.toasts.remove(id);
            }
            Message::SaveWindowSize => {
                self.persist_window_size_sync();
            }
            Message::CloseContextDrawer => {
                self.context_drawer_screen = None;
                self.sync_context_drawer();
            }
            Message::ToggleAbout => self.toggle_about(),
            Message::OpenUrl(url) => {
                if let Err(err) = open::that_detached(&url) {
                    tracing::error!("error opening url {url}: {err:?}");
                }
            }
            Message::ToggleSettings => self.toggle_settings(),
            Message::SetPreferredLanguage(language_index) => {
                let result_receiver = self.config.modify(|inner| {
                    inner.preferred_language = self.available_languages[language_index]
                        .as_ref()
                        .map(ToString::to_string);
                });

                return Task::future(async move {
                    if let Err(err) = result_receiver.await.unwrap() {
                        tracing::error!("error writing to config file: {err:?}");
                        Message::Warning(err.to_string())
                    } else {
                        Message::None
                    }
                })
                .map(Into::into);
            }
            Message::SetTheme(theme_index) => {
                let result_receiver = self.config.modify(|inner| {
                    inner.theme = AppTheme::VARIANTS[theme_index];
                });

                return Task::batch([
                    self.apply_theme(),
                    Task::future(async move {
                        if let Err(err) = result_receiver.await.unwrap() {
                            tracing::error!("error writing to config file: {err:?}");
                            Message::Warning(err.to_string())
                        } else {
                            Message::None
                        }
                    })
                    .map(Into::into),
                ]);
            }
        }
        Task::none()
    }

    fn system_theme_mode_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::ThemeMode,
    ) -> cosmic::app::Task<Self::Message> {
        if matches!(self.config.get().theme, AppTheme::System) {
            let resolved = if new_theme.is_dark {
                cosmic::Theme::dark()
            } else {
                cosmic::Theme::light()
            };
            return self.apply_windows_titlebar_style_for(&resolved);
        }
        Task::none()
    }
}

impl AppModel {
    fn apply_theme(&self) -> cosmic::app::Task<Message> {
        let resolved = crate::theme::resolve_cosmic_theme(
            self.config.get().theme,
            Some(self.core.system_theme()),
        );
        let titlebar_cmd = self.apply_windows_titlebar_style_for(&resolved);
        Task::batch([cosmic::command::set_theme(resolved), titlebar_cmd])
    }

    fn apply_windows_titlebar_style(&self) -> cosmic::app::Task<Message> {
        let resolved = crate::theme::resolve_cosmic_theme(
            self.config.get().theme,
            Some(self.core.system_theme()),
        );
        self.apply_windows_titlebar_style_for(&resolved)
    }

    #[cfg(target_os = "windows")]
    fn apply_windows_titlebar_style_for(
        &self,
        theme: &cosmic::Theme,
    ) -> cosmic::app::Task<Message> {
        let Some(id) = self.core.main_window_id() else {
            return Task::none();
        };
        let palette = crate::theme::SoundcorePalette::from_theme(theme);
        let is_dark = palette.is_dark;
        let caption = colorref(palette.background);
        let text = colorref(palette.text_primary);
        let border = colorref(palette.surface_card);

        cosmic::iced::window::run_with_handle(id, move |handle| {
            use cosmic::iced::window::raw_window_handle::RawWindowHandle;
            use windows::Win32::{
                Foundation::HWND,
                Graphics::Dwm::{
                    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
                    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
                },
            };

            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
                let dark_mode: i32 = i32::from(is_dark);
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_USE_IMMERSIVE_DARK_MODE,
                        std::ptr::from_ref(&dark_mode).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_CAPTION_COLOR,
                        std::ptr::from_ref(&caption).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_TEXT_COLOR,
                        std::ptr::from_ref(&text).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_BORDER_COLOR,
                        std::ptr::from_ref(&border).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                }
            }
            Message::None
        })
        .map(Into::into)
    }

    #[cfg(not(target_os = "windows"))]
    fn apply_windows_titlebar_style_for(
        &self,
        _theme: &cosmic::Theme,
    ) -> cosmic::app::Task<Message> {
        Task::none()
    }

    pub fn update_title(&mut self) -> cosmic::app::Task<Message> {
        if let Some(id) = self.core.main_window_id() {
            let (header_title, window_title) = match (&self.screen, &self.active_device) {
                (Screen::DeviceSettings, Some(active)) => {
                    let device_name = active.paired_device.model.translate();
                    (
                        format!("{device_name} — {}", fl!("openscq30")),
                        format!("{device_name} — {}", fl!("openscq30")),
                    )
                }
                _ => (fl!("openscq30"), fl!("openscq30")),
            };
            self.set_header_title(header_title);
            self.set_window_title(window_title, id)
        } else {
            Task::none()
        }
    }

    fn sync_context_drawer(&mut self) {
        let should_show = self.context_drawer().is_some();
        self.set_show_context(should_show);
    }

    fn persist_window_size_sync(&mut self) {
        let Some((width, height)) = self.pending_window_size else {
            return;
        };
        let current = self.config.get();
        if current.window_width == Some(width) && current.window_height == Some(height) {
            return;
        }
        if let Err(err) = self.config.modify_sync(|inner| {
            inner.window_width = Some(width);
            inner.window_height = Some(height);
        }) {
            tracing::warn!("failed to persist window size: {err:?}");
        }
    }

    fn handle_add_device_action(
        &mut self,
        action: add_device::Action,
    ) -> cosmic::app::Task<Message> {
        match action {
            add_device::Action::None => cosmic::app::Task::none(),
            add_device::Action::Back => Task::done(Message::BackToDeviceSelection.into()),
            add_device::Action::OpenSettings => {
                self.toggle_settings();
                Task::none()
            }
            add_device::Action::OpenAbout => {
                self.toggle_about();
                Task::none()
            }
            add_device::Action::Task(task) => task.map(Message::AddDeviceScreen).map(Into::into),
            add_device::Action::AddDevice(paired_device) => {
                let database = self.session.clone();
                Task::future(async move {
                    database
                        .pair(paired_device)
                        .await
                        .map_err(handle_soft_error!())?;
                    Ok(Message::ActivateDeviceSelectionScreen.into())
                })
                .map(coalesce_result)
            }
            add_device::Action::FocusTextInput(id) => widget::text_input::focus(id),
        }
    }

    fn handle_device_settings_action(
        &mut self,
        action: device_settings::Action,
    ) -> cosmic::app::Task<Message> {
        match action {
            device_settings::Action::None => Task::none(),
            device_settings::Action::Task(task) => {
                task.map(Message::DeviceSettingsScreen).map(Into::into)
            }
            device_settings::Action::Warning(message) => {
                Task::done(Message::Warning(message).into())
            }
            device_settings::Action::CopyToClipboard(text) => Task::batch([
                cosmic::iced::clipboard::write(text),
                self.toasts
                    .push(widget::toaster::Toast::new(fl!("copied-to-clipboard")))
                    .map(Into::into),
            ]),
            device_settings::Action::FocusTextInput(id) => widget::text_input::focus(id),
            device_settings::Action::SwitchDevice => {
                Task::done(Message::BackToDeviceSelection.into())
            }
            device_settings::Action::OpenSettings => {
                self.toggle_settings();
                Task::none()
            }
            device_settings::Action::OpenAbout => {
                self.toggle_about();
                Task::none()
            }
            device_settings::Action::Disconnect => {
                self.active_device = None;
                self.sync_context_drawer();
                if matches!(self.screen, Screen::DeviceSettings) {
                    Task::done(Message::ActivateDeviceSelectionScreen.into())
                } else {
                    Task::none()
                }
            }
        }
    }

    fn toggle_about(&mut self) {
        if matches!(self.context_drawer_screen, Some(ContextDrawerScreen::About)) {
            self.context_drawer_screen = None;
        } else {
            self.context_drawer_screen = Some(ContextDrawerScreen::About);
        }
        self.sync_context_drawer();
    }

    fn toggle_settings(&mut self) {
        if matches!(
            self.context_drawer_screen,
            Some(ContextDrawerScreen::Settings)
        ) {
            self.context_drawer_screen = None;
        } else {
            self.context_drawer_screen = Some(ContextDrawerScreen::Settings);
        }
        self.sync_context_drawer();
    }
}

#[cfg(target_os = "windows")]
fn colorref(c: cosmic::iced::Color) -> u32 {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    r | (g << 8) | (b << 16)
}

fn key_binds() -> HashMap<KeyBind, KeyBindAction> {
    let mut key_binds = HashMap::new();

    key_binds.insert(
        KeyBind {
            modifiers: vec![widget::menu::key_bind::Modifier::Ctrl],
            key: keyboard::Key::Character(",".into()),
        },
        KeyBindAction::Settings,
    );
    key_binds.insert(
        KeyBind {
            modifiers: Vec::new(),
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
        },
        KeyBindAction::CloseDialog,
    );

    key_binds
}
