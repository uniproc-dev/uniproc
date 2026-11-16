use app_contracts::features::compact::ProcessTableProfile;
use domain::features::processes::{ProcessesDeps, ProcessesFeature};
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, layout, mount};
use windows_reactor::View;

use crate::pages::{Processes, ProcessesSettings};
use crate::routes::ProcessesRoute;

#[derive(Default)]
pub struct ProcessesArea;

#[layout]
impl Layout for ProcessesArea {
    fn install(cx: &Install, deps: ProcessesDeps) -> anyhow::Result<Self> {
        cx.install::<ProcessesFeature>(&deps)?;

        Ok(Self)
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.outlet::<ProcessesRoute>(|route| match route {
            ProcessesRoute::Overview => mount::<Processes>(ProcessTableProfile::Full),
            ProcessesRoute::Settings => mount::<ProcessesSettings>(()),
        })
        .into()
    }
}
