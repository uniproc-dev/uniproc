use crate::routes::ServicesRoute;
use amethystate::Store;
use guinea::feature::Install;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::services::{ServicesSettingsMsg, ServicesSettingsPage};
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

pub struct ServicesSettings(ServicesSettingsPage);

#[page]
impl Page for ServicesSettings {
    type Message = ServicesSettingsMsg;

    fn install(_cx: &Install, store: Store) -> anyhow::Result<Self> {
        Ok(Self(ServicesSettingsPage::new(super::page::open_settings(
            &store,
        )?)))
    }

    fn update(&mut self, message: ServicesSettingsMsg, _cx: &mut UpdateCx<'_, Self>) {
        self.0.update(message);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let nav = cx.navigate::<ServicesRoute>();
        self.0.view(
            &l10n,
            palette,
            forward,
            nav.to_callback(ServicesRoute::Overview),
        )
    }
}
