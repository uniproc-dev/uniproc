use domain::features::activity::ActivityWatchFeature;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, layout, mount};
use windows_reactor::View;

use crate::pages::{Activity, ActivityGroups};
use crate::routes::ActivityRoute;

#[derive(Default)]
pub struct ActivityArea;

#[layout]
impl Layout for ActivityArea {
    fn install(cx: &Install) -> anyhow::Result<Self> {
        cx.install::<ActivityWatchFeature>(&())?;

        Ok(Self)
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.outlet::<ActivityRoute>(|route| match route {
            ActivityRoute::Overview => mount::<Activity>(()),
            ActivityRoute::Groups => mount::<ActivityGroups>(()),
        })
        .into()
    }
}
