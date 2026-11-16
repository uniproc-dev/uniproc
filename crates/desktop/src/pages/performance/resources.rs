use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use guinea::feature::Install;
use guinea::winui::{Page, PageCx, page};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{ResourceListProps, resources_view};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, Grid, View};

pub(super) struct Resources {
    charts: [Chart; 2],
    select: Callback<Resource>,
}

#[page]
impl Page for Resources {
    type Params = Callback<Resource>;

    fn install(cx: &Install<Callback<Resource>>) -> anyhow::Result<Self> {
        Ok(Self {
            charts: Default::default(),
            select: cx.params().clone(),
        })
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        let (metrics, _) = cx.read::<MetricsState>();
        let (settings, _) = cx.read::<SettingsState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        resources_view(ResourceListProps {
            state: &metrics.performance,
            metrics: &metrics,
            charts: &self.charts,
            l10n: &l10n,
            palette,
            units: settings.units.bytes,
            cadence_ms: settings.update_interval_ms,
            select: self.select.clone(),
        })
    }
}
