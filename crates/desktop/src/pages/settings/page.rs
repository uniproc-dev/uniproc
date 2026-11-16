use crate::routes::SettingsRoute;
use app_contracts::features::settings::SettingsState;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::settings::settings_view;
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct Settings;

#[page]
impl Page for Settings {
    type Message = ();

    fn update(&mut self, _message: (), _cx: &mut UpdateCx<'_, Self>) {}

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let (state, dispatch) = cx.read::<SettingsState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let nav = cx.navigate::<SettingsRoute>();
        let compact = Callback::new(move |()| {
            let _ = nav.to(SettingsRoute::Compact);
        });

        settings_view(&state, &dispatch, &l10n, palette, compact)
    }
}

#[cfg(test)]
mod tests {
    use crate::routes::Route;
    use app_contracts::features::settings::{
        AppTheme, ByteUnits, NetworkUnits, SetByteUnits, SetNetworkUnits, SetStartPage, SetTheme, SetUpdateInterval, SidebarChart, StartPage,
        UpdateInterval, UpdateIntervalChanged,
    };
    use domain::features::settings::settings::GeneralSettings;
    use domain::features::settings::SettingsFeature;
    use guinea::app::Harness;
    use guinea::winui::harness::{Mounted, PropertyId, PropertyValue};
    use guinea_plugin_store::amethystate::store::builder::Backend;
    use guinea_plugin_store::StoreAccess;
    use ui::pages::settings::SettingsMark;

    use super::*;

    fn stored(store: &amethystate::Store) -> GeneralSettings {
        store.try_settings::<GeneralSettings>().expect("open test settings")
    }

    fn start(h: &mut Harness) -> amethystate::Store {
        crate::test_support::install(h)
    }

    fn mount(h: &Harness) -> Mounted<'_, Settings> {
        h.install::<SettingsFeature>(&()).unwrap();
        let mut page = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Overview)).unwrap();
        page.settle();
        page
    }

    fn value(page: &Mounted<'_, Settings>, mark: SettingsMark, property: PropertyId) -> PropertyValue {
        let node = page.find(mark).unwrap_or_else(|| panic!("{mark:?}: {:#?}", page.tree()));
        page.property(node, property).cloned().unwrap_or_else(|| panic!("{mark:?} has no {property:?}"))
    }

    fn shown_interval(page: &Mounted<'_, Settings>) -> PropertyValue {
        value(page, SettingsMark::UpdateSpeedValue, PropertyId::Value)
    }

    #[guinea::test(iterations = 4)]
    fn the_page_shows_the_defaults(h: &mut Harness) {
        start(h);
        let h = &*h;
        let page = mount(h);

        assert_eq!(value(&page, SettingsMark::Theme, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(0)));
        assert_eq!(value(&page, SettingsMark::StartPage, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(0)));
        assert_eq!(value(&page, SettingsMark::UpdateSpeed, PropertyId::Value), PropertyValue::F64(1500.0));
        assert_eq!(value(&page, SettingsMark::UpdateSpeed, PropertyId::Minimum), PropertyValue::F64(100.0));
        assert_eq!(value(&page, SettingsMark::UpdateSpeed, PropertyId::Maximum), PropertyValue::F64(5000.0));
        assert_eq!(shown_interval(&page), PropertyValue::OptionalF64(Some(1500.0)));
        assert_eq!(value(&page, SettingsMark::ByteUnits, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(0)));
        assert_eq!(value(&page, SettingsMark::NetworkUnits, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(0)));
        assert!(page.find_text("Use system setting").is_none(), "a closed choice shows no list");
    }

    #[guinea::test(iterations = 4)]
    fn choices_are_shown_and_kept(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        let dispatch = h.dispatch::<SettingsState>();
        dispatch.emit(SetTheme(AppTheme::Dark));
        dispatch.emit(SetStartPage(StartPage::Wsl));
        dispatch.emit(SetUpdateInterval(300));
        dispatch.emit(SetByteUnits(ByteUnits::Iec));
        dispatch.emit(SetNetworkUnits(NetworkUnits::Bytes));
        page.settle();

        assert_eq!(value(&page, SettingsMark::Theme, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(2)));
        assert_eq!(value(&page, SettingsMark::StartPage, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(3)));
        assert_eq!(value(&page, SettingsMark::UpdateSpeed, PropertyId::Value), PropertyValue::F64(300.0));
        assert_eq!(shown_interval(&page), PropertyValue::OptionalF64(Some(300.0)));
        assert_eq!(value(&page, SettingsMark::ByteUnits, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(1)));
        assert_eq!(value(&page, SettingsMark::NetworkUnits, PropertyId::SelectedIndex), PropertyValue::SelectionIndex(Some(1)));

        let stored = stored(&store);
        assert_eq!(stored.byte_units_choice(), ByteUnits::Iec);
        assert_eq!(stored.network_units_choice(), NetworkUnits::Bytes);
        assert_eq!(stored.theme_choice(), AppTheme::Dark);
        assert_eq!(stored.start_page_choice(), StartPage::Wsl);
        assert_eq!(stored.update_interval_ms().get(), 300);
    }

    #[guinea::test(iterations = 4)]
    fn temperature_values_are_hidden_until_enabled_and_the_choice_is_stored(h: &mut Harness) {
        let store = start(h);
        let mut page = mount(h);
        assert_eq!(value(&page, SettingsMark::TemperatureValues, PropertyId::IsOn), PropertyValue::Bool(false));
        page.click(SettingsMark::TemperatureValues).settle();
        assert!(h.state::<SettingsState>().show_temperature_values);
        assert!(stored(&store).show_temperature_values().get());
        drop(page);
        let mut page: Mounted<'_, Settings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Overview)).unwrap();
        page.settle();
        assert_eq!(value(&page, SettingsMark::TemperatureValues, PropertyId::IsOn), PropertyValue::Bool(true));
    }

    #[guinea::test(iterations = 4)]
    fn monochrome_navigation_choice_is_stored(h: &mut Harness) {
        let store = start(h);
        let mut page = mount(h);
        assert_eq!(value(&page, SettingsMark::MonochromeNavigation, PropertyId::IsOn), PropertyValue::Bool(false));
        page.click(SettingsMark::MonochromeNavigation).settle();
        assert!(h.state::<SettingsState>().monochrome_navigation);
        assert!(stored(&store).monochrome_navigation().get());
        drop(page);
        let mut page: Mounted<'_, Settings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Overview)).unwrap();
        page.settle();
        assert_eq!(value(&page, SettingsMark::MonochromeNavigation, PropertyId::IsOn), PropertyValue::Bool(true));
    }

    #[guinea::test(iterations = 4)]
    fn accent_navigation_choice_is_stored_independently_of_monochrome(h: &mut Harness) {
        let store = start(h);
        let mut page = mount(h);
        assert_eq!(value(&page, SettingsMark::AccentNavigation, PropertyId::IsOn), PropertyValue::Bool(false));
        page.click(SettingsMark::AccentNavigation).settle();
        assert!(h.state::<SettingsState>().accent_navigation);
        assert!(stored(&store).accent_navigation().get());
        page.click(SettingsMark::MonochromeNavigation).settle();
        assert!(h.state::<SettingsState>().monochrome_navigation);
        assert!(h.state::<SettingsState>().accent_navigation);
        drop(page);
        let mut page: Mounted<'_, Settings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Overview)).unwrap();
        page.settle();
        assert_eq!(value(&page, SettingsMark::AccentNavigation, PropertyId::IsOn), PropertyValue::Bool(true));
        assert_eq!(value(&page, SettingsMark::AccentNavigation, PropertyId::IsEnabled), PropertyValue::Bool(false));
    }

    fn ticked(page: &Mounted<'_, Settings>, chart: SidebarChart) -> PropertyValue {
        value(page, SettingsMark::sidebar_chart(chart), PropertyId::IsChecked)
    }

    #[guinea::test(iterations = 4)]
    fn a_chart_unticked_here_leaves_the_pane_and_is_kept(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        for chart in SidebarChart::ALL {
            assert_eq!(ticked(&page, chart), PropertyValue::OptionalBool(Some(true)), "{chart:?}");
        }

        page.click(SettingsMark::sidebar_chart(SidebarChart::Network)).settle();
        page.settle();

        assert_eq!(ticked(&page, SidebarChart::Network), PropertyValue::OptionalBool(Some(false)));
        assert_eq!(ticked(&page, SidebarChart::Disk), PropertyValue::OptionalBool(Some(true)));
        assert!(!h.state::<SettingsState>().sidebar_charts.shows(SidebarChart::Network));
        assert_eq!(stored(&store).hidden_sidebar_charts().get(), "network");
    }

    #[guinea::test(iterations = 4)]
    fn an_interval_edited_out_of_range_in_the_file_is_read_inside_it(h: &mut Harness) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"general":{"update_interval_ms":0}}"#).unwrap();
        let store = h.app(|app| {
            let guinea_plugin_store::StorePlugin(store, _) = app.plugin::<guinea_plugin_store::StorePlugin>(
                guinea_plugin_store::StoreConfig::at(dir.path().join("settings")).backend(Backend::Json)
            )?;
            Ok(store)
        }).unwrap();

        assert_eq!(stored(&store).update_interval(), UpdateInterval::Min);
    }

    #[guinea::test(iterations = 4)]
    fn a_new_interval_is_announced_once_and_inside_the_range(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        let first = h.act::<SettingsState>(SetUpdateInterval(9_000));
        first.settle();
        assert!(first.chain().published::<UpdateIntervalChanged>(), "{:#?}", first.chain());
        page.settle();
        assert_eq!(h.state::<SettingsState>().update_interval_ms, 5_000);
        assert_eq!(shown_interval(&page), PropertyValue::OptionalF64(Some(5000.0)));

        let again = h.act::<SettingsState>(SetUpdateInterval(5_000));
        again.settle();
        assert!(!again.chain().published::<UpdateIntervalChanged>(), "the same interval is not news");

        let over_again = h.act::<SettingsState>(SetUpdateInterval(9_000));
        over_again.settle();
        assert!(!over_again.chain().published::<UpdateIntervalChanged>(), "out of range lands on the same bound");
        assert_eq!(stored(&store).update_interval_ms().get(), 5_000);
    }
}
