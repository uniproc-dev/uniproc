use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::process_chart::{
    CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER, CpuComposition, CpuParticipant, CpuPeriod,
    ProcessChartState,
};
use guinea::winui::MarkExt;
use guinea_widgets::chart::{BandInterpolation, Chart, ChartBand, HoverInfo, XSelectionEvent};
use windows_reactor::{
    Border, Callback, Component, ComponentContext, Grid, GridLength, HorizontalAlignment,
    PointerEventInfo, TextTrimming, TextWrapping, TooltipExt, VerticalAlignment, View, ViewContext,
};

use super::super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, color_f, space};
use crate::widgets::metric_chart::publish_chart;
use crate::widgets::selection::SelectionMark;
use crate::widgets::table::{ColumnSpec, Look, column_heading, table};
use crate::widgets::text::{body_strong, caption};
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
}

pub struct ProcessChartView {
    pub plot: View,
    pub information: Option<View>,
}

type CpuPoints = Vec<(u64, f32)>;

#[derive(Default)]
pub struct ProcessCpuChart {
    chart: Rc<Chart>,
    applied: Cell<Option<CpuPeriod>>,
    published: RefCell<Option<(Arc<CpuComposition>, Palette)>>,
    brushing: Rc<Cell<bool>>,
    dismissed: Cell<bool>,
    latest: Rc<RefCell<CpuPoints>>,
    frozen: Rc<RefCell<Option<CpuPoints>>>,
    viewport: Rc<Cell<Option<(f64, f64)>>>,
}

fn layer_color(composition: &CpuComposition, id: u64, palette: Palette) -> windows_reactor::Color {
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
        let composition = &props.state.composition;
        let palette = props.palette;
        if composition.period.is_none() {
            self.dismissed.set(false);
        }
        let points: Vec<_> = props
            .metrics
            .cpu_history
            .ready()
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default();
        *self.latest.borrow_mut() = points.clone();
        if composition.period.is_some() && self.frozen.borrow().is_none() && !self.dismissed.get() {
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
        if composition.period.is_none() && self.applied.get().is_some() && !self.brushing.get() {
            self.frozen.borrow_mut().take();
            self.chart.set_x_range(None);
        }
        let points = self.frozen.borrow().clone().unwrap_or(points);
        publish_chart(
            &self.chart,
            SidebarChart::Cpu,
            points,
            100.0,
            props.cadence_ms,
            palette,
            true,
            false,
        );
        let changed = self
            .published
            .borrow()
            .as_ref()
            .is_none_or(|(before, colors)| !Arc::ptr_eq(before, composition) || *colors != palette);
        if changed && !self.dismissed.get() {
            self.chart.set_bands(
                composition
                    .layers
                    .iter()
                    .map(|l| ChartBand {
                        id: l.id,
                        points: l.points.to_vec(),
                        color: color_f(layer_color(composition, l.id, palette)),
                    })
                    .collect(),
                composition.period.map(|p| (p.from, p.to)),
            );
            self.chart
                .set_band_interpolation(BandInterpolation::Monotone);
            *self.published.borrow_mut() = Some((composition.clone(), palette));
        }
        self.sync_selection(composition.period);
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
}

fn participants(props: &ProcessChartProps<'_>) -> View {
    let composition = props.state.composition.clone();
    let palette = props.palette;
    let highlighted = props.hovered;
    let label = props.l10n.performance_process_chart_executable();
    let hover = props.hover.clone();
    let gap_label = props.l10n.performance_process_unattributed();
    let rows = composition.rows.to_vec();
    let name_composition = composition.clone();
    let process = ColumnSpec::new_with_header(
        Column::Process,
        move || column_heading(label.clone(), palette, 0.0),
        220.0,
        move |row: &CpuParticipant| {
            let enter = hover.clone();
            let leave = hover.clone();
            let id = row.layer;
            let name = if row.id == CPU_UNATTRIBUTED_LAYER {
                gap_label.clone()
            } else {
                row.name.to_string()
            };
            Border::new()
                .background(if highlighted == Some(id) {
                    palette.row_hovered
                } else {
                    windows_reactor::Color::transparent()
                })
                .on_pointer_entered(move |_: PointerEventInfo| enter.call(Some(id)))
                .on_pointer_exited(move |_: PointerEventInfo| leave.call(None))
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
                            caption(name.clone())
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
    let cpu_hover = props.hover.clone();
    let cpu = ColumnSpec::new_with_header(
        Column::CpuTime,
        move || column_heading(label.clone(), palette, 0.0),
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
            linked_cell(
                caption(value)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .into(),
                row.layer,
                cpu_hover.clone(),
                highlighted,
                palette,
            )
        },
    );
    let label = props.l10n.performance_process_chart_average();
    let missing = props.l10n.performance_unavailable();
    let average_hover = props.hover.clone();
    let average = ColumnSpec::new_with_header(
        Column::Average,
        move || column_heading(label.clone(), palette, 0.0),
        105.0,
        move |row: &CpuParticipant| {
            let value = caption(
                row.average
                    .map(format::percent)
                    .unwrap_or_else(|| missing.clone()),
            )
            .horizontal_alignment(HorizontalAlignment::Right)
            .into();
            linked_cell(
                value,
                row.layer,
                average_hover.clone(),
                highlighted,
                palette,
            )
        },
    );
    table(rows, vec![process, cpu, average])
        .look(Look::standard(palette))
        .build()
}

fn linked_cell(
    content: View,
    id: u64,
    hover: Callback<Option<u64>>,
    highlighted: Option<u64>,
    palette: Palette,
) -> View {
    let leave = hover.clone();
    Border::new()
        .background(if highlighted == Some(id) {
            palette.row_hovered
        } else {
            windows_reactor::Color::transparent()
        })
        .on_pointer_entered(move |_: PointerEventInfo| hover.call(Some(id)))
        .on_pointer_exited(move |_: PointerEventInfo| leave.call(None))
        .content(content)
        .into()
}

pub fn process_chart(props: ProcessChartProps<'_>) -> ProcessChartView {
    let composition = &props.state.composition;
    props.chart.prepare(&props);
    let period = props.period.clone();
    let freeze = props.freeze.clone();
    let painted = props.chart.chart.clone();
    let brushing = props.chart.brushing.clone();
    let latest = props.chart.latest.clone();
    let frozen = props.chart.frozen.clone();
    let viewport = props.chart.viewport.clone();
    let previous = composition.period;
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
    let information = composition.period.map(|period| {
        let end = composition.window.map_or(period.to, |w| w.to);
        let title = props.l10n.performance_process_period(
            format!("{:.1}", end.saturating_sub(period.from) as f64 / 1000.0),
            format!("{:.1}", end.saturating_sub(period.to) as f64 / 1000.0),
        );
        let mut children = vec![
            body_strong(title).into(),
            Border::new()
                .mark(SelectionMark::Keeper)
                .grid_row(1)
                .content(participants(&props))
                .into(),
        ];
        if composition.exceeds_total || composition.incomplete {
            children.push(
                caption(if composition.exceeds_total {
                    props.l10n.performance_process_mismatch()
                } else {
                    props.l10n.performance_process_incomplete()
                })
                .foreground(props.palette.secondary_text)
                .text_wrapping(TextWrapping::Wrap)
                .grid_row(2)
                .into(),
            );
        }
        Grid::new()
            .mark(PerformanceMark::ProcessInspection)
            .min_height(120.0)
            .rows([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
            .row_spacing(space::Control)
            .children(children)
            .into()
    });
    ProcessChartView {
        plot: View::component::<PageLease>(LeaseInput {
            content: Border::new()
                .mark(PerformanceMark::ProcessHistory)
                .content(plot)
                .into(),
            presented: props.presented,
        }),
        information,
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
