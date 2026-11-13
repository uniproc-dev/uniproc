use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::process_chart::{
    CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER, CpuComposition, CpuParticipant, CpuPeriod,
    ProcessChartState,
};
use guinea::winui::MarkExt;
use guinea_widgets::chart::{
    Chart, ChartBand, ChartGrid, HoverInfo, Interpolation, LineChartOptions, Series,
    XSelectionEvent,
};
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, ComboBox, Component, ComponentContext, Grid, GridLength,
    HorizontalAlignment, PointerEventInfo, TextTrimming, TextWrapping, TooltipExt,
    VerticalAlignment, View, ViewContext,
};

use super::super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, color_f, radius, space};
use crate::widgets::table::{ColumnSpec, Look, column_heading, table};
use crate::widgets::text::{body_strong, caption};

pub struct ProcessChartProps<'a> {
    pub state: &'a ProcessChartState,
    pub chart: &'a ProcessCpuChart,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub period: Callback<Option<CpuPeriod>>,
    pub freeze: Callback<CpuPeriod>,
    pub interval: Callback<u64>,
    pub presented: Callback<bool>,
    pub hovered: Option<u64>,
    pub hover: Callback<Option<u64>>,
}

#[derive(Default)]
pub struct ProcessCpuChart {
    chart: Rc<Chart>,
    applied: Cell<Option<CpuPeriod>>,
    published: RefCell<Option<(Arc<CpuComposition>, Palette)>>,
    brushing: Rc<Cell<bool>>,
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
    fn prepare(
        &self,
        composition: &Arc<CpuComposition>,
        palette: Palette,
        highlighted: Option<u64>,
    ) {
        let changed = self
            .published
            .borrow()
            .as_ref()
            .is_none_or(|(before, colors)| !Arc::ptr_eq(before, composition) || *colors != palette);
        if changed {
            let mut color = color_f(palette.share_apps);
            if composition.period.is_some() {
                color.a *= 0.4;
            }
            let mut series: Vec<_> = composition
                .total
                .iter()
                .map(|points| Series {
                    points: points.to_vec(),
                    color,
                    fill: composition
                        .period
                        .is_none()
                        .then(|| color_f(palette.track_idle)),
                    interpolation: Interpolation::Linear,
                })
                .collect();
            if let Some(period) = composition.period {
                series.extend(composition.total.iter().map(|points| Series {
                    points: clip_curve(points, period),
                    color: color_f(palette.share_apps),
                    fill: None,
                    interpolation: Interpolation::Linear,
                }));
            }
            self.chart.publish(
                series,
                LineChartOptions {
                    x_window: Some(60_000),
                    live: None,
                    y_range: Some((0.0, 100.0)),
                    background: None,
                    border: None,
                    grid: Some(ChartGrid {
                        every_t: Some(5_000),
                        at_v: vec![25.0, 50.0, 75.0],
                        color: color_f(palette.divider_stroke),
                    }),
                    corner_radius: Some(radius::Control as f32),
                },
            );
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
            *self.published.borrow_mut() = Some((composition.clone(), palette));
        }
        self.chart.set_x_selection_enabled(true);
        if self.applied.get() != composition.period {
            self.applied.set(composition.period);
            self.brushing.set(false);
            self.chart
                .set_x_selection(composition.period.map(|p| (p.from, p.to)));
        }
        self.chart.set_highlighted_band(highlighted);
    }
}

fn clip_curve(points: &[(u64, f32)], period: CpuPeriod) -> Vec<(u64, f32)> {
    let mut result = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.0 < period.from || a.0 > period.to {
            continue;
        }
        if a.0 == b.0 {
            result.extend([a, b]);
            continue;
        }
        let from = a.0.max(period.from);
        let to = b.0.min(period.to);
        if from > to {
            continue;
        }
        let at = |t| (t, a.1 + (b.1 - a.1) * (t - a.0) as f32 / (b.0 - a.0) as f32);
        result.extend([at(from), at(to)]);
    }
    result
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

pub fn process_chart(props: ProcessChartProps<'_>) -> View {
    let composition = &props.state.composition;
    props
        .chart
        .prepare(composition, props.palette, props.hovered);
    let mut intervals = vec![100, 200, 500, 1000, 2000, 5000];
    if !intervals.contains(&props.state.interval_ms) {
        intervals.push(props.state.interval_ms);
        intervals.sort_unstable();
    }
    let changed = props.interval.clone();
    let interval = ComboBox::new()
        .mark(PerformanceMark::ProcessInterval)
        .items_source(
            intervals
                .iter()
                .map(|v| props.l10n.performance_process_chart_ms(v.to_string()))
                .collect::<Vec<_>>(),
        )
        .selected_index(intervals.iter().position(|&v| v == props.state.interval_ms))
        .on_selection_changed(move |i: Option<usize>| {
            if let Some(&v) = i.and_then(|i| intervals.get(i)) {
                changed.call(v);
            }
        });
    let period = props.period.clone();
    let freeze = props.freeze.clone();
    let painted = props.chart.chart.clone();
    let brushing = props.chart.brushing.clone();
    let previous = composition.period;
    let hover = props.hover.clone();
    let plot = Border::new()
        .mark(PerformanceMark::ProcessHistory)
        .grid_row(1)
        .min_width(320.0)
        .min_height(180.0)
        .content(props.chart.chart.view_with_bands(
            |_: Option<HoverInfo>| {},
            move |event: XSelectionEvent| match event {
                XSelectionEvent::Began(_) => {
                    brushing.set(true);
                    if let Some((from, to)) = painted
                        .painted_x_range()
                        .filter(|(a, b)| a.is_finite() && b.is_finite() && a < b && *b > 0.0)
                    {
                        freeze.call(CpuPeriod {
                            from: from.max(0.0).floor() as u64,
                            to: to.ceil() as u64,
                        });
                    }
                }
                XSelectionEvent::Ended((from, to)) => {
                    brushing.set(false);
                    period.call((from < to).then_some(CpuPeriod { from, to }))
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
    let axes = Grid::new()
        .grid_row(2)
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            caption(props.l10n.performance_history_start())
                .foreground(props.palette.secondary_text),
            caption(props.l10n.performance_history_end())
                .grid_column(1)
                .foreground(props.palette.secondary_text),
        ));
    let labels = Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .children((
            caption(props.l10n.performance_cpu_history()).foreground(props.palette.secondary_text),
            caption(props.l10n.performance_percent_ceiling())
                .grid_column(1)
                .foreground(props.palette.secondary_text),
        ));
    let chart = Grid::new()
        .grid_row(1)
        .rows([
            GridLength::Auto,
            GridLength::Star(1.0).min(180.0),
            GridLength::Auto,
        ])
        .row_spacing(space::Compact)
        .children((labels, plot, axes));
    let selected = composition.period.is_some();
    let mut children: Vec<View> = vec![
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto])
            .children((
                caption(props.l10n.performance_process_chart_interval())
                    .foreground(props.palette.secondary_text),
                Border::new().grid_column(1).content(interval),
            ))
            .into(),
        chart.into(),
    ];
    if let Some(period) = composition.period {
        let clear = props.period.clone();
        let end = composition.window.map_or(period.to, |w| w.to);
        let title = props.l10n.performance_process_period(
            format!("{:.1}", end.saturating_sub(period.from) as f64 / 1000.0),
            format!("{:.1}", end.saturating_sub(period.to) as f64 / 1000.0),
        );
        children.push(
            Grid::new()
                .grid_row(2)
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    body_strong(title),
                    Button::new()
                        .mark(PerformanceMark::ProcessClear)
                        .grid_column(1)
                        .style(ButtonStyle::Subtle)
                        .on_click(move || clear.call(None))
                        .content(caption(props.l10n.performance_process_clear())),
                ))
                .into(),
        );
        children.push(
            Border::new()
                .mark(PerformanceMark::ProcessInspection)
                .grid_row(3)
                .min_height(120.0)
                .content(participants(&props))
                .into(),
        );
        if composition.exceeds_total || composition.incomplete {
            children.push(
                caption(if composition.exceeds_total {
                    props.l10n.performance_process_mismatch()
                } else {
                    props.l10n.performance_process_incomplete()
                })
                .foreground(props.palette.secondary_text)
                .text_wrapping(TextWrapping::Wrap)
                .grid_row(4)
                .into(),
            );
        }
    } else {
        children.push(
            caption(props.l10n.performance_process_select_period())
                .foreground(props.palette.secondary_text)
                .text_wrapping(TextWrapping::Wrap)
                .grid_row(2)
                .into(),
        );
    }
    let content = Grid::new()
        .rows([
            GridLength::Auto,
            if selected {
                GridLength::Star(1.3).min(205.0)
            } else {
                GridLength::Star(1.0).min(205.0)
            },
            GridLength::Auto,
            if selected {
                GridLength::Star(1.0).min(120.0)
            } else {
                GridLength::Pixel(0.0)
            },
            GridLength::Auto,
        ])
        .row_spacing(space::Control)
        .children(children);
    View::component::<PageLease>(LeaseInput {
        content: content.into(),
        presented: props.presented,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_compositions_do_not_echo_an_old_range_into_an_uncommitted_brush() {
        let chart = ProcessCpuChart::default();
        let live = Arc::new(CpuComposition {
            total: Arc::from([Arc::from([(1, 10.0), (100, 30.0)])]),
            ..Default::default()
        });
        let palette = Palette::of(windows_reactor::ColorScheme::Dark);
        chart.prepare(&live, palette, None);
        chart.chart.set_x_selection(Some((10, 20)));
        chart.prepare(&Arc::new((*live).clone()), palette, None);
        assert_eq!(chart.chart.x_selection(), Some((10, 20)));
        let committed = Arc::new(CpuComposition {
            period: Some(CpuPeriod { from: 10, to: 20 }),
            ..(*live).clone()
        });
        chart.prepare(&committed, palette, None);
        chart.prepare(&live, palette, None);
        assert_eq!(chart.chart.x_selection(), None);
    }
}
