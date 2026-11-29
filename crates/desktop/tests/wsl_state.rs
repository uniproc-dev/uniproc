use std::cell::Cell;
use std::time::Duration;

use app_contracts::features::agents::{LinuxMachineStats, RemoteScan, RemoteScanResult};
use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
use app_contracts::features::wsl::{AgentPresence, DistroRow, WslState};
use domain::features::window_presentation::{
    ApplicationPresentationPlugin, WindowPresentationFeature, WindowPresentationSource,
};
use domain::features::wsl::{DistroScan, WslDeps, WslFeature};
use guinea::app::Harness;
use guinea_plugin_store::{StoreConfig, StorePlugin};

thread_local! {
    static ADDED_DISTRO: Cell<bool> = const { Cell::new(false) };
    static SCANS: Cell<u32> = const { Cell::new(0) };
}

fn listed(_: Duration) -> DistroScan {
    let mut names = vec!["Alpha", "Beta", "Gamma"];
    if ADDED_DISTRO.get() {
        names.insert(0, "Aardvark");
    }

    Box::pin(async move {
        Ok(names
            .into_iter()
            .map(|name| DistroRow {
                name: name.into(),
                running: true,
                is_default: false,
                agent: AgentPresence::NotChecked,
                metrics: None,
            })
            .collect())
    })
}

fn install(h: &mut Harness, scan: fn(Duration) -> DistroScan) {
    h.plugin::<StorePlugin>(StoreConfig::in_memory()).unwrap();
    h.plugin::<ApplicationPresentationPlugin>(()).unwrap();
    h.install::<WindowPresentationFeature>(&WindowPresentationSource::Manual)
        .unwrap();
    h.install::<WslFeature>(&WslDeps { scan }).unwrap();
    h.settled();
}

#[guinea::test(iterations = 4)]
fn the_wsl_scanner_updates_its_state_while_the_window_is_hidden(h: &mut Harness) {
    ADDED_DISTRO.set(false);
    install(h, listed);
    assert_eq!(h.state::<WslState>().total(), 3);

    h.act::<WindowPresentationState>(SetWindowPresented(false))
        .settle();
    ADDED_DISTRO.set(true);
    h.advance(Duration::from_secs(3));
    let state = h.state::<WslState>();
    assert_eq!(state.total(), 4);
    let names: Vec<_> = state
        .distros()
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(names, ["Aardvark", "Alpha", "Beta", "Gamma"]);
}

fn hanging(_: Duration) -> DistroScan {
    SCANS.set(SCANS.get() + 1);
    Box::pin(std::future::pending())
}

fn answering(_: Duration) -> DistroScan {
    SCANS.set(SCANS.get() + 1);
    Box::pin(async { Ok(Vec::new()) })
}

fn scans_in_ten_seconds(h: &mut Harness, scan: fn(Duration) -> DistroScan) -> u32 {
    SCANS.set(0);
    install(h, scan);
    h.advance(Duration::from_secs(10));
    SCANS.get()
}

#[guinea::test(iterations = 4)]
fn a_wsl_that_does_not_answer_is_not_asked_again(h: &mut Harness) {
    assert_eq!(scans_in_ten_seconds(h, hanging), 1);
}

#[guinea::test(iterations = 4)]
fn a_wsl_that_answers_is_asked_every_tick(h: &mut Harness) {
    assert!(scans_in_ten_seconds(h, answering) > 1);
}

fn sampled(h: &Harness, busy_ns: u64, at_ns: u64) {
    h.publish(RemoteScanResult::Scan(RemoteScan {
        schema_id: "wsl",
        processes: Vec::new(),
        machine: LinuxMachineStats {
            busy_ns,
            last_tsc: at_ns,
            cpu_count: 4,
            ..LinuxMachineStats::default()
        },
        environments: Vec::new(),
        docker_containers: Vec::new(),
    }))
    .settle();
}

#[guinea::test(iterations = 4)]
fn the_machine_cpu_is_measured_over_the_time_between_the_agents_samples(h: &mut Harness) {
    install(h, answering);
    let second = Duration::from_secs(1).as_nanos() as u64;

    sampled(h, 0, 10 * second);
    sampled(h, second, 11 * second);
    let percent = h
        .state::<WslState>()
        .machine
        .as_ref()
        .and_then(|machine| machine.cpu_percent);
    assert!(
        percent.is_some_and(|percent| (percent - 25.0).abs() < 0.01),
        "{percent:?}"
    );
}
