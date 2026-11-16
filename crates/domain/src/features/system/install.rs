use std::path::PathBuf;

use amethystate::Store;
use app_contracts::features::system::SystemState;
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;

use super::actor::{Rescan, SystemActor, favourites};
use super::settings::SystemSettings;
use super::tools;
use crate::platform::shell::{self, Launch};

#[derive(Clone, Copy, Debug)]
pub struct SystemDeps {
    pub locate: fn(&str) -> Option<PathBuf>,
    pub launch: fn(Launch),
}

impl Default for SystemDeps {
    fn default() -> Self {
        Self {
            locate: tools::locate,
            launch: shell::launch,
        }
    }
}

feature! {
    pub SystemFeature {
        exports { SystemState }
    }
}

#[installs]
fn system(cx: &Install<SystemDeps>, store: Store) -> anyhow::Result<SystemFeature> {
    let deps = *cx.params();
    let settings = store.try_settings::<SystemSettings>()?;
    let (pinned, frequent) = favourites(&settings);
    let seed = SystemState {
        pinned,
        frequent,
        ..SystemState::default()
    };

    let (system, addr) = cx
        .state::<SystemState>()
        .seed(seed)
        .driven_by(|push| SystemActor::new(push, deps, settings));
    addr.send(Rescan);

    Ok(SystemFeature(system))
}
