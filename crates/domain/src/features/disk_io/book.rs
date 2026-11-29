use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;

use app_contracts::features::performance::disk::*;

const RETAINED_BUCKETS: usize = DISK_PLOT_BUCKETS + DISK_BUCKETS_PER_SECOND;
const SECOND_TICKS: u64 = DISK_BUCKET_TICKS * DISK_BUCKETS_PER_SECOND as u64;

pub(super) struct Row {
    pub disk: Option<u32>,
    pub process: DiskProcessId,
    pub name: Option<Arc<str>>,
    pub path: Option<Arc<str>>,
    pub file_key: Option<Arc<str>>,
    pub bytes: DiskBytes,
}

pub(super) struct Bucket {
    pub start_at: u64,
    pub complete: bool,
    pub rows: Vec<Row>,
    pub operations: Option<Vec<(u32, DiskOperations)>>,
}

#[derive(Clone, Default)]
pub(super) struct Book {
    buckets: VecDeque<Arc<StoredBucket>>,
    gaps: Vec<Range<u64>>,
    process_metadata_gaps: Vec<Range<u64>>,
}

struct StoredBucket {
    bucket: Bucket,
    totals: BTreeMap<u32, DiskBytes>,
}

impl Book {
    pub fn push(&mut self, bucket: Bucket) {
        if self
            .buckets
            .back()
            .is_some_and(|last| bucket.start_at <= last.bucket.start_at)
        {
            return;
        }

        let from = bucket
            .start_at
            .saturating_sub(DISK_BUCKET_TICKS * (RETAINED_BUCKETS - 1) as u64);
        while self
            .buckets
            .front()
            .is_some_and(|first| first.bucket.start_at < from)
        {
            self.buckets.pop_front();
        }
        if self.buckets.len() == RETAINED_BUCKETS {
            self.buckets.pop_front();
        }
        self.gaps.retain(|gap| gap.end > from);
        self.process_metadata_gaps.retain(|gap| gap.end > from);

        let mut totals = BTreeMap::<u32, DiskBytes>::new();
        for row in &bucket.rows {
            if let Some(disk) = row.disk {
                totals.entry(disk).or_default().add(row.bytes);
            }
        }
        self.buckets
            .push_back(Arc::new(StoredBucket { bucket, totals }));
    }

    pub fn gap(&mut self, gap: Range<u64>) {
        if self.can_retain(&gap) {
            merge_gap(&mut self.gaps, gap);
        }
    }

    pub fn process_metadata_gap(&mut self, gap: Range<u64>) -> bool {
        self.can_retain(&gap) && merge_gap(&mut self.process_metadata_gaps, gap)
    }

    fn can_retain(&self, gap: &Range<u64>) -> bool {
        gap.start < gap.end
            && self
                .buckets
                .front()
                .is_none_or(|bucket| gap.end > bucket.bucket.start_at)
    }

    pub fn end_at(&self) -> Option<u64> {
        self.buckets
            .back()
            .map(|stored| stored.bucket.start_at.saturating_add(DISK_BUCKET_TICKS))
    }

    pub fn rate(&self, device: u32, end: u64) -> Option<DiskBytes> {
        let start = end.checked_sub(SECOND_TICKS)?;
        let gap = self.gaps.partition_point(|gap| gap.end <= start);
        if self.gaps.get(gap).is_some_and(|gap| gap.start < end)
            || self.buckets.len() < DISK_BUCKETS_PER_SECOND
        {
            return None;
        }

        let mut total = DiskBytes::default();
        for (index, stored) in self
            .buckets
            .iter()
            .rev()
            .take(DISK_BUCKETS_PER_SECOND)
            .enumerate()
        {
            let expected = end - (index as u64 + 1) * DISK_BUCKET_TICKS;
            if !stored.bucket.complete || stored.bucket.start_at != expected {
                return None;
            }
            total.add(stored.totals.get(&device).copied().unwrap_or_default());
        }
        Some(total)
    }

    fn covered(&self, end: u64) -> impl Iterator<Item = (usize, &StoredBucket)> {
        let last = end.saturating_sub(DISK_BUCKET_TICKS);
        let mut gaps = self.gaps.iter().peekable();
        self.buckets
            .iter()
            .take_while(move |stored| stored.bucket.start_at < end)
            .filter_map(move |stored| {
                let bucket = &stored.bucket;
                let distance = last.saturating_sub(bucket.start_at) / DISK_BUCKET_TICKS;
                let index = (DISK_PLOT_BUCKETS - 1).checked_sub(distance as usize)?;
                while gaps.peek().is_some_and(|gap| gap.end <= bucket.start_at) {
                    gaps.next();
                }
                let intersects = gaps.peek().is_some_and(|gap| {
                    gap.start < bucket.start_at.saturating_add(DISK_BUCKET_TICKS)
                });
                (bucket.complete && !intersects).then_some((index, stored.as_ref()))
            })
    }

    pub fn minis(&self, end: u64, devices: &[DiskDevice]) -> Arc<[DiskMiniHistory]> {
        let mut complete = [0; DISK_PLOT_SECONDS];
        let mut totals = vec![[DiskBytes::default(); DISK_PLOT_SECONDS]; devices.len()];
        let full_second = end - end % SECOND_TICKS;
        for (index, stored) in self.covered(full_second) {
            let second = index / DISK_BUCKETS_PER_SECOND;
            complete[second] += 1;
            for (device, total) in devices.iter().zip(&mut totals) {
                if let Some(bytes) = stored.totals.get(&device.number) {
                    total[second].add(*bytes);
                }
            }
        }
        devices
            .iter()
            .zip(totals)
            .map(|(device, totals)| DiskMiniHistory {
                device: device.number,
                end_at: end,
                buckets: std::array::from_fn(|i| {
                    (complete[i] == DISK_BUCKETS_PER_SECOND).then_some(totals[i])
                }),
            })
            .collect()
    }

    #[tracing::instrument(skip(self), level = "debug", name = "disk_io.project")]
    pub fn frame(&self, device: u32) -> Option<DiskFrame> {
        let end_at = self.end_at()?;
        let mut buckets = vec![None; DISK_PLOT_BUCKETS];
        let mut operations = vec![None; DISK_PLOT_BUCKETS];
        let incomplete_attribution = self.incomplete_attribution(end_at);
        let mut processes = BTreeMap::<DiskProcessId, Process>::new();
        for (index, stored) in self.covered(end_at) {
            let metadata_lost = incomplete_attribution[index];

            for row in stored
                .bucket
                .rows
                .iter()
                .filter(|row| row.disk == Some(device))
            {
                if row.bytes.combined() > 0 {
                    let id = if metadata_lost {
                        DiskProcessId::UNATTRIBUTED
                    } else {
                        row.process
                    };
                    processes
                        .entry(id)
                        .or_default()
                        .take(index, row, !metadata_lost);
                }
            }
            buckets[index] = Some(stored.totals.get(&device).copied().unwrap_or_default());
            operations[index] = stored.bucket.operations.as_ref().map(|totals| {
                totals
                    .iter()
                    .find(|(number, _)| *number == device)
                    .map_or_else(DiskOperations::default, |(_, operations)| *operations)
            });
        }

        Some(DiskFrame {
            device,
            end_at,
            buckets: buckets.into(),
            operations: operations.into(),
            incomplete_attribution: incomplete_attribution.into(),
            processes: processes
                .into_iter()
                .map(|(id, usage)| usage.finish(id))
                .collect(),
        })
    }

    fn incomplete_attribution(&self, end: u64) -> Vec<bool> {
        let mut incomplete = vec![false; DISK_PLOT_BUCKETS];
        for gap in self
            .process_metadata_gaps
            .iter()
            .take_while(|gap| gap.start < end)
        {
            let start = (end - gap.start).div_ceil(DISK_BUCKET_TICKS);
            let stop = end.saturating_sub(gap.end) / DISK_BUCKET_TICKS;
            let start = (DISK_PLOT_BUCKETS as u64).saturating_sub(start) as usize;
            let stop = (DISK_PLOT_BUCKETS as u64).saturating_sub(stop) as usize;
            incomplete[start..stop].fill(true);
        }
        incomplete
    }
}

fn merge_gap(gaps: &mut Vec<Range<u64>>, gap: Range<u64>) -> bool {
    let first = gaps.partition_point(|item| item.end < gap.start);
    let end = first + gaps[first..].partition_point(|item| item.start <= gap.end);
    if end == first + 1 && gaps[first].start <= gap.start && gap.end <= gaps[first].end {
        return false;
    }

    let start_at = (first < end)
        .then(|| gaps[first].start)
        .map_or(gap.start, |at| at.min(gap.start));
    let end_at = (first < end)
        .then(|| gaps[end - 1].end)
        .map_or(gap.end, |at| at.max(gap.end));
    gaps.splice(first..end, [start_at..end_at]);
    true
}

pub fn correct_frozen_attribution(frozen: &DiskFrame, live: &DiskFrame) -> Option<DiskFrame> {
    if frozen.device != live.device {
        return None;
    }
    let elapsed = live.end_at.checked_sub(frozen.end_at)?;
    if !elapsed.is_multiple_of(DISK_BUCKET_TICKS) {
        return None;
    }
    let shift = usize::try_from(elapsed / DISK_BUCKET_TICKS).ok()?;
    let overlap = frozen.incomplete_attribution.get(shift..)?;
    if !overlap
        .iter()
        .zip(&*live.incomplete_attribution)
        .any(|(old, new)| !old && *new)
    {
        return None;
    }
    let mut incomplete = frozen.incomplete_attribution.to_vec();
    for (old, new) in incomplete[shift..]
        .iter_mut()
        .zip(&*live.incomplete_attribution)
    {
        *old |= *new;
    }

    // File buckets partition each process's transfers, including those without a path.
    let mut records = Vec::new();
    for process in &*frozen.processes {
        for file in &*process.files {
            for &(index, bytes) in &*file.buckets {
                records.push((index, process, file, bytes));
            }
        }
    }
    records.sort_unstable_by_key(|(index, _, _, _)| *index);
    let mut processes = BTreeMap::<DiskProcessId, Process>::new();
    for (index, process, file, bytes) in records {
        let process_known = !incomplete[index];
        let id = if process_known {
            process.id
        } else {
            DiskProcessId::UNATTRIBUTED
        };
        let row = Row {
            disk: Some(frozen.device),
            process: id,
            name: process.name.clone(),
            path: file.path.clone(),
            file_key: file.id.as_ref().map(|id| id.0.clone()),
            bytes,
        };
        processes
            .entry(id)
            .or_default()
            .take(index, &row, process_known);
    }

    Some(DiskFrame {
        incomplete_attribution: incomplete.into(),
        processes: processes
            .into_iter()
            .map(|(id, usage)| usage.finish(id))
            .collect(),
        ..frozen.clone()
    })
}

#[derive(Default)]
struct Activity {
    total: DiskBytes,
    buckets: Vec<(usize, DiskBytes)>,
}

impl Activity {
    fn add(&mut self, index: usize, bytes: DiskBytes) {
        if index >= DISK_HISTORY_START {
            self.total.add(bytes);
        }
        match self.buckets.last_mut() {
            Some((last, existing)) if *last == index => existing.add(bytes),
            _ => self.buckets.push((index, bytes)),
        }
    }
}

#[derive(Default)]
struct File {
    path: Option<Arc<str>>,
    activity: Activity,
}

#[derive(Default)]
struct Process {
    name: Option<Arc<str>>,
    activity: Activity,
    files: BTreeMap<Option<Arc<str>>, File>,
}

impl Process {
    fn take(&mut self, index: usize, row: &Row, process_known: bool) {
        if process_known && row.name.is_some() {
            self.name = row.name.clone();
        }
        self.activity.add(index, row.bytes);

        let file = self
            .files
            .entry(row.file_key.clone())
            .or_insert_with(|| File {
                path: row.path.clone(),
                ..File::default()
            });
        file.activity.add(index, row.bytes);
    }

    fn finish(self, id: DiskProcessId) -> DiskProcessUsage {
        DiskProcessUsage {
            id,
            name: self.name,
            total: self.activity.total,
            buckets: self.activity.buckets.into(),
            files: self
                .files
                .into_iter()
                .map(|(id, file)| DiskFileUsage {
                    id: id.map(DiskFileId),
                    path: file.path,
                    total: file.activity.total,
                    buckets: file.activity.buckets.into(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(disk: u32, pid: u32, started: u64, path: &str, read: u64, write: u64) -> Row {
        Row {
            disk: Some(disk),
            process: DiskProcessId {
                pid: Some(pid),
                started: Some(started),
            },
            name: None,
            path: Some(Arc::from(path)),
            file_key: Some(Arc::from(path.to_lowercase())),
            bytes: DiskBytes { read, write },
        }
    }

    #[test]
    fn windows_keep_gaps_distinct_from_idle_and_do_not_mix_disks_or_reused_pids() {
        let mut book = Book::default();
        book.push(Bucket {
            start_at: DISK_BUCKET_TICKS,
            complete: true,
            operations: Some(vec![
                (0, DiskOperations { read: 3, write: 1 }),
                (1, DiskOperations { read: 8, write: 9 }),
            ]),
            rows: vec![
                row(0, 16, 1, r"C:\One\shared.dat", 4, 6),
                row(0, 16, 1, r"c:\one\SHARED.dat", 0, 2),
                row(1, 16, 1, r"D:\One\shared.dat", 100, 200),
            ],
        });
        book.push(Bucket {
            start_at: 3 * DISK_BUCKET_TICKS,
            complete: true,
            operations: Some(Vec::new()),
            rows: Vec::new(),
        });
        book.push(Bucket {
            start_at: 4 * DISK_BUCKET_TICKS,
            complete: true,
            operations: None,
            rows: vec![row(0, 16, 2, r"C:\Two\shared.dat", 2, 0)],
        });
        let initial = book.frame(0).unwrap();
        assert_eq!(
            &initial.history()[DISK_HISTORY_BUCKETS - 4..],
            &[
                Some(DiskBytes { read: 4, write: 8 }),
                None,
                Some(DiskBytes::default()),
                Some(DiskBytes { read: 2, write: 0 }),
            ]
        );
        assert_eq!(initial.processes.len(), 2);
        assert_eq!(
            &initial.operations[DISK_PLOT_BUCKETS - 4..],
            &[
                Some(DiskOperations { read: 3, write: 1 }),
                None,
                Some(DiskOperations::default()),
                None,
            ],
        );
        assert_eq!(
            book.frame(1).unwrap().operations[DISK_PLOT_BUCKETS - 4],
            Some(DiskOperations { read: 8, write: 9 }),
        );
        assert_eq!(initial.processes[0].files.len(), 1);
        assert_eq!(
            initial.processes[0].files[0].total,
            DiskBytes { read: 4, write: 8 }
        );
        assert_ne!(
            initial.processes[0].files[0].id,
            initial.processes[1].files[0].id
        );

        book.gap(3 * DISK_BUCKET_TICKS..4 * DISK_BUCKET_TICKS);
        let partial = book.frame(0).unwrap();
        assert_eq!(partial.history()[DISK_HISTORY_BUCKETS - 2], None);
        assert_eq!(partial.operations[DISK_PLOT_BUCKETS - 2], None);
        assert_eq!(
            partial.buckets.last(),
            Some(&Some(DiskBytes { read: 2, write: 0 }))
        );
    }

    #[test]
    fn delayed_process_loss_preserves_physical_metrics_and_file_paths() {
        let mut book = Book::default();
        let bytes = DiskBytes {
            read: 8192,
            write: 4096,
        };
        let operations = DiskOperations { read: 2, write: 1 };
        let device = DiskDevice {
            number: 0,
            name: "disk".into(),
            volumes: Arc::default(),
        };
        for index in 0..DISK_BUCKETS_PER_SECOND as u64 {
            book.push(Bucket {
                start_at: index * DISK_BUCKET_TICKS,
                complete: true,
                operations: Some(vec![(0, operations)]),
                rows: vec![row(0, 42, 101, "Example", bytes.read, bytes.write)],
            });
        }
        let end = book.end_at().unwrap();
        let rate = book.rate(0, end);
        assert!(rate.is_some());
        let minis = book.minis(end, std::slice::from_ref(&device));
        let before = book.frame(0).unwrap();
        assert!(!before.has_incomplete_attribution(None));
        assert!(book.process_metadata_gap(DISK_BUCKET_TICKS..2 * DISK_BUCKET_TICKS));
        assert!(!book.process_metadata_gap(DISK_BUCKET_TICKS..2 * DISK_BUCKET_TICKS));

        let after = book.frame(0).unwrap();
        assert_eq!(after.buckets, before.buckets);
        assert_eq!(after.operations, before.operations);
        assert_eq!(book.rate(0, end), rate);
        assert_eq!(book.minis(end, &[device]), minis);
        assert!(after.has_incomplete_attribution(Some(DISK_HISTORY_SECONDS - 1)));
        assert!(!after.has_incomplete_attribution(Some(DISK_HISTORY_SECONDS - 2)));
        let unidentified = after
            .processes
            .iter()
            .find(|row| row.id == DiskProcessId::UNATTRIBUTED)
            .unwrap();
        assert_eq!(unidentified.name, None);
        assert_eq!(unidentified.total, bytes);
        assert_eq!(
            unidentified.files[0].path,
            before.processes[0].files[0].path
        );
        assert!(after.processes.iter().any(|row| row.id.pid == Some(42)));

        book.push(Bucket {
            start_at: end,
            complete: true,
            operations: Some(vec![(0, operations)]),
            rows: vec![row(0, 42, 101, "Example", bytes.read, bytes.write)],
        });
        let live = book.frame(0).unwrap();
        let corrected = correct_frozen_attribution(&before, &live).unwrap();
        assert_eq!(corrected, after);
        assert!(correct_frozen_attribution(&corrected, &live).is_none());

        book.gap(DISK_BUCKET_TICKS..2 * DISK_BUCKET_TICKS);
        assert!(
            book.frame(0).unwrap().buckets.iter().flatten().count()
                < live.buckets.iter().flatten().count()
        );
    }

    #[test]
    fn mini_history_sums_all_processes_on_each_disk_and_preserves_gaps() {
        let mut book = Book::default();
        for index in 1..=20 {
            book.push(Bucket {
                start_at: index * DISK_BUCKET_TICKS,
                complete: index != 5,
                operations: None,
                rows: vec![
                    row(1, 16, 1, "first", 2, 3),
                    row(1, 24, 2, "second", 4, 5),
                    row(2, 16, 1, "first", 7, 0),
                ],
            });
        }

        let devices = [1, 2, 3].map(|number| DiskDevice {
            number,
            name: "".into(),
            volumes: Arc::default(),
        });
        let histories = book.minis(book.end_at().unwrap(), &devices);
        assert_eq!(
            histories[0].buckets[DISK_PLOT_SECONDS - 2..],
            [
                None,
                Some(DiskBytes {
                    read: 60,
                    write: 80
                })
            ]
        );
        assert_eq!(
            histories[1].buckets[DISK_PLOT_SECONDS - 1],
            Some(DiskBytes { read: 70, write: 0 })
        );
        assert_eq!(
            histories[2].buckets[DISK_PLOT_SECONDS - 1],
            Some(DiskBytes::default())
        );

        let end = book.end_at().unwrap();
        assert_eq!(
            book.rate(1, end),
            Some(DiskBytes {
                read: 60,
                write: 80
            })
        );
        assert_eq!(book.rate(3, end), Some(DiskBytes::default()));
        book.gap(end - DISK_BUCKET_TICKS..end);
        assert_eq!(book.rate(1, end), None);
    }

    #[test]
    fn live_lead_in_does_not_count_toward_table_totals() {
        let mut book = Book::default();
        book.push(Bucket {
            start_at: 0,
            complete: true,
            operations: None,
            rows: vec![row(0, 16, 1, "fixture", 4, 1)],
        });
        book.push(Bucket {
            start_at: DISK_HISTORY_BUCKETS as u64 * DISK_BUCKET_TICKS,
            complete: true,
            operations: None,
            rows: vec![row(0, 16, 1, "fixture", 8, 2)],
        });

        let frame = book.frame(0).unwrap();
        let process = &frame.processes[0];
        assert_eq!(frame.history().len(), DISK_HISTORY_BUCKETS);
        assert_eq!(
            &*process.buckets,
            &[
                (DISK_HISTORY_START - 1, DiskBytes { read: 4, write: 1 }),
                (DISK_PLOT_BUCKETS - 1, DiskBytes { read: 8, write: 2 }),
            ]
        );
        assert_eq!(process.total, DiskBytes { read: 8, write: 2 });
        assert_eq!(process.files[0].total, process.total);
    }
}
