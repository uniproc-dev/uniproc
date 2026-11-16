use super::PerformanceMark;
use super::resource::{OverviewChart, ResourceProps, overview, resource_view};
use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::popup_menu::PopupContent;
use crate::widgets::process_menu::MenuCommand;
use app_contracts::features::process_chart::CpuPeriod;
use guicons::icon;
use guinea_widgets::chart::Chart;
use windows_reactor::{Border, Callback, View};

#[derive(Clone, Debug)]
pub enum CpuMsg {
    SelectCpuPeriod(Option<CpuPeriod>),
    FreezeCpuWindow(CpuPeriod),
    HoverCpuLayer(Option<u64>),
    OpenCpuMenu { id: u64, x: f64, y: f64 },
    CpuMenuCommand(MenuCommand),
    DismissCpuMenu,
    OpenCpuChartMenu { x: f64, y: f64 },
    PositionCpuMenu { x: f64, y: f64 },
    TogglePersistentCpuComposition,
}

pub enum CpuContent {
    Overview(OverviewChart),
    Details,
}

pub fn cpu_view(props: &ResourceProps<'_>, content: CpuContent, charts: &[Chart; 2]) -> View {
    let body = match content {
        CpuContent::Overview(chart) => overview(props, chart, space::SelectionGutter),
        CpuContent::Details => super::components::details(props, charts),
    };

    resource_view(props, body)
}

pub fn cpu_chart_menu(
    anchor: (f64, f64),
    persistent: bool,
    l10n: &L10n,
    palette: Palette,
    toggle: Callback<()>,
    dismiss: Callback<()>,
) -> PopupContent {
    use crate::widgets::popup_menu::{MenuLine, PopupMenu, popup_menu};
    let check: View = if persistent {
        icon!(checkmark).size(size::Icon).build_element()
    } else {
        Border::new().width(size::Icon).height(size::Icon).into()
    };

    popup_menu(PopupMenu {
        x: anchor.0,
        y: anchor.1,
        lines: vec![MenuLine::entry(
            PerformanceMark::PersistentComposition,
            check,
            l10n.performance_cpu_persistent_composition(),
            (),
        )],
        card: PerformanceMark::ChartMenu,
        backdrop: PerformanceMark::ChartMenuBackdrop,
        palette,
        on_command: toggle,
        on_dismiss: dismiss,
    })
}
