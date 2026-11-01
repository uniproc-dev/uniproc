use app_contracts::features::metrics::History;
use app_contracts::features::settings::SidebarChart;
use guinea::prelude::Load;
use guinea_widgets::chart::{Chart, ChartGrid, HoverInfo, Interpolation, LineChartOptions, Live, Series};
use guinea_widgets::color::{hex, hex_alpha};
use windows_canvas::ColorF;
use windows_reactor::{
    Border, Color, Grid, GridLength, HorizontalAlignment, StackPanel, ThemeBrush, Thickness, VerticalAlignment,
    View,
};

use crate::format::{self, Rate};
use crate::l10n::L10n;
use crate::theme::{color_f, radius, space, Palette};
use crate::widgets::text::caption;

pub fn chart_title(l10n: &L10n, chart: SidebarChart) -> String {
    match chart {
        SidebarChart::Cpu => l10n.metric_chart_cpu(),
        SidebarChart::Memory => l10n.metric_chart_memory(),
        SidebarChart::Disk => l10n.metric_chart_disk(),
        SidebarChart::Network => l10n.metric_chart_network(),
        SidebarChart::Gpu => l10n.metric_chart_gpu(),
    }
}

fn rgb(chart: SidebarChart) -> u32 {
    match chart {
        SidebarChart::Cpu => 0x60a5fa,
        SidebarChart::Memory => 0x34d399,
        SidebarChart::Disk => 0xfbbf24,
        SidebarChart::Network => 0xf472b6,
        SidebarChart::Gpu => 0xa78bfa,
    }
}

fn line_color(chart: SidebarChart) -> ColorF {
    hex(rgb(chart))
}

fn fill_color(chart: SidebarChart) -> ColorF {
    const FILL_ALPHA: u8 = 36;
    hex_alpha(rgb(chart), FILL_ALPHA)
}

fn bar_color(chart: SidebarChart) -> Color {
    let rgb = rgb(chart);
    Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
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
    const Tick: u64 = 5_000;
    const Window: u64 = 60_000;
    const PerSecond: f64 = 1000.0;
    const Levels: [f32; 3] = [25.0, 50.0, 75.0];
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
            round_up(bits, RateScale::LeastBits, &RateScale::BitUnits).div_ceil(RateScale::BitsInByte)
        }
    }
}

fn current(history: &Load<History>) -> f32 {
    history.ready().and_then(History::last).map_or(0.0, |(_, v)| v)
}

pub fn chart_level(history: &Load<History>, scale: Scale) -> f32 {
    let value = current(history);
    match scale {
        Scale::Percent => value,
        Scale::Rate(rate) => {
            let ceiling = history.ready().map_or(0, |points| rate_ceiling(points.iter(), rate));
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

    const Warning: Color = Color { a: 255, r: 0xFF, g: 0xB9, b: 0x00 };
    const Critical: Color = Color { a: 255, r: 0xE7, g: 0x48, b: 0x56 };
    const TrackWarning: Color = Color { a: 130, ..Self::Warning };
    const TrackCritical: Color = Color { a: 130, ..Self::Critical };
}

pub fn metric_mini_bar(palette: Palette, chart: SidebarChart, level: f32, warns: bool) -> View {
    let level = level.clamp(0.0, 100.0);

    let fill = if warns && level >= MiniBar::CriticalFillFrom {
        MiniBar::Critical
    } else {
        bar_color(chart)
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
    pub chart: &'a Chart,
    pub kind: SidebarChart,
    pub history: &'a Load<History>,
    pub scale: Scale,
    pub cadence_ms: u64,
    pub height: f64,
    pub detail: Option<String>,
    pub corner: Option<String>,
    pub palette: Palette,
}

fn window_points(history: &History, lag: u64) -> Vec<(u64, f32)> {
    let newest = history.last().map_or(0, |(at, _)| at);
    let oldest = newest.saturating_sub(Timeline::Window.saturating_add(lag));
    let visible = history.iter().rev().take_while(|&&(at, _)| at >= oldest).count();
    history.iter().skip(history.iter().len().saturating_sub(visible + 1)).copied().collect()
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
        corner,
        palette,
    } = props;

    let points: Vec<(u64, f32)> = history.ready().map(|history| window_points(history, cadence_ms)).unwrap_or_default();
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

    chart.publish(
        vec![Series {
            color: line_color(kind),
            interpolation: Interpolation::Linear,
            fill: Some(fill_color(kind)),
            points,
        }],
        LineChartOptions {
            background: None,
            border: None,
            grid: Some(ChartGrid {
                every_t: Some(Timeline::Tick),
                at_v: Timeline::Levels.iter().map(|level| ceiling * level / 100.0).collect(),
                color: color_f(palette.divider_stroke),
            }),
            x_window: Some(Timeline::Window),
            live: Some(Live {
                per_second: Timeline::PerSecond,
                lag: cadence_ms,
            }),
            y_range: Some((0.0, ceiling.max(1.0))),
            corner_radius: Some((radius::Control - 1.0) as f32),
        },
    );

    let reading = match detail {
        Some(detail) => l10n.metric_chart_reading_detail(reading, detail),
        None => reading,
    };
    let mut heading: Vec<View> = vec![caption(chart_title(l10n, kind)).grid_column(0).into()];
    if let Some(corner) = bound.or(corner) {
        heading.push(
            caption(corner)
                .foreground(palette.tertiary_text)
                .horizontal_alignment(HorizontalAlignment::Right)
                .grid_column(1)
                .into(),
        );
    }
    let title = Grid::new().columns([GridLength::Auto, GridLength::Star(1.0)]).children(heading);
    let label = StackPanel::new()
        .margin(Thickness::xy(space::Header, space::Compact))
        .vertical_alignment(VerticalAlignment::Top)
        .children((title, caption(reading).foreground(palette.secondary_text)));

    Border::new()
        .height(height)
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(radius::Control)
        .content(Grid::new().children((chart.view(|_: Option<HoverInfo>| {}), label)))
        .into()
}

#[cfg(test)]
mod tests {
    use app_contracts::features::settings::ByteUnits;

    use super::*;

    const BYTES: Rate = Rate::Bytes(ByteUnits::Windows);

    #[test]
    fn published_history_keeps_the_window_lag_and_one_point_before_it() {
        let mut history = History::default();
        for at in 0..600 {
            history.push((at * 1_000, at as f32));
        }
        let points = window_points(&history, 1_000);
        assert_eq!(points.len(), 63);
        assert_eq!(points.first(), Some(&(537_000, 537.0)));
        assert_eq!(points.last(), history.last().as_ref());
        assert_eq!(rate_ceiling(&points, BYTES), rate_ceiling(history.iter(), BYTES));
    }

    #[test]
    fn published_history_preserves_empty_short_and_sparse_inputs() {
        let mut history = History::default();
        assert!(window_points(&history, 1_000).is_empty());
        history.push((1, 2.0));
        history.push((200_000, 3.0));
        assert_eq!(window_points(&history, 1_000), vec![(1, 2.0), (200_000, 3.0)]);
        assert_eq!(window_points(&history, u64::MAX), vec![(1, 2.0), (200_000, 3.0)]);
    }

    #[test]
    fn a_rate_scale_rounds_the_peak_up_to_a_step() {
        assert_eq!(rate_ceiling(&[], BYTES), 100 << 10);
        assert_eq!(rate_ceiling(&[(0, 3_000.0)], BYTES), 100 << 10);
        assert_eq!(rate_ceiling(&[(0, 150.0 * 1024.0)], BYTES), 200 << 10);
        assert_eq!(rate_ceiling(&[(0, 60.0 * 1024.0 * 1024.0)], BYTES), 100 << 20);
        assert_eq!(rate_ceiling(&[(1_000, 3.0 * 1024.0 * 1024.0)], BYTES), 5 << 20);
    }

    #[test]
    fn a_scale_in_bits_lands_on_a_round_number_of_bits() {
        assert_eq!(rate_ceiling(&[], Rate::Bits) * 8, 100_000);
        assert_eq!(rate_ceiling(&[(0, 1_000_000.0)], Rate::Bits) * 8, 10_000_000);
        assert_eq!(format::rate_bound(Rate::Bits, rate_ceiling(&[(0, 1_000_000.0)], Rate::Bits)), "10 Mbps");
    }

    #[test]
    fn a_peak_that_left_the_window_no_longer_holds_the_scale() {
        let points = [(0, 90.0 * 1024.0 * 1024.0), (Timeline::Window + 1, 1_000.0)];
        assert_eq!(rate_ceiling(&points, BYTES), 100 << 10);
    }
}
