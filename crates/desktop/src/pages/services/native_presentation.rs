use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use app_contracts::features::agents::{WindowsReport, WindowsServiceState, WindowsServiceStats};

use crate::test_agent;

pub(super) fn configure() -> anyhow::Result<()> {
    let step = std::env::var_os("UNIPROC_NATIVE_SERVICES_STEP_FILE")
        .map(PathBuf::from)
        .context("The Services presentation scenario requires a report control file")?;
    test_agent::serve(report("Fixture service before minimize"));
    std::thread::spawn(move || {
        // The scenario writes the new step only after observing the minimize event.
        for _ in 0..4800 {
            match std::fs::read_to_string(&step) {
                Ok(command) if command == "update" => {
                    test_agent::serve(report("Fixture service updated while minimized"));
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                _ => std::thread::sleep(Duration::from_millis(25)),
            }
        }
    });
    Ok(())
}

fn report(display_name: &str) -> WindowsReport {
    WindowsReport {
        services: (0..128)
            .map(|index| WindowsServiceStats {
                name: format!("fixture-service-{index:03}").into(),
                display_name: if index == 0 {
                    display_name.into()
                } else {
                    format!("Service filler {index:03}").into()
                },
                state: WindowsServiceState::Running,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}
