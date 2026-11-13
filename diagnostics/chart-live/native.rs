use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use guinea_widgets::chart::{
    Chart, ChartFrameTiming, ChartGrid, Interpolation, LineChartOptions, LineStroke, Live, LiveFps,
    Series,
};
use guinea_widgets::color::{hex, hex_alpha};
use windows_reactor::{
    App, Border, Component, ComponentContext, ComponentTimer, Grid, GridLength, TextBlock, View,
    ViewContext,
};

enum Message {
    Pulse,
}

struct Probe {
    charts: [Chart; 3],
    samples: Rc<RefCell<Vec<(usize, ChartFrameTiming)>>>,
    dropped: Rc<RefCell<usize>>,
    timer: Option<ComponentTimer>,
    start: Instant,
    last: Instant,
    phase: usize,
    tick: u64,
    scene: View,
    gaps: Vec<f64>,
    frames: String,
    summary: String,
    next_sequence: [u64; 3],
}

const NAMES: [&str; 4] = ["pixel", "smooth", "paused", "unmounted"];

impl Probe {
    fn publish(&self, tick: u64) {
        for chart in &self.charts {
            let points: Vec<_> = (0..61)
                .map(|i| {
                    let at = tick + i;
                    (
                        at * 1000,
                        (40.0 + (at as f32 * 0.47).sin() * 28.0 + (at as f32 * 1.7).sin() * 8.0)
                            .clamp(0.0, 100.0),
                    )
                })
                .collect();
            chart.publish(
                vec![
                    Series {
                        color: hex(0x60a5fa),
                        interpolation: Interpolation::Monotone,
                        fill: Some(hex_alpha(0x60a5fa, 36)),
                        points: points.clone(),
                    },
                    Series {
                        color: hex(0x60a5fa),
                        interpolation: Interpolation::Monotone,
                        fill: None,
                        points: points.into_iter().map(|(t, v)| (t, v * 0.3)).collect(),
                    },
                ],
                LineChartOptions {
                    background: None,
                    border: None,
                    grid: Some(ChartGrid {
                        every_t: Some(5000),
                        at_v: vec![25.0, 50.0, 75.0],
                        color: hex_alpha(0xffffff, 24),
                    }),
                    y_range: Some((0.0, 100.0)),
                    x_window: Some(60000),
                    corner_radius: Some(4.0),
                    live: Some(Live {
                        per_second: 1000.0,
                        lag: 1000,
                    }),
                },
            );
        }
    }

    fn scene(&self) -> View {
        if self.phase == 3 {
            return TextBlock::new().text("Unmounted").into();
        }
        Grid::new()
            .rows([GridLength::Pixel(180.0), GridLength::Pixel(52.0)])
            .children((
                Border::new()
                    .width(800.0)
                    .height(180.0)
                    .content(self.charts[0].view(|_| {})),
                Grid::new()
                    .grid_row(1)
                    .columns([GridLength::Pixel(220.0); 2])
                    .children((
                        Border::new()
                            .width(220.0)
                            .height(52.0)
                            .content(self.charts[1].view(|_| {})),
                        Border::new()
                            .grid_column(1)
                            .width(220.0)
                            .height(52.0)
                            .content(self.charts[2].view(|_| {})),
                    )),
            ))
            .into()
    }

    fn flush(&mut self) {
        let samples = self.samples.borrow();
        let mut counts = [0; 3];
        let mut missing = 0;
        for (index, frame) in samples.iter() {
            counts[*index] += 1;
            if frame.sequence != self.next_sequence[*index] {
                missing += 1;
            }
            self.next_sequence[*index] = frame.sequence + 1;
            let t = frame.timing;
            self.frames.push_str(&format!(
                "{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}\n",
                NAMES[self.phase],
                index,
                frame.sequence,
                t.device.as_secs_f64() * 1e6,
                t.surface.as_secs_f64() * 1e6,
                t.prepare.as_secs_f64() * 1e6,
                t.begin.as_secs_f64() * 1e6,
                t.paint.as_secs_f64() * 1e6,
                t.finish.as_secs_f64() * 1e6,
                t.attach.as_secs_f64() * 1e6
            ));
        }
        self.gaps.sort_by(f64::total_cmp);
        let p95 = self
            .gaps
            .get(self.gaps.len() * 95 / 100)
            .copied()
            .unwrap_or(0.0);
        let max = self.gaps.last().copied().unwrap_or(0.0);
        let line = format!(
            "{},{},{},{},{},{},{:.3},{:.3}\n",
            NAMES[self.phase],
            counts[0],
            counts[1],
            counts[2],
            missing,
            *self.dropped.borrow(),
            p95,
            max
        );
        print!("PHASE {line}");
        self.summary.push_str(&line);
    }
}

impl Component for Probe {
    type Input = ();
    type Message = Message;
    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let samples = Rc::new(RefCell::new(Vec::with_capacity(20000)));
        let dropped = Rc::new(RefCell::new(0));
        let charts: [Chart; 3] = std::array::from_fn(|index| {
            let chart = Chart::default();
            chart.set_live_fps(match std::env::var("CHART_PROBE_FPS").as_deref() {
                Ok("30") => LiveFps::Fps30,
                Ok("60") | Err(_) => LiveFps::Fps60,
                _ => panic!("CHART_PROBE_FPS must be 30 or 60"),
            });
            let samples = samples.clone();
            let dropped = dropped.clone();
            chart.set_series_stroke(1, LineStroke::Dash);
            chart.set_frame_observer(Some(Rc::new(move |frame| {
                let mut samples = samples.borrow_mut();
                if samples.len() < samples.capacity() {
                    samples.push((index, frame));
                } else {
                    *dropped.borrow_mut() += 1;
                }
            })));
            chart
        });
        let now = Instant::now();
        let mut probe = Self { charts, samples, dropped, timer: None, start:now,last:now,phase:0,tick:0,scene:Grid::new().into(),
            gaps:Vec::with_capacity(2000),frames:"phase,chart,sequence,device_us,surface_us,prepare_us,begin_us,paint_us,finish_us,attach_us\n".into(),
            summary:"phase,main_frames,mini1_frames,mini2_frames,sequence_gaps,overflow,heartbeat_p95_ms,heartbeat_max_ms\n".into(), next_sequence:[1;3] };
        probe.publish(0);
        probe.scene = probe.scene();
        probe.timer = Some(cx.set_timeout(Duration::from_millis(16), Message::Pulse));
        probe
    }
    fn update(&mut self, _: Message, cx: &ComponentContext<Self>) {
        let now = Instant::now();
        self.gaps
            .push(now.duration_since(self.last).as_secs_f64() * 1000.0);
        self.last = now;
        let elapsed = self.start.elapsed().as_secs_f64();
        if elapsed >= 12.0 {
            self.flush();
            self.phase += 1;
            if self.phase == 4 {
                let directory = std::env::var("CHART_PROBE_OUTPUT").unwrap();
                std::fs::write(format!("{directory}/frames.csv"), &self.frames).unwrap();
                std::fs::write(format!("{directory}/summary.csv"), &self.summary).unwrap();
                self.timer = None;
                let _ = cx.close_window();
                return;
            }
            self.samples.borrow_mut().clear();
            *self.dropped.borrow_mut() = 0;
            self.gaps.clear();
            for chart in &self.charts {
                chart.set_smooth_live(self.phase >= 1);
                chart.set_active(self.phase < 2);
            }
            self.scene = self.scene();
            self.start = Instant::now();
            self.tick = 0;
        }
        let tick = self.start.elapsed().as_secs();
        if tick != self.tick {
            self.tick = tick;
            if self.phase == 3 && tick == 1 {
                for chart in &self.charts {
                    chart.set_active(true);
                }
            }
            self.publish(tick);
        }
        self.timer = Some(cx.set_timeout(Duration::from_millis(16), Message::Pulse));
    }
    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_frame("Chart native timing probe", self.scene.clone())
    }
}

fn main() {
    App::run_component::<Probe>(()).unwrap();
}
