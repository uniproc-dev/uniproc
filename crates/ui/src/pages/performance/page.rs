use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Grid, GridLength, HorizontalAlignment,
    ScrollBarVisibility, ScrollViewer, StackPanel, Thickness, View,
};

use super::PerformanceMark;
use super::components::{statistics, temperatures};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, space};
use crate::widgets::metric_chart::{MetricChart, Scale, metric_chart};
use crate::widgets::page::{page_frame, page_title, status_text};
use crate::widgets::text::{caption, subtitle};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 210.0;
    const MiniChart: f64 = 86.0;
    const Chart: f64 = 280.0;
}

pub struct PerformanceProps<'a> {
    pub state: &'a PerformanceState,
    pub selected: Resource,
    pub charts: &'a [Chart; 3],
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub select: Callback<Resource>,
}

fn graph(props: &PerformanceProps<'_>, resource: Resource, index: usize, height: f64) -> View {
    let (kind, history) = match resource {
        Resource::Cpu => (SidebarChart::Cpu, &props.state.cpu),
        Resource::Memory => (SidebarChart::Memory, &props.state.memory),
    };
    if history.ready().is_none() {
        let title = match resource {
            Resource::Cpu => props.l10n.performance_cpu(),
            Resource::Memory => props.l10n.performance_memory(),
        };
        let message = if props.state.connected {
            props.l10n.performance_no_data()
        } else {
            props.l10n.performance_waiting()
        };
        return Border::new()
            .height(height)
            .padding(Thickness::uniform(space::Control))
            .content(StackPanel::new().spacing(space::Control).children((
                caption(title),
                caption(message).foreground(props.palette.secondary_text),
            )))
            .into();
    }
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
        height,
        detail,
        corner: Some(props.l10n.performance_percent_ceiling()),
        palette: props.palette,
    })
}

pub fn performance_view(props: PerformanceProps<'_>) -> View {
    let resources: Vec<View> = [Resource::Cpu, Resource::Memory]
        .into_iter()
        .enumerate()
        .map(|(index, resource)| {
            let select = props.select.clone();
            Button::new()
                .mark(match resource {
                    Resource::Cpu => PerformanceMark::Cpu,
                    Resource::Memory => PerformanceMark::Memory,
                })
                .style(ButtonStyle::Subtle)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .background(if resource == props.selected {
                    props.palette.row_selected
                } else {
                    props.palette.card_fill
                })
                .on_click(move || select.call(resource))
                .content(graph(&props, resource, index, Layout::MiniChart))
                .into()
        })
        .collect();
    let title = match props.selected {
        Resource::Cpu => props.l10n.performance_cpu(),
        Resource::Memory => props.l10n.performance_memory(),
    };
    let detail = StackPanel::new()
        .mark(PerformanceMark::Details)
        .spacing(space::Section)
        .children((
            subtitle(title),
            graph(&props, props.selected, 2, Layout::Chart),
            caption(props.l10n.performance_history()).foreground(props.palette.secondary_text),
            statistics(&props),
            temperatures(&props),
        ));
    let body = Grid::new()
        .columns([GridLength::Pixel(Layout::Resources), GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .margin(Thickness::uniform(space::Card))
        .children((
            StackPanel::new()
                .spacing(space::Control)
                .children(resources),
            ScrollViewer::new()
                .grid_column(1)
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(detail),
        ));
    let status = if props.state.connected {
        props.l10n.performance_live()
    } else {
        props.l10n.performance_waiting()
    };
    page_frame(
        page_title(props.l10n.performance_title()),
        body,
        status_text(status, props.palette),
        props.palette,
    )
}
