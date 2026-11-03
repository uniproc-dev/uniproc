#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod layouts;
mod pages;
mod parts;
mod platform;
mod route_memory;
mod routes;
#[cfg(test)]
mod test_agent;
#[cfg(test)]
mod test_system;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod services_e2e;
mod tracing_init;
mod window_press;
mod table_events;
mod menu;
mod xaml_resources;

mod meta {
    guinea::meta::manifest!();
}

use std::{cell::RefCell, rc::Rc};

use anyhow::Context as _;
use guinea::observability::trace;
use guinea::winui::run;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::builder()
        .file_name(std::env::var_os("UNIPROC_DHAT_FILE").unwrap_or_else(|| "dhat-heap.json".into()))
        .build();

    tracing_init::init()?;
    domain::features::agent_link::wait_for_the_copy_it_replaces();

    let recording = Rc::new(RefCell::new(None));
    let started = Rc::clone(&recording);
    let app_result = run(move |cx| {
        let sink = trace::current_sink().context("Guinea application trace sink is unavailable")?;
        *started.borrow_mut() = trace::perfetto::from_env(&sink)?;
        app::app(cx)
    });
    let trace_result = recording.borrow_mut().take().map(|recording| recording.finish()).transpose();
    app_result?;
    trace_result?;
    Ok(())
}
