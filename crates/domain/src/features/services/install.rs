use app_contracts::features::services::ServicesState;
use guinea::prelude::*;

use super::actor::ServicesActor;
use crate::platform::shell::{self, Launch, ShellRequest};

#[derive(Clone, Copy)]
pub struct ServicesDeps {
    pub shell: fn(ShellRequest),
    pub launch: fn(Launch),
}

impl Default for ServicesDeps {
    fn default() -> Self {
        Self {
            shell: shell::run,
            launch: shell::launch,
        }
    }
}

feature! {
    pub ServicesFeature {
        exports { ServicesState }
    }
}

#[installs]
fn services(cx: &Install<ServicesDeps>) -> anyhow::Result<ServicesFeature> {
    let deps = *cx.params();
    let (services, _) = cx
        .state::<ServicesState>()
        .driven_by(move |push| ServicesActor::new(push, deps.shell, deps.launch));

    Ok(ServicesFeature(services))
}
