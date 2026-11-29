use crate::routes::SettingsRoute;
use app_contracts::features::settings::SettingsState;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::settings::settings_view;
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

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
        let compact = nav.to_callback(SettingsRoute::Compact);

        settings_view(&state, &dispatch, &l10n, palette, compact)
    }
}
