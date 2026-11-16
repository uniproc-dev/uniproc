use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use uniproc_windows_agent::api::{self, MachineMetric, MachineMetrics, MetricSpec, ProcessMetric};

use super::book::Reading;

pub(super) fn spec(interval_ms: u64) -> MetricSpec {
    MetricSpec {
        interval: Duration::from_millis(interval_ms.clamp(100, 60_000)),
        processes: ProcessMetric::CpuUserTime | ProcessMetric::CpuKernelTime,
        machine: MachineMetrics::only(MachineMetric::Cpu),
    }
}

pub(super) struct Batch {
    pub from: u64,
    pub to: u64,
    pub readings: Vec<Reading>,
    pub total: Option<f32>,
    pub capacity_ms: Option<f64>,
}

#[derive(Default)]
pub(super) struct Rates {
    previous: HashMap<(u32, u64), (u64, u64)>,
    clock: Option<u64>,
    anchor: Option<(u64, u64)>,
    machine: Option<api::MachineCpu>,
}

impl Rates {
    pub fn take(&mut self, update: &api::Update, now_ms: u64) -> Batch {
        let sample = &update.sample;
        let clock = sample.sampled_at;

        if self.clock.is_some_and(|before| clock <= before) {
            self.previous.clear();
            self.clock = None;
            self.anchor = None;
            self.machine = None;
        }

        let (base_clock, base_ms) = *self.anchor.get_or_insert((clock, now_ms));
        let to = base_ms.saturating_add(clock.saturating_sub(base_clock) / 10_000);
        let from = self.clock.map_or(to, |before| {
            base_ms.saturating_add(before.saturating_sub(base_clock) / 10_000)
        });

        let elapsed = self
            .machine
            .zip(sample.machine.cpu)
            .and_then(|(before, now)| {
                Some(
                    now.kernel_time.checked_sub(before.kernel_time)? as u128
                        + now.user_time.checked_sub(before.user_time)? as u128,
                )
            })
            .filter(|value| *value > 0);
        let total = self.machine.zip(sample.machine.cpu).zip(elapsed).and_then(
            |((before, now), elapsed)| {
                let idle = now.idle_time.checked_sub(before.idle_time)? as u128;
                let busy = elapsed.checked_sub(idle)?;

                Some((busy as f64 / elapsed as f64 * 100.0) as f32)
            },
        );

        let capacity_ms = elapsed.map(|elapsed| elapsed as f64 / 10_000.0);
        let passports: HashMap<_, _> = update
            .snapshot
            .processes
            .value
            .iter()
            .map(|p| ((p.pid, p.sequence_number), p))
            .collect();
        let mut next = HashMap::with_capacity(sample.pids.len());
        let mut groups: HashMap<String, Reading> = HashMap::new();

        for (row, (&pid, &sequence)) in sample
            .pids
            .iter()
            .zip(sample.sequence_numbers.iter())
            .enumerate()
        {
            if pid == 0 {
                continue;
            }

            let instance = (pid, sequence);
            let Some(info) = passports.get(&instance) else {
                continue;
            };

            let read = |column: &Option<Arc<[u64]>>| {
                column
                    .as_deref()
                    .and_then(|v| v.get(row))
                    .copied()
                    .filter(|&v| v != api::NO_DATA_U64)
            };

            let times =
                read(&sample.columns.cpu_user_time).zip(read(&sample.columns.cpu_kernel_time));
            let percent = times
                .zip(self.previous.get(&instance).copied())
                .zip(elapsed)
                .and_then(|((now, before), elapsed)| {
                    let used =
                        now.0.checked_sub(before.0)? as u128 + now.1.checked_sub(before.1)? as u128;

                    Some(((used as f64 / elapsed as f64) * 100.0).clamp(0.0, 100.0) as f32)
                });

            if let Some(times) = times {
                next.insert(instance, times);
            }

            let name: Arc<str> = info.name.as_str().into();
            let image: Arc<str> = info.image_path.as_str().into();
            let key = if image.is_empty() {
                format!("name:{}", name.to_lowercase())
            } else {
                format!("path:{}", image.to_lowercase())
            };

            match groups.get_mut(&key) {
                Some(group) => {
                    group.processes += 1;
                    group.percent = group
                        .percent
                        .zip(percent)
                        .map(|(a, b)| (a + b).clamp(0.0, 100.0));
                }
                None => {
                    groups.insert(
                        key.clone(),
                        Reading {
                            key,
                            name,
                            image,
                            processes: 1,
                            percent,
                        },
                    );
                }
            }
        }

        self.previous = next;
        self.clock = Some(clock);
        self.machine = sample.machine.cpu;
        let mut readings: Vec<_> = groups.into_values().collect();
        readings.sort_by(|a, b| a.key.cmp(&b.key));
        Batch {
            from,
            to,
            readings,
            total,
            capacity_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(clock: u64, system: u64, sequence: u64, used: u64) -> api::Update {
        api::Update {
            snapshot: api::Snapshot {
                services: api::Tagged {
                    etag: 1,
                    value: Arc::from([]),
                },
                processes: api::Tagged {
                    etag: 1,
                    value: Arc::from([api::ProcessInfo {
                        pid: 8,
                        sequence_number: sequence,
                        name: "fixture.exe".into(),
                        image_path: "C:\\fixture.exe".into(),
                        ..Default::default()
                    }]),
                },
                states: api::Tagged {
                    etag: 1,
                    value: Default::default(),
                },
            },
            sample: api::Sample {
                sampled_at: clock,
                pids: Arc::from([8]),
                sequence_numbers: Arc::from([sequence]),
                columns: api::Columns {
                    cpu_user_time: Some(Arc::from([used])),
                    cpu_kernel_time: Some(Arc::from([0])),
                    ..Default::default()
                },
                machine: api::MachineSample {
                    cpu: Some(api::MachineCpu {
                        kernel_time: system,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ..Default::default()
            },
            changes: Default::default(),
        }
    }

    #[test]
    fn a_watch_baselines_first_and_uses_actual_elapsed_time_and_all_cpu_time() {
        let mut rates = Rates::default();
        let first = rates.take(&update(10_000_000, 120_000_000, 1, 5000), 1000);
        assert_eq!(first.readings[0].percent, None);
        let second = rates.take(&update(12_000_000, 144_000_000, 1, 2_405_000), 3000);
        assert_eq!((second.from, second.to), (1000, 1200));
        assert_eq!(second.readings[0].percent, Some(10.0));
        assert_eq!(first.total, None);
        assert_eq!(second.capacity_ms, Some(2400.0));
    }

    #[test]
    fn machine_total_excludes_idle_and_rejects_regressing_idle_counters() {
        let mut rates = Rates::default();
        let mut first = update(10_000_000, 120_000_000, 1, 5000);
        first.sample.machine.cpu.as_mut().unwrap().idle_time = 60_000_000;
        rates.take(&first, 1000);
        let mut second = update(12_000_000, 144_000_000, 1, 2_405_000);
        second.sample.machine.cpu.as_mut().unwrap().idle_time = 72_000_000;
        assert_eq!(rates.take(&second, 1200).total, Some(50.0));
        let mut regressed = update(14_000_000, 168_000_000, 1, 3_000_000);
        regressed.sample.machine.cpu.as_mut().unwrap().idle_time = 1;
        assert_eq!(rates.take(&regressed, 1400).total, None);
    }

    #[test]
    fn interval_changes_pid_reuse_and_counter_regressions_restart_the_baseline() {
        let mut rates = Rates::default();
        rates.take(&update(10_000_000, 120_000_000, 1, 5000), 1000);
        assert_eq!(
            rates
                .take(&update(11_000_000, 132_000_000, 2, 100), 1100)
                .readings[0]
                .percent,
            None
        );
        assert_eq!(
            rates
                .take(&update(12_000_000, 144_000_000, 2, 50), 1200)
                .readings[0]
                .percent,
            None
        );
        let mut changed_watch = Rates::default();
        assert_eq!(
            changed_watch
                .take(&update(13_000_000, 156_000_000, 2, 10_000), 1300)
                .readings[0]
                .percent,
            None
        );
        assert_eq!(
            changed_watch
                .take(&update(12_000_000, 144_000_000, 2, 9000), 1400)
                .readings[0]
                .percent,
            None
        );
    }

    #[test]
    fn cpu_spec_does_not_accelerate_memory_gpu_io_or_temperature_metrics() {
        let spec = spec(100);
        assert_eq!(
            spec.processes,
            ProcessMetric::CpuUserTime | ProcessMetric::CpuKernelTime
        );
        assert_eq!(spec.machine, MachineMetrics::only(MachineMetric::Cpu));
        assert_eq!(spec.period(), Duration::from_millis(100));
    }

    #[tokio::test]
    #[ignore]
    async fn live_cpu_watch_changes_its_interval_without_requesting_unrelated_metrics() {
        let agent = uniproc_windows_agent::agent::Agent::remote(Duration::from_secs(3))
            .await
            .unwrap();
        for interval in [100, 500] {
            let mut watch = agent.watch(spec(interval)).await.unwrap();
            let mut rates = Rates::default();
            let mut deltas = Vec::new();
            for sample in 0..6 {
                let update = tokio::time::timeout(Duration::from_secs(10), watch.next())
                    .await
                    .unwrap()
                    .unwrap();
                assert!(update.sample.columns.working_set.is_none());
                assert!(update.sample.columns.gpu_dedicated.is_none());
                assert!(update.sample.machine.temperatures.is_none());
                assert!(update.sample.machine.memory.is_none());
                let batch = rates.take(&update, 1_000_000);
                if sample == 0 {
                    assert!(batch.readings.iter().all(|r| r.percent.is_none()));
                } else {
                    assert!(batch.to > batch.from);
                    assert!(batch.readings.iter().any(|r| r.percent.is_some()));
                    assert!(
                        batch
                            .readings
                            .iter()
                            .filter_map(|r| r.percent)
                            .all(|v| v.is_finite() && (0.0..=100.0).contains(&v))
                    );
                    deltas.push(batch.to - batch.from);
                }
            }
            println!("CPU-only watch requested={interval}ms actual_intervals_ms={deltas:?}");
            drop(watch);
        }
    }
}
