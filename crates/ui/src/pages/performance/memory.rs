use std::rc::Rc;

use super::components::memory_processes::{participants, process_plot};
use super::resource::{OverviewChart, ResourceProps, overview};
use super::{ParticipantInteraction, PerformanceMark};
use crate::format;
use crate::theme::{radius, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::percent_plot;
use crate::widgets::text::caption;
use app_contracts::features::metrics::MemoryProcessesState;
use app_contracts::features::settings::SidebarChart;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Callback, Color, Grid, GridLength, StackPanel, TextTrimming, Thickness, TooltipExt,
    VerticalAlignment, View,
};

const COMPOSITION_HEIGHT: f64 = 48.0;
const COMPOSITION_STROKE_OPACITY: u8 = 72;

pub struct MemoryParticipants<'a> {
    pub state: &'a MemoryProcessesState,
    pub interaction: ParticipantInteraction,
    pub other_expanded: bool,
    pub toggle_other: Callback<()>,
}

fn composition(props: &ResourceProps<'_>) -> Option<View> {
    let sample = props.state.sample.as_ref()?;
    if sample.total_bytes == 0 || sample.available_bytes > sample.total_bytes {
        return None;
    }

    let label = props.l10n.performance_memory_composition();
    let used = sample.used_bytes();
    let available = sample.available_bytes;
    let details = &sample.memory_details;
    let stroke = Color {
        a: COMPOSITION_STROKE_OPACITY,
        ..props.palette.memory_chart
    };
    let used_fill = Color { a: 130, ..stroke };
    let l10n = props.l10n;
    let breakdown = details
        .modified_bytes
        .zip(details.standby_bytes)
        .zip(details.free_bytes)
        .and_then(|((modified, standby), free)| {
            let inactive = modified.checked_add(standby)?.checked_add(free)?;
            let active = sample.total_bytes.checked_sub(inactive)?;
            Some([
                (l10n.performance_in_use(), active, used_fill),
                (
                    l10n.performance_memory_modified(),
                    modified,
                    Color { a: 88, ..stroke },
                ),
                (
                    l10n.performance_memory_standby(),
                    standby,
                    Color { a: 42, ..stroke },
                ),
                (
                    l10n.performance_memory_free(),
                    free,
                    props.palette.card_fill,
                ),
            ])
        });
    let segments = breakdown.map_or_else(
        || {
            vec![
                (l10n.performance_in_use(), used, used_fill),
                (
                    l10n.performance_available(),
                    available,
                    props.palette.card_fill,
                ),
            ]
        },
        |breakdown| breakdown.into(),
    );
    let segments: Vec<_> = segments
        .into_iter()
        .filter(|(_, bytes, _)| *bytes > 0)
        .collect();
    let (columns, bar): (Vec<_>, Vec<View>) = segments
        .iter()
        .enumerate()
        .map(|(index, (label, bytes, fill))| {
            let tooltip =
                l10n.performance_memory_segment(label.clone(), format::bytes(props.units, *bytes));
            let leading_border = if index > 0 {
                space::Hairline
            } else {
                0.0
            };
            (
                GridLength::Star(*bytes as f64 / sample.total_bytes as f64),
                Border::new()
                    .grid_column(index as i32)
                    .automation_name(tooltip.clone())
                    .background(*fill)
                    .border_brush(stroke)
                    .border_thickness(Thickness::new(leading_border, 0.0, 0.0, 0.0))
                    .tooltip(tooltip)
                    .into(),
            )
        })
        .unzip();
    let legend_columns = vec![GridLength::Star(1.0); segments.len()];
    let legend: Vec<View> =
        segments
            .into_iter()
            .enumerate()
            .map(|(index, (label, bytes, fill))| {
                Grid::new()
                    .grid_column(index as i32)
                    .columns([GridLength::Auto, GridLength::Star(1.0)])
                    .column_spacing(space::Compact)
                    .children((
                        Border::new()
                            .width(space::Control)
                            .height(space::Control)
                            .corner_radius(radius::Control / 2.0)
                            .border_brush(stroke)
                            .border_thickness(Thickness::uniform(space::Hairline))
                            .vertical_alignment(VerticalAlignment::Center)
                            .background(fill),
                        caption(label.clone())
                            .grid_column(1)
                            .foreground(props.palette.secondary_text)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .tooltip(l10n.performance_memory_segment(
                                label,
                                format::bytes(props.units, bytes),
                            )),
                    ))
                    .into()
            })
            .collect();

    Some(
        StackPanel::new()
            .spacing(space::Compact)
            .children((
                caption(label.clone())
                    .margin(Thickness::xy(space::Compact, 0.0))
                    .foreground(props.palette.secondary_text),
                Border::new()
                    .mark(PerformanceMark::MemoryComposition)
                    .automation_name(label)
                    .height(COMPOSITION_HEIGHT)
                    .corner_radius(radius::Control)
                    .border_brush(stroke)
                    .border_thickness(Thickness::uniform(space::Hairline))
                    .content(Grid::new().columns(columns).children(bar)),
                Grid::new()
                    .margin(Thickness::xy(space::Compact, 0.0))
                    .columns(legend_columns)
                    .column_spacing(space::Compact)
                    .children(legend),
            ))
            .into(),
    )
}

pub fn memory_view(
    props: &ResourceProps<'_>,
    processes: Option<MemoryParticipants<'_>>,
    chart: &Rc<Chart>,
) -> View {
    let content = match processes.as_ref() {
        Some(processes) => OverviewChart {
            chart: chart.clone(),
            plot: process_plot(props, chart, processes),
            below_plot: None,
            information: Some(card().content(participants(props, processes)).into()),
        },
        None => OverviewChart {
            chart: chart.clone(),
            plot: percent_plot(
                chart,
                SidebarChart::Memory,
                &props.metrics.memory_history,
                props.cadence_ms,
                props.palette,
            ),
            below_plot: composition(props),
            information: None,
        },
    };

    overview(props, content)
}
