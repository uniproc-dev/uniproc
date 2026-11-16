use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
pub(super) struct Totals {
    pub(super) clock_100ns: u64,
    pub(super) disk_bytes: u64,
    pub(super) network_bytes: u64,
}

#[expect(non_upper_case_globals)]
impl Totals {
    const TicksPerMs: u64 = 10_000;
    const Window: u64 = 1_000 * Self::TicksPerMs;
}

impl Totals {
    fn went_back(&self, later: &Totals) -> bool {
        later.clock_100ns <= self.clock_100ns
            || later.disk_bytes < self.disk_bytes
            || later.network_bytes < self.network_bytes
    }
}

#[derive(Debug, Default)]
pub(super) struct Trailing(VecDeque<Totals>);

impl Trailing {
    pub(super) fn push(&mut self, totals: Totals) -> Option<(u64, u64)> {
        if self.0.back().is_some_and(|last| last.went_back(&totals)) {
            self.0.clear();
        }

        self.0.push_back(totals);
        let start = totals.clock_100ns.saturating_sub(Totals::Window);

        while self.0.get(1).is_some_and(|next| next.clock_100ns <= start) {
            self.0.pop_front();
        }

        let first = self.0.front().filter(|_| self.0.len() > 1)?;
        let elapsed = (totals.clock_100ns - first.clock_100ns) / Totals::TicksPerMs;

        Some((
            per_second(first.disk_bytes, totals.disk_bytes, elapsed),
            per_second(first.network_bytes, totals.network_bytes, elapsed),
        ))
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

fn per_second(before: u64, now: u64, elapsed_ms: u64) -> u64 {
    if elapsed_ms == 0 {
        return 0;
    }

    now.saturating_sub(before).saturating_mul(1_000) / elapsed_ms
}

#[cfg(test)]
mod tests {
    use super::{Totals, Trailing, per_second};

    fn at(ms: u64, disk_bytes: u64) -> Totals {
        Totals {
            clock_100ns: ms * Totals::TicksPerMs,
            disk_bytes,
            network_bytes: 0,
        }
    }

    fn disk(trailing: &mut Trailing, ms: u64, bytes: u64) -> Option<u64> {
        trailing.push(at(ms, bytes)).map(|(disk, _)| disk)
    }

    #[test]
    fn a_burst_in_one_tick_counts_over_the_whole_second() {
        let mut trailing = Trailing::default();
        assert_eq!(disk(&mut trailing, 0, 0), None);
        for ms in [200, 400, 600, 800] {
            assert_eq!(disk(&mut trailing, ms, 0), Some(0));
        }
        assert_eq!(
            disk(&mut trailing, 1_000, 1_000),
            Some(1_000),
            "not 5000/s from 1000 bytes in 200 ms"
        );
        assert_eq!(
            disk(&mut trailing, 1_200, 1_000),
            Some(1_000),
            "still inside the last second"
        );
        assert_eq!(
            disk(&mut trailing, 2_000, 1_000),
            Some(0),
            "the burst left the window"
        );
    }

    #[test]
    fn a_steady_flow_reads_the_same_on_every_tick() {
        let mut trailing = Trailing::default();
        disk(&mut trailing, 0, 0);
        for tick in 1..=10u64 {
            assert_eq!(disk(&mut trailing, tick * 200, tick * 100), Some(500));
        }
    }

    #[test]
    fn counters_that_start_over_start_the_window_over() {
        let mut trailing = Trailing::default();
        disk(&mut trailing, 0, 5_000);
        disk(&mut trailing, 200, 6_000);
        assert_eq!(disk(&mut trailing, 400, 100), None);
        assert_eq!(disk(&mut trailing, 600, 300), Some(1_000));
    }

    #[test]
    fn a_rate_is_the_difference_over_the_elapsed_time() {
        assert_eq!(per_second(1_000, 3_000, 500), 4_000);
        assert_eq!(
            per_second(5_000, 1_000, 500),
            0,
            "a counter that started over is not negative"
        );
        assert_eq!(per_second(0, 1_000, 0), 0);
    }
}
