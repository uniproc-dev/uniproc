use app_contracts::features::system::SystemState;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

use crate::routes::SystemRoute;

#[derive(Default)]
pub struct System;

#[page]
impl Page for System {
    type Message = ();

    fn update(&mut self, _message: (), _cx: &mut UpdateCx<'_, Self>) {}

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let (state, dispatch) = cx.read::<SystemState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let nav = cx.navigate::<SystemRoute>();
        let open_tools = nav.to_callback(SystemRoute::Tools);

        ui::pages::system::system_view(&state, &dispatch, &l10n, palette, open_tools)
    }
}
