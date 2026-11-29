use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use windows_reactor::Color;

use app_contracts::features::process_chart::{
    CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER, CpuComposition, CpuParticipant, ProcessChartState,
};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Callback, Component, ComponentContext, Grid, GridLength, HorizontalAlignment,
    PointerEventInfo, TextTrimming, Thickness, TooltipExt, VerticalAlignment, View, ViewContext,
};

use super::super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, size, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::publish_chart;
use crate::widgets::selection::SelectionMark;
use crate::widgets::table::{ColumnSpec, heading_frame, heading_label};
use crate::widgets::table_cell::cell_text;
use crate::widgets::text::caption;
use app_contracts::features::settings::SidebarChart;

pub struct ProcessChartProps<'a> {
    pub state: &'a ProcessChartState,
    pub chart: &'a ProcessCpuChart,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub cadence_ms: u64,
    pub presented: Callback<bool>,
    pub hovered: Option<u64>,
    pub hover: Callback<Option<u64>>,
    pub context: Callback<(u64, PointerEventInfo)>,
    pub other_expanded: bool,
    pub toggle_other: Callback<()>,
}

use super::super::resource::OverviewChart;
use super::participant_plot::{band_view, render_layers};
use super::participant_table::{ParticipantInteraction, other_processes_button, participant_table};

#[derive(Default)]
pub struct ProcessCpuChart {
    chart: Rc<Chart>,
    active: Cell<bool>,
    presented: RefCell<Option<Callback<bool>>>,
    published: RefCell<Option<(Arc<CpuComposition>, Palette)>>,
}

fn layer_color(composition: &CpuComposition, id: u64, palette: Palette) -> Color {
    let index = composition.layers.iter().position(|layer| layer.id == id);
    super::participant_plot::layer_color(palette, index.unwrap_or(0), id)
}

impl ProcessCpuChart {
    pub fn set_active(&self, active: bool) {
        self.chart.set_active(active);
        if self.active.replace(active) != active
            && let Some(presented) = self.presented.borrow().as_ref()
        {
            presented.call(active);
        }
    }

    fn prepare(&self, props: &ProcessChartProps<'_>) {
        *self.presented.borrow_mut() = Some(props.presented.clone());
        let composition = &props.state.composition;
        let palette = props.palette;

        let points = composition
            .total
            .iter()
            .flat_map(|segment| segment.iter().copied())
            .collect();
        let changed = self
            .published
            .borrow()
            .as_ref()
            .is_none_or(|(before, colors)| !Arc::ptr_eq(before, composition) || *colors != palette);
        let overlays = render_layers(
            &self.chart,
            composition
                .layers
                .iter()
                .map(|layer| (layer.id, layer.points.as_ref())),
            palette,
            props.hovered,
            changed,
        );

        publish_chart(
            &self.chart,
            SidebarChart::Cpu,
            points,
            100.0,
            props.cadence_ms,
            palette,
            radius::Card,
            overlays,
        );

        if changed {
            *self.published.borrow_mut() = Some((composition.clone(), palette));
        }
    }
}

#[derive(Clone, PartialEq)]
struct LeaseInput {
    content: View,
    presented: Callback<bool>,
}
struct PageLease(Callback<bool>);
impl Drop for PageLease {
    fn drop(&mut self) {
        self.0.call(false);
    }
}
impl Component for PageLease {
    type Input = LeaseInput;
    type Message = ();

    fn create(input: &LeaseInput, _: &ComponentContext<Self>) -> Self {
        input.presented.call(true);

        Self(input.presented.clone())
    }
    fn input_changed(&mut self, input: &LeaseInput, _: &ComponentContext<Self>) {
        self.0 = input.presented.clone();
    }
    fn update(&mut self, _: (), _: &ComponentContext<Self>) {}
    fn view(&self, input: &LeaseInput, _: &mut ViewContext<Self>) -> View {
        input.content.clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, guinea::Mark)]
enum Column {
    Process,
    CpuTime,
    Average,
    Peak,
}

pub(super) fn heading(label: String, palette: Palette, alignment: HorizontalAlignment) -> View {
    heading_frame()
        .height(size::TableHeader - space::Control)
        .children((heading_label(label, palette)
            .horizontal_alignment(alignment)
            .vertical_alignment(VerticalAlignment::Bottom),))
        .into()
}

pub(super) fn percentage_cell(content: View, label: &str, maximum: &str) -> View {
    Grid::new()
        .children((
            caption(label).opacity(0.0),
            caption(maximum).opacity(0.0),
            content,
        ))
        .into()
}

fn percentage_column(
    id: Column,
    label: String,
    tooltip: String,
    l10n: &L10n,
    palette: Palette,
    reading: fn(&CpuParticipant) -> Option<f32>,
) -> ColumnSpec<CpuParticipant, Column> {
    let cell_label = label.clone();
    let maximum = l10n.performance_process_at_least(format::percent(100.0));
    let cell_maximum = maximum.clone();
    let missing = l10n.performance_unavailable();
    let l10n = l10n.clone();

    ColumnSpec::new_with_header(
        id,
        move || {
            percentage_cell(
                heading(label.clone(), palette, HorizontalAlignment::Right)
                    .tooltip(tooltip.clone()),
                &label,
                &maximum,
            )
        },
        0.0,
        move |row: &CpuParticipant| {
            let value = reading(row)
                .map(format::percent)
                .map(|value| {
                    if row.complete {
                        value
                    } else {
                        l10n.performance_process_at_least(value)
                    }
                })
                .unwrap_or_else(|| missing.clone());

            percentage_cell(
                cell_text(value)
                    .foreground(palette.primary_text)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .into(),
                &cell_label,
                &cell_maximum,
            )
        },
    )
    .auto()
}

fn participants(props: &ProcessChartProps<'_>) -> View {
    let composition = props.state.composition.clone();
    let palette = props.palette;
    let label = props.l10n.performance_process_chart_executable();
    let gap_label = props.l10n.performance_process_unattributed();
    let (other_rows, mut rows): (Vec<_>, Vec<_>) = composition
        .rows
        .iter()
        .cloned()
        .partition(|row| row.id != CPU_OTHER_LAYER && row.layer == CPU_OTHER_LAYER);
    let count = other_rows.len();
    if props.other_expanded
        && let Some(index) = rows.iter().position(|row| row.id == CPU_OTHER_LAYER)
    {
        rows.splice(index + 1..index + 1, other_rows);
    }

    let other_label = props.l10n.performance_cpu_other_processes(count as i64);
    let other_tip = props.l10n.performance_cpu_other_processes_tip();
    let expanded = props.other_expanded;
    let toggle_other = props.toggle_other.clone();
    let name_composition = composition.clone();
    let process = ColumnSpec::new_with_header(
        Column::Process,
        move || heading(label.clone(), palette, HorizontalAlignment::Left),
        220.0,
        move |row: &CpuParticipant| {
            let id = row.layer;
            let name = if row.id == CPU_UNATTRIBUTED_LAYER {
                gap_label.clone()
            } else {
                row.name.to_string()
            };

            let (cell, tip): (View, _) = if row.id == CPU_OTHER_LAYER {
                (
                    other_processes_button(
                        other_label.clone(),
                        expanded,
                        toggle_other.clone(),
                        PerformanceMark::CpuOtherProcesses,
                    ),
                    other_tip.clone(),
                )
            } else {
                let tip = if row.image.is_empty() {
                    name.clone()
                } else {
                    row.image.to_string()
                };
                (
                    cell_text(name)
                        .foreground(palette.primary_text)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .into(),
                    tip,
                )
            };
            let indent = if row.id != row.layer {
                space::Cell
            } else {
                0.0
            };

            Border::new()
                .content(
                    Grid::new()
                        .margin(Thickness::new(indent, 0.0, 0.0, 0.0))
                        .columns([GridLength::Pixel(10.0), GridLength::Star(1.0)])
                        .column_spacing(space::Control)
                        .children((
                            Border::new()
                                .height(8.0)
                                .width(8.0)
                                .corner_radius(2.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .background(layer_color(&name_composition, id, palette)),
                            Border::new().grid_column(1).content(cell),
                        )),
                )
                .tooltip(tip)
        },
    )
    .fill();
    let label = props.l10n.performance_process_cpu_time();
    let missing = props.l10n.performance_unavailable();
    let seconds = props.l10n.clone();
    let cpu = ColumnSpec::new_with_header(
        Column::CpuTime,
        move || heading(label.clone(), palette, HorizontalAlignment::Right),
        115.0,
        move |row: &CpuParticipant| {
            let value = row
                .cpu_ms
                .map(|ms| seconds.performance_process_seconds(format!("{:.2}", ms / 1000.0)))
                .map(|v| {
                    if row.complete {
                        v
                    } else {
                        seconds.performance_process_at_least(v)
                    }
                })
                .unwrap_or_else(|| missing.clone());

            cell_text(value)
                .foreground(palette.primary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .into()
        },
    );

    let average = percentage_column(
        Column::Average,
        props.l10n.performance_process_chart_average(),
        props.l10n.performance_process_chart_average_tip(),
        props.l10n,
        palette,
        |row| row.average,
    );

    let peak = percentage_column(
        Column::Peak,
        props.l10n.performance_process_chart_peak(),
        props.l10n.performance_process_chart_peak_tip(),
        props.l10n,
        palette,
        |row| row.peak,
    );

    participant_table(
        rows,
        vec![process, cpu, average, peak],
        palette,
        ParticipantInteraction {
            hovered: props.hovered,
            hover: props.hover.clone(),
            context: props.context.clone(),
        },
        |row| (row.id, row.layer),
    )
}

pub fn process_chart(props: ProcessChartProps<'_>) -> OverviewChart {
    props.chart.prepare(&props);

    let plot = band_view(&props.chart.chart, props.hover.clone());
    let information = card().mark(PerformanceMark::ProcessInspection).content(
        Border::new()
            .mark(SelectionMark::Keeper)
            .content(participants(&props)),
    );

    OverviewChart {
        chart: props.chart.chart.clone(),
        plot: View::component::<PageLease>(LeaseInput {
            content: Border::new()
                .mark(PerformanceMark::ProcessHistory)
                .content(plot)
                .into(),
            presented: props.presented,
        }),
        below_plot: None,
        information: Some(information.into()),
    }
}
