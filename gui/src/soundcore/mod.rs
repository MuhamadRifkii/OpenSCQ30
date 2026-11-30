pub mod artwork;
pub mod battery;
pub mod controls;
pub mod custom_eq;
pub mod dashboard;
pub mod dual_connections;
pub mod helpers;
pub mod more_settings;
pub mod safe_volume;
pub mod sidebar;
pub mod sound_effects;

use std::{borrow::Cow, collections::HashMap};

use cosmic::{
    Element,
    iced::{Length, Size},
    widget,
};
use openscq30_lib::{
    DeviceModel,
    settings::{self, SettingId, Value},
};

use crate::{
    device_settings::{
        Message as DeviceMessage, SettingUiState, quick_presets::QuickPresetsModel,
    },
    fl,
    soundcore::helpers::{
        get_equalizer, get_modifiable_select, get_multi_select_with_remove, get_preset_eq,
        parse_db_value,
    },
    theme::desktop_page,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoundcoreRoute {
    #[default]
    Dashboard,
    SoundEffects,
    CustomEqualizer,
    Controls,
    MoreSettings,
    DualConnections,
    SafeVolume,
    QuickPresets,
    ClassicView,
}

#[derive(Clone, Debug)]
pub enum SoundcoreMessage {
    Navigate(SoundcoreRoute),
    SelectTabIndex(usize),
    Back,
    TogglePresetMore,
    ActivateCustomEq,
    ResetCustomEqFlat,
    ToggleEqImportExport,
    SelectCustomEqProfile(usize),
    OpenGesturePicker(SettingId),
    CloseGesturePicker,
    AskResetControls,
    ConfirmResetControls,
    CancelDialog,
    ToggleManageDualHistory,
    AskRemoveDualDevice(String, String),
    ConfirmRemoveDualDevice,
    RequestConnectNewDevice,
    ConfirmConnectNewDevice,
    ToggleSafeVolumeInfo,
    WaveTick,
}

#[derive(Clone, Debug)]
pub enum SoundcoreDialog {
    ResetControlsConfirm,
    RemoveDualDevice { mac: String, name: String },
    ConnectNewDeviceConfirm,
}

#[derive(Default)]
pub struct SoundcoreUiState {
    pub route: SoundcoreRoute,
    pub preset_expanded: bool,
    pub eq_import_export_open: bool,
    pub last_custom_profile: Option<Cow<'static, str>>,
    pub picking_gesture: Option<SettingId>,
    pub manage_dual_history: bool,
    pub pairing_notice: bool,
    pub dialog: Option<SoundcoreDialog>,
    pub safe_volume_info: bool,
    pub displayed_db: f32,
    pub wave_phase: f32,
}

pub struct UpdateOutcome {
    pub settings_to_apply: Vec<(SettingId, Value)>,
}

impl SoundcoreUiState {
    pub fn is_classic_view(&self) -> bool {
        self.route == SoundcoreRoute::ClassicView
    }

    pub fn is_safe_volume_active(&self) -> bool {
        self.route == SoundcoreRoute::SafeVolume
    }

    pub fn can_navigate_back(&self) -> bool {
        self.picking_gesture.is_some() || self.route == SoundcoreRoute::ClassicView
    }

    pub fn navigate_back(&mut self) -> Vec<(SettingId, Value)> {
        if self.picking_gesture.take().is_some() {
            return Vec::new();
        }
        let prev = self.route;
        self.route = match prev {
            SoundcoreRoute::Dashboard => SoundcoreRoute::Dashboard,
            SoundcoreRoute::ClassicView => SoundcoreRoute::MoreSettings,
            SoundcoreRoute::SoundEffects
            | SoundcoreRoute::CustomEqualizer
            | SoundcoreRoute::Controls
            | SoundcoreRoute::MoreSettings
            | SoundcoreRoute::DualConnections
            | SoundcoreRoute::SafeVolume
            | SoundcoreRoute::QuickPresets => SoundcoreRoute::Dashboard,
        };
        if prev == SoundcoreRoute::SafeVolume && self.route != SoundcoreRoute::SafeVolume {
            return vec![(
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(false),
            )];
        }
        if prev == SoundcoreRoute::DualConnections {
            self.manage_dual_history = false;
            self.pairing_notice = false;
        }
        Vec::new()
    }

    pub fn on_disconnect_cleanup(&mut self) -> Vec<(SettingId, Value)> {
        if self.route == SoundcoreRoute::SafeVolume {
            self.route = SoundcoreRoute::Dashboard;
            return vec![(
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(false),
            )];
        }
        Vec::new()
    }

    fn transition_route(
        &mut self,
        next_raw: SoundcoreRoute,
        settings: &HashMap<SettingId, SettingUiState>,
        settings_to_apply: &mut Vec<(SettingId, Value)>,
    ) {
        let next = if next_raw == SoundcoreRoute::CustomEqualizer {
            SoundcoreRoute::SoundEffects
        } else {
            next_raw
        };
        let prev = self.route;
        self.route = next;
        if next != SoundcoreRoute::Controls {
            self.picking_gesture = None;
        }
        if prev == SoundcoreRoute::DualConnections && next != SoundcoreRoute::DualConnections {
            self.manage_dual_history = false;
            self.pairing_notice = false;
        }
        if next == SoundcoreRoute::SafeVolume && prev != SoundcoreRoute::SafeVolume {
            self.displayed_db = helpers::get_info(settings, SettingId::LimitHighVolumeCurrentDb)
                .and_then(parse_db_value)
                .unwrap_or(0) as f32;
            settings_to_apply.push((
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(true),
            ));
        } else if prev == SoundcoreRoute::SafeVolume && next != SoundcoreRoute::SafeVolume {
            settings_to_apply.push((
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(false),
            ));
        }
    }

    pub fn update(
        &mut self,
        message: SoundcoreMessage,
        settings: &HashMap<SettingId, SettingUiState>,
    ) -> UpdateOutcome {
        let mut settings_to_apply = Vec::new();

        if let Some((_, Some(active_custom))) =
            get_modifiable_select(settings, SettingId::CustomEqualizerProfile)
        {
            self.last_custom_profile = Some(active_custom.clone());
        }

        match message {
            SoundcoreMessage::Navigate(next) => {
                self.transition_route(next, settings, &mut settings_to_apply);
            }
            SoundcoreMessage::SelectTabIndex(idx) => {
                let items = sidebar::available_nav_items(settings, true);
                if let Some(item) = items.get(idx) {
                    self.transition_route(item.route, settings, &mut settings_to_apply);
                }
            }
            SoundcoreMessage::Back => {
                settings_to_apply.extend(self.navigate_back());
            }
            SoundcoreMessage::TogglePresetMore => {
                self.preset_expanded = !self.preset_expanded;
            }
            SoundcoreMessage::ToggleEqImportExport => {
                self.eq_import_export_open = !self.eq_import_export_open;
            }
            SoundcoreMessage::ActivateCustomEq => {
                if let Some((select, _)) =
                    get_modifiable_select(settings, SettingId::CustomEqualizerProfile)
                {
                    if let Some(target) = self
                        .last_custom_profile
                        .as_ref()
                        .filter(|name| select.options.contains(name))
                        .or_else(|| select.options.first())
                    {
                        settings_to_apply.push((
                            SettingId::CustomEqualizerProfile,
                            Value::OptionalString(Some(target.clone())),
                        ));
                    } else if get_preset_eq(settings, SettingId::PresetEqualizerProfile).is_some()
                    {
                        settings_to_apply.push((
                            SettingId::PresetEqualizerProfile,
                            Value::OptionalString(None),
                        ));
                    }
                } else if get_preset_eq(settings, SettingId::PresetEqualizerProfile).is_some() {
                    settings_to_apply.push((
                        SettingId::PresetEqualizerProfile,
                        Value::OptionalString(None),
                    ));
                }
            }
            SoundcoreMessage::ResetCustomEqFlat => {
                if let Some((eq_spec, read_only, _)) =
                    get_equalizer(settings, SettingId::VolumeAdjustments)
                    && !read_only
                {
                    settings_to_apply.push((
                        SettingId::VolumeAdjustments,
                        Value::I16Vec(vec![0; eq_spec.band_hz.len()]),
                    ));
                }
            }
            SoundcoreMessage::SelectCustomEqProfile(idx) => {
                if let Some((select, _)) =
                    get_modifiable_select(settings, SettingId::CustomEqualizerProfile)
                    && let Some(opt) = select.options.get(idx)
                {
                    self.last_custom_profile = Some(opt.clone());
                    settings_to_apply.push((
                        SettingId::CustomEqualizerProfile,
                        Value::OptionalString(Some(opt.clone())),
                    ));
                }
            }
            SoundcoreMessage::OpenGesturePicker(id) => {
                self.picking_gesture = Some(id);
            }
            SoundcoreMessage::CloseGesturePicker => {
                self.picking_gesture = None;
            }
            SoundcoreMessage::AskResetControls => {
                self.dialog = Some(SoundcoreDialog::ResetControlsConfirm);
            }
            SoundcoreMessage::ConfirmResetControls => {
                self.dialog = None;
                settings_to_apply.push((SettingId::ResetButtonsToDefault, Value::Bool(false)));
            }
            SoundcoreMessage::CancelDialog => {
                self.dialog = None;
            }
            SoundcoreMessage::ToggleManageDualHistory => {
                self.manage_dual_history = !self.manage_dual_history;
            }
            SoundcoreMessage::AskRemoveDualDevice(mac, name) => {
                self.dialog = Some(SoundcoreDialog::RemoveDualDevice { mac, name });
            }
            SoundcoreMessage::ConfirmRemoveDualDevice => {
                if let Some(SoundcoreDialog::RemoveDualDevice { mac, .. }) = self.dialog.take() {
                    settings_to_apply.push((
                        SettingId::DualConnectionsDevices,
                        Value::MultiSelectWithRemoveCommand(
                            settings::MultiSelectWithRemoveCommand::Remove(mac.into()),
                        ),
                    ));
                }
            }
            SoundcoreMessage::RequestConnectNewDevice => {
                let connected_count =
                    get_multi_select_with_remove(settings, SettingId::DualConnectionsDevices)
                        .map_or(0, |(_, values)| values.len());
                if connected_count >= 2 {
                    self.dialog = Some(SoundcoreDialog::ConnectNewDeviceConfirm);
                } else {
                    self.pairing_notice = true;
                    settings_to_apply.push((
                        SettingId::DualConnectionsConnectNewDevice,
                        Value::Bool(false),
                    ));
                }
            }
            SoundcoreMessage::ConfirmConnectNewDevice => {
                self.dialog = None;
                self.pairing_notice = true;
                settings_to_apply.push((
                    SettingId::DualConnectionsConnectNewDevice,
                    Value::Bool(false),
                ));
            }
            SoundcoreMessage::ToggleSafeVolumeInfo => {
                self.safe_volume_info = !self.safe_volume_info;
            }
            SoundcoreMessage::WaveTick => {
                self.wave_phase = (self.wave_phase + 0.11) % std::f32::consts::TAU;
                if let Some(raw_db) =
                    helpers::get_info(settings, SettingId::LimitHighVolumeCurrentDb)
                        .and_then(parse_db_value)
                {
                    let target = raw_db as f32;
                    if (self.displayed_db - target).abs() < 0.05 {
                        self.displayed_db = target;
                    } else {
                        self.displayed_db += (target - self.displayed_db) * 0.28;
                    }
                }
            }
        }

        UpdateOutcome { settings_to_apply }
    }

    pub fn dialog(&self) -> Option<Element<'_, DeviceMessage>> {
        let dlg = self.dialog.as_ref()?;
        Some(match dlg {
            SoundcoreDialog::ResetControlsConfirm => widget::dialog()
                .title(fl!("reset"))
                .body(fl!("reset-controls-confirm"))
                .primary_action(
                    widget::button::destructive(fl!("reset")).on_press(
                        DeviceMessage::Soundcore(SoundcoreMessage::ConfirmResetControls),
                    ),
                )
                .secondary_action(
                    widget::button::text(fl!("cancel")).on_press(DeviceMessage::Soundcore(
                        SoundcoreMessage::CancelDialog,
                    )),
                )
                .into(),
            SoundcoreDialog::RemoveDualDevice { name, .. } => widget::dialog()
                .title(fl!("remove-item", name = name.as_str()))
                .body(fl!("remove-item-confirm", name = name.as_str()))
                .primary_action(
                    widget::button::destructive(fl!("remove")).on_press(
                        DeviceMessage::Soundcore(SoundcoreMessage::ConfirmRemoveDualDevice),
                    ),
                )
                .secondary_action(
                    widget::button::text(fl!("cancel")).on_press(DeviceMessage::Soundcore(
                        SoundcoreMessage::CancelDialog,
                    )),
                )
                .into(),
            SoundcoreDialog::ConnectNewDeviceConfirm => widget::dialog()
                .title(fl!("connect-new-device"))
                .body(fl!("connect-new-device-disconnect-confirm"))
                .primary_action(
                    widget::button::suggested(fl!("confirm")).on_press(
                        DeviceMessage::Soundcore(SoundcoreMessage::ConfirmConnectNewDevice),
                    ),
                )
                .secondary_action(
                    widget::button::text(fl!("cancel")).on_press(DeviceMessage::Soundcore(
                        SoundcoreMessage::CancelDialog,
                    )),
                )
                .into(),
        })
    }

    pub fn view<'a>(
        &'a self,
        device_model: DeviceModel,
        device_name: &'a str,
        settings: &'a HashMap<SettingId, SettingUiState>,
        quick_presets_model: &'a QuickPresetsModel,
        has_quick_presets: bool,
        inline_app_controls: bool,
    ) -> Element<'a, DeviceMessage> {
        widget::responsive(move |size: Size| {
            let content = self.render_active_route(
                device_model,
                device_name,
                settings,
                quick_presets_model,
                has_quick_presets,
                size.width,
            );

            if size.width >= 780.0 {
                widget::row![
                    sidebar::desktop_sidebar(
                        device_model,
                        device_name,
                        settings,
                        self.route,
                        has_quick_presets,
                        inline_app_controls,
                    ),
                    widget::container(content)
                        .width(Length::Fill)
                        .height(Length::Fill),
                ]
                .spacing(12)
                .padding([8, 12])
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            } else {
                widget::column![
                    sidebar::compact_top_nav(
                        settings,
                        self.route,
                        has_quick_presets,
                        inline_app_controls,
                    ),
                    widget::container(content)
                        .width(Length::Fill)
                        .height(Length::Fill),
                ]
                .spacing(8)
                .padding([8, 12])
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
        })
        .into()
    }

    fn render_active_route<'a>(
        &'a self,
        device_model: DeviceModel,
        device_name: &'a str,
        settings: &'a HashMap<SettingId, SettingUiState>,
        quick_presets_model: &'a QuickPresetsModel,
        has_quick_presets: bool,
        viewport_width: f32,
    ) -> Element<'a, DeviceMessage> {
        let content_width = if viewport_width >= 780.0 {
            viewport_width - 284.0
        } else {
            viewport_width - 24.0
        };

        match self.route {
            SoundcoreRoute::Dashboard => dashboard::view(
                device_model,
                device_name,
                settings,
                quick_presets_model.presets(),
                has_quick_presets,
                content_width,
            ),
            SoundcoreRoute::SoundEffects | SoundcoreRoute::CustomEqualizer => {
                sound_effects::view(
                    settings,
                    self.preset_expanded,
                    self.eq_import_export_open,
                    content_width,
                )
            }
            SoundcoreRoute::Controls => {
                controls::view(settings, self.picking_gesture, content_width)
            }
            SoundcoreRoute::MoreSettings => {
                more_settings::view(settings, has_quick_presets, content_width)
            }
            SoundcoreRoute::DualConnections => dual_connections::view(
                settings,
                self.manage_dual_history,
                self.pairing_notice,
                content_width,
            ),
            SoundcoreRoute::SafeVolume => safe_volume::view(
                settings,
                self.displayed_db,
                self.wave_phase,
                self.safe_volume_info,
                content_width,
            ),
            SoundcoreRoute::QuickPresets => desktop_page(
                widget::column![
                    widget::text::title2(fl!("quick-presets")).font(cosmic::font::bold()),
                    quick_presets_model.view().map(Into::into),
                ]
                .spacing(14)
                .padding([4, 0]),
            ),
            SoundcoreRoute::ClassicView => dashboard::view(
                device_model,
                device_name,
                settings,
                quick_presets_model.presets(),
                has_quick_presets,
                content_width,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_settings::SettingVariantUiState;
    use openscq30_lib::settings::Equalizer;

    fn eq_setting(read_only: bool, bands: usize, values: Vec<i16>) -> SettingUiState {
        SettingUiState {
            setting_id: SettingId::VolumeAdjustments,
            translated_name: "EQ".to_string(),
            variant_state: SettingVariantUiState::Equalizer {
                setting: Equalizer {
                    band_hz: (0..bands).map(|i| 100 * (1 << i) as u16).collect(),
                    fraction_digits: 1,
                    min: -60,
                    max: 60,
                },
                read_only,
                value: values,
            },
        }
    }

    #[test]
    fn tab_navigation_and_back_cleanup() {
        let mut settings = HashMap::new();
        settings.insert(SettingId::VolumeAdjustments, eq_setting(false, 8, vec![10; 8]));
        settings.insert(
            SettingId::LimitHighVolume,
            SettingUiState {
                setting_id: SettingId::LimitHighVolume,
                translated_name: "Safe Volume".to_string(),
                variant_state: SettingVariantUiState::Toggle { value: true },
            },
        );

        let mut ui = SoundcoreUiState::default();
        assert_eq!(ui.route, SoundcoreRoute::Dashboard);
        assert!(!ui.can_navigate_back());

        // Jump to Sound & EQ (index 1)
        ui.update(SoundcoreMessage::SelectTabIndex(1), &settings);
        assert_eq!(ui.route, SoundcoreRoute::SoundEffects);

        // Navigate to SafeVolume enables monitoring
        let out = ui.update(
            SoundcoreMessage::Navigate(SoundcoreRoute::SafeVolume),
            &settings,
        );
        assert_eq!(ui.route, SoundcoreRoute::SafeVolume);
        assert_eq!(
            out.settings_to_apply,
            vec![(
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(true)
            )]
        );

        // Back from SafeVolume turns monitoring off
        let out = ui.update(SoundcoreMessage::Back, &settings);
        assert_eq!(ui.route, SoundcoreRoute::Dashboard);
        assert_eq!(
            out.settings_to_apply,
            vec![(
                SettingId::LimitHighVolumeDecibelMonitoring,
                Value::Bool(false)
            )]
        );
    }

    #[test]
    fn reset_custom_eq_flat_produces_zeroes() {
        let mut settings = HashMap::new();
        settings.insert(
            SettingId::VolumeAdjustments,
            eq_setting(false, 8, vec![20, -10, 5, 0, 15, -20, 30, 10]),
        );

        let mut ui = SoundcoreUiState::default();
        let out = ui.update(SoundcoreMessage::ResetCustomEqFlat, &settings);
        assert_eq!(
            out.settings_to_apply,
            vec![(SettingId::VolumeAdjustments, Value::I16Vec(vec![0; 8]))]
        );
    }
}
