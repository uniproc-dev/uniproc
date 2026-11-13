use std::sync::Arc;

use guinea::prelude::*;

use super::{CpuCell, CpuInspection, ProcessChartMsg};

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessChartState {
    pub cells: Arc<[Option<CpuCell>]>,
    pub history: Arc<std::collections::BTreeMap<u64, super::CpuStatistics>>,
    pub selected: Arc<[u64]>,
    pub inspection: Arc<CpuInspection>,
    pub interval_ms: u64,
    pub connected: bool,
    pub active: bool,
}

impl Default for ProcessChartState {
    fn default() -> Self {
        Self {
            cells: Arc::from([]),
            history: Arc::default(),
            selected: Arc::from([]),
            inspection: Arc::default(),
            interval_ms: 100,
            connected: false,
            active: false,
        }
    }
}

#[reducer]
fn process_chart(this: &mut ProcessChartState, msg: ProcessChartMsg) {
    match msg {
        ProcessChartMsg::Cells { cells, connected } => {
            this.cells = cells;
            this.connected = connected;
        }
        ProcessChartMsg::Inspection {
            selected,
            inspection,
        } => {
            this.selected = selected;
            this.inspection = inspection;
        }
        ProcessChartMsg::Interval(value) => this.interval_ms = value,
        ProcessChartMsg::Active(value) => this.active = value,
        ProcessChartMsg::History(value) => this.history = value,
    }
}
