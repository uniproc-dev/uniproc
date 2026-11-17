use crate::layouts::CompactProcessesArea;
use crate::menu::apply_menu_acrylic;
#[cfg(not(feature = "panel-preview"))]
use crate::window_press;
#[cfg(feature = "panel-preview")]
use crate::{
    compact_window,
    layouts::MainWindow,
    meta::WINDOW_TITLE,
    routes::{OpenCompactSettings, ProcessesRoute, Route, SettingsRoute},
    window_press::WindowInput,
};
#[cfg(feature = "panel-preview")]
use app_contracts::features::compact::{CompactBehavior, CompactState};
use app_contracts::features::settings::{AppTheme, SettingsState};
#[cfg(not(feature = "panel-preview"))]
use app_contracts::features::window::{Deactivated, PressedAway};
use domain::features::settings::SettingsFeature;
use domain::features::window_presentation::{WindowPresentationFeature, WindowPresentationSource};
use guinea::feature::Install;
#[cfg(feature = "panel-preview")]
use guinea::winui::Window;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use ui::l10n::use_tr;
use ui::pages::processes::content_only_context;
use ui::processes_panel;
use ui::theme::{Palette, scheme_context};
use ui::widgets::popup_menu::{MenuMaterialBridge, menu_material_context};
#[cfg(feature = "panel-preview")]
use windows_reactor::{Border, Callback, HorizontalAlignment, VerticalAlignment};
use windows_reactor::{ColorScheme, View, WindowTheme, WindowVisuals, provide};
#[cfg(not(feature = "panel-preview"))]
use windows_reactor::{WindowBackdrop, WindowConstraints};

use super::main_window::icon_theme;

#[derive(Default)]
pub struct ProcessesPreview {
    scheme: ColorScheme,
    #[cfg(feature = "panel-preview")]
    input: WindowInput,
}

#[layout]
impl Layout for ProcessesPreview {
    type Message = ColorScheme;

    fn install(cx: &Install) -> anyhow::Result<Self> {
        cx.install::<SettingsFeature>(&())?;
        cx.install::<WindowPresentationFeature>(&WindowPresentationSource::Native)?;

        let window = Self::default();

        #[cfg(feature = "panel-preview")]
        window.input.install(cx)?;

        guicons::set_theme(icon_theme(window.scheme));

        Ok(window)
    }

    fn update(&mut self, scheme: ColorScheme, _: &mut UpdateCx<'_, Self>) {
        self.scheme = scheme;
        guicons::set_theme(icon_theme(scheme));
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        #[cfg(feature = "panel-preview")]
        self.input.connect(cx.bus());

        #[cfg(not(feature = "panel-preview"))]
        {
            let bus = cx.bus();
            cx.use_effect_guard("uniproc::window_press", (), move || {
                window_press::install(move || bus.publish(PressedAway))
            });

            let bus = cx.bus();
            cx.use_effect_guard("uniproc::window_deactivation", (), move || {
                window_press::install_deactivation(move || bus.publish(Deactivated))
            });
        }

        let on_scheme = cx.on(|scheme| scheme);
        cx.on_color_scheme(on_scheme);

        let (settings, _) = cx.read::<SettingsState>();
        #[cfg(feature = "panel-preview")]
        let (compact, _) = cx.read::<CompactState>();
        let theme = match settings.theme {
            AppTheme::System => WindowTheme::System,
            AppTheme::Light => WindowTheme::Light,
            AppTheme::Dark => WindowTheme::Dark,
        };

        let visuals = WindowVisuals::new().theme(theme);

        #[cfg(not(feature = "panel-preview"))]
        let visuals = visuals
            .client_size(600.0, 500.0)
            .constraints(WindowConstraints {
                min_width: Some(400.0),
                min_height: Some(320.0),
                ..Default::default()
            })
            .backdrop(WindowBackdrop::Mica);

        #[cfg(feature = "panel-preview")]
        let visuals = visuals
            .panel_position(compact_window::edge(compact.position))
            .panel_monitor(compact_window::monitor(compact.monitor))
            .panel_auto_hide(compact.behavior == CompactBehavior::Transient);
        cx.window_visuals(visuals);

        let content: View = cx.mount::<CompactProcessesArea>(&()).into();

        #[cfg(feature = "panel-preview")]
        let open = cx.show_window(
            Window::of::<MainWindow>()
                .named("full-main")
                .title(WINDOW_TITLE)
                .at(Route::Processes(ProcessesRoute::Overview)),
        );

        #[cfg(feature = "panel-preview")]
        let open = {
            let hide = self.input.hide();
            let auto_hide = compact.behavior == CompactBehavior::Transient;

            Some(Callback::new(move |()| {
                open.call(());
                if auto_hide {
                    hide.call(());
                }
            }))
        };

        #[cfg(not(feature = "panel-preview"))]
        let open = None;

        #[cfg(feature = "panel-preview")]
        let settings = {
            let bus = cx.bus();
            let show = cx.show_window(
                Window::of::<MainWindow>()
                    .named("full-main")
                    .title(WINDOW_TITLE)
                    .at(Route::Settings(SettingsRoute::Compact)),
            );
            let hide = self.input.hide();
            let auto_hide = compact.behavior == CompactBehavior::Transient;

            Some(Callback::new(move |()| {
                bus.publish(OpenCompactSettings);
                show.call(());
                if auto_hide {
                    hide.call(());
                }
            }))
        };

        #[cfg(not(feature = "panel-preview"))]
        let settings = None;

        let l10n = use_tr(cx);
        let palette = Palette::of(self.scheme);
        let content = processes_panel(content, &l10n, palette, open, settings);

        #[cfg(feature = "panel-preview")]
        let content = Border::new()
            .width(600.0)
            .height(500.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Top)
            .content(content);

        let content = provide(
            menu_material_context(),
            Some(apply_menu_acrylic as MenuMaterialBridge),
            content,
        );

        let content = provide(scheme_context(), self.scheme, content);

        provide(content_only_context(), true, content)
    }
}

#[cfg(test)]
mod tests {
    use app_contracts::features::processes::ProcessesState;
    use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
    use guinea::app::Harness;
    use guinea::winui::Window;
    use guinea::winui::harness::Mounted;
    use ui::widgets::table::TableMark;

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn compact_and_full_windows_keep_independent_tables_and_open_global_compact_settings(
        h: &mut Harness,
    ) {
        use crate::routes::{OpenCompactSettings, Route, SettingsRoute};
        use app_contracts::features::compact::{CompactState, RefreshCompactTable};
        use app_contracts::features::processes::{ProcessColumn, Sort};
        use domain::features::compact::settings::CompactSettings;
        use domain::features::processes::{ProcessesDeps, windows_scan::AppWindows};
        use guinea_plugin_store::StoreAccess;
        use ui::pages::settings::{CompactSettingsMark, SettingsMark};

        crate::test_agent::reset(true);
        crate::test_agent::serve(app_contracts::features::agents::WindowsReport {
            processes: vec![app_contracts::features::agents::WindowsProcessStats {
                pid: 42,
                name: "compact-fixture.exe".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let store = h
            .app(|app| {
                crate::app::with_fakes(
                    app,
                    crate::platform::PlatformDeps {
                        processes: ProcessesDeps {
                            windows: AppWindows::default,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        let mut full: Mounted<'_, Route> = Mounted::from_window(
            h,
            Window::of::<crate::layouts::MainWindow>()
                .at(Route::Processes(crate::routes::ProcessesRoute::Overview)),
        )
        .unwrap();
        let mut compact: Mounted<'_, crate::routes::ProcessesRoute> = Mounted::from_window(
            h,
            Window::of::<super::ProcessesPreview>().at(crate::routes::ProcessesRoute::Overview),
        )
        .unwrap();
        h.advance(std::time::Duration::from_secs(1));
        full.settle();
        compact.settle();

        assert!(
            full.within(TableMark::ColumnsHeader)
                .find(ProcessColumn::Disk)
                .is_some()
        );
        assert!(
            compact
                .within(TableMark::ColumnsHeader)
                .find(ProcessColumn::Disk)
                .is_none()
        );
        assert!(
            full.within(TableMark::ColumnsHeader)
                .find(ProcessColumn::Gpu)
                .is_some()
        );
        assert!(
            compact
                .within(TableMark::ColumnsHeader)
                .find(ProcessColumn::Gpu)
                .is_none()
        );
        full.dispatch::<ProcessesState>()
            .emit(Sort(ProcessColumn::Memory));
        full.settle();
        compact.settle();
        assert_eq!(
            full.state::<ProcessesState>().sort_column,
            ProcessColumn::Memory
        );
        assert_eq!(
            compact.state::<ProcessesState>().sort_column,
            ProcessColumn::Cpu
        );

        let settings = store.try_settings::<CompactSettings>().unwrap();
        let mut disk = settings.columns().configs().get("disk").unwrap();
        disk.visible = true;
        settings
            .columns()
            .configs()
            .insert("disk".to_string(), &disk)
            .unwrap();
        h.dispatch::<CompactState>().emit(RefreshCompactTable);
        compact.settle();
        assert!(
            compact
                .within(TableMark::ColumnsHeader)
                .find(ProcessColumn::Disk)
                .is_some()
        );

        full.navigate(Route::Settings(SettingsRoute::Overview))
            .settle();
        full.click(SettingsMark::Compact).settle();
        assert_eq!(full.route(), Route::Settings(SettingsRoute::Compact));
        full.click(CompactSettingsMark::Back).settle();
        assert_eq!(full.route(), Route::Settings(SettingsRoute::Overview));

        h.bus().publish(OpenCompactSettings);
        full.settle();
        assert_eq!(full.route(), Route::Settings(SettingsRoute::Compact));
        assert_eq!(compact.route(), crate::routes::ProcessesRoute::Overview);
    }

    fn fixture(node: &guinea::winui::harness::Node) -> bool {
        node.text.as_deref() == Some("preview-fixture.exe") || node.children.iter().any(fixture)
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn preview_mounts_live_processes_without_navigation_and_pauses_when_hidden(h: &mut Harness) {
        crate::test_agent::reset(true);
        crate::test_agent::serve(app_contracts::features::agents::WindowsReport {
            processes: vec![app_contracts::features::agents::WindowsProcessStats {
                pid: 42,
                name: "preview-fixture.exe".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps::default()))
            .unwrap();
        let mut window: Mounted<'_, crate::routes::ProcessesRoute> = Mounted::from_window(
            h,
            Window::of::<super::ProcessesPreview>().at(crate::routes::ProcessesRoute::Overview),
        )
        .unwrap();
        h.advance(std::time::Duration::from_secs(1));
        window.settle();
        assert!(window.is_mounted::<crate::pages::Processes>());
        assert!(window.find(TableMark::Scroll).is_some());
        assert!(window.items().iter().any(fixture));
        assert!(window.find(ui::widgets::page::PageMark::Header).is_none());
        assert!(window.find(ui::widgets::page::PageMark::Status).is_none());
        assert!(window.find(ui::ProcessesPanelMark::Footer).is_some());
        assert!(
            window
                .find(ui::ProcessesPanelMark::OpenMainWindow)
                .is_some()
        );
        assert!(!window.is_mounted::<crate::pages::Performance>());
        assert_eq!(window.state::<ProcessesState>().rows()[0].pid, 42);
        window.item_where(fixture).click_here();
        window.settle();
        assert_eq!(window.state::<ProcessesState>().selected, Some(42));
        window.click(TableMark::EmptyArea).settle();
        assert_eq!(window.state::<ProcessesState>().selected, None);
        window
            .dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        window.settle();
        assert!(window.find(TableMark::Scroll).is_none());
        assert_eq!(window.state::<ProcessesState>().rows()[0].pid, 42);
        window
            .dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        window.settle();
        assert!(window.items().iter().any(fixture));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_hidden_panel_does_not_pause_the_main_window_and_closing_the_last_visible_root_does(
        h: &mut Harness,
    ) {
        use app_contracts::features::window::WindowPresentationChanged;
        use std::{cell::RefCell, rc::Rc};
        crate::test_agent::reset(true);
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps::default()))
            .unwrap();
        let mut panel: Mounted<'_, crate::routes::ProcessesRoute> = Mounted::from_window(
            h,
            Window::of::<super::ProcessesPreview>().at(crate::routes::ProcessesRoute::Overview),
        )
        .unwrap();
        let mut main = crate::test_support::mount_application(
            h,
            crate::routes::Route::Processes(crate::routes::ProcessesRoute::Overview),
        )
        .unwrap();
        h.settled();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let events = seen.clone();
        let _subscription = h
            .bus()
            .subscribe_fn(move |WindowPresentationChanged(value)| {
                events.borrow_mut().push(value);
            });
        panel
            .dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        panel.settle();
        assert!(seen.borrow().is_empty());
        main.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        main.settle();
        assert_eq!(&*seen.borrow(), &[false]);
        panel
            .dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        panel.settle();
        assert_eq!(&*seen.borrow(), &[false, true]);
        drop(panel);
        main.settle();
        assert_eq!(&*seen.borrow(), &[false, true, false]);
    }
}
