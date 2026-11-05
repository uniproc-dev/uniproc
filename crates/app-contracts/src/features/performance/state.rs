use guinea::prelude::*;

use super::{PerformanceMsg, PerformanceSample};
use crate::features::metrics::History;

#[derive(Clone, Debug, PartialEq)]
pub struct PerformanceState {
    pub sample: Option<PerformanceSample>,
    pub cpu: Load<History>,
    pub memory: Load<History>,
    pub connected: bool,
}

impl Default for PerformanceState {
    fn default() -> Self {
        Self {
            sample: None,
            cpu: Load::Loading,
            memory: Load::Loading,
            connected: false,
        }
    }
}

fn append(history: &mut Load<History>, at: u64, value: f32) {
    if !value.is_finite() {
        return;
    }
    if !matches!(history, Load::Ready(_)) {
        *history = Load::Ready(History::default());
    }
    if let Load::Ready(history) = history {
        history.push((at, value.clamp(0.0, 100.0)));
    }
}

#[reducer]
fn performance(this: &mut PerformanceState, message: PerformanceMsg) {
    match message {
        PerformanceMsg::Sample { at, sample } => {
            append(&mut this.cpu, at, sample.cpu_percent);
            if let Some(percent) = sample.memory_percent() {
                append(&mut this.memory, at, percent);
            } else {
                this.memory = Load::Loading;
            }
            this.sample = Some(sample);
            this.connected = true;
        }
        PerformanceMsg::Unavailable => *this = PerformanceState::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_have_bounded_histories_and_physical_memory_is_not_commit() {
        let mut state = PerformanceState::default();
        for at in 0..700 {
            state.reduce(PerformanceMsg::Sample {
                at,
                sample: PerformanceSample {
                    cpu_percent: 25.0,
                    total_bytes: 100,
                    available_bytes: 40,
                    committed_bytes: 150,
                    ..Default::default()
                },
            });
        }
        assert_eq!(state.cpu.ready().unwrap().iter().len(), History::Points);
        let (at, percent) = state.memory.ready().unwrap().last().unwrap();
        assert_eq!(at, 699);
        assert!((percent - 60.0).abs() < 0.001);
        assert_eq!(state.sample.as_ref().unwrap().committed_bytes, 150);
        state.reduce(PerformanceMsg::Unavailable);
        assert_eq!(state, PerformanceState::default());
    }

    #[test]
    fn missing_memory_and_invalid_cpu_do_not_become_zero_samples() {
        let mut state = PerformanceState::default();
        state.reduce(PerformanceMsg::Sample {
            at: 1,
            sample: PerformanceSample {
                cpu_percent: f32::NAN,
                ..Default::default()
            },
        });
        assert!(state.cpu.ready().is_none());
        assert!(state.memory.ready().is_none());
        assert_eq!(
            PerformanceSample {
                total_bytes: 10,
                available_bytes: 20,
                ..Default::default()
            }
            .used_bytes(),
            0
        );
    }
}
