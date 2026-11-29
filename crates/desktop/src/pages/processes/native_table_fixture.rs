use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Context;
use app_contracts::features::agents::{
    AgentStateRequest, EnvironmentKind, LinuxEnvironmentInfo, LinuxProcessStats, RemoteScan,
    RemoteScanResult, SignatureStatus, WindowsMachineStats, WindowsProcessStats, WindowsReport,
};
use domain::features::processes::{settings::ProcessesSettings, windows_scan::AppWindows};
use guinea::prelude::FeatureBuilder;
use guinea_plugin_store::StoreAccess;

use super::record_action;
use crate::{platform::PlatformDeps, test_agent};

const NOTEPAD: u32 = 10;
const NOTEPAD_NET_BYTES_PER_SECOND: u64 = 1_250_000;
const NOTEPAD_DISK_BYTES_PER_SECOND: u64 = 2 << 20;

pub(super) fn configure(deps: &mut PlatformDeps) {
    deps.processes.windows = || {
        let mut windows = AppWindows::default();
        windows.add(NOTEPAD, 1001, "Untitled - Notepad".into());
        windows
    };
    test_agent::serve(phase_report("base"));
}

pub(super) fn observe(app: &FeatureBuilder, store: &amethystate::Store) -> anyhow::Result<()> {
    let step = std::env::var_os("UNIPROC_PROCESSES_TABLE_STEP")
        .map(PathBuf::from)
        .context("Missing Processes table fixture step file")?;
    let settings = store.try_settings::<ProcessesSettings>()?;
    let columns = settings.columns().order();
    let sections = settings.grouping().section_order();
    let bus = app.__scope().bus();
    let has_wsl = Rc::new(Cell::new(false));
    let current = has_wsl.clone();
    let publish = bus.clone();
    app.subscribe(move |_: AgentStateRequest| {
        if current.get() {
            publish.publish(linux_report());
        }
    });

    let mut previous = String::from("base");
    let mut report = phase_report("base");
    let started = Instant::now();
    let mut ranks = None;
    app.repeat(Duration::from_millis(50), move || {
        let next = std::fs::read_to_string(&step).unwrap_or_default();
        let next = next.trim();
        if next != previous && matches!(next, "grown" | "wsl") {
            report = phase_report(next);
            if next == "wsl" {
                has_wsl.set(true);
                bus.publish(linux_report());
            }
            previous = next.into();
        }
        update_counters(&mut report, started.elapsed());
        test_agent::serve(report.clone());
        let now = (
            columns.get(&"memory".to_string()),
            columns.get(&"cpu".to_string()),
            sections.get(&"app".to_string()),
        );
        if ranks != Some(now) {
            let (memory, cpu, app) = now;
            record_action(format_args!("ranks\t{memory:?}\t{cpu:?}\t{app:?}"));
            ranks = Some(now);
        }
    });
    Ok(())
}

fn update_counters(report: &mut WindowsReport, elapsed: Duration) {
    // The fake service takes snapshots of the latest report on its own cadence.
    // Keep counters advancing through phase changes and page sleep/wake.
    let notepad = report
        .processes
        .iter_mut()
        .find(|process| process.pid == NOTEPAD)
        .expect("all table fixture phases include Notepad");
    let seconds = elapsed.as_secs_f64();
    notepad.net_rx_bytes = (seconds * NOTEPAD_NET_BYTES_PER_SECOND as f64) as u64;
    notepad.disk_read_bytes = (seconds * NOTEPAD_DISK_BYTES_PER_SECOND as f64) as u64;
}

fn phase_report(step: &str) -> WindowsReport {
    let mut processes: Vec<_> = [
        (60, "RuntimeBroker.exe", 0.3),
        (NOTEPAD, "notepad.exe", 5.0),
        (21, "chrome.exe", 3.0),
        (22, "chrome.exe", 2.0),
        (23, "chrome.exe", 1.0),
        (30, "svchost.exe", 0.5),
        (40, "cmd.exe", 0.2),
        (41, "conhost.exe", 0.1),
        (50, "idle.exe", 0.0),
    ]
    .into_iter()
    .map(|(pid, name, cpu)| WindowsProcessStats {
        pid,
        name: name.into(),
        cpu_percent: cpu,
        private_working_set_bytes: 1_024_000 * u64::from(pid),
        is_service: pid == 30,
        signature: if [30, 60].contains(&pid) {
            SignatureStatus::Microsoft
        } else {
            SignatureStatus::ThirdParty
        },
        console_host_pid: if pid == 40 {
            41
        } else {
            0
        },
        parent_pid: if pid == 41 {
            40
        } else {
            0
        },
        ..Default::default()
    })
    .collect();
    match step {
        "grown" => processes.extend((200..300).map(|pid| WindowsProcessStats {
            pid,
            name: "status-count-filler.exe".into(),
            signature: SignatureStatus::ThirdParty,
            ..Default::default()
        })),
        "wsl" => processes.push(WindowsProcessStats {
            pid: 70,
            name: "vmmemWSL".into(),
            cpu_percent: 1.5,
            signature: SignatureStatus::ThirdParty,
            ..Default::default()
        }),
        _ => {}
    }
    WindowsReport {
        processes,
        machine: WindowsMachineStats {
            total_physical_bytes: 16 << 30,
            available_physical_bytes: 12 << 30,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn linux_report() -> RemoteScanResult {
    RemoteScanResult::Scan(RemoteScan {
        schema_id: "wsl",
        processes: [
            (NOTEPAD, 1, 1, "init"),
            (90, 2, 1, "bash"),
            (95, 3, 2, "cupsd"),
        ]
        .into_iter()
        .map(|(global_pid, local_pid, mnt_ns, name)| LinuxProcessStats {
            global_pid,
            local_pid,
            mnt_ns,
            pid_ns: 1,
            name: name.into(),
            ..Default::default()
        })
        .collect(),
        environments: vec![
            LinuxEnvironmentInfo {
                mnt_ns: 2,
                pid_ns: 1,
                name: "".into(),
                kind: EnvironmentKind::Unknown,
            },
            LinuxEnvironmentInfo {
                mnt_ns: 1,
                pid_ns: 1,
                name: "Ubuntu".into(),
                kind: EnvironmentKind::CurrentDistro,
            },
        ],
        machine: Default::default(),
        docker_containers: Vec::new(),
    })
}
