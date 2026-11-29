use crate::features::agents::WindowsReport;
use crate::features::performance::PerformanceSample;
use crate::machine::MachineSummary;
use std::sync::Arc;

#[derive(Clone, Debug, guinea::Event)]
pub enum MetricsHistorySample {
    Report { at: u64, report: Arc<WindowsReport> },
    Unavailable,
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
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RateMetricsMsg {
    Unavailable,
    Sample { at: u64, disk: u64, network: u64 },
}
