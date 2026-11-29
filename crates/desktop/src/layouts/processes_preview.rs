use std::rc::Rc;

use crate::frame_ready;
use crate::layouts::CompactProcessesArea;
use crate::menu::apply_menu_acrylic;
use crate::window_press::WindowInput;
#[cfg(feature = "panel-preview")]
use crate::{
    compact_window,
    layouts::MainWindow,
    meta::APP,
    routes::{OpenCompactSettings, ProcessesRoute, Route, SettingsRoute},
};
#[cfg(feature = "panel-preview")]
use app_contracts::features::compact::{CompactBehavior, CompactState};
use app_contracts::features::settings::{AppTheme, SettingsState};
use app_contracts::features::window::WindowPresentationState;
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
use ui::widgets::list_search::{
    ListSearch, SearchField, search_box, search_context, search_shortcut,
};
use ui::widgets::popup_menu::{MenuMaterialBridge, menu_material_context};
use windows_reactor::{Border, Callback, ColorScheme, ElementRef, View, WindowTheme, provide};
#[cfg(feature = "panel-preview")]
use windows_reactor::{CornerRadius, HorizontalAlignment, Thickness, VerticalAlignment};
#[cfg(not(feature = "panel-preview"))]
use windows_reactor::{WindowBackdrop, WindowConstraints, WindowVisuals};

use super::main_window::icon_theme;

#[derive(Default)]
pub struct ProcessesPreview {
    scheme: ColorScheme,
    query: Rc<str>,
    search_field: SearchField,
    search_return_focus: ElementRef<Border>,
    input: WindowInput,
}

pub enum ProcessesPreviewMsg {
    Scheme(ColorScheme),
    Search(Rc<str>),
}

#[layout]
impl Layout for ProcessesPreview {
    type Message = ProcessesPreviewMsg;

    fn install(cx: &Install) -> anyhow::Result<Self> {
        cx.install::<SettingsFeature>(&())?;
        cx.install::<WindowPresentationFeature>(&WindowPresentationSource::Native)?;

        let window = Self::default();

        window.input.install(cx)?;
        #[cfg(feature = "panel-preview")]
        compact_window::install(cx)?;

        guicons::set_theme(icon_theme(window.scheme));

        Ok(window)
    }

    fn update(&mut self, message: ProcessesPreviewMsg, _: &mut UpdateCx<'_, Self>) {
        match message {
            ProcessesPreviewMsg::Scheme(scheme) => {
                self.scheme = scheme;
                guicons::set_theme(icon_theme(scheme));
            }
            ProcessesPreviewMsg::Search(query) => self.query = query,
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        self.input.connect(cx.bus());

        let on_scheme = cx.on(ProcessesPreviewMsg::Scheme);
        cx.on_color_scheme(on_scheme);

        let (settings, _) = cx.read::<SettingsState>();
        #[cfg(feature = "panel-preview")]
        let (position, behavior) = {
            let (compact, _) = cx.read::<CompactState>();
            (compact.position, compact.behavior)
        };
        let theme = match settings.theme {
            AppTheme::System => WindowTheme::System,
            AppTheme::Light => WindowTheme::Light,
            AppTheme::Dark => WindowTheme::Dark,
        };

        #[cfg(not(feature = "panel-preview"))]
        let visuals = WindowVisuals::new()
            .theme(theme)
            .client_size(600.0, 500.0)
            .constraints(WindowConstraints {
                min_width: Some(400.0),
                min_height: Some(320.0),
                ..Default::default()
            })
            .backdrop(WindowBackdrop::Mica);

        #[cfg(feature = "panel-preview")]
        let visuals = compact_window::visuals().theme(theme);
        cx.window_visuals(visuals);

        #[cfg(feature = "panel-preview")]
        cx.use_effect_guard(
            "uniproc::compact_settings",
            (position, behavior),
            move || {
                compact_window::apply_settings(position, behavior);
            },
        );

        let (presentation, _) = cx.read::<WindowPresentationState>();
        let presented = presentation.presented;
        let field = self.search_field.clone();
        #[cfg(feature = "panel-preview")]
        let can_focus = self.input.is_active();
        #[cfg(not(feature = "panel-preview"))]
        let can_focus = || true;

        cx.use_effect_guard("uniproc::compact_search_focus", presented, move || {
            presented.then(|| {
                frame_ready::schedule(Callback::new(move |()| {
                    if can_focus() {
                        let _ = field.request_focus();
                    }
                }))
            })
        });

        let content = provide(
            search_context(),
            ListSearch {
                query: self.query.clone(),
                field: Some(self.search_field.clone()),
            },
            cx.mount::<CompactProcessesArea>(&()),
        );

        #[cfg(feature = "panel-preview")]
        let open = cx.show_window(
            Window::of::<MainWindow>()
                .named("full-main")
                .title(APP.window_title)
                .at(Route::Processes(ProcessesRoute::Overview)),
        );

        #[cfg(feature = "panel-preview")]
        let open = {
            let auto_hide = behavior == CompactBehavior::Transient;

            Some(Callback::new(move |()| {
                open.call(());
                if auto_hide {
                    compact_window::hide();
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
                    .title(APP.window_title)
                    .at(Route::Settings(SettingsRoute::Compact)),
            );
            let auto_hide = behavior == CompactBehavior::Transient;

            Some(Callback::new(move |()| {
                bus.publish(OpenCompactSettings);
                show.call(());
                if auto_hide {
                    compact_window::hide();
                }
            }))
        };

        #[cfg(not(feature = "panel-preview"))]
        let settings = None;

        let l10n = use_tr(cx);
        let palette = Palette::of(self.scheme);
        let search = search_box(
            self.query.clone(),
            &l10n.processes_panel_search(),
            cx.on(ProcessesPreviewMsg::Search),
            &self.search_field,
            self.search_return_focus.clone(),
        );
        let content = processes_panel(content, &l10n, palette, open, settings, search);
        let content = Border::new()
            .is_tab_stop(true)
            .element_ref(&self.search_return_focus)
            .on_preview_key_down(search_shortcut(self.search_field.clone()))
            .content(content);

        #[cfg(feature = "panel-preview")]
        let content = content
            .width(compact_window::WIDTH)
            .height(compact_window::HEIGHT)
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Top)
            .corner_radius(CornerRadius::uniform(ui::theme::radius::Overlay))
            .border_brush(palette.card_stroke)
            .border_thickness(Thickness::uniform(1.0));

        let content = provide(
            menu_material_context(),
            Some(apply_menu_acrylic as MenuMaterialBridge),
            content,
        );

        let content = provide(scheme_context(), self.scheme, content);

        provide(content_only_context(), true, content)
    }
}
