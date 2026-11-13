mod actions;
mod events;
mod tasks;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use app_contracts::features::agents::{WindowsReport, WindowsReportMessage};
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
    selected: Vec<u64>,
    inspection: CpuInspection,
    history: std::collections::BTreeMap<u64, CpuStatistics>,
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
    selected: Vec<u64>,
    period: Option<CpuPeriod>,
    report: Option<Arc<WindowsReport>>,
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
            selected: Vec::new(),
            period: None,
            report: None,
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

    fn cells(&self, connected: bool) {
        self.push.send(ProcessChartMsg::Cells {
            cells: self.book.cells(),
            connected,
        });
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
        let cells = self.book.cells();
        self.selected
            .retain(|id| cells.iter().flatten().any(|cell| cell.id == *id));
        self.wanted = true;
    }

    fn work(&mut self) -> Option<impl Future<Output = Inspected> + Send + 'static + use<>> {
        if self.inspecting || !self.wanted {
            return None;
        }
        self.wanted = false;
        self.inspecting = true;
        let mut book = self.book.clone();
        let selected = self.selected.clone();
        let period = self.period;
        let epoch = self.inspection_epoch;
        Some(async move {
            let history = book.history();
            book.retain_snapshot(&selected);
            let inspection = book.inspect(&selected, period);
            Inspected {
                epoch,
                selected,
                inspection,
                history,
            }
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
            SelectCpuCells => { task Inspected }
            SelectCpuPeriod => { task Inspected }
            Streamed => { task Retry, task Inspected }
            Inspected => { task Inspected loop }
            Retry => { send Restart loop }
        }
        subscribes {
            CpuTransport => { send Restart },
            WindowPresentationChanged => { send Restart },
            WindowsReportMessage,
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
