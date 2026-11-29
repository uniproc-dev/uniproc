use app_contracts::features::metrics::{MemoryProcessesState, MetricsState, RateMetricsState};
use guinea::prelude::*;

use super::actor::MetricsActor;
use super::memory_processes::MemoryProcessesActor;

feature! {
    pub MetricsFeature {
        exports { MetricsState, RateMetricsState, MemoryProcessesState }
    }
}

#[installs]
fn metrics(cx: &Install) -> anyhow::Result<MetricsFeature> {
    let rates = cx.state::<RateMetricsState>().plain();
    let (metrics, _) = cx
        .state::<MetricsState>()
        .driven_by(move |push| MetricsActor::new(push, rates.pusher()));
    let (memory, _) = cx.state::<MemoryProcessesState>().driven_by(MemoryProcessesActor::new);

    Ok(MetricsFeature(metrics, rates, memory))
}
