use app_contracts::features::settings::{AppTheme, SettingsState};
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use windows_reactor::{ColorScheme, View, WindowBackdrop, WindowConstraints, WindowTheme, WindowVisuals};

#[derive(Default)]
pub struct CpuProcessesPreview {
    scheme: ColorScheme,
}

#[cfg(test)]
mod tests {
    use app_contracts::features::process_chart::ProcessChartState;
    use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
    use guinea::app::Harness;
    use guinea::winui::Window;
    use guinea::winui::harness::Mounted;
    use ui::pages::performance::PerformanceMark;

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn preview_mounts_live_processes_without_navigation_and_pauses_when_hidden(h: &mut Harness) {
        crate::test_agent::reset(true);
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps::default()))
            .unwrap();
        let mut window: Mounted<'_, crate::routes::Route> = Mounted::from_window(
            h,
            Window::of::<super::CpuProcessesPreview>().at(crate::routes::Route::Performance {}),
        ).unwrap();
        h.advance(std::time::Duration::from_secs(1));
        window.settle();
        assert!(window.is_mounted::<crate::pages::Performance>());
        assert!(window.find(PerformanceMark::ProcessHistory).is_some());
        assert!(window.find(PerformanceMark::ProcessInspection).is_some());
        assert!(window.find(PerformanceMark::CpuResource).is_none());
        assert!(window.find(PerformanceMark::Selector).is_none());
        assert!(window.find(ui::widgets::page::PageMark::Header).is_none());
        assert!(window.find_text("CPU time").is_some());
        assert!(window.find_text("Average").is_some());
        assert!(window.find_text("Peak").is_some());
        assert!(window.state::<ProcessChartState>().active);
        assert!(window.state::<ProcessChartState>().persistent);
        assert!(window.state::<ProcessChartState>().selected_period.is_none());
        window.dispatch::<WindowPresentationState>().emit(SetWindowPresented(false));
        window.settle();
        assert!(window.find(PerformanceMark::ProcessHistory).is_none());
        assert!(!window.state::<ProcessChartState>().active);
        window.dispatch::<WindowPresentationState>().emit(SetWindowPresented(true));
        window.settle();
        assert!(window.find(PerformanceMark::ProcessInspection).is_some());
        assert!(window.state::<ProcessChartState>().active);
    }
}

#[layout]
impl Layout for CpuProcessesPreview {
    type Message = ColorScheme;

    fn install(cx: &Install) -> anyhow::Result<Self> {
        cx.install::<domain::features::settings::SettingsFeature>(&())?;
        cx.install::<domain::features::metrics::MetricsFeature>(&())?;
        cx.install::<domain::features::window_presentation::WindowPresentationFeature>(
            &domain::features::window_presentation::WindowPresentationSource::Native,
        )?;
        Ok(Self::default())
    }

    fn update(&mut self, scheme: ColorScheme, _: &mut UpdateCx<'_, Self>) {
        self.scheme = scheme;
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let bus = cx.bus();
        cx.use_effect_guard("uniproc::window_press", (), move || {
            crate::window_press::install(move || {
                bus.publish(app_contracts::features::window::PressedAway)
            })
        });
        let bus = cx.bus();
        cx.use_effect_guard("uniproc::window_deactivation", (), move || {
            crate::window_press::install_deactivation(move || {
                bus.publish(app_contracts::features::window::Deactivated)
            })
        });
        let on_scheme = cx.on(|scheme| scheme);
        cx.on_color_scheme(on_scheme);
        let (settings, _) = cx.read::<SettingsState>();
        let theme = match settings.theme {
            AppTheme::System => WindowTheme::System,
            AppTheme::Light => WindowTheme::Light,
            AppTheme::Dark => WindowTheme::Dark,
        };
        cx.window_visuals(WindowVisuals::new().client_size(600.0, 400.0)
            .constraints(WindowConstraints {
                min_width: Some(400.0),
                min_height: Some(320.0),
                ..Default::default()
            })
            .backdrop(WindowBackdrop::Mica).theme(theme));
        let content: View = cx.mount::<crate::pages::Performance>(&()).into();
        let content = windows_reactor::provide(
            ui::widgets::popup_menu::menu_material_context(),
            Some(crate::menu::apply_menu_acrylic as ui::widgets::popup_menu::MenuMaterialBridge),
            content,
        );
        windows_reactor::provide(ui::pages::performance::compact_context(), true,
            windows_reactor::provide(ui::theme::scheme_context(), self.scheme, content))
    }
}
