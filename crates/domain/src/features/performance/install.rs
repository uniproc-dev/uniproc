use app_contracts::features::performance::PerformanceState;
use guinea::prelude::*;

use super::actor::{PerformanceActor, Started};

feature! {
    pub PerformanceFeature {
        exports { PerformanceState }
    }
}

#[installs]
fn performance(cx: &Install) -> anyhow::Result<PerformanceFeature> {
    let (state, actor) = cx
        .state::<PerformanceState>()
        .driven_by(PerformanceActor::new);
    actor.send(Started);
    Ok(PerformanceFeature(state))
}
