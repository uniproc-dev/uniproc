use std::sync::Arc;

use guinea::prelude::*;

use super::ProcessChartMsg;

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessChartState {
    pub composition: Arc<super::CpuComposition>,
    pub interval_ms: u64,
    pub connected: bool,
    pub active: bool,
}

impl Default for ProcessChartState {
    fn default() -> Self {
        Self {
            composition: Arc::default(),
            interval_ms: 100,
            connected: false,
            active: false,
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
    }
}
