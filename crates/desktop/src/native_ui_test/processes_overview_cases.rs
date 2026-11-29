use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use amethystate::Store;
use anyhow::{Context, bail};
use app_contracts::features::agents::{
    SignatureStatus, WindowsAction, WindowsProcessStats, WindowsReport, WindowsServiceState,
    WindowsServiceStats,
};
use app_contracts::features::processes::{ColumnConfig, ProcessColumn, ProcessWindow, StatusIcon};
use domain::features::agents::providers::windows::{SERVICE_DISPLAY_NAME, SERVICE_NAME};
use domain::features::processes::settings::ProcessesSettings;
use domain::features::processes::windows_scan::AppWindows;
use futures::future::BoxFuture;
use guinea_plugin_store::StoreAccess;

use super::record_action;
use crate::{platform::PlatformDeps, test_agent};

const CASE: &str = "UNIPROC_PROCESSES_OVERVIEW_CASE";
const CHROME: [u32; 3] = [21, 22, 23];
static HUNG_CHROME: AtomicBool = AtomicBool::new(false);

pub(super) fn configure(deps: &mut PlatformDeps) -> anyhow::Result<()> {
    super::processes_pointer::configure(deps)?;
    match std::env::var(CASE)?.as_str() {
        "HostedService" | "Focus" | "Pins" | "Headers" | "NameOnly" => {}
        "Protected" => test_agent::serve(protected()),
        "WindowGroup" => test_agent::serve(window_group()),
        "Identity" | "Details" | "PidSort" => {
            deps.processes.windows = AppWindows::default;
            test_agent::serve(cells());
        }
        "StatusBadges" => {
            let step = std::env::var_os("UNIPROC_PROCESSES_POINTER_STEP")
                .map(PathBuf::from)
                .context("Missing Processes report control file")?;
            HUNG_CHROME.store(true, Ordering::Relaxed);
            deps.processes.windows = badge_windows;
            test_agent::serve(badges(true));
            std::thread::spawn(move || {
                loop {
                    match std::fs::read_to_string(&step) {
                        Ok(value) if value.trim() == "badges-clear" => {
                            HUNG_CHROME.store(false, Ordering::Relaxed);
                            test_agent::serve(badges(false));
                            record_action(format_args!("report\tbadges-cleared"));
                            break;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                        _ => std::thread::sleep(Duration::from_millis(25)),
                    }
                }
            });
        }
        case => bail!("Unknown Processes overview case: {case}"),
    }
    Ok(())
}

pub(super) fn seed(store: &Store) -> anyhow::Result<()> {
    use ProcessColumn::*;

    let settings = store.try_settings::<ProcessesSettings>()?;
    let case = std::env::var(CASE)?;
    let enabled: &[ProcessColumn] = match case.as_str() {
        "NameOnly" => &[Name],
        "Identity" | "PidSort" => &[Name, Pid, ProcessName],
        "Details" => &[Name, Status, Publisher, CommandLine, Elevated],
        "StatusBadges" => {
            let field = settings.grouping().status_icons().clone();
            let mut icons = field.get();
            icons.set(StatusIcon::Debugged, true);
            field.set(icons);
            return Ok(());
        }
        _ => return Ok(()),
    };
    if case == "PidSort" {
        settings.grouping().by_type().set(false);
    }
    let columns = settings.columns();
    for column in ProcessColumn::ALL {
        let width = match column {
            Name => 155,
            Status => 94,
            Publisher => 135,
            CommandLine => 252,
            Elevated => 72,
            _ => column.default_config().width,
        };
        columns.configs().insert(
            column.id().to_string(),
            &ColumnConfig {
                width,
                visible: enabled.contains(&column),
            },
        )?;
    }
    Ok(())
}

pub(crate) fn act(action: &WindowsAction) -> Option<BoxFuture<'static, u32>> {
    if std::env::var("UNIPROC_NATIVE_UI_TEST").as_deref() != Ok("processes-overview-cases") {
        return None;
    }
    match action {
        WindowsAction::ServiceStop { name }
            if name == "Audiosrv" && std::env::var(CASE).as_deref() == Ok("HostedService") =>
        {
            Some(Box::pin(async { 170 }))
        }
        _ => None,
    }
}

fn process(pid: u32, name: &str) -> WindowsProcessStats {
    WindowsProcessStats {
        pid,
        name: name.into(),
        signature: SignatureStatus::ThirdParty,
        ..Default::default()
    }
}

fn protected() -> WindowsReport {
    const AGENT_PID: u32 = 71_001;
    WindowsReport {
        processes: vec![
            process(10, "notepad.exe"),
            process(std::process::id(), "uniproc.exe"),
            process(AGENT_PID, "uniproc-windows-agent.exe"),
            WindowsProcessStats {
                is_kernel_process: true,
                signature: SignatureStatus::Microsoft,
                ..process(4, "System")
            },
        ],
        services: vec![WindowsServiceStats {
            name: SERVICE_NAME.into(),
            display_name: SERVICE_DISPLAY_NAME.into(),
            pid: AGENT_PID,
            state: WindowsServiceState::Running,
            ..Default::default()
        }]
        .into(),
        ..Default::default()
    }
}

fn window_group() -> WindowsReport {
    WindowsReport {
        processes: vec![
            WindowsProcessStats {
                console_host_pid: 41,
                ..process(10, "notepad.exe")
            },
            process(11, "notepad.exe"),
            WindowsProcessStats {
                parent_pid: 10,
                ..process(41, "conhost.exe")
            },
        ],
        ..Default::default()
    }
}

fn cells() -> WindowsReport {
    let mut notepad = process(10, "notepad.exe");
    notepad.publisher = "Microsoft Windows".into();
    notepad.command_line = r#""C:\Windows\notepad.exe" notes.txt"#.into();
    notepad.elevated = Some(false);
    notepad.state.suspended = Some(true);
    let mut processes = vec![process(50, "idle.exe"), notepad, process(40, "cmd.exe")];
    processes.extend(CHROME.map(|pid| WindowsProcessStats {
        publisher: "Google LLC".into(),
        command_line: "chrome.exe --type=renderer".into(),
        ..process(pid, "chrome.exe")
    }));
    WindowsReport {
        processes,
        ..Default::default()
    }
}

fn badges(active: bool) -> WindowsReport {
    let mut processes: Vec<_> = CHROME.map(|pid| process(pid, "chrome.exe")).into();
    if active {
        let member = &mut processes[1];
        member.state.suspended = Some(true);
        member.state.efficiency_mode = Some(true);
        member.state.debugged = Some(true);
        member.elevated = Some(true);
    }
    WindowsReport {
        processes,
        ..Default::default()
    }
}

fn badge_windows() -> AppWindows {
    let mut windows = AppWindows::default();
    windows.add_window(
        CHROME[1],
        ProcessWindow {
            handle: 1002,
            title: "Editor - Chrome".into(),
            hung: HUNG_CHROME.load(Ordering::Relaxed),
        },
    );
    windows
}
