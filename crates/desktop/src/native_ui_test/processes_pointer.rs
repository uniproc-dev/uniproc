use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use app_contracts::features::agents::{
    AgentStateRequest, EnvironmentKind, LinuxEnvironmentInfo, LinuxProcessStats, RemoteScan,
    RemoteScanResult, SignatureStatus, WindowsActionRequest, WindowsMachineStats,
    WindowsProcessStats, WindowsReport, WindowsServiceState, WindowsServiceStats,
};
use app_contracts::features::window::{Deactivated, PressedAway};
use domain::features::processes::{ProcessesDeps, windows_scan::AppWindows};
use domain::features::services::ServicesDeps;
use domain::platform::shell::ShellRequest;
use guinea::actor::event_bus::RpcRequest;
use guinea::observability::trace::{self, Observing, Point, Trace};
use guinea::prelude::*;

use super::record_action;
use crate::{platform::PlatformDeps, test_agent};

const NOTEPAD: u32 = 10;
const CHROME: [u32; 3] = [21, 22, 23];
const SERVICE_HOST: u32 = 30;
const CMD: u32 = 40;
const CONHOST: u32 = 41;
const IDLE: u32 = 50;
const WINDOW: isize = 1001;

pub(super) fn configure(deps: &mut PlatformDeps) -> anyhow::Result<()> {
    let step = std::env::var_os("UNIPROC_PROCESSES_POINTER_STEP")
        .map(PathBuf::from)
        .context("The Processes pointer fixture requires a report control file")?;
    let initial = std::fs::read_to_string(&step)?;
    anyhow::ensure!(initial.trim() == "base", "The initial step must be base");
    let log = std::env::var_os("UNIPROC_NATIVE_UI_LOG").context("Missing fixture action log")?;
    std::fs::OpenOptions::new().append(true).open(log)?;
    deps.processes = ProcessesDeps { windows, shell };
    deps.services = ServicesDeps {
        shell,
        launch: |request| record_action(format_args!("launch\t{}\t{}", request.file, request.args)),
    };

    let with_tree =
        std::env::var_os("UNIPROC_PROCESSES_TREE_FIXTURE").is_some_and(|value| value == "1");
    test_agent::serve(report("base", with_tree));
    std::thread::spawn(move || {
        let mut previous = initial.trim().to_owned();
        loop {
            match std::fs::read_to_string(&step) {
                Ok(contents) => {
                    let next = contents.trim();
                    if next != previous
                        && matches!(
                            next,
                            "base"
                                | "resort"
                                | "exit-notepad"
                                | "exit-chrome-member"
                                | "notepad-suspended"
                                | "service-stopped"
                                | "long-list"
                        )
                    {
                        test_agent::serve(report(next, with_tree));
                        previous = next.to_owned();
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
    Ok(())
}

pub(super) fn observe(app: &mut FeatureBuilder) {
    app.spawn(PointerObserver);
    if let Some(path) = std::env::var_os("UNIPROC_PROCESSES_POINTER_TRACE") {
        observe_reports(path);
    }
}

thread_local! {
    static TRACE: RefCell<Option<Observing>> = const { RefCell::new(None) };
}

fn observe_reports(path: std::ffi::OsString) {
    let sink = trace::current_sink().expect("the pointer fixture needs a trace sink");
    let log = RefCell::new(
        std::fs::OpenOptions::new()
            .append(true)
            .open(path)
            .expect("open pointer fixture trace log"),
    );
    let observer = sink.observe(move |event| {
        let (Trace::Begin(record) | Trace::Mark(record)) = event else {
            return;
        };
        let kind = match &record.point {
            Point::Publish { event, .. } if event.ends_with("WindowsReportMessage") => "report",
            Point::Push { reducer } if reducer.ends_with("ServicesState") => "services",
            Point::Render { segment, .. }
                if *segment == "Processes" || segment.ends_with("::Processes") =>
            {
                "processes-render"
            }
            _ => "-",
        };
        writeln!(
            log.borrow_mut(),
            "{}\t{}\t{kind}",
            record.id.get(),
            record.parent.map_or(0, |parent| parent.get())
        )
        .expect("write pointer fixture trace");
    });
    TRACE.with(|trace| {
        trace.replace(Some(observer));
    });
}

fn shell(request: ShellRequest) {
    record_action(format_args!("shell\t{request:?}"));
}

struct PointerObserver;

actor! {
    PointerObserver {
        subscribes { RpcRequest<WindowsActionRequest>, AgentStateRequest, PressedAway, Deactivated }
        publishes { RemoteScanResult }
    }
}

#[handler]
fn requested(In(_, request, _): In<PointerObserver, RpcRequest<WindowsActionRequest>>) {
    record_action(format_args!("rpc\t{:?}", request.payload.0));
}

#[handler]
fn away(In(_, _, _): In<PointerObserver, PressedAway>) {
    record_action(format_args!("window\tPressedAway"));
}

#[handler]
fn deactivated(In(_, _, _): In<PointerObserver, Deactivated>) {
    record_action(format_args!("window\tDeactivated"));
}

#[handler]
fn wsl_requested(In(_, _, cx): In<PointerObserver, AgentStateRequest>) {
    cx.publish(RemoteScanResult::Scan(RemoteScan {
        schema_id: "wsl",
        processes: [(NOTEPAD, "init"), (90, "bash"), (95, "cupsd")]
            .into_iter()
            .enumerate()
            .map(|(index, (pid, name))| LinuxProcessStats {
                global_pid: pid,
                local_pid: index as u32 + 1,
                mnt_ns: 1,
                name: name.into(),
                ..Default::default()
            })
            .collect(),
        environments: vec![LinuxEnvironmentInfo {
            mnt_ns: 1,
            pid_ns: 1,
            kind: EnvironmentKind::CurrentDistro,
            name: "Ubuntu".into(),
        }],
        machine: Default::default(),
        docker_containers: Vec::new(),
    }));
}

fn windows() -> AppWindows {
    let mut windows = AppWindows::default();
    windows.add(NOTEPAD, WINDOW, "Untitled - Notepad".into());
    windows
}

fn tree_processes() -> [WindowsProcessStats; 2] {
    const LAUNCHER: u32 = 1200;

    [
        (LAUNCHER, 0, 1, "fixture-launcher.exe", 8.0),
        (1201, LAUNCHER, 2, "fixture-worker.exe", 7.0),
    ]
    .map(
        |(pid, parent_pid, start_time, name, cpu_percent)| WindowsProcessStats {
            pid,
            parent_pid,
            start_time,
            name: name.into(),
            image_path: format!(r"C:\Process Fixtures\{name}").into(),
            cpu_percent,
            signature: SignatureStatus::ThirdParty,
            ..Default::default()
        },
    )
}

fn report(step: &str, with_tree: bool) -> WindowsReport {
    let mut processes: Vec<_> = [
        (NOTEPAD, "notepad.exe", 5.0),
        (CHROME[0], "chrome.exe", 3.0),
        (CHROME[1], "chrome.exe", 2.0),
        (CHROME[2], "chrome.exe", 1.0),
        (SERVICE_HOST, "svchost.exe", 0.5),
        (CMD, "cmd.exe", 0.2),
        (CONHOST, "conhost.exe", 0.1),
        (IDLE, "idle.exe", 0.0),
        (60, "RuntimeBroker.exe", 0.3),
        (70, "vmmemWSL", 0.15),
        (4, "System", 0.4),
    ]
    .into_iter()
    .map(|(pid, name, cpu_percent)| WindowsProcessStats {
        pid,
        name: name.into(),
        cpu_percent,
        private_working_set_bytes: 1_024_000 * u64::from(pid),
        image_path: format!(r"C:\Process Fixtures\{name}").into(),
        is_service: pid == SERVICE_HOST,
        is_kernel_process: pid == 4,
        console_host_pid: if pid == CMD {
            CONHOST
        } else {
            0
        },
        signature: if [4, SERVICE_HOST, 60].contains(&pid) {
            SignatureStatus::Microsoft
        } else {
            SignatureStatus::ThirdParty
        },
        ..Default::default()
    })
    .collect();
    if with_tree {
        processes.extend(tree_processes());
    }
    match step {
        "exit-notepad" => processes.retain(|row| row.pid != NOTEPAD),
        "exit-chrome-member" => processes.retain(|row| row.pid != CHROME[1]),
        "notepad-suspended" => {
            if let Some(notepad) = processes.iter_mut().find(|row| row.pid == NOTEPAD) {
                notepad.state.suspended = Some(true);
            }
        }
        "long-list" => {
            processes.extend((1..=80).map(|index| WindowsProcessStats {
                pid: 1000 + index,
                name: format!("wheel-fixture-{index:02}.exe").into(),
                signature: SignatureStatus::ThirdParty,
                ..Default::default()
            }));
        }
        "resort" => {
            for process in &mut processes {
                if process.pid == CMD || process.pid == CHROME[2] {
                    process.cpu_percent = 20.0;
                }
            }
        }
        _ => {}
    }
    WindowsReport {
        processes,
        services: [("Audiosrv", "Windows Audio"), ("Dhcp", "DHCP Client")]
            .into_iter()
            .map(|(name, title)| WindowsServiceStats {
                name: name.into(),
                display_name: title.into(),
                pid: SERVICE_HOST,
                state: if name == "Audiosrv" && step == "service-stopped" {
                    WindowsServiceState::Stopped
                } else {
                    WindowsServiceState::Running
                },
                accepted_controls: 1,
                image_path: r#""C:\Service Fixtures\host.exe" --service"#.into(),
                ..Default::default()
            })
            .collect(),
        machine: WindowsMachineStats {
            total_physical_bytes: 16 << 30,
            available_physical_bytes: 12 << 30,
            ..Default::default()
        },
        ..Default::default()
    }
}
