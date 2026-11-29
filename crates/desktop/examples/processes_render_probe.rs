#[path = "../../ui/examples/support/processes_fixture.rs"]
mod fixture;
#[path = "../../ui/examples/support/processes_profile.rs"]
mod profile;

use app_contracts::features::processes::{ProcessCategory, ProcessColumn, ProcessesState};
use app_contracts::features::settings::{NetworkUnits, Units};
use guinea::Mark;
use guinea::prelude::{Dispatch, Load};
use guinea_plugin_l10n::Localization;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use ui::l10n::L10n;
use ui::pages::processes::{ProcessesMsg, ProcessesPage};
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
    construction: Option<Construction>,
    forward: Callback<ProcessesMsg>,
    open_settings: Callback<()>,
    units: Units,
}

#[derive(Default)]
struct Construction {
    initial_rows: usize,
    initial_cells: BTreeMap<String, usize>,
}

impl Probe {
    const CONSTRUCTION_CASES: [&'static str; 8] = [
        "mount",
        "equal_report",
        "header_cpu",
        "sort",
        "select_first",
        "one_cpu",
        "network_scale",
        "network_units",
    ];

    fn case(&self) -> &'static str {
        if self.construction.is_some() {
            return Self::CONSTRUCTION_CASES[self.index];
        }
        match self.index {
            0 => "mount",
            1..=6 => "same_snapshot",
            7..=12 => "new_equal_snapshot",
            13..=18 => "metrics_and_rank",
            19..=24 => "metrics_stable_order",
            _ => "rank_only",
        }
    }

    fn prepare_construction(&mut self) {
        match self.case() {
            "equal_report" => self.state.rows = Load::Ready(self.state.rows().to_vec().into()),
            "header_cpu" => {
                let mut machine = self.state.machine_summary().unwrap().clone();
                machine.cpu_percent = 31.5;
                self.state.machine_summary = Load::Ready(machine);
            }
            "sort" => self.state.descending = !self.state.descending,
            "select_first" => {
                self.state.selected = Some(1000);
                self.state.selected_pids = vec![1000];
            }
            "one_cpu" | "network_scale" => {
                let mut rows = self.state.rows().to_vec();
                if self.case() == "one_cpu" {
                    rows[0].cpu_percent = 35.0;
                } else {
                    rows[0].net_bytes = 1_250_000;
                }
                self.state.rows = Load::Ready(rows.into());
            }
            "network_units" => self.units.network = NetworkUnits::Bytes,
            _ => {}
        }
    }

    fn verify_construction(&mut self, case: &str) {
        let Some(construct) = self.construction.as_mut() else {
            return;
        };
        let rows = self.samples.calls("processes_probe.row_view");
        let cells = self.samples.cells();
        let column = |column: ProcessColumn| cells.get(column.name()).copied().unwrap_or(0);
        println!("CONSTRUCTION {case} rows={rows} cells={cells:?}");
        match case {
            "mount" => {
                assert!(rows > 0, "no rendered table rows were measured");
                assert!(
                    cells.values().sum::<usize>() > rows,
                    "no rendered cell spans were measured"
                );
                construct.initial_rows = rows;
                construct.initial_cells = cells;
            }
            "equal_report" | "header_cpu" | "sort" => {
                assert_eq!(rows, 0, "{case} reconstructed rows");
                assert!(cells.is_empty(), "{case} reconstructed cells {cells:?}");
            }
            "one_cpu" => {
                assert!(
                    (1..construct.initial_rows).contains(&rows),
                    "CPU change rebuilt {rows} rows"
                );
                assert!(column(ProcessColumn::Cpu) > 0);
            }
            "network_scale" => {
                let name = column(ProcessColumn::Name);
                assert!(column(ProcessColumn::Net) > name, "{cells:?}");
                assert!(
                    name < construct.initial_cells[ProcessColumn::Name.name()],
                    "{cells:?}"
                );
                assert_eq!(column(ProcessColumn::Cpu), name, "{cells:?}");
            }
            "network_units" => {
                assert!(column(ProcessColumn::Net) > 0, "{cells:?}");
                for unaffected in [
                    ProcessColumn::Name,
                    ProcessColumn::Cpu,
                    ProcessColumn::Memory,
                    ProcessColumn::Disk,
                ] {
                    assert_eq!(column(unaffected), 0, "{cells:?}");
                }
            }
            _ => {}
        }
    }
}

impl Component for Probe {
    type Input = profile::Measurements;
    type Message = Message;

    fn create(samples: &Self::Input, cx: &ComponentContext<Self>) -> Self {
        let verify = std::env::var("UNIPROC_PROFILE_VERIFY_CELLS").is_ok_and(|value| value == "1");
        let count = if verify {
            9
        } else {
            std::env::var("UNIPROC_PROFILE_ROWS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(400)
        };
        let group_size = if verify {
            1
        } else {
            std::env::var("UNIPROC_PROFILE_GROUP_SIZE")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(1)
        };
        let mut state = fixture::state(fixture::rows(count, group_size, 0));
        if verify {
            let mut rows = state.rows().to_vec();
            for row in &mut rows {
                row.category = ProcessCategory::BackgroundThirdParty;
            }
            state.rows = Load::Ready(rows.into());
            state.sort_column = ProcessColumn::Cpu;
            state.selected = None;
        }
        Self {
            timer: Some(cx.set_timeout(Duration::from_secs(2), Message::Advance)),
            scene: TextBlock::new().text("Processes rendering probe").into(),
            page: ProcessesPage::new(None),
            state,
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
            construction: verify.then(Construction::default),
            forward: Callback::new(|_: ProcessesMsg| {}),
            open_settings: Callback::new(|()| {}),
            units: Units::default(),
        }
    }

    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        match message {
            Message::Advance => {
                if self.construction.is_some() {
                    self.prepare_construction();
                } else {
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
                                row.cpu_percent =
                                    (((row.pid - 1000) as usize * 7) % 100) as f32 / 10.0;
                            }

                            self.state.rows = Load::Ready(rows.into());
                        }
                        "rank_only" => self.state.descending = !self.state.descending,
                        _ => {}
                    }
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
                    self.forward.clone(),
                    self.open_settings.clone(),
                    self.units,
                    &Default::default(),
                    &Dispatch::nowhere(),
                    false,
                    &Default::default(),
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

                let case = self.case();
                self.verify_construction(case);
                let tag = format!("{case}-{}", self.index);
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

                let count = if self.construction.is_some() {
                    Self::CONSTRUCTION_CASES.len()
                } else {
                    31
                };
                if self.index == count {
                    let path = std::env::var("UNIPROC_PROFILE_REPORT")
                        .unwrap_or_else(|_| "target/processes-native.csv".into());

                    std::fs::write(&path, &self.report).unwrap();

                    std::fs::write(format!("{path}.spans.csv"), &self.spans).unwrap();
                    if self.construction.is_some() {
                        println!("PASS Processes native row and cell constructions");
                    }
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
