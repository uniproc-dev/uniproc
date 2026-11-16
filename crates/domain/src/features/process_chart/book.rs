use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use imbl::Vector;

use super::settings::SavedSlot;
mod composition;
use app_contracts::features::process_chart::CpuCell;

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
    trimmed: bool,
}

#[derive(Clone, Default)]
pub(super) struct Book {
    slots: Vec<Option<Record>>,
    keys: HashMap<String, usize>,
    next_id: u64,
    revision: u64,
    totals: Vector<composition::Total>,
    reference: Vector<Reference>,
}

#[derive(Clone)]
struct Reference {
    at: u64,
    total: f32,
    values: Arc<[(u64, Option<f32>)]>,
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

    pub fn take(&mut self, from: u64, to: u64, readings: Vec<Reading>) {
        if to < from {
            return;
        }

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

    #[cfg(test)]
    pub fn cells(&self) -> Arc<[Option<CpuCell>]> {
        self.slots
            .iter()
            .map(|record| record.as_ref().map(|record| record.cell.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests;
