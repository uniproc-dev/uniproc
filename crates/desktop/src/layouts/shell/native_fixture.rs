use std::any::type_name;
use std::cell::Cell;
use std::ffi::OsStr;
use std::io::Write;
use std::rc::Rc;
use std::{env, fs, path::PathBuf, sync::Arc, time::Duration};

use amethystate::Store;
use app_contracts::features::agents::{
    WindowsMachineSample, WindowsMachineStats, WindowsProcessStats, WindowsReport,
    WindowsReportMessage, WindowsServiceState, WindowsServiceStats,
};
use app_contracts::features::{services::ServicesState, settings::StartPage, window::PressedAway};
use domain::features::settings::settings::GeneralSettings;
use guinea::app::roots;
use guinea::observability::trace;
use guinea::prelude::FeatureBuilder;
use guinea_plugin_store::StoreAccess;

use crate::routes::{Route, ServicesRoute, SettingsRoute};
use crate::{layouts::ServicesArea, route_memory};

pub(crate) fn attach(cx: &FeatureBuilder, store: &Store) -> anyhow::Result<()> {
    if let Ok(width) = env::var("UNIPROC_NATIVE_SHELL_WIDTH") {
        store.set(["sidebar", "width"], &width.parse::<u64>()?)?;
    }
    store
        .try_settings::<GeneralSettings>()?
        .start_page()
        .set(StartPage::LastOpened.id().to_owned());

    let command = env::var_os("UNIPROC_NATIVE_SHELL_STEP").map(PathBuf::from);
    let saved = env::var_os("UNIPROC_NATIVE_SHELL_SAVED_ROUTE").map(PathBuf::from);
    let store = store.clone();
    let mut previous_step = String::new();
    let mut previous_route = None;
    cx.repeat(Duration::from_millis(25), move || {
        if let Some(path) = &saved
            && let Ok(route) = route_memory::restore(&store)
            && previous_route.as_ref() != Some(&route)
        {
            fs::write(path, route.save().unwrap()).expect("write the last-page observation");
            previous_route = Some(route);
        }

        let Some(path) = &command else {
            return;
        };
        let Ok(step) = fs::read_to_string(path) else {
            return;
        };
        if step == previous_step || step.is_empty() {
            return;
        }
        let Some((_, window)) = roots::opened().into_iter().next() else {
            return;
        };
        let _recording = trace::sink_of(window).map(|sink| trace::record_into(&sink));
        let bus = window.bus();
        let services_area = || {
            window
                .subtree()
                .into_iter()
                .find(|scope| guinea::mount::name(*scope) == Some(type_name::<ServicesArea>()))
        };
        match step.as_str() {
            "initial" => bus.publish(report("shell-before.exe", "Shell fixture service")),
            "rates" => {
                bus.publish(sample(0, 0));
                bus.publish(sample(10_000_000, 2 << 20));
            }
            "processes-update" | "processes-update-visible" => {
                bus.publish(report("shell-after.exe", "Shell fixture service"));
            }
            "services-pending" => {
                let nav = guinea::mount::navigator::<Route>(window);
                if nav.current() != Some(Route::Services(ServicesRoute::Overview)) {
                    return;
                }
                let Some(scope) = services_area().filter(|scope| scope.is_awake()) else {
                    return;
                };
                let trace = env::var_os("UNIPROC_NATIVE_UI_TRACE").expect("the fixture trace path");
                let marked = Cell::new(false);
                scope.on_sleep(move || {
                    if !marked.replace(true) {
                        mark_scope(&trace, "ServicesAsleep");
                    }
                });
                bus.publish(report("shell-after.exe", "Pending service update"));
                nav.to(Route::Settings(SettingsRoute::Overview));
            }
            "services-hidden" => {
                let Some(scope) = services_area().filter(|scope| !scope.is_awake()) else {
                    return;
                };
                let state = scope.state::<ServicesState>();
                let before = state.borrow().clone();
                bus.publish(report("shell-after.exe", "Service report while hidden"));
                let after = state.borrow().clone();
                let trace = env::var_os("UNIPROC_NATIVE_UI_TRACE").expect("the fixture trace path");
                let marker = if Rc::ptr_eq(&before, &after) {
                    "ServicesStateRetained"
                } else {
                    "ServicesStateChanged"
                };
                mark_scope(&trace, marker);
            }
            "leave-activity" => {
                bus.publish(PressedAway);
                guinea::mount::navigator::<Route>(window)
                    .to(Route::Services(ServicesRoute::Overview));
            }
            _ => panic!("unknown shell fixture step {step}"),
        }
        previous_step = step;
    });
    Ok(())
}

fn mark_scope(path: &OsStr, marker: &str) {
    let mut output = fs::OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open the fixture trace");
    writeln!(output, "scope\t{marker}").expect("record Services route state");
}

fn report(process: &str, service: &str) -> WindowsReportMessage {
    WindowsReportMessage::Report(Arc::new(WindowsReport {
        machine: WindowsMachineStats {
            cpu_current_mhz: 3800,
            cpu_max_mhz: 2900,
            ..Default::default()
        },
        processes: vec![WindowsProcessStats {
            pid: 64,
            name: process.into(),
            ..Default::default()
        }],
        services: vec![WindowsServiceStats {
            name: "shell-fixture".into(),
            display_name: service.into(),
            state: WindowsServiceState::Running,
            ..Default::default()
        }]
        .into(),
        ..Default::default()
    }))
}

fn sample(clock_100ns: u64, bytes: u64) -> WindowsMachineSample {
    WindowsMachineSample {
        machine: Arc::new(WindowsMachineStats {
            disk_read_bytes: bytes,
            net_rx_bytes: bytes / 2,
            ..Default::default()
        }),
        clock_100ns,
    }
}
