use guinea_widgets::chart::{Chart, Interpolation, LineChartOptions, Live, Series};
use guinea_widgets::color::{hex, hex_alpha};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_reactor::{
    App, Component, ComponentContext, ComponentTimer, Grid, StackPanel, View, ViewContext,
};

struct Probe {
    charts: [Chart; 5],
    tick: u64,
    cadence: u64,
    started: Instant,
    points: std::collections::VecDeque<(u64, f32)>,
    mode: String,
    timer: Option<ComponentTimer>,
}

impl Probe {
    fn publish(&self) {
        if self.mode == "blank" || self.mode == "none" {
            return;
        }
        for chart in &self.charts {
            chart.publish(
                vec![Series {
                    color: hex(0x60a5fa),
                    fill: Some(hex_alpha(0x60a5fa, 36)),
                    interpolation: Interpolation::Linear,
                    points: self
                        .points
                        .iter()
                        .skip(if self.mode == "clipped" {
                            let newest = self.points.back().map_or(0, |p| p.0);
                            let visible = self
                                .points
                                .iter()
                                .rev()
                                .take_while(|p| p.0 >= newest.saturating_sub(60_000 + self.cadence))
                                .count();
                            self.points.len().saturating_sub(visible + 1)
                        } else {
                            0
                        })
                        .copied()
                        .collect(),
                }],
                LineChartOptions {
                    live: (self.mode != "stepped").then_some(Live {
                        per_second: 1000.0,
                        lag: self.cadence,
                    }),
                    x_window: Some(60_000),
                    y_range: Some((0.0, 100.0)),
                    ..Default::default()
                },
            );
        }
    }
}

impl Component for Probe {
    type Input = ();
    type Message = ();
    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let cadence = std::env::var("CHART_PROBE_CADENCE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1000);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let this = Self {
            cadence,
            started: Instant::now(),
            points: (0..600)
                .map(|i| {
                    (
                        now.saturating_sub((599 - i) * cadence),
                        30.0 + (i % 40) as f32,
                    )
                })
                .collect(),
            charts: Default::default(),
            tick: 0,
            mode: std::env::var("CHART_PROBE_MODE").unwrap_or_else(|_| "live".into()),
            timer: Some(cx.set_timeout(Duration::from_millis(cadence), ())),
        };
        this.publish();
        this
    }
    fn update(&mut self, _: (), cx: &ComponentContext<Self>) {
        self.tick += 1;
        if self.started.elapsed() >= Duration::from_secs(16) {
            let _ = cx.close_window();
            return;
        }
        if self.mode != "frozen" {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            self.points.pop_front();
            self.points
                .push_back((now, 30.0 + ((599 + self.tick) % 40) as f32));
            if self.mode == "push" {
                for chart in &self.charts {
                    chart.push(0, *self.points.back().unwrap());
                }
            } else {
                self.publish();
            }
        }
        self.timer = Some(cx.set_timeout(Duration::from_millis(self.cadence), ()));
    }
    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        let views: Vec<View> = self
            .charts
            .iter()
            .filter(|_| self.mode != "none")
            .map(|chart| {
                Grid::new()
                    .height(48.0)
                    .children((chart.view(|_| {}),))
                    .into()
            })
            .collect();
        cx.window_frame(
            format!("Sidebar CPU probe: {}", self.mode),
            StackPanel::new().width(200.0).children(views),
        )
    }
}
#[derive(Default)]
struct PaintCounts {
    frames: std::sync::atomic::AtomicU64,
    hits: std::sync::atomic::AtomicU64,
    misses: std::sync::atomic::AtomicU64,
}

struct CountsLayer(std::sync::Arc<PaintCounts>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for CountsLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        use std::sync::atomic::Ordering::Relaxed;
        if event.metadata().target() == "guinea_widgets::chart::frame" {
            self.0.frames.fetch_add(1, Relaxed);
        } else {
            struct Hit(Option<bool>);
            impl tracing::field::Visit for Hit {
                fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
                    if field.name() == "hit" {
                        self.0 = Some(value);
                    }
                }
                fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
            }
            let mut hit = Hit(None);
            event.record(&mut hit);
            match hit.0 {
                Some(true) => {
                    self.0.hits.fetch_add(1, Relaxed);
                }
                Some(false) => {
                    self.0.misses.fetch_add(1, Relaxed);
                }
                None => {}
            }
        }
    }
}

fn main() {
    use std::sync::atomic::Ordering::Relaxed;
    use tracing_subscriber::prelude::*;
    let counts = std::sync::Arc::new(PaintCounts::default());
    let count_run = std::env::var_os("CHART_PROBE_COUNTS").is_some();
    if count_run {
        tracing_subscriber::registry()
            .with(
                CountsLayer(counts.clone()).with_filter(tracing_subscriber::filter::filter_fn(
                    |m| {
                        matches!(
                            m.target(),
                            "guinea_widgets::chart::frame" | "guinea_widgets::chart::cache"
                        )
                    },
                )),
            )
            .init();
    }
    App::run_component::<Probe>(()).unwrap();
    if count_run {
        eprintln!(
            "PAINT_COUNTS frames={} hits={} misses={}",
            counts.frames.load(Relaxed),
            counts.hits.load(Relaxed),
            counts.misses.load(Relaxed)
        );
    }
}
