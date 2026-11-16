use std::time::Duration;

use app_contracts::features::settings::{
    AppTheme, ByteUnits, NetworkUnits, SetAccentNavigation, SetByteUnits, SetMonochromeNavigation,
    SetNetworkUnits, SetStartPage, SetTheme, SetUpdateInterval, SettingsState, ShowSidebarChart,
    ShowTemperatureValues, SidebarChart, StartPage, UpdateInterval,
};
use guicons::icon;
use guinea::prelude::Dispatch;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Callback, CheckBox, NumberBox, Orientation, Slider, StackPanel, Thickness,
    VerticalAlignment, View,
};

use super::marks::SettingsMark;
use crate::l10n::L10n;
use crate::theme::{Palette, setting, space};
use crate::widgets::link_card::{LinkCard, Trailing, link_card};
use crate::widgets::setting_card::{
    SettingCard, card_words, choice, expander_rows, setting_card, setting_expander, setting_switch,
};
use crate::widgets::settings_column::{settings_column, settings_section};
use crate::widgets::text::{subtitle, text};

struct Control;

#[expect(non_upper_case_globals)]
impl Control {
    const SliderWidth: f64 = 200.0;
    const ValueWidth: f64 = 88.0;
}

fn theme_label(l10n: &L10n, theme: AppTheme) -> String {
    match theme {
        AppTheme::System => l10n.settings_theme_system(),
        AppTheme::Light => l10n.settings_theme_light(),
        AppTheme::Dark => l10n.settings_theme_dark(),
    }
}

fn start_page_label(l10n: &L10n, page: StartPage) -> String {
    match page {
        StartPage::LastOpened => l10n.settings_start_page_last_opened(),
        StartPage::Processes => l10n.settings_start_page_processes(),
        StartPage::Services => l10n.settings_start_page_services(),
        StartPage::Wsl => l10n.settings_start_page_wsl(),
    }
}

fn theme_card(state: &SettingsState, dispatch: &Dispatch, l10n: &L10n, palette: Palette) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: Some(icon!(color).size(setting::Icon).build_element()),
            title: l10n.settings_theme(),
            description: l10n.settings_theme_description(),
            control: choice(
                SettingsMark::Theme,
                &AppTheme::ALL,
                state.theme,
                |theme| theme_label(l10n, theme),
                move |theme| dispatch.emit(SetTheme(theme)),
            ),
        },
        palette,
    )
}

fn start_page_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: Some(icon!(start_page).size(setting::Icon).build_element()),
            title: l10n.settings_start_page(),
            description: l10n.settings_start_page_description(),
            control: choice(
                SettingsMark::StartPage,
                &StartPage::ALL,
                state.start_page,
                |page| start_page_label(l10n, page),
                move |page| dispatch.emit(SetStartPage(page)),
            ),
        },
        palette,
    )
}

fn byte_units_label(l10n: &L10n, units: ByteUnits) -> String {
    match units {
        ByteUnits::Windows => l10n.settings_byte_units_windows(),
        ByteUnits::Iec => l10n.settings_byte_units_iec(),
    }
}

fn byte_units_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: Some(icon!(byte_units).size(setting::Icon).build_element()),
            title: l10n.settings_byte_units(),
            description: l10n.settings_byte_units_description(),
            control: choice(
                SettingsMark::ByteUnits,
                &ByteUnits::ALL,
                state.units.bytes,
                |units| byte_units_label(l10n, units),
                move |units| dispatch.emit(SetByteUnits(units)),
            ),
        },
        palette,
    )
}

fn network_units_label(l10n: &L10n, units: NetworkUnits) -> String {
    match units {
        NetworkUnits::Bits => l10n.settings_network_units_bits(),
        NetworkUnits::Bytes => l10n.settings_network_units_bytes(),
    }
}

fn network_units_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: Some(icon!(network_units).size(setting::Icon).build_element()),
            title: l10n.settings_network_units(),
            description: l10n.settings_network_units_description(),
            control: choice(
                SettingsMark::NetworkUnits,
                &NetworkUnits::ALL,
                state.units.network,
                |units| network_units_label(l10n, units),
                move |units| dispatch.emit(SetNetworkUnits(units)),
            ),
        },
        palette,
    )
}

fn sidebar_chart_label(l10n: &L10n, chart: SidebarChart) -> String {
    match chart {
        SidebarChart::Cpu => l10n.settings_sidebar_chart_cpu(),
        SidebarChart::Memory => l10n.settings_sidebar_chart_memory(),
        SidebarChart::Disk => l10n.settings_sidebar_chart_disk(),
        SidebarChart::Network => l10n.settings_sidebar_chart_network(),
        SidebarChart::Gpu => l10n.settings_sidebar_chart_gpu(),
    }
}

fn sidebar_charts_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let toggles: Vec<(String, View)> = SidebarChart::ALL
        .into_iter()
        .map(|chart| {
            let dispatch = dispatch.clone();
            let toggle = CheckBox::new()
                .mark(SettingsMark::sidebar_chart(chart))
                .is_checked(state.sidebar_charts.shows(chart))
                .on_is_checked_changed(move |shown: Option<bool>| {
                    dispatch.emit(ShowSidebarChart(chart, shown == Some(true)))
                })
                .content(text(sidebar_chart_label(l10n, chart)));
            (chart.id().to_string(), toggle.into())
        })
        .collect();

    let header = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .margin(Thickness::xy(0.0, setting::ExpanderHeaderInset))
        .children((
            Border::new()
                .margin(setting::icon_margin())
                .vertical_alignment(VerticalAlignment::Center)
                .content(icon!(sidebar_charts).size(setting::Icon).build_element()),
            card_words(
                l10n.settings_sidebar_charts(),
                Some(l10n.settings_sidebar_charts_description()),
                palette,
            ),
        ));

    setting_expander()
        .mark(SettingsMark::SidebarCharts)
        .header(header)
        .content(expander_rows(toggles))
        .into()
}

fn update_speed_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();
    let millis = |interval: Duration| interval.as_millis() as f64;
    let typed = dispatch.clone();
    let value = NumberBox::new()
        .mark(SettingsMark::UpdateSpeedValue)
        .width(Control::ValueWidth)
        .minimum(millis(UpdateInterval::Min))
        .maximum(millis(UpdateInterval::Max))
        .value(state.update_interval_ms as f64)
        .vertical_alignment(VerticalAlignment::Center)
        .on_value_changed(move |value: Option<f64>| {
            if let Some(value) = value {
                typed.emit(SetUpdateInterval(value.round() as u64));
            }
        });

    let unit =
        text(l10n.settings_update_speed_unit()).vertical_alignment(VerticalAlignment::Center);
    let slider = Slider::new()
        .mark(SettingsMark::UpdateSpeed)
        .width(Control::SliderWidth)
        .minimum(millis(UpdateInterval::Min))
        .maximum(millis(UpdateInterval::Max))
        .step_frequency(millis(UpdateInterval::Step))
        .value(state.update_interval_ms as f64)
        .vertical_alignment(VerticalAlignment::Center)
        .on_value_changed(move |value: f64| {
            dispatch.emit(SetUpdateInterval(value.round() as u64));
        });

    let control = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(space::Control)
        .children((
            slider.margin(Thickness::new(0.0, 0.0, space::Header, 0.0)),
            value,
            unit,
        ));

    setting_card(
        SettingCard {
            icon: Some(icon!(top_speed).size(setting::Icon).build_element()),
            title: l10n.settings_update_speed(),
            description: l10n.settings_update_speed_description(),
            control: control.into(),
        },
        palette,
    )
}

pub fn settings_view(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
    compact: Callback<()>,
) -> View {
    let appearance = settings_section(
        l10n.settings_section_appearance(),
        (
            theme_card(state, dispatch, l10n, palette),
            monochrome_navigation_card(state, dispatch, l10n, palette),
            accent_navigation_card(state, dispatch, l10n, palette),
        ),
    );

    let general = settings_section(
        l10n.settings_section_general(),
        (
            start_page_card(state, dispatch, l10n, palette),
            update_speed_card(state, dispatch, l10n, palette),
            byte_units_card(state, dispatch, l10n, palette),
            network_units_card(state, dispatch, l10n, palette),
            temperature_values_card(state, dispatch, l10n, palette),
            sidebar_charts_card(state, dispatch, l10n, palette),
            link_card(
                SettingsMark::Compact,
                LinkCard {
                    icon: Some(icon!(system).size(setting::Icon).build_element()),
                    title: l10n.settings_compact_title(),
                    description: Some(l10n.settings_compact_description()),
                    trailing: Trailing::Chevron,
                    accessory: None,
                },
                palette,
                move || compact.call(()),
            ),
        ),
    );

    settings_column((subtitle(l10n.settings_title()), appearance, general))
}

fn temperature_values_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_temperature_values(),
            description: l10n.settings_temperature_values_description(),
            control: setting_switch(
                SettingsMark::TemperatureValues,
                state.show_temperature_values,
                true,
                if state.show_temperature_values {
                    l10n.settings_temperature_values_on()
                } else {
                    l10n.settings_temperature_values_off()
                },
                palette,
                move |shown| dispatch.emit(ShowTemperatureValues(shown)),
            ),
        },
        palette,
    )
}

fn monochrome_navigation_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_monochrome_navigation(),
            description: l10n.settings_monochrome_navigation_description(),
            control: setting_switch(
                SettingsMark::MonochromeNavigation,
                state.monochrome_navigation,
                true,
                if state.monochrome_navigation {
                    l10n.settings_monochrome_navigation_on()
                } else {
                    l10n.settings_monochrome_navigation_off()
                },
                palette,
                move |enabled| dispatch.emit(SetMonochromeNavigation(enabled)),
            ),
        },
        palette,
    )
}

fn accent_navigation_card(
    state: &SettingsState,
    dispatch: &Dispatch,
    l10n: &L10n,
    palette: Palette,
) -> View {
    let dispatch = dispatch.clone();

    setting_card(
        SettingCard {
            icon: None,
            title: l10n.settings_accent_navigation(),
            description: l10n.settings_accent_navigation_description(),
            control: setting_switch(
                SettingsMark::AccentNavigation,
                state.accent_navigation,
                !state.monochrome_navigation,
                if state.accent_navigation {
                    l10n.settings_accent_navigation_on()
                } else {
                    l10n.settings_accent_navigation_off()
                },
                palette,
                move |enabled| dispatch.emit(SetAccentNavigation(enabled)),
            ),
        },
        palette,
    )
}
