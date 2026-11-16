mod actions;

use super::settings::GeneralSettings;
use guinea::prelude::*;

use app_contracts::features::settings::{
    SetAccentNavigation, SetByteUnits, SetMonochromeNavigation, SetNetworkUnits, SetStartPage,
    SetTheme, SetUpdateInterval, SettingsMsg, SettingsState, ShowSidebarChart,
    ShowTemperatureValues, UpdateIntervalChanged,
};

#[derive(Debug)]
pub struct SettingsActor {
    push: Push<SettingsState>,
    settings: GeneralSettings,
}

impl SettingsActor {
    pub fn new(push: Push<SettingsState>, settings: GeneralSettings) -> Self {
        Self { push, settings }
    }

    fn publish(&self) {
        let state = self.settings.snapshot();
        self.push.send(SettingsMsg::Set {
            theme: state.theme,
            start_page: state.start_page,
            update_interval_ms: state.update_interval_ms,
            units: state.units,
            sidebar_charts: state.sidebar_charts,
            show_temperature_values: state.show_temperature_values,
            monochrome_navigation: state.monochrome_navigation,
            accent_navigation: state.accent_navigation,
        });
    }
}

actor! {
    SettingsActor {
        handlers {
            SetTheme,
            SetStartPage,
            SetUpdateInterval,
            SetByteUnits,
            SetNetworkUnits,
            ShowSidebarChart,
            ShowTemperatureValues,
            SetMonochromeNavigation,
            SetAccentNavigation,
        }
        publishes { UpdateIntervalChanged }
    }
}
