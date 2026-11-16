#[path = "../../ui/examples/support/processes_fixture.rs"]
mod fixture;
#[path = "../../ui/examples/support/processes_profile.rs"]
mod profile;

use app_contracts::features::processes::ProcessesState;
use app_contracts::features::settings::Units;
use guinea::prelude::{Dispatch, Load};
use guinea_plugin_l10n::Localization;
use std::time::{Duration, Instant};
use ui::l10n::L10n;
use ui::pages::processes::ProcessesPage;
use ui::theme::Palette;
use windows_reactor::{
    App, Callback, ColorScheme, Component, ComponentContext, ComponentTimer, Grid, TextBlock, View,
    ViewContext,
};

enum Message {
    Advance,
    Measured,
}

struct Probe {
    timer: Option<ComponentTimer>,
    scene: View,
    page: ProcessesPage,
    state: ProcessesState,
    l10n: L10n,
    index: usize,
    count: usize,
    group_size: usize,
    pending: Instant,
    last: Instant,
    settling: Option<Instant>,
    build: f64,
    first_turn: f64,
    gaps: Vec<f64>,
    report: String,
    spans: String,
    samples: profile::Measurements,
}

impl Probe {
    fn case(&self) -> &'static str {
        match self.index {
            0 => "mount",
            1..=6 => "same_snapshot",
            7..=12 => "new_equal_snapshot",
            13..=18 => "metrics_and_rank",
            19..=24 => "metrics_stable_order",
            _ => "rank_only",
        }
    }
}

impl Component for Probe {
    type Input = profile::Measurements;
    type Message = Message;

    fn create(samples: &Self::Input, cx: &ComponentContext<Self>) -> Self {
        let count = std::env::var("UNIPROC_PROFILE_ROWS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(400);
        let group_size = std::env::var("UNIPROC_PROFILE_GROUP_SIZE")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(1);
        Self {
            timer: Some(cx.set_timeout(Duration::from_secs(2), Message::Advance)),
            scene: TextBlock::new().text("Processes rendering probe").into(),
            page: ProcessesPage::new(None),
            state: fixture::state(fixture::rows(count, group_size, 0)),
            l10n: L10n::for_tag("en").unwrap(),
            index: 0,
            count,
            group_size,
            pending: Instant::now(),
            last: Instant::now(),
            settling: None,
            build: 0.0,
            first_turn: 0.0,
            gaps: Vec::new(),
            samples: samples.clone(),
            report: "case,visit,rows,group_size,rust_view_ms,ui_turn_ms,max_gap_ms\n".into(),
            spans: "case,span,calls,total_ms,median_ms,p95_ms\n".into(),
        }
    }

    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        match message {
            Message::Advance => {
                match self.case() {
                    "new_equal_snapshot" => {
                        self.state.rows = Load::Ready(self.state.rows().to_vec().into())
                    }
                    "metrics_and_rank" => {
                        self.state.rows =
                            Load::Ready(fixture::rows(self.count, self.group_size, self.index))
                    }
                    "metrics_stable_order" => {
                        let mut rows =
                            fixture::rows(self.count, self.group_size, self.index).to_vec();

                        for row in &mut rows {
                            row.cpu_percent = (((row.pid - 1000) as usize * 7) % 100) as f32 / 10.0;
                        }

                        self.state.rows = Load::Ready(rows.into());
                    }
                    "rank_only" => self.state.descending = !self.state.descending,
                    _ => {}
                }

                self.samples.clear();
                self.gaps.clear();
                self.settling = None;
                self.pending = Instant::now();
                self.last = self.pending;
                let table = self.page.view(
                    &self.state,
                    &Dispatch::nowhere(),
                    &self.l10n,
                    Palette::of(ColorScheme::Dark),
                    Callback::new(|_| {}),
                    Callback::new(|()| {}),
                    Units::default(),
                    &Default::default(),
                    &Dispatch::nowhere(),
                    false,
                );

                self.scene = Grid::new()
                    .children((
                        table,
                        ui::widgets::action_failure::action_failure(None, &self.l10n, || {}),
                    ))
                    .into();

                self.build = self.pending.elapsed().as_secs_f64() * 1000.0;
                self.timer = Some(cx.set_timeout(Duration::from_millis(1), Message::Measured));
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

                if now.duration_since(self.settling.unwrap()) < Duration::from_millis(300) {
                    self.timer = Some(cx.set_timeout(Duration::from_millis(10), Message::Measured));
                    return;
                }

                let tag = format!("{}-{}", self.case(), self.index);
                self.spans.push_str(&self.samples.report(&tag));
                self.report.push_str(&format!(
                    "{},{},{},{},{:.6},{:.6},{:.6}\n",
                    self.case(),
                    self.index,
                    self.count,
                    self.group_size,
                    self.build,
                    self.first_turn,
                    self.gaps.iter().copied().fold(0.0, f64::max)
                ));
                self.index += 1;

                if self.index == 31 {
                    let path = std::env::var("UNIPROC_PROFILE_REPORT")
                        .unwrap_or_else(|_| "target/processes-native.csv".into());

                    std::fs::write(&path, &self.report).unwrap();

                    std::fs::write(format!("{path}.spans.csv"), &self.spans).unwrap();
                    let _ = cx.close_window();
                    return;
                }

                self.timer = Some(cx.set_timeout(Duration::from_millis(300), Message::Advance));
            }
        }
    }

    fn view(&self, _: &Self::Input, cx: &mut ViewContext<Self>) -> View {
        cx.window_frame(
            "Processes rendering probe",
            Grid::new()
                .width(1000.0)
                .height(720.0)
                .children((self.scene.clone(),)),
        )
    }
}

fn main() {
    App::run_component::<Probe>(profile::Measurements::install()).unwrap();
}
