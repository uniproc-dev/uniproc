use super::PerformanceSample;

#[derive(Clone, Debug)]
pub enum PerformanceMsg {
    Sample { at: u64, sample: PerformanceSample },
    Unavailable,
}
