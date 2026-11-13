use std::sync::Arc;

use serde::Deserialize;

use super::{CpuCell, CpuInspection, CpuPeriod, CpuStatistics};

#[derive(Clone, Debug, PartialEq)]
pub enum ProcessChartMsg {
    Cells {
        cells: Arc<[Option<CpuCell>]>,
        connected: bool,
    },
    Inspection {
        selected: Arc<[u64]>,
        inspection: Arc<CpuInspection>,
    },
    Interval(u64),
    Active(bool),
    History(Arc<std::collections::BTreeMap<u64, CpuStatistics>>),
}

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SelectCpuCells(pub Vec<u64>);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SelectCpuPeriod(pub Option<CpuPeriod>);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCpuInterval(pub u64);

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct PresentProcessChart(pub bool);
