mod actions;
mod events;
mod tasks;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use app_contracts::features::agents::{WindowsReport, WindowsReportMessage};
use app_contracts::features::metrics::CpuHistorySample;
use app_contracts::features::process_chart::*;
use app_contracts::features::window::WindowPresentationChanged;
use futures::stream::AbortHandle;
use guinea::prelude::*;
use uniproc_windows_agent::agent::Agent;

use super::book::Book;
use super::rates::Batch;
use super::settings::ProcessChartSettings;
use crate::features::agents::cpu::CpuTransport;

pub(super) enum Streamed {
    Sample { epoch: u64, batch: Batch },
    Ended { epoch: u64, error: String },
}

struct Inspected {
    epoch: u64,
    composition: CpuComposition,
}

pub(super) struct ProcessChartActor {
    push: Push<ProcessChartState>,
    book: Book,
    transport: Option<Agent>,
    watching: Option<AbortHandle>,
    epoch: u64,
    active: bool,
    presented: bool,
    interval: u64,
    period: Option<CpuPeriod>,
    persistent: bool,
    top: Vec<u64>,
    frozen: Option<Book>,
    frozen_window: Option<CpuPeriod>,
    report_at: Option<u64>,
    inspection_at: u64,
    inspection_epoch: u64,
    inspecting: bool,
    wanted: bool,
    settings: ProcessChartSettings,
    saved_at: u64,
    saved_revision: u64,
}

impl ProcessChartActor {
    pub fn new(
        push: Push<ProcessChartState>,
        book: Book,
        settings: ProcessChartSettings,
        interval: u64,
    ) -> Self {
        let saved_revision = book.revision();
        Self {
            push,
            book,
            transport: None,
            watching: None,
            epoch: 0,
            active: false,
            presented: true,
            interval,
            period: None,
            persistent: settings.persistent().get(),
            top: Vec::new(),
            frozen: None,
            frozen_window: None,
            report_at: None,
            inspection_at: 0,
            inspection_epoch: 0,
            inspecting: false,
            wanted: false,
            settings,
            saved_at: now_ms(),
            saved_revision,
        }
    }

    fn stop(&mut self) {
        self.epoch += 1;

        if let Some(watching) = self.watching.take() {
            watching.abort();
        }

        self.report_at = None;
    }

    fn connection(&self, connected: bool) {
        self.push.send(ProcessChartMsg::Connected(connected));
    }

    fn remember(&mut self, at: u64) {
        if at.saturating_sub(self.saved_at) >= 60_000 || self.saved_revision != self.book.revision()
        {
            self.settings.slots().set(self.book.saved());
            self.saved_at = at;
            self.saved_revision = self.book.revision();
        }
    }

    fn inspect(&mut self) {
        self.wanted = true;
    }

    fn work(&mut self) -> Option<impl Future<Output = Inspected> + Send + 'static + use<>> {
        if self.inspecting || !self.wanted {
            return None;
        }

        self.wanted = false;
        self.inspecting = true;
        let book = self.frozen.as_ref().unwrap_or(&self.book).clone();
        let persistent = self.persistent && self.active && self.presented;
        let window = self.frozen_window.or_else(|| {
            if persistent {
                book.inspection_window()
            } else {
                None
            }
        });

        let period = self.period.or(window.filter(|_| persistent));
        let epoch = self.inspection_epoch;
        let top = self.top.clone();

        Some(async move {
            let mut composition = book.compose_at(period, window, &top);
            book.align_reference(&mut composition, window);
            Inspected { epoch, composition }
        })
    }
}

impl Drop for ProcessChartActor {
    fn drop(&mut self) {
        self.stop();
    }
}

actor! {
    ProcessChartActor {
        handlers {
            Restart => { task Streamed }
            SetCpuInterval => { send Restart }
            PresentProcessChart => { send Restart, task Inspected }
            SelectCpuPeriod => { task Inspected }
            SetPersistentCpuComposition => { task Inspected }
            FreezeCpuWindow => { task Inspected }
            Streamed => { task Retry, task Inspected }
            Inspected => { task Inspected loop }
            Retry => { send Restart loop }
        }
        subscribes {
            CpuTransport => { send Restart },
            WindowPresentationChanged => { send Restart },
            WindowsReportMessage,
            CpuHistorySample => { task Inspected },
        }
    }
}

#[derive(Clone, Debug)]
struct Restart;

struct Retry(u64);

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |v| v.as_millis() as u64)
}
