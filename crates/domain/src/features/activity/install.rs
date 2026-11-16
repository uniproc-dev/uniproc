use amethystate::Store;
use app_contracts::features::activity::{ActivityState, Clock};
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;

use super::actor::ActivityActor;
use super::clock;
use super::settings::{ActivitySettings, remembered, remembered_groups};

#[derive(Clone, Copy)]
pub struct ActivityDeps {
    pub now: fn() -> u64,
    pub clock: fn(u64) -> Clock,
}

impl Default for ActivityDeps {
    fn default() -> Self {
        Self {
            now: clock::now,
            clock: clock::local,
        }
    }
}

feature! { pub ActivityFeature { exports { ActivityState } } }

#[installs]
fn activity(
    app: &mut FeatureBuilder,
    store: Store,
    deps: ActivityDeps,
) -> anyhow::Result<ActivityFeature> {
    let settings = store.try_settings::<ActivitySettings>()?;
    let (span, filter) = remembered(&settings);
    let seed = ActivityState {
        span,
        filter,
        groups: remembered_groups(&settings),
        ..ActivityState::default()
    };

    let (activity, _) = app
        .state::<ActivityState>()
        .seed(seed.clone())
        .driven_by(move |push| ActivityActor::new(push, deps, settings, &seed));

    Ok(ActivityFeature(activity))
}
