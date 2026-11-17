use amethystate::Store;
use amethystate_guinea::IntoChanging;
use app_contracts::features::compact::{CompactState, default_compact_shortcut};
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;

use super::{
    CompactDeps,
    actor::{CompactActor, ShortcutStatus},
    settings::CompactSettings,
};

feature! { pub CompactFeature { exports { CompactState } } }

#[installs]
fn compact(
    app: &mut FeatureBuilder,
    store: Store,
    deps: CompactDeps,
) -> anyhow::Result<CompactFeature> {
    let settings = store.try_settings::<CompactSettings>()?;
    let seed = CompactState {
        position: settings.position_choice(),
        monitor: settings.monitor_choice(),
        behavior: settings.behavior_choice(),
        shortcut: settings
            .shortcut()
            .get()
            .unwrap_or_else(default_compact_shortcut),
        ..Default::default()
    };

    let binding = HotkeyBinding::follows(settings.shortcut().changing()).recovering();

    let (state, actor) = app
        .state::<CompactState>()
        .seed(seed)
        .driven_by(move |push| CompactActor { push, settings });

    if let Some(registration) = (deps.register)(app, binding)? {
        app.follow(registration.status, move |status| {
            actor.send(ShortcutStatus((*status).clone()))
        });
    }

    Ok(CompactFeature(state))
}
