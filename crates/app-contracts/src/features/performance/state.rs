use super::PerformanceSample;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct PerformanceState {
    pub sample: Option<PerformanceSample>,
    pub connected: bool,
}
