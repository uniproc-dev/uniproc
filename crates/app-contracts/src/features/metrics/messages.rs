use crate::features::performance::PerformanceSample;
use crate::machine::MachineSummary;

#[derive(Clone, PartialEq, Debug)]
pub enum MetricsMsg {
    Unavailable,
    Machine {
        at: u64,
        cpu: f32,
        memory: f32,
        gpu: f32,
        machine: MachineSummary,
        performance: PerformanceSample,
    },
    Rates {
        at: u64,
        disk: u64,
        network: u64,
    },
}
