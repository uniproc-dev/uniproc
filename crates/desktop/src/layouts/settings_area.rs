use guinea::winui::{Layout, LayoutCx, layout, mount};
use windows_reactor::View;

use crate::pages::{CompactSettings, Settings};
use crate::routes::SettingsRoute;

#[derive(Default)]
pub struct SettingsArea;

#[layout]
impl Layout for SettingsArea {
    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.outlet::<SettingsRoute>(|route| match route {
            SettingsRoute::Overview => mount::<Settings>(()),
            SettingsRoute::Compact => mount::<CompactSettings>(()),
        })
        .into()
    }
}
