use std::sync::Arc;

use serde::Deserialize;

pub type CpuSegment = Arc<[(u64, f32)]>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuComposition {
    pub window: Option<CpuPeriod>,
    pub period: Option<CpuPeriod>,
    pub total: Arc<[CpuSegment]>,
    pub layers: Arc<[CpuLayer]>,
    pub rows: Arc<[CpuParticipant]>,
    pub average: Option<f32>,
    pub cpu_ms: Option<f64>,
    pub incomplete: bool,
    pub exceeds_total: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuLayer {
    pub id: u64,
    pub points: Arc<[(u64, f32, f32)]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuParticipant {
    pub id: u64,
    pub name: Arc<str>,
    pub image: Arc<str>,
    pub layer: u64,
    pub average: Option<f32>,
    pub peak: Option<f32>,
    pub cpu_ms: Option<f64>,
    pub complete: bool,
}

pub const CPU_OTHER_LAYER: u64 = u64::MAX - 1;
pub const CPU_UNATTRIBUTED_LAYER: u64 = u64::MAX;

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
