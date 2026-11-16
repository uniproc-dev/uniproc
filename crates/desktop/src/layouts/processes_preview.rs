use crate::layouts::ProcessesArea;
use crate::menu::apply_menu_acrylic;
#[cfg(not(feature = "panel-preview"))]
use crate::window_press;
#[cfg(feature = "panel-preview")]
use crate::{
    layouts::MainWindow,
    meta::WINDOW_TITLE,
    routes::{ProcessesRoute, Route},
    window_press::WindowInput,
};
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
        let visuals = visuals.panel_hotkey(3, 0x50);
        cx.window_visuals(visuals);

        let content: View = cx.mount::<ProcessesArea>(&()).into();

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

            Some(Callback::new(move |()| {
                open.call(());
                hide.call(());
            }))
        };

        #[cfg(not(feature = "panel-preview"))]
        let open = None;

        let l10n = use_tr(cx);
        let palette = Palette::of(self.scheme);
        let content = processes_panel(content, &l10n, palette, open);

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

    fn fixture(node: &guinea::winui::harness::Node) -> bool {
        node.text.as_deref() == Some("preview-fixture.exe") || node.children.iter().any(fixture)
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn preview_mounts_live_processes_without_navigation_and_pauses_when_hidden(h: &mut Harness) {
        crate::test_agent::reset(true);
        crate::test_agent::serve(app_contracts::features::agents::WindowsReport {
            processes: vec![app_contracts::features::agents::WindowsProcessStats {
                pid: 42, name: "preview-fixture.exe".into(), ..Default::default()
            }],
            ..Default::default()
        });
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps::default()))
            .unwrap();
        let mut window: Mounted<'_, crate::routes::ProcessesRoute> = Mounted::from_window(
            h,
            Window::of::<super::ProcessesPreview>().at(crate::routes::ProcessesRoute::Overview),
        ).unwrap();
        h.advance(std::time::Duration::from_secs(1));
        window.settle();
        assert!(window.is_mounted::<crate::pages::Processes>());
        assert!(window.find(TableMark::Scroll).is_some());
        assert!(window.items().iter().any(fixture));
        assert!(window.find(ui::widgets::page::PageMark::Header).is_none());
        assert!(window.find(ui::widgets::page::PageMark::Status).is_none());
        assert!(window.find(ui::ProcessesPanelMark::Footer).is_some());
        assert!(window.find(ui::ProcessesPanelMark::OpenMainWindow).is_some());
        assert!(!window.is_mounted::<crate::pages::Performance>());
        assert_eq!(window.state::<ProcessesState>().rows()[0].pid, 42);
        window.item_where(fixture).click_here();
        window.settle();
        assert_eq!(window.state::<ProcessesState>().selected, Some(42));
        window.click(TableMark::EmptyArea).settle();
        assert_eq!(window.state::<ProcessesState>().selected, None);
        window.navigate(crate::routes::ProcessesRoute::Settings);
        window.settle();
        assert!(window.is_mounted::<crate::pages::ProcessesSettings>());
        window.navigate(crate::routes::ProcessesRoute::Overview);
        window.settle();
        assert!(window.items().iter().any(fixture));
        assert!(window.find(ui::widgets::page::PageMark::Header).is_none());
        window.dispatch::<WindowPresentationState>().emit(SetWindowPresented(false));
        window.settle();
        assert!(window.find(TableMark::Scroll).is_none());
        assert_eq!(window.state::<ProcessesState>().rows()[0].pid, 42);
        window.dispatch::<WindowPresentationState>().emit(SetWindowPresented(true));
        window.settle();
        assert!(window.items().iter().any(fixture));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_hidden_panel_does_not_pause_the_main_window_and_closing_the_last_visible_root_does(h: &mut Harness) {
        use app_contracts::features::window::WindowPresentationChanged;
        use std::{cell::RefCell, rc::Rc};
        crate::test_agent::reset(true);
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps::default())).unwrap();
        let mut panel: Mounted<'_, crate::routes::ProcessesRoute> = Mounted::from_window(
            h, Window::of::<super::ProcessesPreview>().at(crate::routes::ProcessesRoute::Overview),
        ).unwrap();
        let mut main = crate::test_support::mount_application(h, crate::routes::Route::Processes(crate::routes::ProcessesRoute::Overview)).unwrap();
        h.settled();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let events = seen.clone();
        let _subscription = h.bus().subscribe_fn(move |WindowPresentationChanged(value)| {
            events.borrow_mut().push(value);
        });
        panel.dispatch::<WindowPresentationState>().emit(SetWindowPresented(false));
        panel.settle();
        assert!(seen.borrow().is_empty());
        main.dispatch::<WindowPresentationState>().emit(SetWindowPresented(false));
        main.settle();
        assert_eq!(&*seen.borrow(), &[false]);
        panel.dispatch::<WindowPresentationState>().emit(SetWindowPresented(true));
        panel.settle();
        assert_eq!(&*seen.borrow(), &[false, true]);
        drop(panel);
        main.settle();
        assert_eq!(&*seen.borrow(), &[false, true, false]);
    }
}
