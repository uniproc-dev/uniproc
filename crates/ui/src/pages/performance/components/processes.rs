use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use windows_reactor::Color;

use app_contracts::features::process_chart::{
    CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER, CpuComposition, CpuParticipant, CpuPeriod,
    ProcessChartState,
};
use guinea::winui::MarkExt;
use guinea_widgets::chart::{
    BandInterpolation, Chart, ChartBand, HoverInfo, Interpolation, Series, XSelectionEvent,
};
use windows_reactor::{
    Border, Callback, Component, ComponentContext, Grid, GridLength, HorizontalAlignment,
    PointerEventInfo, TextTrimming, Thickness, TooltipExt, VerticalAlignment, View, ViewContext,
};

use super::super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, color_f, opacity, size, space};
use crate::widgets::metric_chart::publish_chart;
use crate::widgets::selection::SelectionMark;
use crate::widgets::table::{ColumnSpec, Look, heading_frame, heading_label, table};
use crate::widgets::table_cell::cell_text;
use crate::widgets::text::caption;
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::settings::SidebarChart;

pub struct ProcessChartProps<'a> {
    pub state: &'a ProcessChartState,
    pub chart: &'a ProcessCpuChart,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub period: Callback<Option<CpuPeriod>>,
    pub freeze: Callback<CpuPeriod>,
    pub metrics: &'a MetricsState,
    pub cadence_ms: u64,
    pub presented: Callback<bool>,
    pub hovered: Option<u64>,
    pub hover: Callback<Option<u64>>,
    pub context: Callback<(u64, PointerEventInfo)>,
    pub chart_context: Callback<PointerEventInfo>,
}

use super::super::resource::OverviewChart;

type CpuPoints = Vec<(u64, f32)>;

#[derive(Default)]
pub struct ProcessCpuChart {
    chart: Rc<Chart>,
    applied: Cell<Option<CpuPeriod>>,
    published: RefCell<Option<(Arc<CpuComposition>, Palette, Option<CpuPeriod>)>>,
    brushing: Rc<Cell<bool>>,
    dismissed: Cell<bool>,
    latest: Rc<RefCell<CpuPoints>>,
    frozen: Rc<RefCell<Option<CpuPoints>>>,
    viewport: Rc<Cell<Option<(f64, f64)>>>,
}

fn layer_color(composition: &CpuComposition, id: u64, palette: Palette) -> Color {
    match id {
        CPU_OTHER_LAYER => palette.tertiary_text,
        CPU_UNATTRIBUTED_LAYER => palette.secondary_text,
        _ => {
            palette.hues[composition
                .layers
                .iter()
                .position(|l| l.id == id)
                .unwrap_or(0)
                % palette.hues.len()]
        }
    }
}

impl ProcessCpuChart {
    pub fn clear(&self) {
        self.dismissed.set(true);
        self.brushing.set(false);
        self.frozen.borrow_mut().take();
        self.viewport.set(None);
        self.applied.set(None);
        self.chart.set_x_selection(None);
        self.chart.set_x_range(None);
        self.chart.set_bands(Vec::new(), None);
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen.borrow().is_some()
    }

    fn prepare(&self, props: &ProcessChartProps<'_>) {
        self.chart.set_x_selection_gutter(space::SelectionGutter);
        let composition = &props.state.composition;
        let palette = props.palette;
        let selected = props.state.selected_period;

        if selected.is_none() && !self.brushing.get() {
            self.dismissed.set(false);
        }

        let points: Vec<_> = props
            .metrics
            .cpu_history
            .ready()
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default();
        *self.latest.borrow_mut() = points.clone();

        if selected.is_some() && self.frozen.borrow().is_none() && !self.dismissed.get() {
            *self.frozen.borrow_mut() = Some(
                composition
                    .total
                    .iter()
                    .flat_map(|p| p.iter().copied())
                    .collect(),
            );

            if let Some(window) = composition.window {
                self.chart
                    .set_x_range(Some((window.from as f64, window.to as f64)));
            }
        }

        if selected.is_none() && self.applied.get().is_some() && !self.brushing.get() {
            self.frozen.borrow_mut().take();
            self.chart.set_x_range(None);
        }

        let points = self.frozen.borrow().clone().unwrap_or(points);
        let clip = selected.filter(|_| !self.dismissed.get());
        self.chart.set_series_x_clip(0, None);

        for index in 1..=composition.layers.len() {
            self.chart
                .set_series_x_clip(index, clip.map(|p| (p.from, p.to)));
        }

        let overlays = if self.dismissed.get() {
            Vec::new()
        } else {
            composition
                .layers
                .iter()
                .map(|layer| {
                    let mut color = color_f(layer_color(composition, layer.id, palette));

                    if props.hovered.is_some_and(|id| id != layer.id) {
                        color.a *= 0.25;
                    }
                    Series {
                        color,
                        fill: None,
                        interpolation: Interpolation::Monotone,
                        points: layer
                            .points
                            .iter()
                            .map(|&(at, _, upper)| (at, upper))
                            .collect(),
                    }
                })
                .collect()
        };

        publish_chart(
            &self.chart,
            SidebarChart::Cpu,
            points,
            100.0,
            props.cadence_ms,
            palette,
            true,
            false,
            overlays,
        );

        let changed =
            self.published
                .borrow()
                .as_ref()
                .is_none_or(|(before, colors, before_clip)| {
                    !Arc::ptr_eq(before, composition) || *colors != palette || *before_clip != clip
                });

        if changed && !self.dismissed.get() {
            self.chart.set_bands(
                composition
                    .layers
                    .iter()
                    .map(|l| ChartBand {
                        id: l.id,
                        points: l.points.to_vec(),
                        color: {
                            let mut color = color_f(layer_color(composition, l.id, palette));
                            color.a = f32::from(opacity::ChartFill) / 255.0;
                            color
                        },
                    })
                    .collect(),
                clip.map(|p| (p.from, p.to)),
            );

            self.chart
                .set_band_interpolation(BandInterpolation::Monotone);
            *self.published.borrow_mut() = Some((composition.clone(), palette, clip));
        }

        self.sync_selection(selected);
        self.chart.set_highlighted_band(props.hovered);
    }

    fn sync_selection(&self, period: Option<CpuPeriod>) {
        self.chart.set_x_selection_enabled(true);

        if !self.dismissed.get() && self.applied.get() != period {
            self.applied.set(period);
            self.brushing.set(false);
            self.chart.set_x_selection(period.map(|p| (p.from, p.to)));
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

fn heading(label: String, palette: Palette, alignment: HorizontalAlignment) -> View {
    heading_frame()
        .height(size::TableHeader - space::Control)
        .children((heading_label(label, palette)
            .horizontal_alignment(alignment)
            .vertical_alignment(VerticalAlignment::Bottom),))
        .into()
}

fn percentage_cell(content: View, label: &str, maximum: &str) -> View {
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
    let highlighted = props.hovered;
    let label = props.l10n.performance_process_chart_executable();
    let hover = props.hover.clone();
    let gap_label = props.l10n.performance_process_unattributed();
    let rows = composition.rows.to_vec();
    let highlighted_rows = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| highlighted == Some(row.layer))
        .map(|(index, _)| index..index + 1)
        .collect();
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

            Border::new()
                .content(
                    Grid::new()
                        .columns([GridLength::Pixel(10.0), GridLength::Star(1.0)])
                        .column_spacing(space::Control)
                        .children((
                            Border::new()
                                .height(8.0)
                                .width(8.0)
                                .corner_radius(2.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .background(layer_color(&name_composition, id, palette)),
                            cell_text(name.clone())
                                .foreground(palette.primary_text)
                                .grid_column(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .tooltip(if row.image.is_empty() {
                                    name
                                } else {
                                    row.image.to_string()
                                }),
                        )),
                )
                .into()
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

    let layers: Vec<_> = rows.iter().map(|row| row.layer).collect();
    let targets: Vec<_> = rows.iter().map(|row| row.id).collect();
    let context = props.context.clone();

    table(rows, vec![process, cpu, average, peak])
        .look(Look {
            selected: palette.row_hovered,
            ..Look::standard(palette)
        })
        .selected_spans(highlighted_rows)
        .on_hover(move |index: Option<usize>| {
            hover.call(index.and_then(|index| layers.get(index).copied()))
        })
        .on_context(move |(index, event): (usize, PointerEventInfo)| {
            if let Some(&id) = targets
                .get(index)
                .filter(|&&id| id != CPU_UNATTRIBUTED_LAYER)
            {
                context.call((id, event));
            }
        })
        .build()
}

pub fn process_chart(props: ProcessChartProps<'_>) -> OverviewChart {
    let composition = &props.state.composition;
    props.chart.prepare(&props);
    let period = props.period.clone();
    let freeze = props.freeze.clone();
    let painted = props.chart.chart.clone();
    let brushing = props.chart.brushing.clone();
    let latest = props.chart.latest.clone();
    let frozen = props.chart.frozen.clone();
    let viewport = props.chart.viewport.clone();
    let previous = props.state.selected_period;
    let hover = props.hover.clone();
    let plot =
        Border::new()
            .mark(SelectionMark::Keeper)
            .content(props.chart.chart.view_with_bands(
                |_: Option<HoverInfo>| {},
                move |event: XSelectionEvent| match event {
                    XSelectionEvent::Began(_) => {
                        brushing.set(true);

                        if frozen.borrow().is_none() {
                            *frozen.borrow_mut() = Some(latest.borrow().clone());
                        }

                        if let Some((from, to)) = painted
                            .painted_x_range()
                            .filter(|(a, b)| a.is_finite() && b.is_finite() && a < b && *b > 0.0)
                        {
                            viewport.set(Some((from, to)));
                            freeze.call(CpuPeriod {
                                from: from.max(0.0).floor() as u64,
                                to: to.ceil() as u64,
                            });
                        }
                    }
                    XSelectionEvent::Ended((from, to)) => {
                        painted.set_x_range(viewport.get());
                        brushing.set(false);
                        period.call((from < to).then_some(CpuPeriod { from, to }));
                    }
                    XSelectionEvent::Cleared => {
                        brushing.set(false);
                        period.call(None);
                    }
                    XSelectionEvent::Cancelled if brushing.replace(false) => period.call(previous),
                    _ => {}
                },
                move |id: Option<u64>| hover.call(id),
            ));
    let period_label = props.state.selected_period.map(|period| {
        let end = composition.window.map_or(period.to, |w| w.to);
        props.l10n.performance_process_period(
            format!("{:.1}", end.saturating_sub(period.from) as f64 / 1000.0),
            format!("{:.1}", end.saturating_sub(period.to) as f64 / 1000.0),
        )
    });

    let information = (props.state.persistent || composition.period.is_some()).then(|| {
        Border::new()
            .mark(PerformanceMark::ProcessInspection)
            .margin(Thickness::new(0.0, -space::Compact, 0.0, 0.0))
            .content(
                Border::new()
                    .mark(SelectionMark::Keeper)
                    .content(participants(&props)),
            )
            .into()
    });
    OverviewChart {
        plot: View::component::<PageLease>(LeaseInput {
            content: Border::new()
                .mark(PerformanceMark::ProcessHistory)
                .on_pointer_pressed(move |event: PointerEventInfo| {
                    if event.is_right_button_pressed {
                        props.chart_context.call(event);
                    }
                })
                .content(plot)
                .into(),
            presented: props.presented,
        }),
        information,
        period_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_updates_preserve_a_native_brush_and_dismissal_cannot_restore_an_old_period() {
        let chart = ProcessCpuChart::default();
        chart.sync_selection(None);
        chart.chart.set_x_selection(Some((10, 20)));
        chart.sync_selection(None);
        assert_eq!(chart.chart.x_selection(), Some((10, 20)));
        let period = Some(CpuPeriod { from: 10, to: 20 });
        chart.sync_selection(period);
        chart.clear();
        chart.sync_selection(period);
        assert_eq!(chart.chart.x_selection(), None);
    }
}
