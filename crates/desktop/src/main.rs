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
#[cfg(test)]
mod services_e2e;
mod table_events;
#[cfg(test)]
mod test_agent;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod test_system;
mod tracing_init;
mod window_press;
mod xaml_resources;

mod meta {
    guinea::meta::manifest!();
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
    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::builder()
        .file_name(std::env::var_os("UNIPROC_DHAT_FILE").unwrap_or_else(|| "dhat-heap.json".into()))
        .build();

    #[cfg(feature = "trace-allocations")]
    let _allocations = trace::allocations::Profiler::install(trace::allocations::Config {
        history_capacity: 4096,
    })?;

    tracing_init::init()?;

    domain::features::agent_link::wait_for_the_copy_it_replaces();

    let recording = Rc::new(RefCell::new(None));
    let started = Rc::clone(&recording);
    let app_result = run(move |cx| {
        let sink = trace::current_sink().context("Guinea application trace sink is unavailable")?;
        *started.borrow_mut() = trace::perfetto::from_env(&sink)?;

        app::app(cx)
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
