use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, Grid, HorizontalAlignment, ResourceOverrides,
    StackPanel, Thickness, VerticalAlignment, View,
};

use super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, space};
use crate::widgets::metric_chart::{MetricChart, Scale, metric_chart};
use crate::widgets::text::caption;

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const ResourceHeight: f64 = 64.0;
}

pub struct ResourceListProps<'a> {
    pub state: &'a PerformanceState,
    pub metrics: &'a MetricsState,
    pub charts: &'a [Chart; 2],
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub select: Callback<Resource>,
}
fn label(props: &ResourceListProps<'_>, resource: Resource) -> String {
    match resource {
        Resource::Cpu => props.l10n.performance_cpu(),
        Resource::Memory => props.l10n.performance_memory(),
    }
}

fn graph(props: &ResourceListProps<'_>, resource: Resource, index: usize) -> View {
    let (kind, history) = match resource {
        Resource::Cpu => (SidebarChart::Cpu, &props.metrics.cpu_history),
        Resource::Memory => (SidebarChart::Memory, &props.metrics.memory_history),
    };

    let detail = props
        .state
        .sample
        .as_ref()
        .and_then(|sample| match resource {
            Resource::Cpu => (sample.current_mhz > 0).then(|| {
                props
                    .l10n
                    .performance_frequency(format::ghz(sample.current_mhz))
            }),
            Resource::Memory => (sample.total_bytes > 0).then(|| {
                props.l10n.performance_pair(
                    format::bytes(props.units, sample.used_bytes()),
                    format::bytes(props.units, sample.total_bytes),
                )
            }),
        });

    metric_chart(MetricChart {
        l10n: props.l10n,
        chart: &props.charts[index],
        kind,
        history,
        scale: Scale::Percent,
        cadence_ms: props.cadence_ms,
        height: Layout::ResourceHeight,
        detail,
        stacked_detail: true,
        temperature: props
            .state
            .sample
            .as_ref()
            .and_then(|sample| sample.temperature(resource))
            .map(|value| {
                props
                    .l10n
                    .performance_temperature_value(format::temperature(value))
            }),
        corner: Some(props.l10n.performance_percent_ceiling()),
        palette: props.palette,
    })
}

fn resource_card(props: &ResourceListProps<'_>, resource: Resource, index: usize) -> View {
    let select = props.select.clone();
    let plot = graph(props, resource, index);

    let button = Button::new()
        .mark(match resource {
            Resource::Cpu => PerformanceMark::CpuResource,
            Resource::Memory => PerformanceMark::MemoryResource,
        })
        .style(ButtonStyle::Subtle)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .background(Color::argb(0, 0, 0, 0))
        .on_click(move || select.call(resource))
        .content(caption(label(props, resource)).opacity(0.0));

    Border::new()
        .height(Layout::ResourceHeight)
        .corner_radius(radius::Control)
        .content(Grid::new().children((plot, button)))
        .into()
}

pub fn resources_view(props: ResourceListProps<'_>) -> View {
    let mut resources: Vec<View> = [Resource::Cpu, Resource::Memory]
        .into_iter()
        .enumerate()
        .map(|(index, resource)| resource_card(&props, resource, index))
        .collect();

    for heading in [
        props.l10n.performance_disk(),
        props.l10n.performance_network(),
    ] {
        resources.push(
            caption(heading)
                .foreground(props.palette.secondary_text)
                .margin(Thickness::new(
                    space::Header,
                    space::Header,
                    space::Header,
                    0.0,
                ))
                .into(),
        );
    }

    StackPanel::new()
        .spacing(space::Control)
        .children(resources)
        .into()
}
