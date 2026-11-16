use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::ByteUnits;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, Orientation, ScrollBarVisibility, ScrollViewer,
    StackPanel, TextTrimming, Thickness, VerticalAlignment, View,
};

use super::PerformanceMark;
use super::components::{statistics, temperatures};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, space};
use crate::widgets::text::{body_medium, caption, title};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const ChartMinHeight: f64 = 180.0;
    const ChartMinWidth: f64 = 320.0;
    const InformationMinHeight: f64 = 200.0;
    const TitleGap: f64 = 6.0;
    const GraphLabelGap: f64 = 2.0;
}

pub struct ResourceProps<'a> {
    pub state: &'a PerformanceState,
    pub metrics: &'a MetricsState,
    pub selected: Resource,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub show_temperature_values: bool,
}

pub struct OverviewChart {
    pub plot: View,
    pub information: Option<View>,
    pub period_label: Option<String>,
}
fn label(props: &ResourceProps<'_>, resource: Resource) -> String {
    match resource {
        Resource::Cpu => props.l10n.performance_cpu(),
        Resource::Memory => props.l10n.performance_memory(),
    }
}

fn identity(props: &ResourceProps<'_>) -> String {
    let Some(sample) = &props.state.sample else {
        return String::new();
    };

    match props.selected {
        Resource::Cpu => sample.cpu_name.as_deref().unwrap_or_default().to_owned(),
        Resource::Memory => {
            if sample.total_bytes > 0 {
                format::bytes(props.units, sample.total_bytes)
            } else {
                String::new()
            }
        }
    }
}

fn framed_plot(plot: View, gutter: f64, palette: Palette) -> View {
    Grid::new()
        .min_height(Layout::ChartMinHeight)
        .min_width(Layout::ChartMinWidth)
        .children((
            Border::new()
                .corner_radius(radius::Control)
                .border_brush(palette.divider_stroke)
                .border_thickness(Thickness::uniform(space::Hairline)),
            Border::new()
                .margin(Thickness::new(
                    space::Hairline - gutter,
                    space::Hairline,
                    space::Hairline - gutter,
                    space::Hairline,
                ))
                .content(plot),
        ))
        .into()
}
pub(super) fn overview(
    props: &ResourceProps<'_>,
    chart_content: OverviewChart,
    gutter: f64,
) -> View {
    let chart_title = match props.selected {
        Resource::Cpu => props.l10n.performance_cpu_history(),
        Resource::Memory => props.l10n.performance_memory_history(),
    };

    let chart = Grid::new()
        .rows([
            GridLength::Auto,
            GridLength::Star(1.0).min(Layout::ChartMinHeight),
            GridLength::Auto,
        ])
        .row_spacing(Layout::GraphLabelGap)
        .children((
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    caption(chart_title).foreground(props.palette.secondary_text),
                    caption(props.l10n.performance_percent_ceiling())
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
            Border::new().grid_row(1).content(framed_plot(
                chart_content.plot.clone(),
                gutter,
                props.palette,
            )),
            Grid::new()
                .grid_row(2)
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(space::Header)
                        .children(
                            std::iter::once(
                                caption(props.l10n.performance_history_start())
                                    .foreground(props.palette.secondary_text)
                                    .into(),
                            )
                            .chain(chart_content.period_label.clone().map(|label| {
                                caption(label)
                                    .foreground(props.palette.secondary_text)
                                    .into()
                            }))
                            .collect::<Vec<View>>(),
                        ),
                    caption(props.l10n.performance_history_end())
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
        ));
    let inspection = chart_content.information;
    let selected = inspection.is_some();
    let information: View = if let Some(inspection) = inspection {
        inspection
    } else if props.selected == Resource::Cpu {
        Border::new()
            .padding(Thickness::new(0.0, space::Header, 0.0, space::Card))
            .content(statistics(props))
            .into()
    } else {
        StackPanel::new()
            .spacing(space::Section)
            .children((statistics(props), temperatures(props)))
            .into()
    };

    Grid::new()
        .mark(PerformanceMark::OverviewBody)
        .rows([
            GridLength::Star(1.3),
            if props.selected == Resource::Cpu {
                GridLength::Star(1.0).min(Layout::InformationMinHeight)
            } else {
                GridLength::Auto
            },
        ])
        .row_spacing(space::Control)
        .children((
            chart,
            Border::new().grid_row(1).content(if selected {
                information
            } else {
                ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(information)
                    .into()
            }),
        ))
        .into()
}

pub(super) fn resource_view(props: &ResourceProps<'_>, content: View) -> View {
    let title = Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            title(label(&props, props.selected)),
            body_medium(identity(&props))
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .text_trimming(TextTrimming::CharacterEllipsis),
        ));

    Grid::new()
        .mark(PerformanceMark::Details)
        .margin(Thickness::new(0.0, 0.0, space::Card, 0.0))
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .row_spacing(Layout::TitleGap)
        .children((title, Border::new().grid_row(1).content(content)))
        .into()
}
