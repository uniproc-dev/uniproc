use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use imbl::Vector;

use super::settings::SavedSlot;
use app_contracts::features::process_chart::{
    CpuCell, CpuConsumer, CpuInspection, CpuPeriod, CpuStatistics,
};

#[derive(Clone, Debug)]
pub(super) struct Reading {
    pub key: String,
    pub name: Arc<str>,
    pub image: Arc<str>,
    pub processes: u32,
    pub percent: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    from: u64,
    to: u64,
    value: Option<f32>,
}

#[derive(Clone)]
struct Record {
    key: String,
    cell: CpuCell,
    seen: u64,
    runs: Vector<Run>,
    lifetime: Arc<[u64; 1001]>,
    total: f64,
    measured: u64,
    peak: f32,
    peak_at: u64,
    trimmed: bool,
}

#[derive(Clone, Default)]
pub(super) struct Book {
    slots: Vec<Option<Record>>,
    keys: HashMap<String, usize>,
    next_id: u64,
    origin: Option<u64>,
    revision: u64,
}

struct Limit;

#[expect(non_upper_case_globals)]
impl Limit {
    const Runs: usize = 4096;
    const RetainMs: u64 = 24 * 60 * 60 * 1000;
}

impl Book {
    pub fn restore(saved: Vec<Option<SavedSlot>>, now: u64) -> Self {
        let mut book = Self::default();
        for saved in saved {
            let slot = book.slots.len();
            let record = saved
                .filter(|saved| {
                    now.saturating_sub(saved.seen) < Limit::RetainMs
                        && !book.keys.contains_key(&saved.key)
                })
                .map(|saved| {
                    book.next_id += 1;
                    book.keys.insert(saved.key.clone(), slot);
                    Record {
                        key: saved.key,
                        cell: CpuCell {
                            id: book.next_id,
                            name: saved.name.into(),
                            image: saved.image.into(),
                            processes: 0,
                            percent: None,
                        },
                        seen: saved.seen,
                        runs: Vector::new(),
                        lifetime: Arc::new([0; 1001]),
                        total: 0.0,
                        measured: 0,
                        peak: 0.0,
                        peak_at: now,
                        trimmed: false,
                    }
                });
            book.slots.push(record);
        }
        book
    }

    pub fn saved(&self) -> Vec<Option<SavedSlot>> {
        self.slots
            .iter()
            .map(|record| {
                record.as_ref().map(|record| SavedSlot {
                    key: record.key.clone(),
                    name: record.cell.name.to_string(),
                    image: record.cell.image.to_string(),
                    seen: record.seen,
                })
            })
            .collect()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn retain_snapshot(&mut self, ids: &[u64]) {
        self.keys.clear();
        for record in &mut self.slots {
            if record.as_ref().is_some_and(|r| !ids.contains(&r.cell.id)) {
                *record = None;
            }
        }
    }

    pub fn take(&mut self, from: u64, to: u64, readings: Vec<Reading>) {
        if to < from {
            return;
        }
        self.origin.get_or_insert(from);
        for record in self.slots.iter_mut().flatten() {
            record.cell.processes = 0;
            record.cell.percent = None;
        }
        for reading in readings {
            let slot = match self.keys.get(&reading.key) {
                Some(&slot) => slot,
                None => {
                    let slot = self
                        .slots
                        .iter()
                        .position(Option::is_none)
                        .unwrap_or(self.slots.len());
                    self.next_id += 1;
                    self.revision += 1;
                    self.keys.insert(reading.key.clone(), slot);
                    let record = Record {
                        key: reading.key,
                        cell: CpuCell {
                            id: self.next_id,
                            name: reading.name.clone(),
                            image: reading.image.clone(),
                            processes: 0,
                            percent: None,
                        },
                        seen: to,
                        runs: Vector::new(),
                        lifetime: Arc::new([0; 1001]),
                        total: 0.0,
                        measured: 0,
                        peak: 0.0,
                        peak_at: from,
                        trimmed: false,
                    };
                    if slot == self.slots.len() {
                        self.slots.push(Some(record));
                    } else {
                        self.slots[slot] = Some(record);
                    }
                    slot
                }
            };
            let record = self.slots[slot].as_mut().unwrap();
            record.cell.name = reading.name;
            record.cell.image = reading.image;
            record.cell.processes = reading.processes;
            record.cell.percent = reading
                .percent
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 100.0));
            record.seen = to;
            let from = record.runs.back().map_or(from, |run| from.max(run.to));
            if to <= from {
                continue;
            }
            let value = record.cell.percent;
            if let Some(percent) = record.cell.percent {
                let duration = to - from;
                Arc::make_mut(&mut record.lifetime)[(percent * 10.0).round() as usize] += duration;
                record.total += percent as f64 * duration as f64;
                record.measured += duration;
                if percent > record.peak {
                    record.peak = percent;
                    record.peak_at = from;
                }
            }
            let runs = &mut record.runs;
            if let Some(last) = runs.back_mut()
                && last.to == from
                && last.value == value
            {
                last.to = to;
            } else {
                if runs.len() == Limit::Runs {
                    runs.pop_front();
                    record.trimmed = true;
                }
                runs.push_back(Run { from, to, value });
            }
        }
        for slot in &mut self.slots {
            if slot.as_ref().is_some_and(|record| {
                record.cell.processes == 0 && to.saturating_sub(record.seen) >= Limit::RetainMs
            }) {
                self.keys.remove(&slot.as_ref().unwrap().key);
                *slot = None;
                self.revision += 1;
            }
        }
    }

    pub fn disconnect(&mut self) {
        for record in self.slots.iter_mut().flatten() {
            record.cell.percent = None;
            record.cell.processes = 0;
        }
    }

    pub fn cells(&self) -> Arc<[Option<CpuCell>]> {
        self.slots
            .iter()
            .map(|record| record.as_ref().map(|record| record.cell.clone()))
            .collect()
    }

    pub fn history(&self) -> BTreeMap<u64, CpuStatistics> {
        self.slots
            .iter()
            .flatten()
            .filter_map(|r| lifetime(r).map(|s| (r.cell.id, s)))
            .collect()
    }

    pub fn inspect(&self, ids: &[u64], requested: Option<CpuPeriod>) -> CpuInspection {
        let records: Vec<_> = self
            .slots
            .iter()
            .flatten()
            .filter(|record| ids.contains(&record.cell.id))
            .collect();
        let first = records
            .iter()
            .filter_map(|record| record.runs.front().map(|run| run.from))
            .min();
        let cutoff = records
            .iter()
            .filter(|record| record.trimmed)
            .filter_map(|record| record.runs.front().map(|run| run.from))
            .max()
            .unwrap_or(0);
        let from = first.map(|first| first.max(cutoff));
        let to = records
            .iter()
            .filter_map(|record| record.runs.back().map(|run| run.to))
            .max();
        let available = from
            .zip(to)
            .filter(|(from, to)| from < to)
            .map(|(from, to)| CpuPeriod { from, to });
        let period = available.and_then(|available| {
            let selected = requested.unwrap_or(available);
            let from = selected.from.max(available.from);
            let to = selected.to.min(available.to);
            (from < to).then_some(CpuPeriod { from, to })
        });
        let mut events: BTreeMap<u64, (f64, i32, i32)> = BTreeMap::new();
        let mut consumers = Vec::new();
        for record in records {
            let mut runs = Vec::new();
            if let Some(available) = available {
                for run in record.runs.iter() {
                    let (from, to) = (run.from.max(available.from), run.to.min(available.to));
                    if from >= to {
                        continue;
                    }
                    let value = run.value.unwrap_or(0.0) as f64;
                    let valid = i32::from(run.value.is_some());
                    let missing = i32::from(run.value.is_none());
                    let begin = events.entry(from).or_default();
                    *begin = (begin.0 + value, begin.1 + valid, begin.2 + missing);
                    let end = events.entry(to).or_default();
                    *end = (end.0 - value, end.1 - valid, end.2 - missing);
                    if let Some(value) = run.value
                        && let Some(period) = period
                    {
                        let (from, to) = (from.max(period.from), to.min(period.to));
                        if from < to {
                            runs.push((from, to, value));
                        }
                    }
                }
            }
            let lifetime = lifetime(record);
            consumers.push(CpuConsumer {
                id: record.cell.id,
                name: record.cell.name.clone(),
                processes: record.cell.processes,
                statistics: statistics(&runs),
                lifetime,
            });
        }
        let (mut sum, mut valid, mut missing) = (0.0f64, 0i32, 0i32);
        let mut before = None;
        let mut combined = Vec::new();
        for (at, delta) in events {
            if let Some(from) = before
                && from < at
                && valid > 0
                && missing == 0
            {
                combined.push((from, at, (sum as f32).clamp(0.0, 100.0)));
            }
            sum += delta.0;
            valid += delta.1;
            missing += delta.2;
            before = Some(at);
        }
        consumers.sort_by(|a, b| {
            let stat = |c: &CpuConsumer| {
                if requested.is_none() {
                    c.lifetime
                } else {
                    c.statistics
                }
            };
            stat(b)
                .map_or(-1.0, |s| s.p99)
                .total_cmp(&stat(a).map_or(-1.0, |s| s.p99))
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut segments: Vec<Vec<(u64, f32)>> = Vec::new();
        for &(from, to, value) in &combined {
            if segments
                .last()
                .and_then(|points| points.last())
                .is_none_or(|last| last.0 != from)
            {
                segments.push(Vec::new());
            }
            segments
                .last_mut()
                .unwrap()
                .extend([(from, value), (to, value)]);
        }
        let chosen: Vec<_> = combined
            .iter()
            .filter_map(|&(from, to, value)| {
                let p = period?;
                let (from, to) = (from.max(p.from), to.min(p.to));
                (from < to).then_some((from, to, value))
            })
            .collect();
        CpuInspection {
            origin: self.origin.unwrap_or(0),
            period,
            available,
            statistics: statistics(&chosen),
            segments: segments.into_iter().map(Arc::from).collect(),
            consumers: consumers.into(),
            full_history: requested.is_none(),
        }
    }
}

fn lifetime(record: &Record) -> Option<CpuStatistics> {
    distribution(
        record
            .lifetime
            .iter()
            .enumerate()
            .filter(|(_, ms)| **ms > 0)
            .map(|(v, &ms)| (v as f32 / 10.0, ms)),
        record.peak_at,
    )
    .map(|mut stats| {
        stats.average = (record.total / record.measured as f64) as f32;
        stats.peak = record.peak;
        stats
    })
}

fn statistics(runs: &[(u64, u64, f32)]) -> Option<CpuStatistics> {
    let peak_at = runs
        .iter()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map_or(0, |run| run.0);
    distribution(
        runs.iter().map(|&(from, to, value)| (value, to - from)),
        peak_at,
    )
}

fn distribution(values: impl Iterator<Item = (f32, u64)>, peak_at: u64) -> Option<CpuStatistics> {
    let mut ordered: Vec<_> = values
        .filter(|&(value, ms)| value.is_finite() && ms > 0)
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let measured_ms: u64 = ordered.iter().map(|v| v.1).sum();
    if measured_ms == 0 {
        return None;
    }
    let quantile = |percent: u64| {
        let threshold = (measured_ms as u128 * percent as u128).div_ceil(100);
        let mut elapsed = 0u128;
        for (index, &(value, ms)) in ordered.iter().enumerate() {
            elapsed += ms as u128;
            if elapsed >= threshold {
                return if percent == 50 && elapsed * 2 == measured_ms as u128 {
                    ordered
                        .get(index + 1)
                        .map_or(value, |next| (value + next.0) / 2.0)
                } else {
                    value
                };
            }
        }
        ordered.last().unwrap().0
    };
    Some(CpuStatistics {
        average: (ordered
            .iter()
            .map(|&(v, ms)| v as f64 * ms as f64)
            .sum::<f64>()
            / measured_ms as f64) as f32,
        median: quantile(50),
        p99: quantile(99),
        peak: ordered.last().unwrap().0,
        peak_at,
        measured_ms,
    })
}

#[cfg(test)]
mod tests;
