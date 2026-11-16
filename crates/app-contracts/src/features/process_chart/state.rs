use super::CpuComposition;
use super::CpuPeriod;
use std::sync::Arc;

use guinea::prelude::*;

use super::ProcessChartMsg;

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessChartState {
    pub composition: Arc<CpuComposition>,
    pub interval_ms: u64,
    pub connected: bool,
    pub active: bool,
    pub persistent: bool,
    pub selected_period: Option<CpuPeriod>,
}

impl Default for ProcessChartState {
    fn default() -> Self {
        Self {
            composition: Arc::default(),
            interval_ms: 100,
            connected: false,
            active: false,
            persistent: false,
            selected_period: None,
        }
    }
}

#[reducer]
fn process_chart(this: &mut ProcessChartState, msg: ProcessChartMsg) {
    match msg {
        ProcessChartMsg::Connected(value) => this.connected = value,
        ProcessChartMsg::Interval(value) => this.interval_ms = value,
        ProcessChartMsg::Active(value) => this.active = value,
        ProcessChartMsg::Composition(value) => this.composition = value,
        ProcessChartMsg::Persistent(value) => this.persistent = value,
        ProcessChartMsg::Selected(value) => this.selected_period = value,
    }
}
