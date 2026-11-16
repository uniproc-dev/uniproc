#[path = "../src/frame_ready.rs"]
mod frame_ready;

use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::pages::activity::AfterFrame;

use app_contracts::features::activity::{
    ActivityRow, ActivityState, ActivityView, Came, Clock, Dot, Launcher, Lived, Scatter,
};
use app_contracts::features::agents::ProcessInstance;
use guinea::prelude::{Dispatch, Load};
use guinea_plugin_l10n::Localization;
use ui::l10n::L10n;
use ui::pages::activity::ActivityPage;
use ui::theme::Palette;
use windows_reactor::{
    App, Callback, ColorScheme, Component, ComponentContext, ComponentTimer, Grid, TextBlock, View,
    ViewContext,
};

enum Message {
    Mount,
    Measured,
    Clear,
    Refresh,
    Rendered { mount: Instant, at: Instant },
}

struct Probe {
    timer: Option<ComponentTimer>,
    refresh_timer: Option<ComponentTimer>,
    refresh_every: Option<Duration>,
    observation: Duration,
    updates: usize,
    scene: View,
    page: Option<ActivityPage>,
    state: ActivityState,
    l10n: L10n,
    index: usize,
    visits: Vec<usize>,
    pending: Instant,
    first_turn: f64,
    first_frame: Option<f64>,
    deferred: bool,
    build: f64,
    last: Instant,
    settling: Option<Instant>,
    gaps: Vec<f64>,
    report: String,
}

fn state(count: usize) -> ActivityState {
    let dot_count = std::env::var("UNIPROC_ACTIVITY_NATIVE_DOTS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let dots: Vec<_> = (0..dot_count)
        .map(|index| {
            Dot::new(
                ProcessInstance {
                    pid: index as u32 + 1,
                    sequence: 1,
                },
                36_000_000_000 + index as u64 * 36_000_000_000 / dot_count as u64,
                Lived::For((index as u64 % 100 + 1) * 1_000_000),
                false,
                None,
            )
        })
        .collect();
    let rows = (0..count)
        .map(|index| {
            ActivityRow::Came(Arc::new(Came {
                key: ProcessInstance {
                    pid: 1000 + index as u32,
                    sequence: 1,
                },
                at: Clock {
                    hour: 12,
                    minute: 30,
                    second: 0,
                },
                name: format!("Process {index}").into(),
                image_path: r"C:\Activity Fixture\process.exe".into(),
                command_line: "process.exe --sample".into(),
                working_dir: "".into(),
                user: "".into(),
                session_id: 1,
                elevated: None,
                launcher: Launcher::Unknown,
                chain: Vec::new(),
                parent_services: Arc::from([]),
                first_seen: false,
                exit: None,
                picks: Vec::new(),
                hue: None,
            }))
        })
        .collect();
    ActivityState {
        view: Load::Ready(Arc::new(ActivityView {
            rows,
            came: count,
            scatter: Arc::new(Scatter {
                now: 72_000_000_000,
                length: 36_000_000_000,
                pieces: if dots.is_empty() {
                    Vec::new()
                } else {
                    vec![dots.into()]
                },
                ..Default::default()
            }),
            ..Default::default()
        })),
        ..Default::default()
    }
}

impl Component for Probe {
    type Input = ();
    type Message = Message;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let refresh_every = std::env::var("UNIPROC_ACTIVITY_NATIVE_UPDATE_MS")
            .ok()
            .map(|value| Duration::from_millis(value.parse::<u64>().unwrap().max(1)));
        let observation = Duration::from_millis(
            std::env::var("UNIPROC_ACTIVITY_NATIVE_OBSERVE_MS")
                .ok()
                .map(|value| value.parse::<u64>().unwrap())
                .unwrap_or(350),
        );
        Self {
            refresh_timer: None, refresh_every, observation, updates: 0,
            timer: Some(cx.set_timeout(Duration::from_secs(2), Message::Mount)),
            scene: TextBlock::new().text("Activity mount probe").into(), page: None,
            state: state(0), l10n: L10n::for_tag("en").unwrap(), index: 0,
            visits: if refresh_every.is_some() { vec![200] } else { [0, 20, 200].into_iter().flat_map(|count| [count; 4]).collect() },
            pending: Instant::now(), first_turn: 0.0, first_frame: None,
            deferred: std::env::var_os("UNIPROC_ACTIVITY_NATIVE_DEFER").is_some(), build: 0.0, last: Instant::now(), settling: None, gaps: Vec::new(),
            report: "rows,visit,rust_view_ms,ui_turn_ms,first_rendered_ms,max_gap_ms,p95_gap_ms,samples,updates,steady_max_ms\n".into(),
        }
    }

    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        match message {
            Message::Mount => {
                self.state = state(self.visits[self.index]);
                self.page = Some(ActivityPage::default());
                self.updates = 0;
                self.refresh_timer = self
                    .refresh_every
                    .map(|interval| cx.set_timeout(interval, Message::Refresh));
                self.pending = Instant::now();
                self.last = self.pending;
                self.first_frame = None;
                self.settling = None;
                self.gaps.clear();
                self.scene = self.page.as_ref().unwrap().view(
                    &self.state,
                    &Dispatch::nowhere(),
                    &self.l10n,
                    Palette::of(ColorScheme::Dark),
                    Callback::new(|_| {}),
                    Callback::new(|()| {}),
                );

                self.build = self.pending.elapsed().as_secs_f64() * 1000.0;
                self.timer = Some(cx.set_timeout(Duration::from_millis(1), Message::Measured));
            }
            Message::Refresh => {
                if self.page.is_none() {
                    return;
                }

                let Load::Ready(view) = &mut self.state.view else {
                    return;
                };

                let scatter = Arc::make_mut(&mut Arc::make_mut(view).scatter);
                scatter.now += (self.refresh_every.unwrap().as_secs_f64() * 10_000_000.0) as u64;
                self.updates += 1;
                self.scene = self.page.as_ref().unwrap().view(
                    &self.state,
                    &Dispatch::nowhere(),
                    &self.l10n,
                    Palette::of(ColorScheme::Dark),
                    Callback::new(|_| {}),
                    Callback::new(|()| {}),
                );

                self.refresh_timer = self
                    .refresh_every
                    .map(|interval| cx.set_timeout(interval, Message::Refresh));
            }
            Message::Rendered { mount, at } => {
                if mount == self.pending && self.page.is_some() && self.first_frame.is_none() {
                    self.first_frame = Some(at.duration_since(mount).as_secs_f64() * 1000.0);
                }
            }
            Message::Measured => {
                let now = Instant::now();
                self.gaps
                    .push(now.duration_since(self.last).as_secs_f64() * 1000.0);
                self.last = now;

                if self.settling.is_none() {
                    self.first_turn = self.pending.elapsed().as_secs_f64() * 1000.0;
                    self.settling = Some(now);
                }

                if now.duration_since(self.settling.unwrap()) < self.observation {
                    self.timer = Some(cx.set_timeout(Duration::from_millis(10), Message::Measured));
                    return;
                }

                self.refresh_timer = None;
                let steady_max = self.gaps.iter().skip(1).copied().fold(0.0_f64, f64::max);
                self.gaps.sort_by(f64::total_cmp);
                let max = self.gaps.last().unwrap();
                let p95 = self.gaps[self.gaps.len() * 95 / 100];
                let first_frame = self
                    .first_frame
                    .map(|value| format!("{value:.3}"))
                    .unwrap_or_default();
                self.report.push_str(&format!(
                    "{},{},{:.3},{:.3},{first_frame},{max:.3},{p95:.3},{},{},{steady_max:.3}\n",
                    self.visits[self.index],
                    self.index % 4,
                    self.build,
                    self.first_turn,
                    self.gaps.len(),
                    self.updates
                ));
                println!(
                    "ACTIVITY_NATIVE rows={} visit={} turn_ms={:.3} rendered_ms={first_frame} max_gap_ms={max:.3}",
                    self.visits[self.index],
                    self.index % 4,
                    self.first_turn
                );

                self.index += 1;
                let drain = Duration::from_millis(
                    std::env::var("UNIPROC_ACTIVITY_NATIVE_DRAIN_MS")
                        .ok()
                        .map(|value| value.parse::<u64>().unwrap())
                        .unwrap_or(300),
                );

                self.timer = Some(cx.set_timeout(drain, Message::Clear));
            }
            Message::Clear => {
                self.refresh_timer = None;
                self.scene = TextBlock::new().text("Between visits").into();
                self.page = None;

                if self.index == self.visits.len() {
                    let path = std::env::var("UNIPROC_ACTIVITY_NATIVE_REPORT")
                        .unwrap_or_else(|_| "target/activity-native-mount.csv".into());

                    std::fs::write(path, &self.report).unwrap();
                    let _ = cx.close_window();
                    return;
                }

                self.timer = Some(cx.set_timeout(Duration::from_millis(100), Message::Mount));
            }
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        if self.page.is_some() {
            let mount = self.pending;
            let rendered = cx.callback(move |()| Message::Rendered {
                mount,
                at: Instant::now(),
            });

            cx.use_effect_guard("activity-probe::first-rendered", mount, move || {
                frame_ready::once(rendered)
                    .expect("WinUI Rendered must be available for the native probe")
            });
        }

        let scene: View = Grid::new()
            .width(1000.0)
            .height(720.0)
            .children((self.scene.clone(),))
            .into();

        let scene = windows_reactor::provide(
            ui::pages::activity::frame_context(),
            self.deferred.then_some(frame_ready::schedule as AfterFrame),
            scene,
        );

        cx.window_frame("Activity native mount probe", scene)
    }
}

fn main() {
    App::run_component::<Probe>(()).unwrap();
}
