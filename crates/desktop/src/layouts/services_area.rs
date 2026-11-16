use crate::pages::{Services, ServicesSettings};
use crate::routes::ServicesRoute;
use domain::features::services::ServicesDeps;
use domain::features::services::ServicesFeature;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, layout, mount};
use windows_reactor::View;

pub struct ServicesArea;

#[layout]
impl Layout for ServicesArea {
    fn install(cx: &Install, deps: ServicesDeps) -> anyhow::Result<Self> {
        cx.install::<ServicesFeature>(&deps)?;

        Ok(Self)
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.outlet::<ServicesRoute>(|route| match route {
            ServicesRoute::Overview => mount::<Services>(()),
            ServicesRoute::Settings => mount::<ServicesSettings>(()),
        })
        .into()
    }
}
