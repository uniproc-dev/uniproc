use amethystate::Store;
use guinea::feature::Install;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage};
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

use super::open_settings;
use crate::routes::ProcessesRoute;

#[derive(Default)]
pub struct ProcessesSettings(ProcessesSettingsPage);

#[page]
impl Page for ProcessesSettings {
    type Message = ProcessesSettingsMsg;

    fn install(_ctx: &Install, store: Store) -> anyhow::Result<Self> {
        Ok(Self(ProcessesSettingsPage::new(Some(open_settings(
            &store,
        )?))))
    }

    fn update(&mut self, message: ProcessesSettingsMsg, _cx: &mut UpdateCx<'_, Self>) {
        self.0.update(message);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let nav = cx.navigate::<ProcessesRoute>();
        let back = nav.to_callback(ProcessesRoute::Overview);

        self.0.view(&l10n, palette, forward, back)
    }
}
