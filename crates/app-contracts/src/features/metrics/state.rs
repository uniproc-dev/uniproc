use crate::features::performance::PerformanceState;
use crate::features::performance::Resource;
use crate::machine::MachineSummary;
use std::collections::VecDeque;
use std::collections::vec_deque::Iter;

use guinea::prelude::*;

use super::messages::MetricsMsg;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct History(VecDeque<(u64, f32)>);

#[expect(non_upper_case_globals)]
impl History {
    pub const Points: usize = 600;
}

impl History {
    pub fn push(&mut self, point: (u64, f32)) {
        if self.0.len() == Self::Points {
            self.0.pop_front();
        }

        self.0.push_back(point);
    }

    pub fn last(&self) -> Option<(u64, f32)> {
        self.0.back().copied()
    }

    pub fn iter(&self) -> Iter<'_, (u64, f32)> {
        self.0.iter()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MetricsState {
    pub cpu_history: Load<History>,
    pub kernel_history: Load<History>,
    pub cpu_temperature_history: Load<History>,
    pub cpu_power_history: Load<History>,
    pub memory_history: Load<History>,
    pub disk_history: Load<History>,
    pub network_history: Load<History>,
    pub gpu_history: Load<History>,
    pub machine: Load<MachineSummary>,
    pub performance: PerformanceState,
}

impl Default for MetricsState {
    fn default() -> Self {
        Self {
            cpu_history: Load::Loading,
            kernel_history: Load::Loading,
            cpu_temperature_history: Load::Loading,
            cpu_power_history: Load::Loading,
            memory_history: Load::Loading,
            disk_history: Load::Loading,
            network_history: Load::Loading,
            gpu_history: Load::Loading,
            machine: Load::Loading,
            performance: PerformanceState::default(),
        }
    }
}

fn ready<T: Default>(load: &mut Load<T>) -> &mut T {
    if !matches!(load, Load::Ready(_)) {
        *load = Load::Ready(T::default());
    }

    match load {
        Load::Ready(value) => value,
        _ => unreachable!(),
    }
}

#[reducer]
fn metrics(this: &mut MetricsState, msg: MetricsMsg) {
    match msg {
        MetricsMsg::Unavailable => *this = MetricsState::default(),
        MetricsMsg::Machine {
            at,
            cpu,
            memory,
            gpu,
            machine,
            performance,
        } => {
            let kernel = performance.kernel_percent;

            if let Some(value) = performance
                .cpu_package_power_watts
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map(|value| value as f32)
                .filter(|value| value.is_finite())
            {
                ready(&mut this.cpu_power_history).push((at, value));
            } else {
                this.cpu_power_history = Load::Loading;
            }

            if let Some(value) = performance
                .temperature(Resource::Cpu)
                .map(|value| value as f32)
                .filter(|value| value.is_finite())
            {
                ready(&mut this.cpu_temperature_history).push((at, value));
            } else {
                this.cpu_temperature_history = Load::Loading;
            }

            this.performance = PerformanceState {
                sample: Some(performance),
                connected: true,
            };

            for (history, value) in [
                (&mut this.cpu_history, cpu),
                (&mut this.kernel_history, kernel),
                (&mut this.gpu_history, gpu),
            ] {
                if value.is_finite() {
                    ready(history).push((at, value.clamp(0.0, 100.0)));
                }
            }

            if memory.is_finite() {
                ready(&mut this.memory_history).push((at, memory.clamp(0.0, 100.0)));
            } else {
                this.memory_history = Load::Loading;
            }

            let shown = ready(&mut this.machine);
            *shown = MachineSummary {
                disk_bytes_per_sec: shown.disk_bytes_per_sec,
                network_bytes_per_sec: shown.network_bytes_per_sec,
                ..machine
            };
        }
        MetricsMsg::Rates { at, disk, network } => {
            ready(&mut this.disk_history).push((at, disk as f32));

            ready(&mut this.network_history).push((at, network as f32));
            let shown = ready(&mut this.machine);
            shown.disk_bytes_per_sec = disk;
            shown.network_bytes_per_sec = network;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_history_keeps_zero_and_rejects_missing_negative_or_nonfinite_values() {
        let message = |at, watts| MetricsMsg::Machine {
            at,
            cpu: 10.0,
            memory: 50.0,
            gpu: 0.0,
            machine: Default::default(),
            performance: crate::features::performance::PerformanceSample {
                cpu_package_power_watts: watts,
                ..Default::default()
            },
        };
        let mut state = MetricsState::default();
        state.reduce(message(1, Some(0.0)));
        assert_eq!(
            state.cpu_power_history.ready().unwrap().last(),
            Some((1, 0.0))
        );
        for (at, watts) in [
            (2, None),
            (3, Some(-1.0)),
            (4, Some(f64::NAN)),
            (5, Some(f64::INFINITY)),
            (6, Some(f64::MAX)),
        ] {
            state.reduce(message(at, watts));
            assert!(state.cpu_power_history.ready().is_none());
        }
        state.reduce(message(7, Some(45.5)));
        assert_eq!(
            state.cpu_power_history.ready().unwrap().last(),
            Some((7, 45.5))
        );
        state.reduce(MetricsMsg::Unavailable);
        assert!(state.cpu_power_history.ready().is_none());
    }

    #[test]
    fn temperature_history_preserves_zero_and_drops_missing_or_unavailable_readings() {
        use crate::features::agents::{
            TemperatureCategory, TemperatureDevice, TemperatureSample, TemperatureSensor,
            TemperatureStatus,
        };
        use crate::features::performance::PerformanceSample;
        let message = |at, value, status| MetricsMsg::Machine {
            at,
            cpu: 10.0,
            memory: 50.0,
            gpu: 0.0,
            machine: Default::default(),
            performance: PerformanceSample {
                temperatures: TemperatureSample {
                    status,
                    devices: vec![TemperatureDevice {
                        category: TemperatureCategory::Cpu,
                        status: TemperatureStatus::Available,
                        sensors: vec![TemperatureSensor {
                            name: "Package".into(),
                            celsius: value,
                            ..Default::default()
                        }]
                        .into(),
                        ..Default::default()
                    }]
                    .into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        let mut state = MetricsState::default();
        state.reduce(message(1, Some(0.0), TemperatureStatus::Available));
        assert_eq!(
            state.cpu_temperature_history.ready().unwrap().last(),
            Some((1, 0.0))
        );
        for (at, value, status) in [
            (2, None, TemperatureStatus::Available),
            (3, Some(70.0), TemperatureStatus::Unavailable),
            (4, Some(f64::MAX), TemperatureStatus::Available),
        ] {
            state.reduce(message(at, value, status));
            assert!(state.cpu_temperature_history.ready().is_none());
        }
        state.reduce(message(5, Some(70.0), TemperatureStatus::Available));
        assert_eq!(
            state.cpu_temperature_history.ready().unwrap().last(),
            Some((5, 70.0))
        );
        state.reduce(MetricsMsg::Unavailable);
        assert!(state.cpu_temperature_history.ready().is_none());
    }

    #[test]
    fn a_history_keeps_the_newest_points() {
        let mut history = History::default();
        for at in 0..=History::Points as u64 {
            history.push((at, at as f32));
        }

        assert_eq!(history.iter().count(), History::Points);
        assert_eq!(history.iter().next(), Some(&(1, 1.0)));
        assert_eq!(
            history.last(),
            Some((History::Points as u64, History::Points as f32))
        );
    }

    #[test]
    fn unavailable_readings_do_not_become_zero_points() {
        let mut state = MetricsState::default();
        state.reduce(MetricsMsg::Machine {
            at: 1,
            cpu: f32::NAN,
            memory: f32::NAN,
            gpu: f32::NAN,
            machine: Default::default(),
            performance: Default::default(),
        });
        assert!(state.cpu_history.ready().is_none());
        assert!(state.memory_history.ready().is_none());
        assert!(state.gpu_history.ready().is_none());
    }

    #[test]
    fn a_rate_keeps_the_machine_and_a_machine_keeps_the_rates() {
        let mut state = MetricsState::default();
        let machine = MachineSummary {
            cpu_percent: 12.0,
            ..MachineSummary::default()
        };
        state.reduce(MetricsMsg::Machine {
            at: 1,
            cpu: 12.0,
            memory: 40.0,
            gpu: 3.0,
            machine: machine.clone(),
            performance: Default::default(),
        });
        state.reduce(MetricsMsg::Rates {
            at: 2,
            disk: 500,
            network: 700,
        });
        state.reduce(MetricsMsg::Machine {
            at: 3,
            cpu: 14.0,
            memory: 41.0,
            gpu: 3.0,
            performance: Default::default(),
            machine: MachineSummary {
                cpu_percent: 14.0,
                ..machine
            },
        });

        let shown = state.machine.ready().unwrap();
        assert_eq!(
            (
                shown.cpu_percent,
                shown.disk_bytes_per_sec,
                shown.network_bytes_per_sec
            ),
            (14.0, 500, 700)
        );
        assert_eq!(state.cpu_history.ready().unwrap().last(), Some((3, 14.0)));
        assert_eq!(state.disk_history.ready().unwrap().last(), Some((2, 500.0)));
    }
    #[test]
    fn total_and_kernel_histories_share_timestamps_and_reset_on_disconnect() {
        let mut state = MetricsState::default();
        state.reduce(MetricsMsg::Machine {
            at: 42,
            cpu: 35.0,
            memory: 50.0,
            gpu: 0.0,
            machine: Default::default(),
            performance: crate::features::performance::PerformanceSample {
                kernel_percent: 12.0,
                ..Default::default()
            },
        });
        assert_eq!(state.cpu_history.ready().unwrap().last(), Some((42, 35.0)));
        assert_eq!(
            state.kernel_history.ready().unwrap().last(),
            Some((42, 12.0))
        );
        state.reduce(MetricsMsg::Unavailable);
        assert!(state.cpu_history.ready().is_none());
        assert!(state.kernel_history.ready().is_none());
    }
}
