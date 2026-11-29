use std::rc::Rc;

use app_contracts::features::metrics::{MetricsState, RateMetricsState};
use app_contracts::features::settings::{SettingsState, ShowSidebarChart, SidebarChart};
use app_contracts::features::sidebar::SidebarState;
use app_contracts::features::window::WindowPresentationState;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, Page, PageCx, layout, page};
use guinea_widgets::chart::Chart;
use ui::{SidebarChartsProps, SidebarTileProps, sidebar_charts, sidebar_tile};
use ui::l10n::use_tr;
use ui::theme::{Palette, scheme_context};
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct SidebarCharts;

#[layout]
impl Layout for SidebarCharts {
    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let (settings, dispatch) = cx.read::<SettingsState>();
        let (sidebar, _) = cx.read::<SidebarState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let tiles = settings
            .sidebar_charts
            .shown()
            .map(|kind| (kind, cx.mount::<SidebarTile>(&kind).into()))
            .collect();

        sidebar_charts(SidebarChartsProps {
            l10n: &l10n,
            palette,
            open: sidebar.open,
            tiles,
            shown: settings.sidebar_charts,
            on_show_chart: Callback::new(move |(chart, shown)| {
                dispatch.emit(ShowSidebarChart(chart, shown))
            }),
        })
    }
}

struct SidebarTile {
    kind: SidebarChart,
    chart: Rc<Chart>,
    content: RetainedView,
}

#[page]
impl Page for SidebarTile {
    type Params = SidebarChart;

    fn install(cx: &Install<SidebarChart>) -> anyhow::Result<Self> {
        Ok(Self {
            kind: *cx.params(),
            chart: Rc::default(),
            content: RetainedView::default(),
        })
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let presented = cx.read::<WindowPresentationState>().0.presented;
        let open = cx.read::<SidebarState>().0.open;
        self.chart.set_active(presented && open);

        self.content.view(presented, || {
            let (settings, _) = cx.read::<SettingsState>();
            let l10n = use_tr(cx);
            let scheme = cx.use_context(scheme_context());
            let view = |history, machine| {
                sidebar_tile(SidebarTileProps {
                    l10n: &l10n,
                    palette: Palette::of(scheme),
                    scheme,
                    open,
                    kind: self.kind,
                    chart: &self.chart,
                    history,
                    machine,
                    units: settings.units,
                    cadence_ms: settings.update_interval_ms,
                })
            };

            match self.kind {
                SidebarChart::Disk | SidebarChart::Network => {
                    let (rates, _) = cx.read::<RateMetricsState>();
                    let history = match self.kind {
                        SidebarChart::Disk => &rates.disk_history,
                        _ => &rates.network_history,
                    };
                    view(history, None)
                }
                _ => {
                    let (metrics, _) = cx.read::<MetricsState>();
                    let history = match self.kind {
                        SidebarChart::Cpu => &metrics.cpu_history,
                        SidebarChart::Memory => &metrics.memory_history,
                        _ => &metrics.gpu_history,
                    };
                    view(history, metrics.machine.ready())
                }
            }
        })
    }
}
