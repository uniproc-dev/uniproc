use crate::features::agents::WindowsReport;
use crate::features::performance::PerformanceSample;
use crate::machine::MachineSummary;
use std::sync::Arc;

#[derive(Clone, Debug, guinea::Event)]
pub struct CpuHistorySample {
    pub at: u64,
    pub report: Arc<WindowsReport>,
}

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
