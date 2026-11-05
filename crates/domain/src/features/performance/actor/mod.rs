mod events;

use app_contracts::features::agents::{AgentStateRequest, WindowsReportMessage};
use app_contracts::features::performance::{PerformanceMsg, PerformanceSample, PerformanceState};
use guinea::prelude::*;

#[derive(Debug)]
pub struct PerformanceActor {
    push: Push<PerformanceState>,
}

impl PerformanceActor {
    pub fn new(push: Push<PerformanceState>) -> Self {
        Self { push }
    }
}

#[derive(Debug)]
pub struct Started;

actor! {
    PerformanceActor {
        handlers { Started }
        subscribes { WindowsReportMessage }
        publishes { AgentStateRequest }
    }
}
