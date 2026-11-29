use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::performance::disk::*;
use guinea::winui::MarkExt;
use guinea_widgets::chart::{
    Chart, ChartBand, ChartGrid, Interpolation, LineChartOptions, Live, Series, XSelection,
    XSelectionEvent,
};
use windows_reactor::{
    Border, Callback, Color, Component, ComponentContext, InputModifiers, PointerEventInfo, View,
    ViewContext,
};

use super::{DiskProps, DiskUiAction, PerformanceMark};
use crate::theme::{Palette, color_f, radius};
use crate::widgets::metric_chart::publish_live_plot;

const STEP: u64 = DISK_BUCKET_TICKS / DISK_TICKS_PER_MS;
const SECOND: u64 = DISK_BUCKETS_PER_SECOND as u64 * STEP;
const WINDOW: u64 = DISK_HISTORY_SECONDS as u64 * SECOND;
const RETAINED: u64 = DISK_PLOT_SECONDS as u64 * SECOND;

#[derive(Clone, Copy)]
struct PlotTime {
    end: u64,
    lag: Option<u64>,
}

impl PlotTime {
    fn live(self) -> Option<Live> {
        self.lag.map(|lag| Live {
            per_second: SECOND as f64,
            lag,
        })
    }
}

fn chart_time(end_at: u64) -> u64 {
    // Shift the origin so that even an early boot leaves room for the lead-in.
    end_at / DISK_TICKS_PER_MS + RETAINED + SECOND
}

fn anchor(end: u64) -> Vec<Series> {
    vec![Series {
        color: color_f(Color::transparent()),
        interpolation: Interpolation::Linear,
        fill: None,
        points: vec![(end.saturating_sub(RETAINED), 0.0), (end, 0.0)],
    }]
}

fn band(id: u64, color: Color, points: Vec<(u64, f32, f32)>) -> ChartBand {
    ChartBand {
        id,
        color: color_f(color),
        points,
    }
}

fn rect(points: &mut Vec<(u64, f32, f32)>, start: u64, span: u64, low: f32, high: f32) {
    if high > low {
        let inset = STEP / 10;
        points.extend([
            (start + inset, low, high),
            (start + span - inset, low, high),
            (start + span, f32::NAN, f32::NAN),
        ]);
    }
}

fn tint(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

fn selection(second: Option<usize>, end: u64) -> Option<XSelection> {
    second.map(|second| {
        let from = end - WINDOW + second as u64 * SECOND;
        (from, from + SECOND)
    })
}

fn publish(
    chart: &Chart,
    mut bands: Vec<ChartBand>,
    peak: f32,
    palette: Palette,
    second: Option<usize>,
    main: bool,
    time: PlotTime,
) {
    let selection = selection(second, time.end);
    chart.set_x_selection(selection);
    if let Some((from, to)) = selection {
        let highlight = band(
            u64::MAX,
            tint(
                palette.primary_text,
                if main {
                    58
                } else {
                    77
                },
            ),
            vec![(from, -peak, peak), (to, -peak, peak)],
        );
        // A Chart with explicit bands paints its own selection only during dragging.
        if main {
            bands.insert(0, highlight);
        } else {
            bands.push(highlight);
        }
    }
    chart.set_bands(bands, None);
    let options = LineChartOptions {
        background: main.then(|| color_f(palette.layer_fill)),
        border: None,
        grid: main.then(|| ChartGrid {
            every_t: None,
            at_v: vec![0.0],
            color: color_f(palette.tertiary_text),
        }),
        y_range: Some((-peak, peak)),
        x_window: Some(WINDOW),
        corner_radius: main.then_some(radius::Card as f32),
        live: time.live(),
    };
    let series = anchor(time.end);
    if main {
        publish_live_plot(chart, series, options);
    } else {
        chart.publish(series, options);
    }
}

pub fn process_color(palette: Palette, id: DiskProcessId) -> Color {
    match id.pid {
        Some(pid) => palette.hues[((pid >> 2) as usize) % palette.hues.len()],
        None => palette.tertiary_text,
    }
}

pub fn mini_plot(
    chart: &Rc<Chart>,
    history: Option<&DiskMiniHistory>,
    palette: Palette,
    cadence_ms: u64,
) -> View {
    let mut points = Vec::new();
    let mut peak = 1.0_f32;
    let mut series = Vec::new();
    let mut live = None;
    if let Some(history) = history {
        let end = chart_time(history.end_at);
        let start = end - end % SECOND - RETAINED;
        for (second, bytes) in history.buckets.iter().enumerate() {
            if let Some(bytes) = bytes {
                let total = bytes.combined() as f32;
                peak = peak.max(total);
                rect(
                    &mut points,
                    start + second as u64 * SECOND,
                    SECOND,
                    0.0,
                    total,
                );
            }
        }
        series = anchor(end);
        live = PlotTime {
            end,
            lag: Some(cadence_ms + SECOND),
        }
        .live();
    }

    chart.set_bands(vec![band(0, palette.share_wsl, points)], None);
    publish_live_plot(
        chart,
        series,
        LineChartOptions {
            background: None,
            border: None,
            grid: None,
            y_range: Some((0.0, peak)),
            x_window: Some(WINDOW),
            corner_radius: Some(radius::Card as f32),
            live,
        },
    );
    chart.view(|_| {})
}

pub fn ceiling(frame: &DiskFrame) -> u64 {
    let peak = frame
        .buckets
        .iter()
        .flatten()
        .map(|value| value.read.max(value.write))
        .max()
        .unwrap_or(0);
    // A bin is 100 ms. The plotted values are bytes per bin, the axis uses bytes per second.
    let step = 100 * 1024;
    peak.div_ceil(step).max(1).saturating_mul(step)
}

pub fn operations_ceiling(frame: &DiskFrame) -> Option<u64> {
    frame
        .operations
        .iter()
        .flatten()
        .map(|counts| counts.read.max(counts.write))
        .max()
        .map(|peak| peak.max(1))
}

pub fn operations_chart(props: &DiskProps<'_>, frame: &DiskFrame, ceiling: u64) -> View {
    let end = chart_time(frame.end_at);
    let start = end - RETAINED;
    let mut read = Vec::new();
    let mut write = Vec::new();

    for (index, counts) in frame.operations.iter().enumerate() {
        if let Some(counts) = counts {
            let x = start + index as u64 * STEP;
            rect(&mut read, x, STEP, 0.0, counts.read as f32);
            rect(&mut write, x, STEP, -(counts.write as f32), 0.0);
        }
    }

    let palette = props.palette;
    let bands = vec![
        band(0, palette.memory_chart, read),
        band(1, palette.share_wsl, write),
    ];
    let time = PlotTime {
        end,
        lag: Some(props.cadence_ms),
    };
    let chart = props.operations_chart;
    publish(chart, bands, ceiling as f32, palette, None, true, time);
    chart.view(|_| {})
}

#[tracing::instrument(skip_all, level = "debug", name = "disk_io.plot")]
pub fn main_chart(props: &DiskProps<'_>, frame: &DiskFrame, ceiling: u64) -> View {
    let chart = props.chart;
    let palette = props.palette;
    let selected = props.selection;
    let second = selected.second.filter(|_| props.processes);
    let end = chart_time(frame.end_at);
    let start = end - RETAINED;
    let frozen = selection(second, end).map(|(_, selected_end)| {
        let previous_end = chart.painted_x_range().map_or(end as f64, |(_, to)| to);
        let earliest = (start + WINDOW).max(selected_end);
        let to = previous_end.clamp(earliest as f64, end as f64);
        (to - WINDOW as f64, to)
    });
    chart.set_x_range(frozen);
    let time = PlotTime {
        end,
        lag: second.is_none().then_some(props.cadence_ms),
    };
    let mut bands = Vec::new();
    let mut owners = Vec::new();
    if props.processes {
        let mut upper = [DiskBytes::default(); DISK_PLOT_BUCKETS];
        for process in &*frame.processes {
            let mut points = [Vec::new(), Vec::new()];
            let mut file_points = [Vec::new(), Vec::new()];
            let mut from_file = None;
            for file in selected.files.iter().filter_map(|file| file.find(process)) {
                let from_file =
                    from_file.get_or_insert_with(|| [DiskBytes::default(); DISK_PLOT_BUCKETS]);
                for &(index, value) in file.buckets.iter() {
                    from_file[index].add(value);
                }
            }
            for &(index, value) in &*process.buckets {
                let base = upper[index];
                let x = start + index as u64 * STEP;
                append_bars(&mut points, x, base, value);
                if let Some(from_file) = &from_file {
                    append_bars(&mut file_points, x, base, from_file[index]);
                }
                upper[index].add(value);
            }
            let color = tint(
                process_color(palette, process.id),
                if selected.processes.contains(&process.id) {
                    242
                } else {
                    124
                },
            );
            for direction in points {
                owners.push(process.id);
                bands.push(band(bands.len() as u64, color, direction));
            }
            for (direction, color) in file_points
                .into_iter()
                .zip([palette.memory_chart, palette.share_wsl])
            {
                if !direction.is_empty() {
                    owners.push(process.id);
                    bands.push(band(bands.len() as u64, color, direction));
                }
            }
        }
    } else {
        let mut points = [Vec::new(), Vec::new()];
        for (index, value) in frame.buckets.iter().enumerate() {
            if let Some(value) = value {
                append_bars(
                    &mut points,
                    start + index as u64 * STEP,
                    DiskBytes::default(),
                    *value,
                );
            }
        }
        for (direction, color) in points
            .into_iter()
            .zip([palette.memory_chart, palette.share_wsl])
        {
            bands.push(band(bands.len() as u64, color, direction));
        }
    }
    publish(chart, bands, ceiling as f32, palette, second, true, time);
    let plot = chart.view(|_| {});
    if !props.processes {
        return plot;
    }
    let chart = Rc::clone(chart);
    let action = props.action.clone();
    Border::new()
        .content(plot)
        .on_pointer_pressed(move |pointer: PointerEventInfo| {
            if pointer.is_left_button_pressed {
                let extend = pointer.modifiers.contains(InputModifiers::CONTROL);
                if let Some(process) = chart.hovered_band().and_then(|id| owners.get(id as usize)) {
                    action.call(DiskUiAction::Process(*process, extend));
                } else if !extend {
                    action.call(DiskUiAction::Clear);
                }
            }
        })
        .into()
}

fn append_bars(
    points: &mut [Vec<(u64, f32, f32)>; 2],
    x: u64,
    bottom: DiskBytes,
    bytes: DiskBytes,
) {
    rect(
        &mut points[0],
        x,
        STEP,
        bottom.read as f32,
        bottom.read.saturating_add(bytes.read) as f32,
    );
    rect(
        &mut points[1],
        x,
        STEP,
        -(bottom.write.saturating_add(bytes.write) as f32),
        -(bottom.write as f32),
    );
}

#[derive(Clone, PartialEq)]
pub struct HeatInput {
    pub buckets: Arc<[(usize, DiskBytes)]>,
    pub coverage: Arc<[Option<DiskBytes>]>,
    pub palette: Palette,
    pub second: Option<usize>,
    pub name: String,
    pub select: Option<Callback<(usize, bool)>>,
    pub claim_press: Option<Callback<PointerEventInfo>>,
    pub file_peak: Option<u64>,
}

#[derive(Default)]
pub struct HeatMap {
    chart: Chart,
    pressed: Rc<Cell<Option<usize>>>,
    control: Rc<Cell<bool>>,
}

impl HeatMap {
    fn publish(&self, input: &HeatInput) {
        let time = PlotTime {
            end: WINDOW,
            lag: None,
        };
        if let Some(peak) = input.file_peak {
            let mut points = [Vec::new(), Vec::new()];
            for &(index, bytes) in &*input.buckets {
                if let Some(index) = index.checked_sub(DISK_HISTORY_START) {
                    append_bars(
                        &mut points,
                        index as u64 * STEP,
                        DiskBytes::default(),
                        bytes,
                    );
                }
            }
            let [read, write] = points;
            let bands = vec![
                band(0, input.palette.memory_chart, read),
                band(1, input.palette.share_wsl, write),
            ];
            publish(
                &self.chart,
                bands,
                peak as f32,
                input.palette,
                input.second,
                false,
                time,
            );
            return;
        }
        let mut bins = [DiskBytes::default(); DISK_HISTORY_SECONDS];
        for &(index, bytes) in &*input.buckets {
            if let Some(index) = index.checked_sub(DISK_HISTORY_START) {
                let peak = &mut bins[index / DISK_BUCKETS_PER_SECOND];
                peak.read = peak.read.max(bytes.read);
                peak.write = peak.write.max(bytes.write);
            }
        }

        let mut bands = Vec::new();
        for (read, color) in [
            (true, input.palette.memory_chart),
            (false, input.palette.share_wsl),
        ] {
            let mut levels: [Vec<_>; 6] = std::array::from_fn(|_| Vec::new());
            for (i, peak) in bins.iter().enumerate() {
                let raw = if read {
                    peak.read
                } else {
                    peak.write
                };
                let level =
                    [1, 16_384, 131_072, 524_288, 2_097_152].partition_point(|floor| *floor <= raw);
                let start = DISK_HISTORY_START + i * DISK_BUCKETS_PER_SECOND;
                if level == 0
                    && input.coverage[start..start + DISK_BUCKETS_PER_SECOND]
                        .iter()
                        .all(Option::is_none)
                {
                    continue;
                }
                let (low, high) = if read {
                    (0.08, 1.0)
                } else {
                    (-1.0, -0.08)
                };
                rect(
                    &mut levels[level],
                    i as u64 * SECOND,
                    SECOND - STEP,
                    low,
                    high,
                );
            }
            for (i, points) in levels.into_iter().enumerate() {
                let color = if i == 0 {
                    input.palette.track_idle
                } else {
                    tint(color, [0, 62, 94, 141, 198, 245][i])
                };
                bands.push(band(bands.len() as u64, color, points));
            }
        }
        publish(
            &self.chart,
            bands,
            1.0,
            input.palette,
            input.second,
            false,
            time,
        );
    }
}

impl Component for HeatMap {
    type Input = HeatInput;
    type Message = ();

    fn create(input: &HeatInput, _: &ComponentContext<Self>) -> Self {
        let this = Self::default();
        this.publish(input);
        this
    }

    fn input_changed(&mut self, input: &HeatInput, _: &ComponentContext<Self>) {
        self.publish(input);
    }

    fn update(&mut self, _: (), _: &ComponentContext<Self>) {}

    fn view(&self, input: &HeatInput, _: &mut ViewContext<Self>) -> View {
        self.chart.set_x_selection_enabled(input.select.is_some());
        let view = if let Some(select) = input.select.clone() {
            let pressed = self.pressed.clone();
            let control = self.control.clone();
            self.chart.view_with_selection(
                |_| {},
                move |event| match event {
                    XSelectionEvent::Began((at, _)) => pressed.set(Some(
                        (at / SECOND).min(DISK_HISTORY_SECONDS as u64 - 1) as usize,
                    )),
                    XSelectionEvent::Cleared | XSelectionEvent::Ended(_) => {
                        if let Some(second) = pressed.take() {
                            select.call((second, control.get()));
                        }
                    }
                    XSelectionEvent::Cancelled => pressed.set(None),
                    XSelectionEvent::Changed(_) => {}
                },
            )
        } else {
            self.chart.view(|_| {})
        };

        let host = Border::new()
            .mark(PerformanceMark::DiskHeatmap)
            .height(17.0)
            .automation_name(&input.name)
            .content(view);
        if let Some(claim_press) = input.claim_press.clone() {
            let control = self.control.clone();
            return host
                .on_pointer_pressed(move |pointer: PointerEventInfo| {
                    if pointer.is_left_button_pressed {
                        control.set(pointer.modifiers.contains(InputModifiers::CONTROL));
                        claim_press.call(pointer);
                    }
                })
                .into();
        }
        host.into()
    }
}
