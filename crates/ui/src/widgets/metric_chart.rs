use std::rc::Rc;

use app_contracts::features::metrics::History;
use app_contracts::features::settings::SidebarChart;
use guinea::prelude::Load;
use guinea_widgets::chart::{
    Chart, GradientStop, HoverInfo, Interpolation, LineChartOptions, LineStroke, Live, LiveFps,
    Series,
};
use windows_reactor::{
    Border, Color, ColorScheme, Grid, GridLength, HorizontalAlignment, Orientation, StackPanel,
    ThemeBrush, Thickness, VerticalAlignment, View,
};

use crate::format::{self, Rate};
use crate::l10n::L10n;
use crate::theme::{Palette, color_f, opacity, radius, space};
use crate::widgets::text::caption;

mod surface;

pub(crate) use surface::plot_surface;

pub fn chart_title(l10n: &L10n, chart: SidebarChart) -> String {
    match chart {
        SidebarChart::Cpu => l10n.metric_chart_cpu(),
        SidebarChart::Memory => l10n.metric_chart_memory(),
        SidebarChart::Disk => l10n.metric_chart_disk(),
        SidebarChart::Network => l10n.metric_chart_network(),
        SidebarChart::Gpu => l10n.metric_chart_gpu(),
    }
}

fn chart_stroke(chart: SidebarChart, palette: Palette) -> Color {
    match chart {
        SidebarChart::Cpu => Color::rgb(0x60, 0xa5, 0xfa),
        SidebarChart::Memory => palette.memory_chart,
        SidebarChart::Disk => Color::rgb(0xfb, 0xbf, 0x24),
        SidebarChart::Network => Color::rgb(0xf4, 0x72, 0xb6),
        SidebarChart::Gpu => Color::rgb(0xa7, 0x8b, 0xfa),
    }
}

pub(crate) fn chart_fill(chart: SidebarChart, palette: Palette) -> Color {
    match chart {
        SidebarChart::Memory => palette.memory_chart_fill,
        _ => Color {
            a: opacity::ChartFill,
            ..chart_stroke(chart, palette)
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Scale {
    Percent,
    Rate(Rate),
}

impl Scale {
    pub fn warns(self) -> bool {
        matches!(self, Scale::Percent)
    }
}

struct Timeline;

#[expect(non_upper_case_globals)]
impl Timeline {
    const Window: u64 = 60_000;
    const PerSecond: f64 = 1000.0;
}

struct RateScale;

#[expect(non_upper_case_globals)]
impl RateScale {
    const Least: u64 = 100 << 10;
    const Units: [u64; 4] = [1 << 10, 1 << 20, 1 << 30, 1 << 40];
    const LeastBits: u64 = 100_000;
    const BitUnits: [u64; 4] = [1_000, 1_000_000, 1_000_000_000, 1_000_000_000_000];
    const Steps: [u64; 9] = [1, 2, 5, 10, 20, 50, 100, 200, 500];
    const BitsInByte: u64 = 8;
}

fn round_up(peak: u64, least: u64, units: &[u64]) -> u64 {
    units
        .iter()
        .flat_map(|unit| RateScale::Steps.iter().map(move |step| step * unit))
        .filter(|ceiling| *ceiling >= least)
        .find(|ceiling| *ceiling >= peak)
        .unwrap_or(peak)
}

fn rate_ceiling<'a, P>(points: P, rate: Rate) -> u64
where
    P: IntoIterator<Item = &'a (u64, f32)>,
    P::IntoIter: DoubleEndedIterator + Clone,
{
    let points = points.into_iter();
    let latest = points.clone().next_back().map_or(0, |&(t, _)| t);
    let peak = points
        .filter(|&&(t, _)| latest.saturating_sub(t) <= Timeline::Window)
        .map(|&(_, v)| v.max(0.0) as u64)
        .max()
        .unwrap_or(0);

    match rate {
        Rate::Bytes(_) => round_up(peak, RateScale::Least, &RateScale::Units),
        Rate::Bits => {
            let bits = peak.saturating_mul(RateScale::BitsInByte);

            round_up(bits, RateScale::LeastBits, &RateScale::BitUnits)
                .div_ceil(RateScale::BitsInByte)
        }
    }
}

fn current(history: &Load<History>) -> f32 {
    history
        .ready()
        .and_then(History::last)
        .map_or(0.0, |(_, v)| v)
}

pub fn chart_level(history: &Load<History>, scale: Scale) -> f32 {
    let value = current(history);

    match scale {
        Scale::Percent => value,
        Scale::Rate(rate) => {
            let ceiling = history
                .ready()
                .map_or(0, |points| rate_ceiling(points.iter(), rate));

            if ceiling == 0 {
                0.0
            } else {
                value / ceiling as f32 * 100.0
            }
        }
    }
}

struct MiniBar;

#[expect(non_upper_case_globals)]
impl MiniBar {
    const Width: f64 = 6.0;
    const Height: f64 = 34.0;

    const WarningAbove: f32 = 65.0;
    const CriticalAbove: f32 = 90.0;
    const CriticalFillFrom: f32 = 95.0;

    const Warning: Color = Color {
        a: 255,
        r: 0xFF,
        g: 0xB9,
        b: 0x00,
    };
    const Critical: Color = Color {
        a: 255,
        r: 0xE7,
        g: 0x48,
        b: 0x56,
    };
    const TrackWarning: Color = Color {
        a: 130,
        ..Self::Warning
    };
    const TrackCritical: Color = Color {
        a: 130,
        ..Self::Critical
    };
}

pub fn metric_mini_bar(palette: Palette, chart: SidebarChart, level: f32, warns: bool) -> View {
    let level = level.clamp(0.0, 100.0);

    let fill = if warns && level >= MiniBar::CriticalFillFrom {
        MiniBar::Critical
    } else {
        chart_stroke(chart, palette)
    };

    let track = if warns && level > MiniBar::CriticalAbove {
        MiniBar::TrackCritical
    } else if warns && level > MiniBar::WarningAbove {
        MiniBar::TrackWarning
    } else {
        palette.track_idle
    };

    let bar = Border::new()
        .height(MiniBar::Height * (level as f64 / 100.0))
        .background(fill)
        .corner_radius(MiniBar::Width / 2.0)
        .vertical_alignment(VerticalAlignment::Bottom);

    Border::new()
        .width(MiniBar::Width)
        .height(MiniBar::Height)
        .corner_radius(MiniBar::Width / 2.0)
        .background(track)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Bottom)
        .content(bar)
        .into()
}

pub struct MetricChart<'a> {
    pub l10n: &'a L10n,
    pub chart: &'a Rc<Chart>,
    pub kind: SidebarChart,
    pub history: &'a Load<History>,
    pub scale: Scale,
    pub cadence_ms: u64,
    pub height: f64,
    pub detail: Option<String>,
    pub temperature: Option<String>,
    pub corner: Option<String>,
    pub palette: Palette,
    pub scheme: ColorScheme,
}

fn plot_options(ceiling: f32, cadence_ms: u64, corner_radius: f64) -> LineChartOptions {
    LineChartOptions {
        background: None,
        border: None,
        grid: None,
        x_window: Some(Timeline::Window),
        live: Some(Live {
            per_second: Timeline::PerSecond,
            lag: cadence_ms,
        }),
        y_range: Some((0.0, ceiling.max(1.0))),
        corner_radius: Some(corner_radius as f32),
    }
}

pub(crate) fn publish_chart(
    chart: &Chart,
    kind: SidebarChart,
    points: Vec<(u64, f32)>,
    ceiling: f32,
    cadence_ms: u64,
    palette: Palette,
    corner_radius: f64,
    overlays: Vec<Series>,
) {
    let mut series = vec![Series {
        color: color_f(chart_stroke(kind, palette)),
        interpolation: Interpolation::Monotone,
        fill: Some(color_f(chart_fill(kind, palette))),
        points,
    }];
    series.extend(overlays);
    publish_live_plot(
        chart,
        series,
        plot_options(ceiling, cadence_ms, corner_radius),
    );
}

pub(crate) fn publish_live_plot(chart: &Chart, series: Vec<Series>, options: LineChartOptions) {
    chart.set_smooth_live(true);
    chart.set_live_fps(LiveFps::Fps30);
    chart.set_series_stroke(1, LineStroke::Solid);
    chart.publish(series, options);
}

pub fn cpu_percent_plot(
    chart: &Chart,
    total: &Load<History>,
    kernel: &Load<History>,
    cadence_ms: u64,
    palette: Palette,
) -> View {
    chart.set_smooth_live(true);
    chart.set_live_fps(LiveFps::Fps30);
    chart.set_series_stroke(1, LineStroke::Dash);
    chart.publish(
        [total, kernel]
            .into_iter()
            .enumerate()
            .map(|(index, history)| Series {
                color: color_f(chart_stroke(SidebarChart::Cpu, palette)),
                interpolation: Interpolation::Monotone,
                fill: (index == 0).then(|| color_f(chart_fill(SidebarChart::Cpu, palette))),
                points: history
                    .ready()
                    .map(|history| history.iter().copied().collect())
                    .unwrap_or_default(),
            })
            .collect(),
        plot_options(100.0, cadence_ms, radius::Card),
    );

    chart.view(|_: Option<HoverInfo>| {})
}

pub fn scalar_plot(
    chart: &Chart,
    history: &Load<History>,
    cadence_ms: u64,
    palette: Palette,
    minimum: f32,
) -> (View, f32) {
    let points: Vec<_> = history
        .ready()
        .map(|history| history.iter().copied().collect())
        .unwrap_or_default();
    let latest = points.last().map_or(0, |&(at, _)| at);
    let peak = points
        .iter()
        .filter(|&&(at, _)| latest.saturating_sub(at) <= Timeline::Window)
        .map(|&(_, value)| value)
        .fold(minimum, f32::max);
    let rounded = (peak / 10.0).ceil() * 10.0;
    let ceiling = if rounded.is_finite() {
        rounded
    } else {
        peak
    };

    publish_chart(
        chart,
        SidebarChart::Cpu,
        points,
        ceiling,
        cadence_ms,
        palette,
        radius::Card,
        Vec::new(),
    );
    (chart.view(|_: Option<HoverInfo>| {}), ceiling)
}

pub fn cpu_plot_legend(total: String, kernel: String, palette: Palette) -> View {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(space::Header)
        .children(
            [total, kernel]
                .into_iter()
                .enumerate()
                .map(|(index, label)| {
                    let stroke = StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(2.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(
                            (0..if index == 0 {
                                1
                            } else {
                                4
                            })
                                .map(|_| {
                                    Border::new()
                                        .width(if index == 0 {
                                            22.0
                                        } else {
                                            4.0
                                        })
                                        .height(1.0)
                                        .background(chart_stroke(SidebarChart::Cpu, palette))
                                        .into()
                                })
                                .collect::<Vec<View>>(),
                        );

                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(space::Compact)
                        .children((stroke, caption(label).foreground(palette.secondary_text)))
                        .into()
                })
                .collect::<Vec<View>>(),
        )
        .into()
}

pub fn percent_plot(
    chart: &Chart,
    kind: SidebarChart,
    history: &Load<History>,
    cadence_ms: u64,
    palette: Palette,
) -> View {
    let points = history
        .ready()
        .map(|history| history.iter().copied().collect())
        .unwrap_or_default();

    publish_chart(
        chart,
        kind,
        points,
        100.0,
        cadence_ms,
        palette,
        radius::Card,
        Vec::new(),
    );

    chart.view(|_: Option<HoverInfo>| {})
}

struct MiniPlotStyle {
    gradient: ChartGradient,
    solid_line: Color,
    background: Color,
}

fn cpu_preview_style(scheme: ColorScheme) -> MiniPlotStyle {
    let gradient = ChartMetric::Usage(SidebarChart::Cpu).gradient(scheme);
    match scheme {
        ColorScheme::Dark => MiniPlotStyle {
            gradient,
            solid_line: Color::rgb(0x81, 0xc6, 0xfc),
            background: Color::rgb(0x21, 0x32, 0x44),
        },
        ColorScheme::Light => MiniPlotStyle {
            gradient,
            solid_line: Color::rgb(0x15, 0x66, 0xab),
            background: Color::rgb(0xce, 0xdf, 0xf4),
        },
    }
}

pub(crate) enum ChartMetric {
    Usage(SidebarChart),
    Temperature,
    Power,
}

impl ChartMetric {
    pub(crate) fn gradient(self, scheme: ColorScheme) -> ChartGradient {
        use SidebarChart::{Cpu, Disk, Gpu, Memory, Network};

        let (middle_at, light, dark) = match self {
            Self::Usage(Cpu) => (
                0.76,
                [0x0078ab, 0x354baa, 0x1479d7, 0x4246b4],
                [0x69ddfd, 0xa5a4fb, 0x288fe9, 0x3d44d6],
            ),
            Self::Usage(Memory) => (
                0.46,
                [0x195dba, 0x4f3e99, 0x4056bd, 0x5d40a4],
                [0x8cb8fc, 0xb6a1f8, 0x526ede, 0x623fb7],
            ),
            Self::Usage(Disk) => (
                0.94,
                [0x885900, 0x9c2e28, 0xc27914, 0xa54532],
                [0xffdc76, 0xff9470, 0xd88f1c, 0xb44925],
            ),
            Self::Usage(Network) => (
                0.94,
                [0xa22c69, 0x6336aa, 0xb5337c, 0x633ba8],
                [0xffa1d7, 0xb7a1ff, 0xdf4d98, 0x6d3cb5],
            ),
            Self::Usage(Gpu) => (
                0.92,
                [0x6440a5, 0x94316f, 0x7853bd, 0x962c77],
                [0xc4afff, 0xefa0ff, 0x935bd9, 0xb44397],
            ),
            Self::Temperature => (
                0.63,
                [0xae4134, 0xa1265e, 0xd04f3e, 0x9d285f],
                [0xffb197, 0xff7ca2, 0xe96950, 0xb22d64],
            ),
            Self::Power => (
                0.85,
                [0x267532, 0x076978, 0x28974f, 0x127380],
                [0x9eeea0, 0x61e0d9, 0x35ba65, 0x127b86],
            ),
        };

        let colors = match scheme {
            ColorScheme::Light => light,
            ColorScheme::Dark => dark,
        };
        // A lower middle stop keeps both hues in the filled area of low traces.
        ChartGradient::new(colors, middle_at)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ChartGradient {
    middle_at: f32,
    top: Color,
    middle: Color,
    bottom: Color,
    stroke: [Color; 2],
}

impl ChartGradient {
    fn new([line_start, line_end, middle, bottom]: [u32; 4], middle_at: f32) -> Self {
        let color =
            |alpha, rgb: u32| Color::argb(alpha, (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);

        Self {
            middle_at,
            top: color(196, line_start),
            middle: color(153, middle),
            bottom: color(97, bottom),
            stroke: [color(255, line_start), color(255, line_end)],
        }
    }

    fn stops(self) -> Vec<GradientStop> {
        vec![
            GradientStop::new(0.0, color_f(self.top)),
            GradientStop::new(self.middle_at, color_f(self.middle)),
            GradientStop::new(1.0, color_f(self.bottom)),
        ]
    }

    fn stroke_stops(self) -> Vec<GradientStop> {
        vec![
            GradientStop::new(0.0, color_f(self.stroke[0])),
            GradientStop::new(1.0, color_f(self.stroke[1])),
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MiniPlotFill {
    Diagonal,
    Vertical,
    Solid,
}

pub(crate) fn mini_percent_plot(
    chart: &Chart,
    history: &Load<History>,
    cadence_ms: u64,
    scheme: ColorScheme,
    fill: MiniPlotFill,
) -> View {
    let style = cpu_preview_style(scheme);
    let gradient = style.gradient;
    let mut options = plot_options(100.0, cadence_ms, radius::Card);
    options.background = Some(color_f(style.background));

    let solid = fill == MiniPlotFill::Solid;
    chart.set_series_fill_gradient(0, (!solid).then(|| gradient.stops()));
    chart.set_series_fill_gradient_axis(
        0,
        (fill == MiniPlotFill::Diagonal).then_some([(0.0, 0.0), (0.88, 0.97)]),
    );
    chart.set_series_stroke_gradient_with_axis(
        0,
        (!solid).then(|| {
            let axis = match fill {
                MiniPlotFill::Diagonal => [(0.0, 0.18), (1.0, 0.75)],
                _ => [(0.0, 0.0), (0.0, 1.0)],
            };
            (axis, gradient.stroke_stops())
        }),
    );

    let points = history
        .ready()
        .map(|history| history.iter().copied().collect())
        .unwrap_or_default();
    let series = vec![Series {
        color: color_f(if solid {
            style.solid_line
        } else {
            gradient.stroke[0]
        }),
        interpolation: Interpolation::Monotone,
        fill: solid.then(|| color_f(gradient.middle)),
        points,
    }];

    publish_live_plot(chart, series, options);
    chart.view(|_: Option<HoverInfo>| {})
}

pub fn metric_chart(props: MetricChart<'_>) -> View {
    let MetricChart {
        l10n,
        chart,
        kind,
        history,
        scale,
        cadence_ms,
        height,
        detail,
        temperature,
        corner,
        palette,
        scheme,
    } = props;

    let points: Vec<(u64, f32)> = history
        .ready()
        .map(|history| history.iter().copied().collect())
        .unwrap_or_default();
    let now = points.last().map_or(0.0, |&(_, v)| v);
    let (ceiling, reading, bound) = match scale {
        Scale::Percent => (100.0, format::percent(now), None),
        Scale::Rate(rate) => {
            let ceiling = rate_ceiling(&points, rate);
            (
                ceiling as f32,
                format::rate(rate, now.max(0.0) as u64),
                Some(format::rate_bound(rate, ceiling)),
            )
        }
    };

    publish_chart(
        chart,
        kind,
        points,
        ceiling,
        cadence_ms,
        palette,
        radius::Control - space::Hairline,
        Vec::new(),
    );

    let reading = match detail {
        Some(detail) => l10n.metric_chart_reading_detail(reading, detail),
        None => reading,
    };

    let mut heading: Vec<View> = vec![caption(chart_title(l10n, kind)).grid_column(0).into()];

    if let Some(corner) = bound.or(corner) {
        heading.push(
            caption(corner)
                .foreground(palette.primary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .grid_column(1)
                .into(),
        );
    }

    let title = Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .children(heading);
    let mut values: Vec<View> = vec![caption(reading).foreground(palette.primary_text).into()];
    if let Some(value) = temperature {
        values.push(
            caption(value)
                .foreground(palette.primary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .grid_column(1)
                .into(),
        );
    }

    let reading = Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .column_spacing(space::Control)
        .children(values);
    let label = StackPanel::new()
        .margin(Thickness::xy(space::Header, space::Compact))
        .vertical_alignment(VerticalAlignment::Top)
        .children((title, reading));

    let fill = ChartMetric::Usage(kind).gradient(scheme);
    let plot = plot_surface(chart, chart.view(|_: Option<HoverInfo>| {}), Some(fill));

    Border::new()
        .height(height)
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(radius::Control)
        .content(Grid::new().children((plot, label)))
        .into()
}

#[cfg(test)]
mod tests {
    use app_contracts::features::settings::ByteUnits;

    use super::*;

    const BYTES: Rate = Rate::Bytes(ByteUnits::Windows);

    #[test]
    fn a_rate_scale_rounds_the_peak_up_to_a_step() {
        assert_eq!(rate_ceiling(&[], BYTES), 100 << 10);
        assert_eq!(rate_ceiling(&[(0, 3_000.0)], BYTES), 100 << 10);
        assert_eq!(rate_ceiling(&[(0, 150.0 * 1024.0)], BYTES), 200 << 10);
        assert_eq!(
            rate_ceiling(&[(0, 60.0 * 1024.0 * 1024.0)], BYTES),
            100 << 20
        );
        assert_eq!(
            rate_ceiling(&[(1_000, 3.0 * 1024.0 * 1024.0)], BYTES),
            5 << 20
        );
    }

    #[test]
    fn a_scale_in_bits_lands_on_a_round_number_of_bits() {
        assert_eq!(rate_ceiling(&[], Rate::Bits) * 8, 100_000);
        assert_eq!(
            rate_ceiling(&[(0, 1_000_000.0)], Rate::Bits) * 8,
            10_000_000
        );
        assert_eq!(
            format::rate_bound(Rate::Bits, rate_ceiling(&[(0, 1_000_000.0)], Rate::Bits)),
            "10 Mbps"
        );
    }

    #[test]
    fn a_peak_that_left_the_window_no_longer_holds_the_scale() {
        let points = [(0, 90.0 * 1024.0 * 1024.0), (Timeline::Window + 1, 1_000.0)];
        assert_eq!(rate_ceiling(&points, BYTES), 100 << 10);
    }
}
