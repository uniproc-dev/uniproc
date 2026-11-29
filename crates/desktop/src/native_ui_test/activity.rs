use std::{env, fs, time::Duration};

use app_contracts::features::agents::{
    ProcessCame, ProcessEvent, ProcessInstance, ProcessWent, WindowsProcessEvents, WindowsReport,
};
use app_contracts::features::wsl::{AgentPresence, DistroRow};
use domain::features::wsl::DistroScan;

use crate::{platform::PlatformDeps, test_agent};

const SECOND: u64 = 10_000_000;

fn instance(pid: u32) -> ProcessInstance {
    ProcessInstance { pid, sequence: 1 }
}

fn started(pid: u32, parent: u32, at: u64, image_path: &str, command_line: &str) -> ProcessEvent {
    ProcessEvent::Came(ProcessCame {
        instance: instance(pid),
        parent: instance(parent),
        at,
        image_path: image_path.into(),
        command_line: command_line.into(),
        ..Default::default()
    })
}

fn exited(pid: u32, at: u64, name: &str, code: u32) -> ProcessEvent {
    ProcessEvent::Went(ProcessWent {
        instance: instance(pid),
        at,
        image_name: name.into(),
        exit_code: code,
        ..Default::default()
    })
}

pub(super) fn configure(deps: &mut PlatformDeps) {
    let now = (deps.activity.now)();
    let quick = now - 25 * SECOND;
    let slow = now - 8 * 60 * SECOND;
    let git = r"C:\Tools\git.exe";
    let events = if env::var_os("UNIPROC_ACTIVITY_EXITS_ONLY").is_some_and(|mode| mode == "1") {
        vec![
            exited(30, now - SECOND, "", 0),
            exited(31, now - 2 * SECOND, "coded.exe", 3),
        ]
    } else {
        vec![
            started(
                4,
                1,
                now - 15 * SECOND,
                r"C:\Launcher\launcher.exe",
                "launcher.exe",
            ),
            started(20, 4, now - 11 * SECOND, git, "git.exe"),
            started(21, 4, now - 10 * SECOND, git, "git.exe"),
            started(22, 4, now - 9 * SECOND, git, "git.exe"),
            started(23, 1, quick, r"C:\Tools\tool.exe", "tool.exe --check"),
            exited(23, quick + 340 * SECOND / 1000, "tool.exe", 0),
            started(24, 1, slow, r"C:\Tools\slow.exe", "slow.exe"),
            exited(24, slow + 6 * 60 * SECOND, "slow.exe", 0),
            started(
                25,
                1,
                now - SECOND,
                r"C:\Windows\System32\taskhostw.exe",
                "taskhostw.exe",
            ),
            started(
                26,
                1,
                now - 2 * 3600 * SECOND,
                r"C:\Tools\earlier.exe",
                "earlier.exe",
            ),
        ]
    };

    test_agent::serve(WindowsReport::default());
    test_agent::tell(WindowsProcessEvents {
        events: events.into(),
        ..Default::default()
    });

    if let Some(step) = env::var_os("UNIPROC_NATIVE_ACTIVITY_UPDATE_FILE") {
        std::thread::spawn(move || {
            for _ in 0..4800 {
                match fs::read_to_string(&step) {
                    Ok(command) if command == "append" => {
                        let events = [
                            started(
                                27,
                                1,
                                now,
                                r"C:\Fixtures\fixture-newer.exe",
                                "fixture-newer.exe",
                            ),
                            started(
                                28,
                                1,
                                now + SECOND,
                                r"C:\Fixtures\fixture-latest.exe",
                                "fixture-latest.exe",
                            ),
                        ];
                        test_agent::tell(WindowsProcessEvents {
                            events: events.to_vec().into(),
                            ..Default::default()
                        });
                        break;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                    _ => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        });
    }
}

pub(super) fn configure_wsl(deps: &mut PlatformDeps) {
    test_agent::serve(WindowsReport::default());
    deps.wsl.scan = scan_wsl;
}

fn scan_wsl(_: Duration) -> DistroScan {
    Box::pin(async {
        let mut names = vec!["Alpha", "Beta", "Gamma"];
        if let Some(path) = env::var_os("UNIPROC_WSL_SCAN_FILE") {
            match fs::read_to_string(&path)?.trim() {
                "rescan" => {
                    fs::write(path, "scanned")?;
                    names.insert(0, "Aardvark");
                }
                "scanned" => names.insert(0, "Aardvark"),
                _ => (),
            }
        }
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
