use app_contracts::features::metrics::MetricsState;
use app_contracts::features::settings::{SettingsState, ShowSidebarChart};
use app_contracts::features::sidebar::SidebarState;
use app_contracts::features::window::WindowPresentationState;
use guinea::winui::{Page, PageCx, page};
use guinea_widgets::chart::Chart;
use ui::SidebarChartsProps;
use ui::l10n::use_tr;
use ui::theme::{Palette, scheme_context};
use windows_reactor::Grid;
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct SidebarCharts {
    charts: [Chart; 5],
}

#[page]
impl Page for SidebarCharts {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        let (metrics, _) = cx.read::<MetricsState>();
        let (settings, dispatch) = cx.read::<SettingsState>();
        let (sidebar, _) = cx.read::<SidebarState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        ui::sidebar_charts(&SidebarChartsProps {
            l10n: &l10n,
            palette,
            open: sidebar.open,
            metrics: &metrics,
            units: settings.units,
            cadence_ms: settings.update_interval_ms,
            charts: &self.charts,
            shown: settings.sidebar_charts,
            on_show_chart: Callback::new(move |(chart, shown)| {
                dispatch.emit(ShowSidebarChart(chart, shown))
            }),
        })
    }
}
