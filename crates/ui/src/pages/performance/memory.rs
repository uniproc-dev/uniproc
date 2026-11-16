use super::resource::{OverviewChart, ResourceProps, overview, resource_view};
use super::{PerformanceMark, PerformanceSection};
use crate::theme::space;
use crate::widgets::metric_chart::percent_plot;
use app_contracts::features::settings::SidebarChart;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{Border, StackPanel, VerticalAlignment, View};

pub fn memory_view(props: &ResourceProps<'_>, section: PerformanceSection, chart: &Chart) -> View {
    let body = match section {
        PerformanceSection::Overview => overview(
            props,
            OverviewChart {
                plot: percent_plot(
                    chart,
                    SidebarChart::Memory,
                    &props.metrics.memory_history,
                    props.cadence_ms,
                    props.palette,
                    true,
                ),
                information: None,
                period_label: None,
            },
            0.0,
        ),
        PerformanceSection::Details => Border::new()
            .mark(PerformanceMark::DetailBody)
            .vertical_alignment(VerticalAlignment::Top)
            .content(StackPanel::new().spacing(space::Section).children((
                super::components::statistics(props),
                super::components::temperatures(props),
            )))
            .into(),
    };

    resource_view(props, body)
}
