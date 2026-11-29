use app_contracts::features::settings::{
    AppTheme, ByteUnits, NetworkUnits, SetAccentNavigation, SetByteUnits, SetMonochromeNavigation,
    SetNetworkUnits, SetStartPage, SetTheme, SetUpdateInterval, SettingsState, ShowSidebarChart,
    ShowTemperatureValues, SidebarChart, StartPage, UpdateInterval, UpdateIntervalChanged,
};
use domain::features::settings::{SettingsFeature, settings::GeneralSettings};
use guinea::app::Harness;
use guinea_plugin_store::amethystate::store::builder::Backend;
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};

#[guinea::test(iterations = 4)]
fn general_choices_update_the_state_and_are_kept_in_the_store(h: &mut Harness) {
    let StorePlugin(store, _) = h.plugin::<StorePlugin>(StoreConfig::in_memory()).unwrap();
    h.install::<SettingsFeature>(&()).unwrap();

    let initial = h.state::<SettingsState>();
    assert_eq!(initial.theme, AppTheme::System);
    assert_eq!(initial.start_page, StartPage::LastOpened);
    assert_eq!(initial.units.bytes, ByteUnits::Windows);
    assert_eq!(initial.units.network, NetworkUnits::Bits);
    assert_eq!(initial.update_interval_ms, 1500);
    assert!(!initial.show_temperature_values);
    assert!(!initial.monochrome_navigation);
    assert!(!initial.accent_navigation);
    assert!(
        SidebarChart::ALL
            .into_iter()
            .all(|chart| initial.sidebar_charts.shows(chart))
    );

    let dispatch = h.dispatch::<SettingsState>();
    dispatch.emit(SetTheme(AppTheme::Dark));
    dispatch.emit(SetStartPage(StartPage::Wsl));
    dispatch.emit(SetByteUnits(ByteUnits::Iec));
    dispatch.emit(SetNetworkUnits(NetworkUnits::Bytes));
    dispatch.emit(SetUpdateInterval(300));
    dispatch.emit(ShowTemperatureValues(true));
    dispatch.emit(SetAccentNavigation(true));
    dispatch.emit(SetMonochromeNavigation(true));
    dispatch.emit(ShowSidebarChart(SidebarChart::Network, false));
    h.settled();

    let state = h.state::<SettingsState>();
    assert_eq!(state.theme, AppTheme::Dark);
    assert_eq!(state.start_page, StartPage::Wsl);
    assert_eq!(state.units.bytes, ByteUnits::Iec);
    assert_eq!(state.units.network, NetworkUnits::Bytes);
    assert_eq!(state.update_interval_ms, 300);
    assert!(state.show_temperature_values);
    assert!(state.monochrome_navigation);
    assert!(state.accent_navigation);
    assert!(!state.sidebar_charts.shows(SidebarChart::Network));
    assert!(state.sidebar_charts.shows(SidebarChart::Disk));

    let stored = store.try_settings::<GeneralSettings>().unwrap();
    assert_eq!(stored.theme_choice(), AppTheme::Dark);
    assert_eq!(stored.start_page_choice(), StartPage::Wsl);
    assert_eq!(stored.byte_units_choice(), ByteUnits::Iec);
    assert_eq!(stored.network_units_choice(), NetworkUnits::Bytes);
    assert_eq!(stored.update_interval_ms().get(), 300);
    assert!(stored.show_temperature_values().get());
    assert!(stored.monochrome_navigation().get());
    assert!(stored.accent_navigation().get());
    assert_eq!(stored.hidden_sidebar_charts().get(), "network");
}

#[guinea::test(iterations = 4)]
fn an_interval_edited_out_of_range_in_the_file_is_read_inside_it(h: &mut Harness) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("settings.json"),
        r#"{"general":{"update_interval_ms":0}}"#,
    )
    .unwrap();

    let store = h
        .app(|app| {
            let config = StoreConfig::at(dir.path().join("settings")).backend(Backend::Json);
            let StorePlugin(store, _) = app.plugin::<StorePlugin>(config)?;
            Ok(store)
        })
        .unwrap();

    let settings = store.try_settings::<GeneralSettings>().unwrap();
    assert_eq!(settings.update_interval(), UpdateInterval::Min);
}

#[guinea::test(iterations = 4)]
fn a_clamped_update_interval_is_announced_once(h: &mut Harness) {
    let StorePlugin(store, _) = h.plugin::<StorePlugin>(StoreConfig::in_memory()).unwrap();
    h.install::<SettingsFeature>(&()).unwrap();

    let first = h.act::<SettingsState>(SetUpdateInterval(9_000));
    first.settle();
    assert!(
        first.chain().published::<UpdateIntervalChanged>(),
        "{:#?}",
        first.chain()
    );
    assert_eq!(h.state::<SettingsState>().update_interval_ms, 5_000);

    let again = h.act::<SettingsState>(SetUpdateInterval(5_000));
    again.settle();
    assert!(
        !again.chain().published::<UpdateIntervalChanged>(),
        "the same interval is not news"
    );

    let over_again = h.act::<SettingsState>(SetUpdateInterval(9_000));
    over_again.settle();
    assert!(
        !over_again.chain().published::<UpdateIntervalChanged>(),
        "out of range lands on the same bound"
    );
    let settings = store.try_settings::<GeneralSettings>().unwrap();
    assert_eq!(settings.update_interval_ms().get(), 5_000);
}
