mod events;

use super::rates::{Totals, Trailing};
use app_contracts::features::agents::{WindowsMachineSample, WindowsReportMessage};
use app_contracts::features::metrics::{MetricsMsg, MetricsState};
use app_contracts::machine::MachineSummary;
use guinea::prelude::*;

#[derive(Debug)]
pub struct MetricsActor {
    push: Push<MetricsState>,
    totals: Trailing,
}

impl MetricsActor {
    pub fn new(push: Push<MetricsState>) -> Self {
        Self {
            push,
            totals: Trailing::default(),
        }
    }

    fn publish(&self, msg: MetricsMsg) {
        self.push.send(msg);
    }
}

actor! {
    MetricsActor {
        subscribes {
            WindowsReportMessage,
            WindowsMachineSample,
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
