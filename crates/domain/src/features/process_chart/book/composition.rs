use super::*;
use app_contracts::features::metrics::History;
use app_contracts::features::process_chart::{
    CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER, CpuComposition, CpuLayer, CpuParticipant, CpuPeriod,
};

#[derive(Clone, Copy)]
pub(super) struct Total {
    from: u64,
    to: u64,
    percent: Option<f32>,
    capacity_ms: Option<f64>,
}

#[derive(Default)]
struct Contribution {
    area: f64,
    peak: Option<f32>,
    cpu_ms: f64,
    active_ms: u64,
    missing: bool,
    missing_capacity: bool,
}

#[derive(Clone, Copy)]
enum Presence {
    Absent,
    Live(Option<f32>),
}

impl Book {
    pub fn inspection_window(&self) -> Option<CpuPeriod> {
        let to = self
            .reference
            .back()
            .map(|sample| sample.at)
            .or_else(|| self.totals.back().map(|sample| sample.to))?;

        Some(CpuPeriod {
            from: to.saturating_sub(60_000),
            to,
        })
    }

    pub fn clear_reference(&mut self) {
        self.reference.clear();
    }

    pub fn take_reference(&mut self, at: u64, total: f32, readings: Vec<Reading>) {
        if !total.is_finite() {
            return;
        }

        self.take(at, at, readings.clone());
        let values = readings
            .into_iter()
            .filter_map(|r| {
                let record = self.slots[self.keys[&r.key]].as_ref()?;

                Some((record.cell.id, r.percent.filter(|v| v.is_finite())))
            })
            .collect();

        if self.reference.len() == History::Points {
            self.reference.pop_front();
        }

        self.reference.push_back(Reference {
            at,
            total: total.clamp(0.0, 100.0),
            values,
        });
    }

    pub fn align_reference(&self, result: &mut CpuComposition, frozen: Option<CpuPeriod>) {
        let Some(last) = self.reference.back() else {
            return;
        };

        let window = frozen.unwrap_or(CpuPeriod {
            from: last.at.saturating_sub(60_000),
            to: last.at,
        });

        result.window = Some(window);
        result.total = Arc::from([self.reference.iter().map(|s| (s.at, s.total)).collect()]);

        if result.period.is_none() {
            return;
        }

        let ids: Vec<_> = result.layers.iter().map(|l| l.id).collect();
        let mut points = vec![Vec::new(); ids.len()];

        for sample in &self.reference {
            let known: f32 = sample.values.iter().filter_map(|(_, v)| *v).sum();
            result.exceeds_total |= result
                .period
                .is_some_and(|p| sample.at >= p.from && sample.at <= p.to)
                && known > sample.total + 0.05;
            let mut lower: f32 = 0.0;

            for (i, &id) in ids.iter().enumerate() {
                let value = if id == CPU_UNATTRIBUTED_LAYER {
                    (sample.total - known).max(0.0)
                } else if id == CPU_OTHER_LAYER {
                    sample
                        .values
                        .iter()
                        .filter(|(id, _)| !ids.contains(id))
                        .filter_map(|(_, v)| *v)
                        .sum()
                } else {
                    sample
                        .values
                        .iter()
                        .find(|(key, _)| *key == id)
                        .and_then(|(_, v)| *v)
                        .unwrap_or(0.0)
                };

                let upper = if id == CPU_UNATTRIBUTED_LAYER {
                    lower.max(sample.total)
                } else {
                    lower + value
                };
                points[i].push((sample.at, lower, upper));
                lower = upper;
            }
        }

        result.layers = ids
            .into_iter()
            .zip(points)
            .map(|(id, points)| CpuLayer {
                id,
                points: points.into(),
            })
            .collect();
    }

    pub fn take_total(
        &mut self,
        from: u64,
        to: u64,
        percent: Option<f32>,
        capacity_ms: Option<f64>,
    ) {
        let clipped = self.totals.back().map_or(from, |last| last.to.max(from));

        if to <= clipped {
            return;
        }

        if self.totals.len() == Limit::Runs {
            self.totals.pop_front();
        }

        self.totals.push_back(Total {
            from: clipped,
            to,
            percent: percent.filter(|p| p.is_finite() && (0.0..=100.0).contains(p)),
            capacity_ms: capacity_ms
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|v| v * (to - clipped) as f64 / (to - from) as f64),
        });
    }

    #[cfg(test)]
    pub fn compose(&self, requested: Option<CpuPeriod>) -> CpuComposition {
        self.compose_at(requested, None, &[])
    }

    pub fn compose_at(
        &self,
        requested: Option<CpuPeriod>,
        frozen: Option<CpuPeriod>,
        held: &[u64],
    ) -> CpuComposition {
        let Some(last) = self.totals.back() else {
            return CpuComposition::default();
        };

        let window = frozen.unwrap_or(CpuPeriod {
            from: last.to.saturating_sub(60_000),
            to: last.to,
        });

        let totals: Vec<_> = self
            .totals
            .iter()
            .copied()
            .filter(|t| t.to > window.from && t.from < window.to)
            .collect();
        let mut total: Vec<Vec<(u64, f32)>> = Vec::new();

        for t in &totals {
            let Some(value) = t.percent else {
                continue;
            };

            let from = t.from.max(window.from);

            if total
                .last()
                .and_then(|s| s.last())
                .is_none_or(|p| p.0 != from)
            {
                total.push(Vec::new());
            }
            total
                .last_mut()
                .unwrap()
                .extend([(from, value), (t.to.min(window.to), value)]);
        }

        let mut result = CpuComposition {
            window: Some(window),
            total: total.into_iter().map(Arc::from).collect(),
            ..Default::default()
        };

        let Some(period) = requested
            .map(|p| CpuPeriod {
                from: p.from.max(window.from),
                to: p.to.min(window.to),
            })
            .filter(|p| p.from < p.to)
        else {
            return result;
        };

        result.period = Some(period);
        let records: Vec<_> = self.slots.iter().flatten().collect();
        let mut events = BTreeMap::<u64, Vec<(usize, Presence)>>::new();
        events.entry(period.from).or_default();
        events.entry(period.to).or_default();

        for (index, record) in records.iter().enumerate() {
            if record.trimmed && record.runs.front().is_some_and(|r| r.from > period.from) {
                events
                    .entry(period.from)
                    .or_default()
                    .push((index, Presence::Live(None)));
            }

            for run in record
                .runs
                .iter()
                .filter(|r| r.to > period.from && r.from < period.to)
            {
                events
                    .entry(run.from.max(period.from))
                    .or_default()
                    .push((index, Presence::Live(run.value)));
                events
                    .entry(run.to.min(period.to))
                    .or_default()
                    .push((index, Presence::Absent));
            }
        }

        for t in &totals {
            for at in [t.from, t.to] {
                if at > period.from && at < period.to {
                    events.entry(at).or_default();
                }
            }
        }

        let times: Vec<_> = events.keys().copied().collect();
        let mut presence = vec![Presence::Absent; records.len()];
        let mut contributions: Vec<Contribution> = (0..records.len())
            .map(|_| Contribution::default())
            .collect();
        let mut intervals = Vec::new();
        let mut total_index = 0;
        let mut total_area = 0.0;
        let mut total_cpu = Some(0.0);
        let mut covered = 0;

        for pair in times.windows(2) {
            let (from, to) = (pair[0], pair[1]);

            for &(index, value) in &events[&from] {
                presence[index] = value;
            }

            while total_index < totals.len() && totals[total_index].to <= from {
                total_index += 1;
            }

            let machine = totals
                .get(total_index)
                .filter(|t| t.from <= from && t.to >= to);
            let dt = (to - from) as f64;
            let percent = machine.and_then(|t| t.percent);
            let capacity =
                machine.and_then(|t| t.capacity_ms.map(|v| v * dt / (t.to - t.from) as f64));

            if let Some(percent) = percent {
                total_area += percent as f64 * dt;
                total_cpu = total_cpu
                    .zip(capacity)
                    .map(|(v, cap)| v + cap * percent as f64 / 100.0);
                covered += to - from;
            } else {
                total_cpu = None;
            }

            for (presence, contribution) in presence.iter().zip(&mut contributions) {
                let Presence::Live(value) = presence else {
                    continue;
                };

                contribution.active_ms += to - from;

                if let Some(value) = value {
                    contribution.peak =
                        Some(contribution.peak.map_or(*value, |peak| peak.max(*value)));
                    contribution.area += *value as f64 * dt;

                    if let Some(capacity) = capacity {
                        contribution.cpu_ms += *value as f64 * capacity / 100.0;
                    } else if *value > 0.0 {
                        contribution.missing_capacity = true;
                    }
                } else {
                    contribution.missing = true;
                }
            }

            let values = presence
                .iter()
                .map(|p| match p {
                    Presence::Absent => Some(0.0),
                    Presence::Live(value) => *value,
                })
                .collect::<Vec<_>>();
            intervals.push((from, to, percent, values));
        }

        let duration = (period.to - period.from) as f64;
        result.incomplete =
            covered != period.to - period.from || contributions.iter().any(|c| c.missing);
        result.average =
            (covered == period.to - period.from).then_some((total_area / duration) as f32);
        result.cpu_ms = total_cpu;
        let mut order: Vec<_> = (0..records.len())
            .filter(|&i| contributions[i].area > 0.0)
            .collect();
        order.sort_by(|&a, &b| {
            contributions[b]
                .cpu_ms
                .total_cmp(&contributions[a].cpu_ms)
                .then_with(|| contributions[b].area.total_cmp(&contributions[a].area))
                .then_with(|| records[a].key.cmp(&records[b].key))
        });

        let mut top: Vec<_> = held
            .iter()
            .filter_map(|id| order.iter().copied().find(|&i| records[i].cell.id == *id))
            .take(4)
            .collect();

        for &candidate in &order {
            if top.contains(&candidate) {
                continue;
            }

            if top.len() < 4 {
                top.push(candidate);
                continue;
            }

            let weakest = (0..top.len())
                .min_by(|&a, &b| {
                    contributions[top[a]]
                        .area
                        .total_cmp(&contributions[top[b]].area)
                })
                .unwrap();
            let previous = contributions[top[weakest]].area;
            let margin = (previous * 0.15).max(duration * 0.3);

            if contributions[candidate].area > previous + margin {
                top[weakest] = candidate;
            }
        }

        let mut layer_ids: Vec<_> = top.iter().map(|&i| records[i].cell.id).collect();
        layer_ids.extend([CPU_OTHER_LAYER, CPU_UNATTRIBUTED_LAYER]);
        let mut bands: Vec<Vec<(u64, f32, f32)>> = vec![Vec::new(); layer_ids.len()];
        let mut residual_area = 0.0;
        let mut residual_peak: f32 = 0.0;
        let mut residual_cpu = Some(0.0);
        let mut other_peak = 0.0_f32;

        for (from, to, total, values) in intervals {
            let other = values
                .iter()
                .enumerate()
                .filter(|(i, _)| !top.contains(i))
                .filter_map(|(_, v)| *v)
                .sum();
            other_peak = other_peak.max(other);

            let Some(total) = total else {
                for points in &mut bands {
                    points.push((from, f32::NAN, f32::NAN));
                }
                continue;
            };

            let known: f64 = values.iter().flatten().map(|v| *v as f64).sum();
            result.exceeds_total |= known > total as f64 + 0.05;
            let residual = (total as f64 - known).max(0.0) as f32;
            residual_peak = residual_peak.max(residual);
            residual_area += residual as f64 * (to - from) as f64;
            let capacity = totals
                .iter()
                .find(|t| t.from <= from && t.to >= to)
                .and_then(|t| {
                    t.capacity_ms
                        .map(|v| v * (to - from) as f64 / (t.to - t.from) as f64)
                });
            residual_cpu = residual_cpu
                .zip(capacity)
                .map(|(v, cap)| v + residual as f64 * cap / 100.0);
            let mut lower = 0.0;

            for (index, id) in layer_ids.iter().enumerate() {
                let value = if *id == CPU_UNATTRIBUTED_LAYER {
                    residual
                } else if *id == CPU_OTHER_LAYER {
                    other
                } else {
                    values[top[index]].unwrap_or(0.0)
                };

                let upper = lower + value;
                bands[index].extend([(from, lower, upper), (to, lower, upper)]);
                lower = upper;
            }
        }

        result.layers = layer_ids
            .iter()
            .zip(bands)
            .map(|(&id, points)| CpuLayer {
                id,
                points: points.into(),
            })
            .collect();
        let mut other = Contribution::default();
        for &index in order.iter().filter(|index| !top.contains(index)) {
            let row = &contributions[index];
            other.area += row.area;
            other.cpu_ms += row.cpu_ms;
            other.missing |= row.missing;
            other.missing_capacity |= row.missing_capacity;
        }

        let mut rows: Vec<_> = order
            .into_iter()
            .map(|i| CpuParticipant {
                id: records[i].cell.id,
                name: records[i].cell.name.clone(),
                image: records[i].cell.image.clone(),
                layer: if top.contains(&i) {
                    records[i].cell.id
                } else {
                    CPU_OTHER_LAYER
                },
                average: Some((contributions[i].area / contributions[i].active_ms as f64) as f32),
                peak: contributions[i].peak,
                cpu_ms: (!contributions[i].missing_capacity).then_some(contributions[i].cpu_ms),
                complete: !contributions[i].missing,
            })
            .collect();

        if other.area > 0.0 {
            rows.push(CpuParticipant {
                id: CPU_OTHER_LAYER,
                layer: CPU_OTHER_LAYER,
                name: Arc::from(""),
                image: Arc::from(""),
                average: Some((other.area / duration) as f32),
                peak: Some(other_peak),
                cpu_ms: (!other.missing_capacity).then_some(other.cpu_ms),
                complete: !other.missing && covered == period.to - period.from,
            });
        }

        if residual_area > 0.0 {
            rows.push(CpuParticipant {
                id: CPU_UNATTRIBUTED_LAYER,
                layer: CPU_UNATTRIBUTED_LAYER,
                name: Arc::from(""),
                image: Arc::from(""),
                average: Some((residual_area / duration) as f32),
                peak: Some(residual_peak),
                cpu_ms: residual_cpu,
                complete: covered == period.to - period.from,
            });
        }

        result.rows = rows.into();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reading(name: &str, value: f32) -> Reading {
        Reading {
            key: name.into(),
            name: name.into(),
            image: name.into(),
            processes: 1,
            percent: Some(value),
        }
    }

    #[test]
    fn a_short_burst_keeps_its_peak_but_only_inside_the_selected_period() {
        let mut book = Book::default();
        book.take(0, 100, vec![reading("a", 30.0)]);
        book.take(100, 1000, vec![reading("a", 0.0)]);
        book.take(1000, 2000, vec![reading("a", 5.0)]);
        book.take_total(0, 2000, Some(40.0), Some(24000.0));
        let burst = book.compose(Some(CpuPeriod { from: 0, to: 1000 }));
        let row = burst.rows.iter().find(|row| &*row.name == "a").unwrap();
        assert_eq!(row.average, Some(3.0));
        assert_eq!(row.peak, Some(30.0));
        let later = book.compose(Some(CpuPeriod {
            from: 100,
            to: 2000,
        }));
        let row = later.rows.iter().find(|row| &*row.name == "a").unwrap();
        assert_eq!(row.peak, Some(5.0));
        let unknown = burst
            .rows
            .iter()
            .find(|row| row.id == CPU_UNATTRIBUTED_LAYER)
            .unwrap();
        assert_eq!(unknown.peak, Some(40.0));
    }

    #[test]
    fn near_equal_consumers_keep_their_layers_until_a_clear_challenger_appears() {
        let mut book = Book::default();
        let readings = |last| {
            vec![
                reading("a", 3.0),
                reading("b", 2.7),
                reading("c", 2.5),
                reading("d", 2.0),
                reading("e", last),
            ]
        };
        book.take(0, 1000, readings(1.9));
        book.take_total(0, 1000, Some(20.0), Some(12000.0));
        let first = book.compose(Some(CpuPeriod { from: 0, to: 1000 }));
        let other = first
            .rows
            .iter()
            .find(|row| row.id == CPU_OTHER_LAYER)
            .unwrap();
        assert_eq!(other.average, Some(1.9));
        assert_eq!(other.peak, Some(1.9));
        assert!((other.cpu_ms.unwrap() - 228.0).abs() < 0.001);
        let held: Vec<_> = first.layers.iter().take(4).map(|layer| layer.id).collect();
        book.take(1000, 2000, readings(2.1));
        book.take_total(1000, 2000, Some(20.0), Some(12000.0));
        let close = book.compose_at(
            Some(CpuPeriod {
                from: 1000,
                to: 2000,
            }),
            None,
            &held,
        );
        assert_eq!(
            close
                .layers
                .iter()
                .take(4)
                .map(|layer| layer.id)
                .collect::<Vec<_>>(),
            held
        );
        assert_eq!(
            close
                .rows
                .iter()
                .find(|row| &*row.name == "e")
                .unwrap()
                .layer,
            CPU_OTHER_LAYER
        );
        book.take(2000, 3000, readings(2.5));
        book.take_total(2000, 3000, Some(20.0), Some(12000.0));
        let clear = book.compose_at(
            Some(CpuPeriod {
                from: 2000,
                to: 3000,
            }),
            None,
            &held,
        );
        assert_eq!(
            clear
                .layers
                .iter()
                .take(3)
                .map(|layer| layer.id)
                .collect::<Vec<_>>(),
            held[..3]
        );
        assert_ne!(
            clear
                .rows
                .iter()
                .find(|row| &*row.name == "e")
                .unwrap()
                .layer,
            CPU_OTHER_LAYER
        );
        assert_eq!(
            clear
                .rows
                .iter()
                .find(|row| &*row.name == "d")
                .unwrap()
                .layer,
            CPU_OTHER_LAYER
        );
    }

    #[test]
    fn shared_report_points_define_the_contour_even_with_faster_counter_samples() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 10.0), reading("b", 5.0)]);
        book.take_total(0, 1000, Some(90.0), Some(4000.0));
        book.take_reference(0, 20.0, vec![reading("a", 10.0), reading("b", 5.0)]);
        book.take_reference(1000, 30.0, vec![reading("a", 15.0), reading("b", 5.0)]);
        let mut result = book.compose(Some(CpuPeriod { from: 200, to: 800 }));
        book.align_reference(&mut result, None);
        assert_eq!(&*result.total[0], &[(0, 20.0), (1000, 30.0)]);
        let upper = &result.layers.last().unwrap().points;
        assert_eq!(
            upper.iter().map(|p| (p.0, p.2)).collect::<Vec<_>>(),
            vec![(0, 20.0), (1000, 30.0)]
        );
        assert_eq!(result.rows[0].cpu_ms, Some(240.0));
        let frozen = book.clone();
        book.take_reference(2000, 60.0, vec![reading("a", 50.0)]);
        frozen.align_reference(&mut result, Some(CpuPeriod { from: 0, to: 1000 }));
        assert_eq!(result.total[0].last(), Some(&(1000, 30.0)));
    }

    #[test]
    fn zero_cpu_is_included_in_the_average_for_the_whole_selected_period() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 20.0)]);
        book.take(1000, 2000, vec![reading("a", 0.0)]);
        book.take(2000, 4000, vec![reading("a", 10.0)]);
        book.take_total(0, 4000, Some(30.0), Some(16000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 4000 }));
        assert_eq!(result.rows[0].average, Some(10.0));
        assert_eq!(result.rows[0].peak, Some(20.0));
        assert_eq!(result.rows[0].cpu_ms, Some(1600.0));
        assert!(result.rows[0].complete);
    }

    #[test]
    fn a_missing_sample_keeps_a_lower_bound_average_without_claiming_complete_data() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 20.0)]);
        let mut missing = reading("a", 0.0);
        missing.percent = None;
        book.take(1000, 2000, vec![missing]);
        book.take_total(0, 2000, Some(30.0), Some(8000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 2000 }));
        assert_eq!(result.rows[0].average, Some(10.0));
        assert_eq!(result.rows[0].peak, Some(20.0));
        assert_eq!(result.rows[0].cpu_ms, Some(800.0));
        assert!(!result.rows[0].complete);
        assert!(result.incomplete);
    }

    #[test]
    fn expanding_the_period_before_start_and_after_exit_does_not_dilute_average() {
        let mut book = Book::default();
        book.take(1000, 2000, vec![reading("a", 20.0)]);
        book.take(2000, 3000, vec![reading("a", 0.0)]);
        book.take(3000, 6000, Vec::new());
        book.take_total(0, 6000, Some(30.0), Some(72000.0));
        let narrow = book.compose(Some(CpuPeriod {
            from: 1000,
            to: 3000,
        }));
        let wide = book.compose(Some(CpuPeriod { from: 0, to: 6000 }));
        assert_eq!(narrow.rows[0].average, Some(10.0));
        assert_eq!(wide.rows[0].average, narrow.rows[0].average);
        assert_eq!(wide.rows[0].cpu_ms, narrow.rows[0].cpu_ms);
        assert!(wide.rows[0].complete);
    }

    #[test]
    fn restarts_exclude_dead_time_but_include_idle_time_while_alive() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 20.0)]);
        book.take(1000, 3000, Vec::new());
        book.take(3000, 4000, vec![reading("a", 40.0)]);
        book.take(4000, 5000, vec![reading("a", 0.0)]);
        book.take_total(0, 5000, Some(40.0), Some(60000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 5000 }));
        assert_eq!(result.rows[0].average, Some(20.0));
        assert_eq!(result.rows[0].cpu_ms, Some(7200.0));
        assert!(result.rows[0].complete);
    }

    #[test]
    fn sequential_consumers_keep_the_total_contour_and_real_cpu_time() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 20.0), reading("b", 0.0)]);
        book.take_total(0, 1000, Some(30.0), Some(12000.0));
        book.take(1000, 2000, vec![reading("a", 0.0), reading("b", 20.0)]);
        book.take_total(1000, 2000, Some(30.0), Some(12000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 2000 }));
        assert_eq!(result.average, Some(30.0));
        assert_eq!(result.cpu_ms, Some(7200.0));
        assert_eq!(result.rows[0].cpu_ms, Some(2400.0));
        assert_eq!(result.rows[0].average, Some(10.0));
        assert_eq!(result.rows.last().unwrap().cpu_ms, Some(2400.0));
        for point in result.layers.last().unwrap().points.iter() {
            assert_eq!(point.2, 30.0);
        }
        assert!(!result.exceeds_total);
    }

    #[test]
    fn inconsistent_counters_are_exposed_without_rescaling_processes() {
        let mut book = Book::default();
        book.take(0, 1000, vec![reading("a", 40.0)]);
        book.take_total(0, 1000, Some(30.0), Some(4000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 1000 }));
        assert!(result.exceeds_total);
        assert_eq!(result.layers[0].points[0].2, 40.0);
        assert_eq!(result.total[0][0].1, 30.0);
    }

    #[test]
    fn no_selection_has_only_total_and_disconnected_intervals_stay_gaps() {
        let mut book = Book::default();
        book.take_total(0, 1000, Some(10.0), Some(4000.0));
        book.take_total(2000, 3000, Some(20.0), Some(4000.0));
        let result = book.compose(None);
        assert_eq!(result.total.len(), 2);
        assert!(result.layers.is_empty() && result.rows.is_empty());
        let selected = book.compose(Some(CpuPeriod { from: 0, to: 3000 }));
        assert!(selected.incomplete);
        assert_eq!(selected.cpu_ms, None);
    }

    #[test]
    fn layer_membership_is_ranked_for_the_whole_period_and_clips_exactly() {
        let mut book = Book::default();
        book.take(
            0,
            900,
            vec![
                reading("a", 20.0),
                reading("b", 10.0),
                reading("c", 5.0),
                reading("d", 0.5),
                reading("e", 0.2),
            ],
        );
        book.take_total(0, 900, Some(40.0), Some(10800.0));
        book.take(
            900,
            1000,
            vec![
                reading("a", 0.0),
                reading("b", 0.0),
                reading("c", 0.0),
                reading("d", 0.0),
                reading("e", 10.0),
            ],
        );
        book.take_total(900, 1000, Some(40.0), Some(1200.0));
        let selected = book.compose(Some(CpuPeriod { from: 100, to: 950 }));
        let e = book
            .slots
            .iter()
            .flatten()
            .find(|r| r.key == "e")
            .unwrap()
            .cell
            .id;
        let d = book
            .slots
            .iter()
            .flatten()
            .find(|r| r.key == "d")
            .unwrap()
            .cell
            .id;
        assert!(selected.layers.iter().any(|l| l.id == e));
        assert!(!selected.layers.iter().any(|l| l.id == d));
        for layer in selected.layers.iter() {
            assert_eq!(layer.points.first().unwrap().0, 100);
            assert_eq!(layer.points.last().unwrap().0, 950);
        }
        assert_eq!(selected.total[0].first().unwrap().0, 0);
        assert_eq!(selected.total[0].last().unwrap().0, 1000);
    }

    #[test]
    fn unknown_process_counters_do_not_invent_a_zero_cpu_participant() {
        let mut book = Book::default();
        let mut unknown = reading("a", 0.0);
        unknown.percent = None;
        book.take(0, 1000, vec![unknown]);
        book.take_total(0, 1000, Some(30.0), Some(12000.0));
        let result = book.compose(Some(CpuPeriod { from: 0, to: 1000 }));
        assert!(result.incomplete);
        assert_eq!(result.rows.len(), 1);
        assert_eq!(result.rows[0].id, CPU_UNATTRIBUTED_LAYER);
        assert_eq!(result.rows[0].cpu_ms, Some(3600.0));
    }
}
