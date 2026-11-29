use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, bail};
use app_contracts::features::agents::{
    WindowsAction, WindowsReport, WindowsServiceState, WindowsServiceStats,
};
use futures::future::BoxFuture;

use super::record_action;
use crate::test_agent;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    Layout,
    Menu,
    Operations,
}

struct Fixture {
    case: Case,
    control: PathBuf,
    panel: Mutex<Option<(usize, bool)>>,
}

static FIXTURE: OnceLock<Fixture> = OnceLock::new();

pub(crate) fn configure() -> anyhow::Result<()> {
    let case = match std::env::var("UNIPROC_SERVICES_POINTER_CASE").as_deref() {
        Ok("ServicesLayout") => Case::Layout,
        Ok("ServicesMenu") => Case::Menu,
        Ok("ServicesOperations") => Case::Operations,
        _ => bail!("Choose a Services pointer case through services-wsl-pointer.ps1"),
    };
    let control = std::env::var_os("UNIPROC_SERVICES_POINTER_CONTROL")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .context("The Services pointer fixture requires a control directory")?;
    if FIXTURE
        .set(Fixture {
            case,
            control: control.clone(),
            panel: Mutex::default(),
        })
        .is_err()
    {
        bail!("The Services pointer fixture was already configured");
    }
    test_agent::serve(report(case, false));

    if case == Case::Layout {
        std::thread::spawn(move || {
            while control.is_dir() {
                if control.join("rename-beta").is_file() {
                    test_agent::serve(report(case, true));
                    record_action(format_args!("report\trename-beta"));
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        });
    }
    Ok(())
}

fn report(case: Case, renamed: bool) -> WindowsReport {
    use WindowsServiceState::{Paused, Running, Stopped};

    let rows: &[(&str, &str, WindowsServiceState, &str)] = match case {
        Case::Layout => &[
            ("alpha", "Alpha", Running, ""),
            (
                "beta",
                if renamed {
                    "Aardvark"
                } else {
                    "Beta"
                },
                Stopped,
                "",
            ),
            ("gamma", "Gamma", Paused, ""),
        ],
        Case::Menu => &[
            ("running", "Fixture Running", Running, ""),
            ("stopped", "Fixture Stopped", Stopped, ""),
            (
                "configured",
                "Fixture Configured",
                Stopped,
                r#""C:\Service Fixtures\host.exe" --service"#,
            ),
        ],
        Case::Operations => &[
            ("alpha", "Fixture Alpha", Running, ""),
            ("beta", "Fixture Beta", Running, ""),
            ("gamma", "Fixture Gamma", Running, ""),
            ("Audiosrv", "Windows Audio", Running, ""),
        ],
    };
    WindowsReport {
        services: rows
            .iter()
            .map(
                |&(name, display_name, state, image_path)| WindowsServiceStats {
                    name: name.into(),
                    display_name: display_name.into(),
                    image_path: image_path.into(),
                    state,
                    ..Default::default()
                },
            )
            .collect(),
        ..Default::default()
    }
}

pub(crate) fn act(action: &WindowsAction) -> Option<BoxFuture<'static, u32>> {
    let fixture = FIXTURE.get()?;
    let (kind, name) = match (fixture.case, action) {
        (Case::Menu, WindowsAction::ServiceRestart { name }) => ("restart", name),
        (Case::Menu, WindowsAction::ServiceStart { name }) => ("start", name),
        (Case::Operations, WindowsAction::ServiceStop { name })
            if matches!(name.as_str(), "alpha" | "beta" | "gamma" | "Audiosrv") =>
        {
            ("stop", name)
        }
        _ => {
            record_action(format_args!("unexpected\t{action:?}"));
            return Some(Box::pin(async { 87 }));
        }
    };
    record_action(format_args!("request\t{kind}\t{name}"));
    let name = name.clone();
    Some(Box::pin(async move {
        let code = if fixture.case == Case::Operations {
            let release = fixture.control.join(format!("reply-{name}"));
            while fixture.control.is_dir() && !release.is_file() {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            if !release.is_file() {
                return u32::MAX;
            }
            if name == "Audiosrv" {
                170
            } else {
                0
            }
        } else {
            0
        };
        record_action(format_args!("reply\t{kind}\t{name}\t{code}"));
        code
    }))
}

pub(crate) fn observe_panel(rows: usize, active: bool) {
    let Some(fixture) = FIXTURE
        .get()
        .filter(|fixture| fixture.case == Case::Operations)
    else {
        return;
    };
    let mut last = fixture.panel.lock().unwrap();
    if last.replace((rows, active)) != Some((rows, active)) {
        record_action(format_args!("panel\t{rows}\t{active}"));
    }
}
