use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use app_contracts::features::process_chart::{
    CpuCell, CpuColorMetric, CpuInspection, CpuPeriod, CpuStatistics, ProcessChartState,
};
use guinea::winui::MarkExt;
use guinea_widgets::chart::{
    Chart, HoverInfo, Interpolation, LineChartOptions, Series, XSelectionEvent,
};
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, ComboBox, Component, ComponentContext, Grid,
    GridLength, HorizontalAlignment, InputModifiers, Orientation, PointerEventInfo, StackPanel,
    TextTrimming, Thickness, TooltipExt, View, ViewContext,
};

use super::super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, accent_color, color_f, space};
use crate::widgets::text::{body_strong, caption};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Columns: usize = 32;
    const CellHeight: f64 = 20.0;
    const Gap: f64 = 3.0;
    const Intervals: [u64; 6] = [100, 200, 500, 1000, 2000, 5000];
}

pub struct ProcessChartProps<'a> {
    pub state: &'a ProcessChartState,
    pub chart: &'a ProcessCpuChart,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub select: Callback<Vec<u64>>,
    pub period: Callback<Option<CpuPeriod>>,
    pub interval: Callback<u64>,
    pub metric: CpuColorMetric,
    pub select_metric: Callback<CpuColorMetric>,
    pub show_all: bool,
    pub toggle_all: Callback<()>,
    pub presented: Callback<bool>,
}

#[derive(Default)]
pub struct ProcessCpuChart {
    chart: Chart,
    applied: Cell<Option<CpuPeriod>>,
    published: RefCell<Option<(Arc<CpuInspection>, Palette)>>,
}

impl ProcessCpuChart {
    fn prepare(&self, inspection: &Arc<CpuInspection>, palette: Palette) {
        let changed = self
            .published
            .borrow()
            .as_ref()
            .is_none_or(|(before, colors)| !Arc::ptr_eq(before, inspection) || *colors != palette);
        if changed {
            self.chart.publish(
                inspection
                    .segments
                    .iter()
                    .map(|points| Series {
                        points: points.to_vec(),
                        color: color_f(palette.share_apps),
                        fill: Some(color_f(palette.track_idle)),
                        interpolation: Interpolation::Linear,
                    })
                    .collect(),
                LineChartOptions {
                    x_window: None,
                    live: None,
                    y_range: Some((0.0, 100.0)),
                    background: None,
                    border: None,
                    grid: None,
                    corner_radius: Some(3.0),
                },
            );
            *self.published.borrow_mut() = Some((inspection.clone(), palette));
        }
        self.chart.set_x_selection_enabled(true);
        let wanted = if inspection.full_history {
            None
        } else {
            inspection.period
        };
        if self.applied.get() != wanted {
            self.applied.set(wanted);
            self.chart.set_x_selection(wanted.map(|p| (p.from, p.to)));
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

#[derive(Clone, PartialEq)]
struct MapInput {
    cells: Arc<[Option<CpuCell>]>,
    selected: Arc<[u64]>,
    palette: Palette,
    select: Callback<Vec<u64>>,
    metric: CpuColorMetric,
    history: Arc<std::collections::BTreeMap<u64, CpuStatistics>>,
}

struct CellMap {
    cells: Arc<[Option<CpuCell>]>,
    selected: BTreeSet<u64>,
    anchor: Option<(usize, BTreeSet<u64>)>,
    select: Callback<Vec<u64>>,
}

enum MapMsg {
    Begin(usize, bool),
    Enter(usize, bool),
    Commit,
}

fn rectangle(cells: &[Option<CpuCell>], a: usize, b: usize, base: &BTreeSet<u64>) -> BTreeSet<u64> {
    let (left, right) = (
        (a % Layout::Columns).min(b % Layout::Columns),
        (a % Layout::Columns).max(b % Layout::Columns),
    );
    let (top, bottom) = (
        (a / Layout::Columns).min(b / Layout::Columns),
        (a / Layout::Columns).max(b / Layout::Columns),
    );
    let mut selected = base.clone();
    for row in top..=bottom {
        for col in left..=right {
            if let Some(Some(cell)) = cells.get(row * Layout::Columns + col) {
                selected.insert(cell.id);
            }
        }
    }
    selected
}

impl Component for CellMap {
    type Input = MapInput;
    type Message = MapMsg;

    fn create(input: &MapInput, _: &ComponentContext<Self>) -> Self {
        Self {
            cells: input.cells.clone(),
            selected: input.selected.iter().copied().collect(),
            anchor: None,
            select: input.select.clone(),
        }
    }

    fn input_changed(&mut self, input: &MapInput, _: &ComponentContext<Self>) {
        self.select = input.select.clone();
        self.cells = input.cells.clone();
        if self.anchor.is_none() {
            self.selected = input.selected.iter().copied().collect();
        }
    }

    fn update(&mut self, msg: MapMsg, _: &ComponentContext<Self>) {
        match msg {
            MapMsg::Begin(index, additive) => {
                let base = if additive {
                    self.selected.clone()
                } else {
                    BTreeSet::new()
                };
                self.selected = base.clone();
                if let Some(Some(cell)) = self.cells.get(index)
                    && !self.selected.remove(&cell.id)
                {
                    self.selected.insert(cell.id);
                }
                self.anchor = Some((index, base));
            }
            MapMsg::Enter(_, false) | MapMsg::Commit => {
                if self.anchor.take().is_some() {
                    self.select.call(self.selected.iter().copied().collect());
                }
            }
            MapMsg::Enter(index, true) => {
                if let Some((anchor, base)) = &self.anchor {
                    self.selected = rectangle(&self.cells, *anchor, index, base);
                }
            }
        }
    }

    fn view(&self, input: &MapInput, cx: &mut ViewContext<Self>) -> View {
        let (rows, columns) = (
            input.cells.len().max(1).div_ceil(Layout::Columns),
            Layout::Columns,
        );
        let cells: Vec<View> = input
            .cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let Some(cell) = cell else {
                    return Grid::new()
                        .grid_row((index / columns) as i32)
                        .grid_column((index % columns) as i32)
                        .into();
                };
                let selected = self.selected.contains(&cell.id);
                let opacity = color_value(cell, input.metric, &input.history)
                    .map_or(0.0, |value| (value.max(0.0) as f64 / 20.0).sqrt().min(1.0));
                let plate = Border::new()
                    .corner_radius(2.0)
                    .background(input.palette.track_idle)
                    .content(
                        Border::new()
                            .corner_radius(2.0)
                            .background(input.palette.share_wsl)
                            .opacity(opacity)
                            .opacity_transition(Duration::from_millis(180)),
                    );
                Border::new()
                    .mark(PerformanceMark::ProcessCell)
                    .grid_row((index / columns) as i32)
                    .grid_column((index % columns) as i32)
                    .automation_name(cell.name.as_ref())
                    .border_thickness(Thickness::uniform(if selected { 2.0 } else { 0.0 }))
                    .border_brush(accent_color())
                    .corner_radius(2.0)
                    .background(Color::transparent())
                    .on_pointer_pressed(cx.callback(move |pointer: PointerEventInfo| {
                        if pointer.is_left_button_pressed {
                            MapMsg::Begin(
                                index,
                                pointer.modifiers.contains(InputModifiers::CONTROL),
                            )
                        } else {
                            MapMsg::Commit
                        }
                    }))
                    .on_pointer_entered(cx.callback(move |pointer: PointerEventInfo| {
                        MapMsg::Enter(index, pointer.is_left_button_pressed)
                    }))
                    .on_pointer_released(cx.callback(|_: PointerEventInfo| MapMsg::Commit))
                    .content(plate)
                    .into()
            })
            .collect();
        Border::new()
            .mark(PerformanceMark::ProcessMap)
            .on_pointer_released(cx.callback(|_: PointerEventInfo| MapMsg::Commit))
            .content(
                Grid::new()
                    .columns(std::iter::repeat_n(GridLength::Star(1.0), columns))
                    .rows(std::iter::repeat_n(
                        GridLength::Pixel(Layout::CellHeight),
                        rows,
                    ))
                    .row_spacing(Layout::Gap)
                    .column_spacing(Layout::Gap)
                    .children(cells),
            )
            .into()
    }
}

fn color_value(
    cell: &CpuCell,
    metric: CpuColorMetric,
    history: &std::collections::BTreeMap<u64, CpuStatistics>,
) -> Option<f32> {
    if metric == CpuColorMetric::Now {
        return cell.percent;
    }
    history.get(&cell.id).map(|s| match metric {
        CpuColorMetric::Average => s.average,
        CpuColorMetric::Median => s.median,
        CpuColorMetric::P99 => s.p99,
        CpuColorMetric::Now => unreachable!(),
    })
}

fn time(l10n: &L10n, at: u64, origin: u64) -> String {
    let seconds = at.saturating_sub(origin) / 1000;
    l10n.performance_process_chart_time(
        format!("{:02}", seconds / 3600),
        format!("{:02}", seconds / 60 % 60),
        format!("{:02}", seconds % 60),
    )
}

fn statistics(l10n: &L10n, stats: Option<CpuStatistics>, palette: Palette) -> View {
    Grid::new()
        .columns([GridLength::Star(1.0); 3])
        .column_spacing(space::Header)
        .children(
            [
                l10n.performance_process_chart_average(),
                l10n.performance_process_chart_median(),
                l10n.performance_process_chart_p99(),
            ]
            .into_iter()
            .enumerate()
            .map(|(column, label)| {
                let value = stats
                    .map(|s| [s.average, s.median, s.p99][column])
                    .map(format::percent)
                    .unwrap_or_else(|| l10n.performance_unavailable());
                StackPanel::new()
                    .grid_column(column as i32)
                    .spacing(space::Compact)
                    .children((
                        caption(label).foreground(palette.secondary_text),
                        body_strong(value),
                    ))
                    .into()
            })
            .collect::<Vec<View>>(),
        )
        .into()
}

pub fn process_chart(props: ProcessChartProps<'_>) -> View {
    let ProcessChartProps {
        state,
        chart,
        l10n,
        palette,
        select,
        period,
        interval,
        metric,
        select_metric,
        show_all,
        toggle_all,
        presented,
    } = props;
    let metrics = [
        CpuColorMetric::Now,
        CpuColorMetric::Average,
        CpuColorMetric::Median,
        CpuColorMetric::P99,
    ];
    let metric_labels = vec![
        l10n.performance_process_chart_now(),
        l10n.performance_process_chart_average(),
        l10n.performance_process_chart_median(),
        l10n.performance_process_chart_p99(),
    ];
    let metric_picker = ComboBox::new()
        .mark(PerformanceMark::ProcessMetric)
        .automation_name(l10n.performance_process_chart_color())
        .items_source(metric_labels)
        .selected_index(metrics.iter().position(|m| *m == metric))
        .on_selection_changed(move |index: Option<usize>| {
            if let Some(metric) = index.and_then(|i| metrics.get(i)) {
                select_metric.call(*metric);
            }
        });
    let interval_changed = interval;
    let mut intervals = Layout::Intervals.to_vec();
    if !intervals.contains(&state.interval_ms) {
        intervals.push(state.interval_ms);
        intervals.sort_unstable();
    }
    let interval_labels: Vec<_> = intervals
        .iter()
        .map(|v| l10n.performance_process_chart_ms(v.to_string()))
        .collect();
    let picker = ComboBox::new()
        .mark(PerformanceMark::ProcessInterval)
        .items_source(interval_labels)
        .selected_index(intervals.iter().position(|v| *v == state.interval_ms))
        .on_selection_changed(move |index: Option<usize>| {
            if let Some(ms) = index.and_then(|i| intervals.get(i)) {
                interval_changed.call(*ms);
            }
        });
    let heading =
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto, GridLength::Auto])
            .column_spacing(space::Control)
            .children((
                caption(l10n.performance_process_chart_count(
                    state.cells.iter().flatten().count().to_string(),
                ))
                .foreground(palette.secondary_text),
                Border::new().grid_column(1).content(metric_picker),
                StackPanel::new()
                    .grid_column(2)
                    .orientation(Orientation::Horizontal)
                    .spacing(space::Control)
                    .children((caption(l10n.performance_process_chart_interval()), picker)),
            ));
    let mut parts: Vec<View> = vec![
        heading.into(),
        View::component::<CellMap>(MapInput {
            cells: state.cells.clone(),
            selected: state.selected.clone(),
            palette,
            select,
            metric,
            history: state.history.clone(),
        }),
        caption(if metric == CpuColorMetric::Now {
            l10n.performance_process_chart_legend()
        } else {
            l10n.performance_process_chart_history_legend()
        })
        .foreground(palette.secondary_text)
        .into(),
    ];
    if state.cells.is_empty() || !state.connected {
        parts.push(
            caption(if state.connected {
                l10n.performance_process_chart_waiting()
            } else {
                l10n.performance_process_chart_unavailable()
            })
            .foreground(palette.secondary_text)
            .into(),
        );
    }
    if state.selected.is_empty() {
        parts.push(
            caption(l10n.performance_process_chart_empty())
                .foreground(palette.secondary_text)
                .into(),
        );
    } else {
        let inspected = &state.inspection;
        parts.push(
            StackPanel::new()
                .mark(PerformanceMark::ProcessInspection)
                .spacing(space::Control)
                .children((
                    body_strong(
                        l10n.performance_process_chart_selected(state.selected.len().to_string()),
                    ),
                    statistics(l10n, inspected.statistics, palette),
                ))
                .into(),
        );
        if let Some(available) = inspected.available {
            chart.prepare(inspected, palette);
            let selection = period.clone();
            parts.push(
                caption(l10n.performance_process_chart_range())
                    .foreground(palette.secondary_text)
                    .into(),
            );
            parts.push(
                Border::new()
                    .mark(PerformanceMark::ProcessHistory)
                    .height(120.0)
                    .content(chart.chart.view_with_selection(
                        |_: Option<HoverInfo>| {},
                        move |event: XSelectionEvent| match event {
                            XSelectionEvent::Ended((from, to)) => {
                                selection.call((from < to).then_some(CpuPeriod { from, to }))
                            }
                            XSelectionEvent::Cleared => selection.call(None),
                            _ => {}
                        },
                    ))
                    .into(),
            );
            let selected = inspected.period.unwrap_or(available);
            let clear = period.clone();
            parts.push(
                Grid::new()
                    .columns([GridLength::Star(1.0), GridLength::Auto])
                    .children((
                        caption(l10n.performance_process_chart_period(
                            time(l10n, selected.from, inspected.origin),
                            time(l10n, selected.to, inspected.origin),
                        ))
                        .foreground(palette.secondary_text),
                        Button::new()
                            .mark(PerformanceMark::ProcessFullHistory)
                            .grid_column(1)
                            .style(ButtonStyle::Subtle)
                            .on_click(move || clear.call(None))
                            .content(caption(l10n.performance_process_chart_full())),
                    ))
                    .into(),
            );
        }
        let mut consumers: Vec<View> = Vec::new();
        parts.push(
            caption(if inspected.full_history {
                l10n.performance_process_chart_lifetime()
            } else {
                l10n.performance_process_chart_selected_period()
            })
            .foreground(palette.secondary_text)
            .tooltip(l10n.performance_process_chart_precision()),
        );
        for consumer in inspected
            .consumers
            .iter()
            .take(if show_all { usize::MAX } else { 10 })
        {
            let value = if inspected.full_history {
                consumer.lifetime
            } else {
                consumer.statistics
            };
            let detail = value.map(|s| {
                l10n.performance_process_chart_peak(
                    format::percent(s.peak),
                    time(l10n, s.peak_at, inspected.origin),
                )
            });
            let name = StackPanel::new().spacing(space::Compact).children(
                std::iter::once(
                    caption(consumer.name.to_string())
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .tooltip(&consumer.name),
                )
                .chain(
                    detail.map(|detail| caption(detail).foreground(palette.secondary_text).into()),
                )
                .collect::<Vec<View>>(),
            );
            consumers.push(
                Grid::new()
                    .columns([GridLength::Star(1.0), GridLength::Star(2.0)])
                    .column_spacing(space::Header)
                    .children((
                        name,
                        Border::new()
                            .grid_column(1)
                            .content(statistics(l10n, value, palette)),
                    ))
                    .into(),
            );
        }
        parts.push(
            StackPanel::new()
                .spacing(space::Header)
                .children(consumers)
                .into(),
        );
        if inspected.consumers.len() > 10 {
            parts.push(
                Button::new()
                    .mark(PerformanceMark::ProcessShowAll)
                    .style(ButtonStyle::Subtle)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .on_click(move || toggle_all.call(()))
                    .content(caption(if show_all {
                        l10n.performance_process_chart_show_top()
                    } else {
                        l10n.performance_process_chart_show_all(
                            inspected.consumers.len().to_string(),
                        )
                    }))
                    .into(),
            );
        }
    }
    View::component::<PageLease>(LeaseInput {
        content: StackPanel::new()
            .spacing(space::Control)
            .children(parts)
            .into(),
        presented,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_color_switches_between_live_average_median_and_p99() {
        let cell = CpuCell {
            id: 1,
            name: "fixture.exe".into(),
            image: "".into(),
            processes: 1,
            percent: Some(0.0),
        };
        let history = std::collections::BTreeMap::from([(
            1,
            CpuStatistics {
                average: 1.0,
                median: 0.0,
                p99: 50.0,
                ..Default::default()
            },
        )]);
        assert_eq!(color_value(&cell, CpuColorMetric::Now, &history), Some(0.0));
        assert_eq!(
            color_value(&cell, CpuColorMetric::Average, &history),
            Some(1.0)
        );
        assert_eq!(
            color_value(&cell, CpuColorMetric::Median, &history),
            Some(0.0)
        );
        assert_eq!(
            color_value(&cell, CpuColorMetric::P99, &history),
            Some(50.0)
        );
        assert_eq!(
            color_value(&cell, CpuColorMetric::P99, &Default::default()),
            None
        );
    }

    #[test]
    fn rectangle_selection_uses_slots_skips_holes_and_keeps_ctrl_members() {
        let cells: Vec<_> = (0..70)
            .map(|i| {
                (i != 33).then(|| CpuCell {
                    id: i + 100,
                    name: "fixture".into(),
                    image: "fixture".into(),
                    processes: 1,
                    percent: Some(0.0),
                })
            })
            .collect();
        let base = BTreeSet::from([169]);
        let selected = rectangle(&cells, 34, 0, &base);
        assert_eq!(selected, BTreeSet::from([100, 101, 102, 132, 134, 169]));
        assert_eq!(rectangle(&cells, 0, 34, &base), selected);
    }

    #[test]
    fn ordinary_live_publications_do_not_clear_a_brush_that_has_not_committed_yet() {
        let state = ProcessCpuChart::default();
        let inspection = Arc::new(CpuInspection {
            full_history: true,
            segments: Arc::from([Arc::from([(1, 0.0), (100, 10.0)])]),
            ..Default::default()
        });
        let palette = Palette::of(windows_reactor::ColorScheme::Dark);
        state.prepare(&inspection, palette);
        state.chart.set_x_selection(Some((10, 20)));
        state.prepare(&Arc::new((*inspection).clone()), palette);
        assert_eq!(state.chart.x_selection(), Some((10, 20)));
        let committed = Arc::new(CpuInspection {
            full_history: false,
            period: Some(CpuPeriod { from: 10, to: 20 }),
            ..(*inspection).clone()
        });
        state.prepare(&committed, palette);
        state.prepare(&inspection, palette);
        assert_eq!(state.chart.x_selection(), None);
    }
}
