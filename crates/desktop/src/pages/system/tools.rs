use app_contracts::features::system::SystemState;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::system::ToolsProps;
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

use crate::routes::SystemRoute;

#[derive(Default)]
pub struct SystemTools {
    back_hovered: bool,
}

#[page]
impl Page for SystemTools {
    type Message = bool;

    fn update(&mut self, hovered: bool, _cx: &mut UpdateCx<'_, Self>) {
        self.back_hovered = hovered;
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let (state, dispatch) = cx.read::<SystemState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let on_back_hover = cx.forward();
        let nav = cx.navigate::<SystemRoute>();

        ui::pages::system::tools_view(ToolsProps {
            state: &state,
            dispatch: &dispatch,
            l10n: &l10n,
            palette,
            back_hovered: self.back_hovered,
            on_back_hover,
            back: nav.to_callback(SystemRoute::Overview),
        })
    }
}
