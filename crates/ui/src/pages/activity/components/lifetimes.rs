use std::iter::FusedIterator;
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::activity::{Area, Fate, Lived, Look as Ink, Scatter};
use app_contracts::features::agents::ProcessInstance;
use guinea_widgets::chart::scatter::{
    Area as Brushed, Level, Marker, Scale, ScatterCursor, ScatterData, ScatterEvent,
    ScatterOptions, ScatterPoint, SeriesStyle,
};
use windows_reactor::Color;

use super::lasted::lasted;
use super::timeline::{Ticks, ticks};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, accent_color, color_f};

struct Look;

#[expect(non_upper_case_globals)]
impl Look {
    const Size: f32 = 5.0;
    const Faint: u8 = 64;
    const Shortest: f32 = 0.1;
    const Longest: f32 = 3600.0;
    const Lines: [u64; 6] = [
        Ticks::Second / 10,
        Ticks::Second,
        10 * Ticks::Second,
        60 * Ticks::Second,
        600 * Ticks::Second,
        3600 * Ticks::Second,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Hover(Option<ProcessInstance>),
    Pick(Area),
    Clear,
}

fn seconds(ticks: u64) -> f32 {
    (ticks as f64 / Ticks::Second as f64) as f32
}

fn level(lived: Lived) -> Level {
    match lived {
        Lived::Unknown => Level::Below(0),
        Lived::For(ticks) => Level::Value(seconds(ticks)),
        Lived::Running => Level::Above(0),
    }
}

fn lived(level: Level) -> Lived {
    match level {
        Level::Below(_) => Lived::Unknown,
        Level::Value(seconds) if seconds <= Look::Shortest => Lived::For(0),
        Level::Value(seconds) if seconds >= Look::Longest => Lived::For(u64::MAX),
        Level::Value(seconds) => {
            Lived::For((f64::from(seconds) * Ticks::Second as f64).round() as u64)
        }
        Level::Above(_) => Lived::Running,
    }
}

fn marker(fate: Fate) -> Marker {
    match fate {
        Fate::Unknown => Marker::Tick,
        Fate::Ended => Marker::Dot,
        Fate::Running => Marker::Ring,
    }
}

fn color(ink: Ink, palette: Palette) -> Color {
    let base = match ink.hue {
        Some(hue) => palette.hue(hue),
        None if ink.fate == Fate::Unknown => palette.critical,
        None => palette.success,
    };

    if ink.faint {
        Color {
            a: Look::Faint,
            ..base
        }
    } else {
        base
    }
}

pub struct Plotted {
    scatter: Arc<Scatter>,
    palette: Palette,
    inks: Vec<Ink>,
}

struct Points {
    scatter: Arc<Scatter>,
    ink: Ink,
    from: u64,
    to: u64,
    piece: usize,
    run: usize,
    dot: usize,
    end: usize,
}

impl Iterator for Points {
    type Item = ScatterPoint<ProcessInstance>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let piece = self.scatter.pieces.get(self.piece)?;

            if self.dot < self.end {
                let dot = piece.dots[self.dot];
                self.dot += 1;
                return Some(ScatterPoint {
                    key: dot.key(),
                    at: dot.at(),
                    value: level(dot.lived()),
                });
            }

            let Some(run) = piece.runs.get(self.run) else {
                self.piece += 1;
                self.run = 0;
                self.dot = 0;
                self.end = 0;
                continue;
            };

            self.run += 1;

            if run.look != self.ink {
                continue;
            }

            let dots = piece.run(run);
            let start = dots.partition_point(|dot| dot.at() < self.from);
            let end = dots.partition_point(|dot| dot.at() <= self.to);
            self.dot = run.from + start;
            self.end = run.from + end.max(start);
        }
    }
}

impl FusedIterator for Points {}

impl Plotted {
    pub fn new(scatter: Arc<Scatter>, palette: Palette) -> Self {
        let mut inks = Vec::new();

        for run in scatter.pieces.iter().flat_map(|piece| piece.runs.iter()) {
            if !inks.contains(&run.look) {
                inks.push(run.look);
            }
        }
        Self {
            scatter,
            palette,
            inks,
        }
    }

    fn cursor_between(&self, index: usize, from: u64, to: u64) -> Points {
        Points {
            scatter: self.scatter.clone(),
            ink: self.inks[index],
            from,
            to,
            piece: if from > to {
                self.scatter.pieces.len()
            } else {
                0
            },
            run: 0,
            dot: 0,
            end: 0,
        }
    }

    pub fn holds(&self, scatter: &Arc<Scatter>, palette: Palette) -> bool {
        Arc::ptr_eq(&self.scatter, scatter) && self.palette == palette
    }
}

impl ScatterData<ProcessInstance> for Plotted {
    fn cursor(self: Rc<Self>, from: u64, to: u64) -> Option<ScatterCursor<ProcessInstance>> {
        let count = self.inks.len();

        Some(Box::new((0..count).flat_map(move |index| {
            self.cursor_between(index, from, to)
                .map(move |point| (index, point))
        })))
    }

    fn series(&self) -> usize {
        self.inks.len()
    }

    fn style(&self, index: usize) -> SeriesStyle {
        let ink = self.inks[index];
        SeriesStyle {
            color: color_f(color(ink, self.palette)),
            marker: marker(ink.fate),
            size: Look::Size,
        }
    }

    fn points(&self, index: usize, each: &mut dyn FnMut(&ScatterPoint<ProcessInstance>)) {
        self.points_between(index, 0, u64::MAX, each);
    }

    fn points_between(
        &self,
        index: usize,
        from: u64,
        to: u64,
        each: &mut dyn FnMut(&ScatterPoint<ProcessInstance>),
    ) {
        for point in self.cursor_between(index, from, to) {
            each(&point);
        }
    }
}

pub fn options(scatter: &Scatter, l10n: &L10n, palette: Palette) -> ScatterOptions {
    ScatterOptions {
        background: None,
        border: None,
        x: (
            scatter.now.saturating_sub(scatter.length + Scatter::Lag),
            scatter.now.saturating_sub(Scatter::Lag),
        ),
        live: Some(Ticks::Second as f64),
        y: Scale::Log {
            from: Look::Shortest,
            to: Look::Longest,
        },
        above: vec![String::new()],
        below: vec![String::new()],
        y_lines: Look::Lines
            .iter()
            .map(|&line| (seconds(line), lasted(l10n, line)))
            .collect(),
        x_ticks: ticks(
            scatter.now,
            scatter.now_clock,
            scatter.length + Scatter::Lag,
        )
        .into_iter()
        .map(|(at, clock)| (at, format::clock(clock)))
        .collect(),
        grid: color_f(palette.divider_stroke),
        ink: color_f(palette.secondary_text),
        accent: color_f(accent_color()),
        selection: scatter.area.map(|area| Brushed {
            x: (area.from, area.to),
            y: (level(area.shortest), level(area.longest)),
        }),
        ..ScatterOptions::default()
    }
}

pub fn acts(event: &ScatterEvent<ProcessInstance>, scatter: &Scatter) -> Vec<Act> {
    match event {
        ScatterEvent::Hovered(hit) => {
            vec![Act::Hover(hit.as_ref().map(|hit| hit.key))]
        }
        ScatterEvent::Brushed(area) => vec![Act::Pick(Area {
            from: area.x.0,
            to: area.x.1,
            shortest: lived(area.y.0),
            longest: lived(area.y.1),
        })],
        ScatterEvent::Clicked(_) => scatter.area.map(|_| Act::Clear).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use app_contracts::features::activity::{Clock, Dot, Hue};
    use guinea_widgets::chart::scatter::{Area as Brushed, Hit, Level, Marker, Scale, ScatterSeries};

    use super::*;
    use crate::pages::activity::components::timeline::Ticks;

    const HOUR: u64 = 3600 * Ticks::Second;
    const NOW: u64 = 1000 * HOUR;

    fn id(pid: u32) -> ProcessInstance {
        ProcessInstance { pid, sequence: 7 }
    }

    fn dot(pid: u32, lived: Lived, faint: bool) -> Dot {
        Dot::new(id(pid), NOW - HOUR / 2, lived, faint, None)
    }

    fn scatter(dots: Vec<Dot>) -> Scatter {
        Scatter {
            pieces: vec![dots.into()],
            now: NOW,
            now_clock: Clock { hour: 12, minute: 0, second: 0 },
            length: HOUR,
            area: None,
        }
    }

    fn palette() -> Palette {
        Palette::of(windows_reactor::ColorScheme::Dark)
    }

    fn series(scatter: &Scatter, palette: Palette) -> Vec<ScatterSeries<ProcessInstance>> {
        let plotted = Plotted::new(Arc::new(scatter.clone()), palette);
        (0..plotted.series())
            .map(|index| {
                let style = plotted.style(index);
                let mut points = Vec::new();
                plotted.points(index, &mut |point| points.push(*point));
                ScatterSeries {
                    color: style.color,
                    marker: style.marker,
                    size: style.size,
                    points,
                }
            })
            .collect()
    }

    #[test]
    fn the_chart_is_handed_new_data_only_for_another_scatter_or_palette() {
        let scatter = Arc::new(scatter(vec![dot(20, Lived::Running, false)]));
        let plotted = Plotted::new(scatter.clone(), palette());

        assert!(plotted.holds(&scatter, palette()));
        assert!(!plotted.holds(&Arc::new((*scatter).clone()), palette()));
        assert!(!plotted.holds(&scatter, Palette::of(windows_reactor::ColorScheme::Light)));
    }

    fn l10n() -> L10n {
        L10n::default()
    }

    #[test]
    fn a_process_is_a_point_by_how_long_it_lived_running_above_and_unknown_below() {
        let scatter = scatter(vec![
            dot(20, Lived::For(2 * Ticks::Second), false),
            dot(21, Lived::Running, false),
            dot(22, Lived::Unknown, false),
        ]);

        let series = series(&scatter, palette());

        let found = |marker: Marker| {
            series
                .iter()
                .filter(|series| series.marker == marker)
                .flat_map(|series| series.points.iter())
                .map(|point| (point.key, point.value))
                .collect::<Vec<_>>()
        };
        assert_eq!(found(Marker::Dot), [(id(20), Level::Value(2.0))], "{series:#?}");
        assert_eq!(found(Marker::Ring), [(id(21), Level::Above(0))], "{series:#?}");
        assert_eq!(found(Marker::Tick), [(id(22), Level::Below(0))], "{series:#?}");
        assert!(series.iter().all(|series| series.points.iter().all(|point| point.at == NOW - HOUR / 2)));
    }

    #[test]
    fn a_look_over_several_minutes_is_one_series_in_time_order() {
        let at = |pid: u32, at: u64, lived: Lived| Dot::new(id(pid), at, lived, false, None);
        let scatter = Scatter {
            pieces: vec![
                vec![at(21, NOW - 50, Lived::Running), at(20, NOW - 60, Lived::Unknown), at(22, NOW - 40, Lived::Unknown)]
                    .into(),
                vec![at(23, NOW - 10, Lived::Unknown), at(24, NOW - 5, Lived::Running)].into(),
            ],
            ..scatter(Vec::new())
        };

        let series = series(&scatter, palette());

        let keys = |marker: Marker| {
            series
                .iter()
                .filter(|series| series.marker == marker)
                .map(|series| series.points.iter().map(|point| point.key.pid).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(Marker::Tick), [vec![20, 22, 23]], "{series:#?}");
        assert_eq!(keys(Marker::Ring), [vec![21, 24]], "{series:#?}");
    }

    #[test]
    fn a_series_asked_for_a_stretch_of_time_hands_over_the_points_within_it_ends_included() {
        let at = |pid: u32, at: u64, lived: Lived| Dot::new(id(pid), at, lived, false, None);
        let scatter = Scatter {
            pieces: vec![
                vec![at(20, NOW - 90, Lived::Unknown), at(21, NOW - 80, Lived::Unknown), at(22, NOW - 70, Lived::Running)]
                    .into(),
                vec![at(23, NOW - 60, Lived::Unknown), at(24, NOW - 50, Lived::Unknown)].into(),
                vec![at(25, NOW - 10, Lived::Unknown)].into(),
            ],
            ..scatter(Vec::new())
        };
        let plotted = Plotted::new(Arc::new(scatter), palette());
        let ticks = (0..plotted.series()).find(|&index| plotted.style(index).marker == Marker::Tick).unwrap_or(0);

        let between = |from: u64, to: u64| {
            let mut pids = Vec::new();
            plotted.points_between(ticks, from, to, &mut |point| pids.push(point.key.pid));
            pids
        };

        assert_eq!(between(NOW - 80, NOW - 50), [21, 23, 24]);
        assert_eq!(between(NOW - 75, NOW - 65), Vec::<u32>::new());
        assert_eq!(between(0, NOW), [20, 21, 23, 24, 25]);
    }

    #[test]
    fn a_faint_process_is_drawn_paler_than_the_rest() {
        let scatter = scatter(vec![
            dot(20, Lived::For(Ticks::Second), false),
            dot(21, Lived::For(Ticks::Second), true),
        ]);

        let series = series(&scatter, palette());

        let alpha = |pid: u32| {
            series
                .iter()
                .find(|series| series.points.iter().any(|point| point.key == id(pid)))
                .map(|series| series.color.a)
        };
        assert!(matches!((alpha(20), alpha(21)), (Some(bold), Some(pale)) if pale < bold), "{series:#?}");
    }

    #[test]
    fn a_process_in_a_group_is_drawn_in_its_hue_whether_its_lifetime_is_known_or_not() {
        let hued = |pid: u32, lived: Lived, hue: Hue| Dot::new(id(pid), NOW - HOUR / 2, lived, false, Some(hue));
        let scatter = scatter(vec![
            hued(20, Lived::For(Ticks::Second), Hue::Purple),
            hued(21, Lived::Unknown, Hue::Purple),
            hued(22, Lived::For(Ticks::Second), Hue::Coral),
            dot(23, Lived::For(Ticks::Second), false),
        ]);

        let series = series(&scatter, palette());

        let color = |pid: u32| {
            series
                .iter()
                .find(|series| series.points.iter().any(|point| point.key == id(pid)))
                .map(|series| series.color)
        };
        let purple = Some(color_f(palette().hue(Hue::Purple)));
        assert_eq!((color(20), color(21)), (purple, purple), "{series:#?}");
        assert_eq!(color(22), Some(color_f(palette().hue(Hue::Coral))), "{series:#?}");
        assert_ne!(color(20), color(22), "{series:#?}");
        assert_ne!(color(20), color(23), "{series:#?}");
    }

    #[test]
    fn the_lifetime_scale_is_labelled_with_durations_and_the_span_moves_with_the_clock() {
        let options = options(&scatter(Vec::new()), &l10n(), palette());

        let labels: Vec<String> =
            options.y_lines.iter().map(|(_, label)| label.replace(['\u{2068}', '\u{2069}'], "")).collect();
        assert!(labels.contains(&"100 ms".to_string()) && labels.contains(&"1 min".to_string()), "{labels:?}");
        assert!(options.above.iter().chain(&options.below).all(String::is_empty), "{options:#?}");
        assert_eq!(options.y, Scale::Log { from: 0.1, to: 3600.0 });
        assert_eq!(options.x, (NOW - HOUR - Scatter::Lag, NOW - Scatter::Lag));
        assert_eq!(options.live, Some(Ticks::Second as f64));
        assert!(!options.x_ticks.is_empty(), "{options:#?}");
    }

    #[test]
    fn the_time_marks_reach_back_to_the_lagging_left_edge() {
        let scatter = Scatter {
            now: NOW + Ticks::Second / 2,
            ..scatter(Vec::new())
        };

        let options = options(&scatter, &l10n(), palette());

        assert!(options.x.0 <= NOW - HOUR, "{:?}", options.x);
        assert!(options.x_ticks.iter().any(|(at, _)| *at == NOW - HOUR), "{options:#?}");
    }

    #[test]
    fn a_dragged_rectangle_picks_the_times_and_lifetimes_it_covers() {
        let scatter = scatter(Vec::new());
        let brushed = ScatterEvent::Brushed(Brushed {
            x: (NOW - HOUR / 2, NOW - HOUR / 4),
            y: (Level::Value(0.5), Level::Above(0)),
        });

        assert_eq!(
            acts(&brushed, &scatter),
            [Act::Pick(Area {
                from: NOW - HOUR / 2,
                to: NOW - HOUR / 4,
                shortest: Lived::For(Ticks::Second / 2),
                longest: Lived::Running,
            })]
        );
    }

    #[test]
    fn a_rectangle_dragged_to_the_ends_of_the_scale_takes_the_points_drawn_on_them() {
        let scatter = scatter(Vec::new());
        let brushed = ScatterEvent::Brushed(Brushed {
            x: (NOW - HOUR / 2, NOW - HOUR / 4),
            y: (Level::Value(Look::Shortest), Level::Value(Look::Longest)),
        });

        let [Act::Pick(area)] = acts(&brushed, &scatter)[..] else {
            panic!("{:?}", acts(&brushed, &scatter));
        };
        let inside = |lived: Lived| (area.shortest..=area.longest).contains(&lived);
        assert!(inside(Lived::For(Ticks::Second / 100)), "{area:?}");
        assert!(inside(Lived::For(2 * HOUR)), "{area:?}");
        assert!(!inside(Lived::Unknown) && !inside(Lived::Running), "{area:?}");
    }

    #[test]
    fn a_hovered_point_names_its_process_and_a_click_lets_a_picked_area_go() {
        let mut scatter = scatter(vec![dot(20, Lived::Running, false), dot(21, Lived::Unknown, false)]);
        let hit = Hit { series: 0, key: id(21), x: 10.0, y: 10.0 };

        assert_eq!(acts(&ScatterEvent::Hovered(Some(hit)), &scatter), [Act::Hover(Some(id(21)))]);
        assert_eq!(acts(&ScatterEvent::Hovered(None), &scatter), [Act::Hover(None)]);
        assert_eq!(acts(&ScatterEvent::Clicked(None), &scatter), []);

        scatter.area = Some(Area::default());
        assert_eq!(acts(&ScatterEvent::Clicked(None), &scatter), [Act::Clear]);
    }
    #[test]
    fn a_progressive_cursor_keeps_series_order_after_the_provider_is_dropped() {
        let plotted: Rc<dyn ScatterData<ProcessInstance>> = Rc::new(Plotted::new(
            Arc::new(scatter(vec![
                dot(20, Lived::Running, false),
                dot(21, Lived::Unknown, true),
                dot(22, Lived::For(Ticks::Second), false),
                dot(23, Lived::Running, true),
            ])),
            palette(),
        ));
        let mut expected = Vec::new();
        for index in 0..plotted.series() {
            plotted.points_between(index, 0, NOW, &mut |point| {
                expected.push((index, point.key, point.at, point.value));
            });
        }
        let mut cursor = plotted.clone().cursor(0, NOW).unwrap();
        let first = cursor.next().unwrap();
        drop(plotted);
        let mut actual = vec![(first.0, first.1.key, first.1.at, first.1.value)];
        actual.extend(cursor.map(|(index, point)| (index, point.key, point.at, point.value)));
        assert_eq!(actual, expected);
    }

    #[test]
    fn a_cursor_resumes_across_pieces_without_losing_or_repeating_points() {
        let piece = |offset: u32| {
            (0..31)
                .map(|index| {
                    Dot::new(
                        id(offset + index),
                        NOW - 200 + u64::from(offset + index),
                        if index % 3 == 0 {
                            Lived::Running
                        } else {
                            Lived::Unknown
                        },
                        index % 2 == 0,
                        Some(Hue::Blue),
                    )
                })
                .collect::<Vec<_>>()
                .into()
        };
        let scatter = Arc::new(Scatter {
            pieces: vec![piece(0), Default::default(), piece(31), piece(62)],
            ..scatter(Vec::new())
        });
        let plotted = Plotted::new(scatter.clone(), palette());
        for index in 0..plotted.series() {
            let expected = scatter
                .dots()
                .filter(|dot| {
                    dot.look() == plotted.inks[index]
                        && dot.at() >= NOW - 180
                        && dot.at() <= NOW - 125
                })
                .map(|dot| (dot.key(), dot.at(), level(dot.lived())))
                .collect::<Vec<_>>();
            for chunk in [1, 7, 256] {
                let mut cursor = plotted.cursor_between(index, NOW - 180, NOW - 125);
                let mut actual = Vec::new();
                loop {
                    let batch = cursor
                        .by_ref()
                        .take(chunk)
                        .map(|point| (point.key, point.at, point.value))
                        .collect::<Vec<_>>();
                    if batch.is_empty() {
                        break;
                    }
                    actual.extend(batch);
                }
                assert_eq!(actual, expected);
                assert!(cursor.next().is_none());
                assert_eq!(plotted.cursor_between(index, NOW, 0).count(), 0);
            }
        }
    }

    #[test]
    fn a_cursor_keeps_its_snapshot_when_a_new_provider_replaces_the_old_one() {
        let source = Arc::new(scatter(
            (0..20).map(|pid| dot(pid, Lived::Running, false)).collect(),
        ));
        let plotted = Plotted::new(source, palette());
        let mut cursor = plotted.cursor_between(0, 0, NOW);
        assert_eq!(cursor.next().unwrap().key, id(0));
        drop(plotted);
        let replacement = Plotted::new(
            Arc::new(scatter(vec![dot(99, Lived::Running, false)])),
            palette(),
        );
        assert_eq!(
            replacement.cursor_between(0, 0, NOW).next().unwrap().key,
            id(99)
        );
        assert_eq!(
            cursor.map(|point| point.key).collect::<Vec<_>>(),
            (1..20).map(id).collect::<Vec<_>>()
        );
    }

    #[test]
    #[ignore = "manual owned point-cursor preparation and traversal timing"]
    fn activity_cursor_probe() {
        use std::{hint::black_box, time::Instant};
        for count in [100_000u32, 1_000_000] {
            let source = Arc::new(scatter(
                (0..count)
                    .map(|pid| dot(pid, Lived::Running, false))
                    .collect(),
            ));
            let plotted = Plotted::new(source, palette());
            for visit in 0..8 {
                let started = Instant::now();
                let mut cursor = black_box(plotted.cursor_between(0, 0, NOW));
                let preparation = started.elapsed();
                let mut total = 0;
                let mut worst = std::time::Duration::ZERO;
                let traversal = Instant::now();
                loop {
                    let batch = Instant::now();
                    let seen = cursor.by_ref().take(4096).map(black_box).count();
                    worst = worst.max(batch.elapsed());
                    total += seen;
                    if seen == 0 {
                        break;
                    }
                }
                assert_eq!(total, count as usize);
                println!(
                    "ACTIVITY_CURSOR count={count} visit={visit} prepare_us={:.3} traverse_ms={:.3} worst_4096_ms={:.3}",
                    preparation.as_secs_f64() * 1e6,
                    traversal.elapsed().as_secs_f64() * 1000.0,
                    worst.as_secs_f64() * 1000.0
                );
            }
        }
    }
}
