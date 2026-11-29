use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Instant;

use windows_reactor::Callback;

use crate::frame_ready;

static START: OnceLock<Instant> = OnceLock::new();
static ENABLED: OnceLock<bool> = OnceLock::new();

thread_local! {
    static REQUEST: Cell<u64> = const { Cell::new(0) };
}

pub fn start() {
    START.get_or_init(Instant::now);
}

pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var_os("UNIPROC_WINDOW_TIMING").is_some())
}

pub fn mark(stage: &'static str) {
    if enabled() {
        let elapsed_us = START.get_or_init(Instant::now).elapsed().as_micros() as u64;
        let request = REQUEST.get();
        tracing::info!(target: "uniproc::window_timing", stage, elapsed_us, request, "window timing");
    }
}

#[cfg(feature = "panel-preview")]
pub fn request(source: &'static str) {
    if enabled() {
        REQUEST.set(REQUEST.get() + 1);
        mark(source);
    }
}

pub fn frame(stage: &'static str) -> Option<frame_ready::Subscription> {
    if !enabled() {
        return None;
    }

    match frame_ready::once(Callback::new(move |()| mark(stage))) {
        Ok(subscription) => Some(subscription),
        Err(error) => {
            tracing::warn!(%error, stage, "could not observe the first rendered frame");
            None
        }
    }
}
