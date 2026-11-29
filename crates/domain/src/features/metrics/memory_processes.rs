use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use app_contracts::features::agents::WindowsReport;
use app_contracts::features::metrics::{
    History, MEMORY_OTHER_LAYER, MEMORY_REMAINDER_LAYER, MemoryLayer, MemoryProcessComposition,
    MemoryProcessRow, MemoryProcessesMsg, MemoryProcessesState, MetricsHistorySample,
    PresentMemoryProcesses,
};
use guinea::prelude::*;

const INDIVIDUAL_LAYERS: usize = 4;

#[derive(Debug)]
struct Image {
    id: u64,
    last_seen: u64,
}

#[derive(Debug)]
struct Sample {
    at: u64,
    total: u64,
    used: u64,
    attributed: u64,
    private: HashMap<u64, u64>,
}

#[derive(Debug, Default)]
struct MemoryHistory {
    images: HashMap<(bool, String), Image>,
    samples: VecDeque<Sample>,
    rows: Vec<MemoryProcessRow>,
    next_id: u64,
}

impl MemoryHistory {
    fn record(&mut self, at: u64, report: &WindowsReport) {
        let machine = &report.machine;
        let total = machine.total_physical_bytes;
        if total == 0 || machine.available_physical_bytes > total {
            *self = Self::default();
            return;
        }

        if self.samples.back().is_some_and(|sample| sample.at == at) {
            self.samples.pop_back();
        }
        // The live viewport lags behind the newest sample. Let the chart clip
        // both the total and the layers using its actual window.
        if self.samples.len() == History::Points {
            self.samples.pop_front();
        }

        let oldest = self.samples.front().map_or(at, |sample| sample.at);
        self.images.retain(|_, image| image.last_seen >= oldest);

        let mut rows = HashMap::<u64, MemoryProcessRow>::new();
        for process in &report.processes {
            if process.pid == 0 || process.private_working_set_bytes == 0 {
                continue;
            }

            let has_path = !process.image_path.is_empty();
            let key = if has_path {
                &process.image_path
            } else {
                &process.name
            };
            let image = self
                .images
                .entry((has_path, key.to_lowercase()))
                .or_insert_with(|| {
                    self.next_id += 1;
                    Image {
                        id: self.next_id,
                        last_seen: at,
                    }
                });
            image.last_seen = at;

            let row = rows.entry(image.id).or_insert_with(|| MemoryProcessRow {
                id: image.id,
                layer: image.id,
                name: process.name.clone(),
                image: process.image_path.clone(),
                bytes: 0,
            });
            row.bytes = row.bytes.saturating_add(process.private_working_set_bytes);
        }

        self.rows = rows.into_values().collect();
        let private = self.rows.iter().map(|row| (row.id, row.bytes)).collect();
        let attributed = self.rows
            .iter()
            .fold(0_u64, |sum, row| sum.saturating_add(row.bytes));
        self.samples.push_back(Sample {
            at,
            total,
            used: machine.used_physical_bytes(),
            attributed,
            private,
        });
    }

    fn compose(&self) -> Option<MemoryProcessComposition> {
        let newest = self.samples.back()?;
        let mut rows = self.rows.clone();
        rows.sort_unstable_by_key(|row| (std::cmp::Reverse(row.bytes), row.id));

        let mut top: Vec<_> = rows
            .iter()
            .take(INDIVIDUAL_LAYERS)
            .map(|row| row.id)
            .collect();
        top.sort_unstable();
        let mut other_process_bytes = 0_u64;
        for row in rows.iter_mut().skip(top.len()) {
            row.layer = MEMORY_OTHER_LAYER;
            other_process_bytes = other_process_bytes.saturating_add(row.bytes);
        }

        let mut layers: Vec<_> = top
            .into_iter()
            .chain([MEMORY_OTHER_LAYER, MEMORY_REMAINDER_LAYER])
            .map(|id| MemoryLayer {
                id,
                points: Vec::with_capacity(self.samples.len()),
            })
            .collect();

        let mut timeline = Vec::with_capacity(self.samples.len());
        for sample in &self.samples {
            let percentage = |bytes: u64| bytes as f32 / sample.total as f32 * 100.0;
            timeline.push((sample.at, percentage(sample.used)));

            let mut lower = 0_u64;
            for layer in &mut layers {
                let upper = match layer.id {
                    MEMORY_OTHER_LAYER => sample.attributed,
                    MEMORY_REMAINDER_LAYER => sample.used.max(lower),
                    id => {
                        lower.saturating_add(sample.private.get(&id).copied().unwrap_or_default())
                    }
                };
                layer
                    .points
                    .push((sample.at, percentage(lower), percentage(upper)));
                lower = upper;
            }
        }

        Some(MemoryProcessComposition {
            total: timeline,
            layers,
            rows,
            capacity_bytes: newest.total,
            other_process_bytes,
            other_memory_bytes: newest.used.saturating_sub(newest.attributed),
        })
    }
}

#[derive(Debug)]
pub(super) struct MemoryProcessesActor {
    push: Push<MemoryProcessesState>,
    history: MemoryHistory,
    presented: bool,
}

impl MemoryProcessesActor {
    pub(super) fn new(push: Push<MemoryProcessesState>) -> Self {
        Self {
            push,
            history: MemoryHistory::default(),
            presented: false,
        }
    }

    fn publish(&self) {
        self.push.send(MemoryProcessesMsg(self.history.compose().map(Arc::new)));
    }
}

actor! {
    MemoryProcessesActor {
        handlers { PresentMemoryProcesses }
        subscribes { MetricsHistorySample }
    }
}

#[handler]
fn present(In(this, PresentMemoryProcesses(presented), _): In<MemoryProcessesActor, PresentMemoryProcesses>) {
    if this.presented != presented {
        this.presented = presented;
        if presented {
            this.publish();
        }
    }
}

#[handler]
fn on_metrics_history_sample(In(this, event, _): In<MemoryProcessesActor, MetricsHistorySample>) {
    match event {
        MetricsHistorySample::Report { at, report } => {
            this.history.record(at, &report);
            if this.presented {
                this.publish();
            }
        }
        MetricsHistorySample::Unavailable => {
            this.history = MemoryHistory::default();
            this.push.send(MemoryProcessesMsg(None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryHistory;
    use app_contracts::features::agents::{WindowsProcessStats, WindowsReport};

    #[test]
    fn live_plot_keeps_both_edge_anchors_for_all_layers() {
        let mut history = MemoryHistory::default();
        let mut report = WindowsReport::default();
        report.machine.total_physical_bytes = 100;
        report.machine.available_physical_bytes = 40;
        report.processes.push(WindowsProcessStats {
            pid: 42,
            name: "sample.exe".into(),
            private_working_set_bytes: 20,
            ..Default::default()
        });

        for at in (0..65_000).step_by(1_000) {
            history.record(at, &report);
        }
        history.record(65_000, &report);
        let plot = history.compose().unwrap();

        // The 60-second plot can still show samples older than 5,000 ms,
        // because the live chart delays its right edge to interpolate.
        assert_eq!(plot.total.first().map(|point| point.0), Some(0));
        assert_eq!(plot.total.last().map(|point| point.0), Some(65_000));
        for layer in &plot.layers {
            assert!(
                layer
                    .points
                    .iter()
                    .map(|point| point.0)
                    .eq(plot.total.iter().map(|point| point.0))
            );
        }
        assert!(
            plot.layers
                .last()
                .unwrap()
                .points
                .iter()
                .map(|&(at, _, upper)| (at, upper))
                .eq(plot.total)
        );
    }
}
