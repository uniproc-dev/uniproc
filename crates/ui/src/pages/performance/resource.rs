use std::rc::Rc;

use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, ColorScheme, Grid, GridLength, HorizontalAlignment, ScrollBarVisibility, ScrollViewer,
    StackPanel, TextTrimming, Thickness, VerticalAlignment, View,
};

use super::PerformanceMark;
use super::components::statistics;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::{ChartGradient, ChartMetric, plot_surface};
use crate::widgets::text::{caption, text, title};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const ChartMinHeight: f64 = 180.0;
    const ChartWithCompositionMinHeight: f64 = 96.0;
    const ChartMinWidth: f64 = 320.0;
    const InformationMinHeight: f64 = 184.0;
    const InformationMaxHeight: f64 = 200.0;
}

pub struct ResourceProps<'a> {
    pub state: &'a PerformanceState,
    pub metrics: &'a MetricsState,
    pub selected: Resource,
    pub l10n: &'a L10n,
    pub scheme: ColorScheme,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub show_temperature_values: bool,
}

pub struct OverviewChart {
    pub chart: Rc<Chart>,
    pub plot: View,
    pub below_plot: Option<View>,
    pub information: Option<View>,
}
fn label(props: &ResourceProps<'_>, resource: Resource) -> String {
    match resource {
        Resource::Cpu => props.l10n.performance_cpu(),
        Resource::Memory => props.l10n.performance_memory(),
        Resource::Disk(_) => props.l10n.performance_disk(),
    }
}

fn identity(props: &ResourceProps<'_>) -> String {
    let Some(sample) = &props.state.sample else {
        return String::new();
    };

    match props.selected {
        Resource::Cpu => sample.cpu_name.as_deref().unwrap_or_default().to_owned(),
        Resource::Memory => {
            let installed = sample
                .memory_details
                .installed_bytes
                .unwrap_or(sample.total_bytes);
            let capacity = (installed > 0)
                .then(|| format::bytes(props.units, installed))
                .unwrap_or_default();

            match sample.memory_details.memory_type.as_deref() {
                Some(kind) if !capacity.is_empty() => props
                    .l10n
                    .performance_memory_installed(capacity, kind.to_owned()),
                _ => capacity,
            }
        }
        Resource::Disk(_) => String::new(),
    }
}

pub(super) fn chart_card(chart: &Rc<Chart>, plot: View, fill: ChartGradient) -> View {
    card().content(plot_surface(chart, plot, Some(fill))).into()
}

pub(super) fn overview(props: &ResourceProps<'_>, chart_content: OverviewChart) -> View {
    let (chart_title, ceiling, kind) = match props.selected {
        Resource::Cpu => (
            props.l10n.performance_cpu_history(),
            props.l10n.performance_percent_ceiling(),
            SidebarChart::Cpu,
        ),
        Resource::Memory => (
            props.l10n.performance_memory_history(),
            props
                .state
                .sample
                .as_ref()
                .filter(|sample| sample.total_bytes > 0)
                .map_or_else(
                    || props.l10n.performance_unavailable(),
                    |sample| format::bytes(props.units, sample.total_bytes),
                ),
            SidebarChart::Memory,
        ),
        Resource::Disk(_) => unreachable!("disk has its own overview chart"),
    };

    let label_margin = Thickness::xy(space::Compact, 0.0);
    let history_axis = Grid::new()
        .margin(label_margin)
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            caption(props.l10n.performance_history_start())
                .foreground(props.palette.secondary_text),
            caption(props.l10n.performance_history_end())
                .grid_column(1)
                .foreground(props.palette.secondary_text),
        ));
    let plot_height = if chart_content.below_plot.is_some() {
        Layout::ChartWithCompositionMinHeight
    } else {
        Layout::ChartMinHeight
    };
    let chart = Grid::new()
        .mark(PerformanceMark::OverviewPlotRegion)
        .rows([
            GridLength::Auto,
            GridLength::Star(1.0).min(plot_height),
            GridLength::Auto,
        ])
        .min_width(Layout::ChartMinWidth)
        .row_spacing(space::Compact)
        .children((
            Grid::new()
                .margin(label_margin)
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    caption(chart_title).foreground(props.palette.secondary_text),
                    caption(ceiling)
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
            Border::new().grid_row(1).content(chart_card(
                &chart_content.chart,
                chart_content.plot,
                ChartMetric::Usage(kind).gradient(props.scheme),
            )),
            StackPanel::new()
                .grid_row(2)
                .spacing(space::Compact)
                .children(
                    std::iter::once(history_axis.into())
                        .chain(chart_content.below_plot)
                        .collect::<Vec<View>>(),
                ),
        ));
    let information = chart_content.information.unwrap_or_else(|| {
        card()
            .content(
                Border::new()
                    .padding(Thickness::xy(space::Header, space::Control))
                    .content(
                        ScrollViewer::new()
                            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .content(statistics(props)),
                    ),
            )
            .into()
    });

    let body = Grid::new()
        .mark(PerformanceMark::OverviewBody)
        .rows([
            GridLength::Star(3.0),
            GridLength::Star(1.0)
                .min(Layout::InformationMinHeight)
                .max(Layout::InformationMaxHeight),
        ])
        .row_spacing(space::Compact)
        .children((chart, Border::new().grid_row(1).content(information)));

    resource_view(props, body.into())
}

fn titled(props: &ResourceProps<'_>, content: View) -> Grid {
    let title = Grid::new()
        .margin(Thickness::xy(space::Compact, 0.0))
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            title(label(props, props.selected)),
            text(identity(props))
                .grid_column(1)
                .foreground(props.palette.secondary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::new(0.0, 0.0, 0.0, space::Compact))
                .text_trimming(TextTrimming::CharacterEllipsis),
        ));

    Grid::new()
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .row_spacing(space::Compact)
        .children((title, Border::new().grid_row(1).content(content)))
}

pub(super) fn resource_view(props: &ResourceProps<'_>, content: View) -> View {
    titled(props, content).mark(PerformanceMark::Details).into()
}
