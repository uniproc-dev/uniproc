#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(feature = "panel-preview")]
mod compact_window;
mod frame_ready;
mod layouts;
mod pages;
mod parts;
mod platform;
mod route_memory;
mod routes;
mod shortcut_capture;

mod menu;
#[cfg(feature = "native-ui-test")]
mod native_ui_test;
#[cfg(test)]
mod services_e2e;
mod table_events;
#[cfg(any(test, feature = "native-ui-test"))]
#[cfg_attr(not(test), allow(dead_code))]
mod test_agent;
#[cfg(test)]
mod test_support;
mod tracing_init;
mod window_press;
mod window_timing;
mod xaml_resources;

mod meta {
    use guinea::app::AppMeta;

    pub const RELEASE: AppMeta = guinea::app_meta!();
    pub const SETTINGS: &str = if cfg!(debug_assertions) {
        "settings-debug"
    } else {
        "settings"
    };

    pub const APP: AppMeta = {
        let mut meta = RELEASE;

        if cfg!(debug_assertions) {
            meta.name = "uniproc-debug";
            meta.identifier = "dev.uniproc.app.debug";
            meta.window_title = "uniproc (Debug)";
        }

        meta
    };
}

use std::{cell::RefCell, rc::Rc};

use anyhow::Context as _;
use guinea::observability::trace;
use guinea::winui::run;

#[cfg(all(feature = "dhat-heap", not(feature = "trace-allocations")))]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[cfg(all(feature = "trace-allocations", not(feature = "dhat-heap")))]
#[global_allocator]
static ALLOC: trace::allocations::Allocator = trace::allocations::allocator(std::alloc::System);

#[cfg(all(feature = "trace-allocations", feature = "dhat-heap"))]
#[global_allocator]
static ALLOC: trace::allocations::Allocator<dhat::Alloc> =
    trace::allocations::allocator(dhat::Alloc);

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "panel-preview")]
    let _compact_first_show = compact_window::install_first_show()?;

    #[cfg(feature = "native-ui-test")]
    if let Some(scenario) = std::env::var_os("UNIPROC_NATIVE_UI_TEST") {
        let scenario = scenario.to_str().context("Invalid native UI scenario name")?;
        return native_ui_test::run(scenario);
    }

    window_timing::start();

    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::builder()
        .file_name(std::env::var_os("UNIPROC_DHAT_FILE").unwrap_or_else(|| "dhat-heap.json".into()))
        .build();

    #[cfg(feature = "trace-allocations")]
    let _allocations = trace::allocations::Profiler::install(trace::allocations::Config {
        history_capacity: 4096,
    })?;

    tracing_init::init()?;
    window_timing::mark("logging_ready");

    domain::features::agent_link::wait_for_the_copy_it_replaces();
    window_timing::mark("reactor_enter");

    let recording = Rc::new(RefCell::new(None));
    let started = Rc::clone(&recording);
    let app_result = run(move |cx| {
        window_timing::mark("runtime_ready");
        let sink = trace::current_sink().context("Guinea application trace sink is unavailable")?;
        *started.borrow_mut() = trace::perfetto::from_env(&sink)?;

        let window = app::app(cx)?;
        window_timing::mark("application_installed");
        Ok(window)
    });

    let trace_result = recording
        .borrow_mut()
        .take()
        .map(|recording| recording.finish())
        .transpose();
    app_result?;
    trace_result?;

    Ok(())
}
