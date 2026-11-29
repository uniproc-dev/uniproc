use crate::frame_ready::{after_restored, schedule};
use crate::layouts::Shell;
use crate::menu::apply_menu_acrylic;
use crate::window_press::WindowInput;
use crate::xaml_resources::override_navigation_view_resources;
use app_contracts::features::settings::{AppTheme, SettingsState};
use domain::features::settings::SettingsFeature;
use domain::features::window_presentation::{WindowPresentationFeature, WindowPresentationSource};
use guicons::Theme as IconTheme;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use ui::pages::activity::{AfterFrame, frame_context};
use ui::theme::scheme_context;
use ui::widgets::popup_menu::{MenuMaterialBridge, menu_material_context};
use windows_reactor::{ColorScheme, WindowBackdrop, View, WindowTheme, WindowVisuals, provide};

struct Window;

#[expect(non_upper_case_globals)]
impl Window {
    const Width: f64 = 1000.0;
    const Height: f64 = 700.0;
}

#[derive(Default)]
pub struct MainWindow {
    scheme: ColorScheme,
    input: WindowInput,
}

fn window_theme(theme: AppTheme) -> WindowTheme {
    match theme {
        AppTheme::System => WindowTheme::System,
        AppTheme::Light => WindowTheme::Light,
        AppTheme::Dark => WindowTheme::Dark,
    }
}

pub(super) fn icon_theme(scheme: ColorScheme) -> IconTheme {
    match scheme {
        ColorScheme::Dark => IconTheme::Dark,
        ColorScheme::Light => IconTheme::Light,
    }
}

#[layout]
impl Layout for MainWindow {
    type Message = ColorScheme;

    fn install(ctx: &Install) -> anyhow::Result<Self> {
        ctx.install::<SettingsFeature>(&())?;
        ctx.install::<WindowPresentationFeature>(&WindowPresentationSource::AfterFrame(
            after_restored,
        ))?;

        override_navigation_view_resources();

        let window = Self::default();

        window.input.install(ctx)?;

        guicons::set_theme(icon_theme(window.scheme));

        Ok(window)
    }

    fn update(&mut self, scheme: ColorScheme, _cx: &mut UpdateCx<'_, Self>) {
        self.scheme = scheme;
        guicons::set_theme(icon_theme(scheme));
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.use_effect_guard("uniproc::main_first_frame", (), || {
            crate::window_timing::frame("main_xaml_rendered")
        });

        self.input.connect(cx.bus());

        let on_scheme = cx.forward();
        cx.on_color_scheme(on_scheme);

        let (settings, _) = cx.read::<SettingsState>();
        cx.window_visuals(
            WindowVisuals::new()
                .client_size(Window::Width, Window::Height)
                .backdrop(WindowBackdrop::Mica)
                .theme(window_theme(settings.theme)),
        );

        let shell = cx.mount::<Shell>(&());

        let shell = provide(frame_context(), Some(schedule as AfterFrame), shell);

        let shell = provide(
            menu_material_context(),
            Some(apply_menu_acrylic as MenuMaterialBridge),
            shell,
        );

        provide(scheme_context(), self.scheme, shell)
    }
}
