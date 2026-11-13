use std::sync::Arc;

use serde::Deserialize;

pub type CpuSegment = Arc<[(u64, f32)]>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CpuColorMetric {
    Now,
    #[default]
    Average,
    Median,
    P99,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct CpuPeriod {
    pub from: u64,
    pub to: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuCell {
    pub id: u64,
    pub name: Arc<str>,
    pub image: Arc<str>,
    pub processes: u32,
    pub percent: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CpuStatistics {
    pub average: f32,
    pub median: f32,
    pub p99: f32,
    pub peak: f32,
    pub peak_at: u64,
    pub measured_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuConsumer {
    pub id: u64,
    pub name: Arc<str>,
    pub processes: u32,
    pub statistics: Option<CpuStatistics>,
    pub lifetime: Option<CpuStatistics>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuInspection {
    pub origin: u64,
    pub period: Option<CpuPeriod>,
    pub available: Option<CpuPeriod>,
    pub statistics: Option<CpuStatistics>,
    pub segments: Arc<[CpuSegment]>,
    pub consumers: Arc<[CpuConsumer]>,
    pub full_history: bool,
}
