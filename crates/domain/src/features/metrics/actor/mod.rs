mod events;

use super::rates::{Totals, Trailing};
use app_contracts::features::agents::{WindowsMachineSample, WindowsReport, WindowsReportMessage};
use app_contracts::features::metrics::{
    MetricsHistorySample, MetricsMsg, MetricsState, RateMetricsMsg, RateMetricsState,
};
use app_contracts::machine::MachineSummary;
use guinea::prelude::*;
use std::sync::{Arc, Weak};
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

#[derive(Debug)]
pub struct MetricsActor {
    push: Push<MetricsState>,
    rates: Push<RateMetricsState>,
    totals: Trailing,
    last_report: Weak<WindowsReport>,
    clock: (u64, tokio::time::Instant),
}

impl MetricsActor {
    pub fn new(push: Push<MetricsState>, rates: Push<RateMetricsState>) -> Self {
        Self {
            push,
            rates,
            totals: Trailing::default(),
            last_report: Weak::new(),
            clock: (now_ms(), tokio::time::Instant::now()),
        }
    }

    fn publish(&self, msg: MetricsMsg) {
        self.push.send(msg);
    }
}

actor! {
    MetricsActor {
        publishes { MetricsHistorySample }
        subscribes {
            WindowsReportMessage,
            WindowsMachineSample,
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
