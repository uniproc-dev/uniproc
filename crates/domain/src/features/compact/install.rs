use amethystate::Store;
use app_contracts::features::compact::CompactState;
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;

use super::{actor::CompactActor, settings::CompactSettings};

feature! { pub CompactFeature { exports { CompactState } } }

#[installs]
fn compact(app: &mut FeatureBuilder, store: Store) -> anyhow::Result<CompactFeature> {
    let settings = store.try_settings::<CompactSettings>()?;
    let seed = CompactState {
        position: settings.position_choice(),
        behavior: settings.behavior_choice(),
        ..Default::default()
    };

    let (state, _) = app
        .state::<CompactState>()
        .seed(seed)
        .driven_by(move |push| CompactActor { push, settings });

    Ok(CompactFeature(state))
}
