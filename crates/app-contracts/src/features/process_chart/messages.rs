use super::CpuComposition;
use std::sync::Arc;

use serde::Deserialize;

use super::CpuPeriod;

#[derive(Clone, Debug, PartialEq)]
pub enum ProcessChartMsg {
    Connected(bool),
    Interval(u64),
    Active(bool),
    Persistent(bool),
    Selected(Option<CpuPeriod>),
    Composition(Arc<CpuComposition>),
}

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SelectCpuPeriod(pub Option<CpuPeriod>);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct FreezeCpuWindow(pub CpuPeriod);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCpuInterval(pub u64);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct PresentProcessChart(pub bool);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetPersistentCpuComposition(pub bool);
