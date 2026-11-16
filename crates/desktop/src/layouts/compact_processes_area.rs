use app_contracts::features::compact::ProcessTableProfile;
use domain::features::processes::{ProcessesDeps, ProcessesFeature};
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, layout};
use windows_reactor::View;

use crate::pages::Processes;

#[derive(Default)]
pub struct CompactProcessesArea;

#[layout]
impl Layout for CompactProcessesArea {
    fn install(cx: &Install, deps: ProcessesDeps) -> anyhow::Result<Self> {
        cx.install::<ProcessesFeature>(&deps)?;

        Ok(Self)
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        cx.mount::<Processes>(&ProcessTableProfile::Compact).into()
    }
}
