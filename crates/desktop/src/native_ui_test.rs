use std::cell::RefCell;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, bail};
use app_contracts::features::agents::WindowsProcessStats;
use domain::features::compact::CompactDeps;
use domain::features::processes::{ProcessesDeps, windows_scan::AppWindows};
use domain::features::system::settings::SystemSettings;
use guinea::observability::trace::{self, Point, Trace};
use guinea::winui::{Window, run as run_window};
use guinea_plugin_store::StoreAccess;

use crate::layouts::MainWindow;
#[cfg(not(feature = "panel-preview"))]
use crate::layouts::ProcessesPreview;
use crate::platform::PlatformDeps;
use crate::routes::{ProcessesRoute, Route};
use crate::{app, test_agent};

mod activity;
#[path = "../tests/support/compact_shortcut.rs"]
mod compact_shortcut;
mod performance;
#[path = "pages/performance/native_disk_fixture.rs"]
mod performance_disk_fixture;
#[path = "pages/performance/native_fixture.rs"]
mod performance_fixture;
pub(crate) mod processes_overview_cases;
mod processes_pointer;
#[path = "pages/processes/native_table_fixture.rs"]
mod processes_table;
mod services;
#[path = "pages/services/native_pointer.rs"]
pub(crate) mod services_pointer;
#[path = "pages/services/native_presentation.rs"]
mod services_presentation;
#[path = "layouts/shell/native_fixture.rs"]
mod shell_fixture;
mod splash;
mod system;

fn record_action(line: std::fmt::Arguments<'_>) {
    let path = std::env::var_os("UNIPROC_NATIVE_UI_LOG").expect("native scenario log path");
    let mut log = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open the native scenario log");
    log.write_all(format!("{line}\n").as_bytes())
        .expect("record a fake action");
}

pub fn run(scenario: &str) -> anyhow::Result<()> {
    if scenario == "performance-disk-input" {
        return run_window(|_| Ok(performance_disk_fixture::window()));
    }

    let route = match std::env::var("UNIPROC_NATIVE_UI_ROUTE") {
        Ok(route) => Route::restore(&route).context("Unknown native UI fixture route")?,
        Err(std::env::VarError::NotPresent) => Route::Processes(ProcessesRoute::Overview),
        Err(error) => return Err(error.into()),
    };

    test_agent::reset(true);
    let mut deps = PlatformDeps {
        processes: ProcessesDeps {
            windows: AppWindows::default,
            shell: |_| {},
        },
        agent_link: test_agent::agent_link(),
        compact: CompactDeps::without_shortcuts(),
        ..PlatformDeps::default()
    };
    match scenario {
        "search" | "routing" | "settings" | "compact-preview" => {
            test_agent::serve(test_agent::search_report());
        }
        "compact-toggle" => {
            test_agent::serve(test_agent::search_report());
            if let Some(update) = std::env::var_os("UNIPROC_NATIVE_COMPACT_UPDATE") {
                let signal = PathBuf::from(update);
                thread::spawn(move || {
                    while !signal.is_file() {
                        thread::sleep(Duration::from_millis(25));
                    }

                    let mut report = test_agent::search_report();
                    report.processes.push(WindowsProcessStats {
                        pid: 43,
                        name: "SearchWorker-New.exe".into(),
                        ..Default::default()
                    });
                    test_agent::serve(report);
                });
            }
        }
        "compact-settings" => {
            test_agent::serve(test_agent::search_report());
            deps.compact.register = compact_shortcut::unavailable;
        }
        "processes-commands" => {
            test_agent::serve(test_agent::search_report());
            deps.processes.shell = |request| record_action(format_args!("{request:?}"));
        }
        "processes-pointer" => processes_pointer::configure(&mut deps)?,
        "processes-overview-cases" => processes_overview_cases::configure(&mut deps)?,
        "processes-table" => processes_table::configure(&mut deps),
        "activity" => activity::configure(&mut deps),
        "performance" => performance::configure(&mut deps),
        "performance-input" => performance_fixture::configure_participants(&mut deps),
        "services" => services::configure(&mut deps),
        "services-pointer" => {
            services::configure(&mut deps);
            services_pointer::configure()?;
        }
        "services-presentation" => {
            services::configure(&mut deps);
            services_presentation::configure()?;
        }
        "splash" => splash::configure()?,
        "shell" => {}
        "system" => system::configure(&mut deps),
        "wsl" => activity::configure_wsl(&mut deps),
        _ => bail!("Unknown native UI fixture: {scenario}"),
    }

    let compact_preview = scenario == "compact-preview";
    let processes_overview = scenario == "processes-overview-cases";
    let observe_processes_pointer = scenario == "processes-pointer" || processes_overview;
    let observe_processes_table = scenario == "processes-table";
    let shell = scenario == "shell";
    let observe_performance = matches!(scenario, "performance" | "performance-input");
    let seed_autoruns = scenario == "system"
        && std::env::var_os("UNIPROC_NATIVE_UI_SYSTEM_SEED_PIN")
            .is_some_and(|value| value == "autoruns");
    let observer = Rc::new(RefCell::new(None));
    let capture = observer.clone();
    let result = run_window(move |cx| {
        if let Some(log) = std::env::var_os("UNIPROC_NATIVE_UI_TRACE") {
            let sink = trace::current_sink().context("No trace sink for the native fixture")?;
            let log = RefCell::new(OpenOptions::new().append(true).open(log)?);
            capture.replace(Some(sink.observe(move |entry| {
                let (Trace::Begin(record) | Trace::Mark(record)) = entry else {
                    return;
                };
                let (kind, name) = match &record.point {
                    Point::Render { segment, .. } => ("render", *segment),
                    Point::Push { reducer }
                        if [
                            "MetricsState",
                            "ServicesState",
                            "ActivityState",
                            "ProcessesState",
                        ]
                        .into_iter()
                        .any(|name| reducer.ends_with(name)) =>
                    {
                        ("push", *reducer)
                    }
                    Point::Publish { event, .. }
                        if [
                            "WindowPresentationChanged",
                            "WindowsReportMessage",
                            "WindowsProcessEvents",
                        ]
                        .into_iter()
                        .any(|name| event.ends_with(name)) =>
                    {
                        ("publish", *event)
                    }
                    _ => return,
                };
                writeln!(log.borrow_mut(), "{kind}\t{name}").expect("write native test trace");
            })));
        }
        let store = app::with_fake_dependencies(cx, deps)?;
        if shell {
            shell_fixture::attach(cx, &store)?;
        }
        if observe_processes_pointer {
            processes_pointer::observe(cx);
        }
        if processes_overview {
            processes_overview_cases::seed(&store)?;
        }
        if observe_processes_table {
            processes_table::observe(cx, &store)?;
        }
        if observe_performance {
            performance_fixture::observe(cx);
        }
        if seed_autoruns {
            store
                .try_settings::<SystemSettings>()?
                .pinned()
                .upsert("autoruns", |_| 1)?;
        }
        if compact_preview {
            #[cfg(feature = "panel-preview")]
            return crate::compact_window::window(&store.try_settings()?);

            #[cfg(not(feature = "panel-preview"))]
            return Ok(Window::of::<ProcessesPreview>()
                .title("Processes")
                .at(ProcessesRoute::Overview));
        }
        let main = Window::of::<MainWindow>()
            .title("Uniproc native UI test")
            .at(route);
        #[cfg(feature = "panel-preview")]
        let main = main.named("full-main");
        Ok(main)
    });
    drop(observer);
    result
}
