use std::rc::Rc;

use super::PerformanceMark;
use super::resource::{OverviewChart, ResourceProps, overview, resource_view};
use crate::l10n::L10n;
use crate::theme::{Palette, size};
use crate::widgets::metric_chart::{cpu_percent_plot, percent_plot};
use crate::widgets::popup_menu::PopupContent;
use crate::widgets::process_menu::MenuCommand;
use app_contracts::features::settings::SidebarChart;
use guicons::icon;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{Border, Callback, PointerEventInfo, View};

#[derive(Clone, Debug)]
pub enum CpuMsg {
    HoverCpuLayer(Option<u64>),
    ToggleOtherProcesses,
    OpenCpuMenu { id: u64, x: f64, y: f64 },
    CpuMenuCommand(MenuCommand),
    DismissCpuMenu,
    OpenCpuChartMenu { x: f64, y: f64 },
    PositionCpuMenu { x: f64, y: f64 },
    ToggleKernelTimes,
}

pub enum CpuContent {
    Overview(OverviewChart),
    Details,
}

pub fn cpu_view(props: &ResourceProps<'_>, content: CpuContent, charts: &[Rc<Chart>; 2]) -> View {
    match content {
        CpuContent::Overview(chart) => overview(props, chart),
        CpuContent::Details => resource_view(props, super::components::details(props, charts)),
    }
}

pub fn cpu_overview(
    props: &ResourceProps<'_>,
    chart: &Rc<Chart>,
    show_kernel: bool,
    context: Callback<PointerEventInfo>,
) -> OverviewChart {
    let plot = if show_kernel {
        cpu_percent_plot(
            chart,
            &props.metrics.cpu_history,
            &props.metrics.kernel_history,
            props.cadence_ms,
            props.palette,
        )
    } else {
        percent_plot(
            chart,
            SidebarChart::Cpu,
            &props.metrics.cpu_history,
            props.cadence_ms,
            props.palette,
        )
    };

    OverviewChart {
        chart: chart.clone(),
        plot: Border::new()
            .mark(PerformanceMark::CpuHistory)
            .on_pointer_pressed(move |event: PointerEventInfo| {
                if event.is_right_button_pressed {
                    context.call(event);
                }
            })
            .content(plot)
            .into(),
        below_plot: None,
        information: None,
    }
}

pub fn cpu_chart_menu(
    anchor: (f64, f64),
    show_kernel: bool,
    l10n: &L10n,
    palette: Palette,
    toggle: Callback<()>,
    dismiss: Callback<()>,
) -> PopupContent {
    use crate::widgets::popup_menu::{MenuLine, PopupMenu, popup_menu};
    let check: View = if show_kernel {
        icon!(checkmark).size(size::Icon).build_element()
    } else {
        Border::new().width(size::Icon).height(size::Icon).into()
    };

    popup_menu(PopupMenu {
        x: anchor.0,
        y: anchor.1,
        lines: vec![MenuLine::entry(
            PerformanceMark::KernelTimes,
            check,
            l10n.performance_cpu_show_kernel_times(),
            (),
        )],
        card: PerformanceMark::ChartMenu,
        backdrop: PerformanceMark::ChartMenuBackdrop,
        palette,
        on_command: toggle,
        on_dismiss: dismiss,
    })
}
