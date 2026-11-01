use super::actor::{GenericAgentActor, Init, Ping};
use super::providers::windows::WindowsBackend;
use super::providers::wsl::{WslBackend, set_launch_config};
use super::settings::AgentSettings;
use super::{actions, providers};
use crate::features::settings::settings::GeneralSettings;
use guinea_plugin_store::StoreAccess;

use guinea::prelude::*;
use tracing::info;

feature! { pub AgentsFeature {} }

#[installs]
fn agents(app: &mut FeatureBuilder, store: amethystate::Store) -> anyhow::Result<AgentsFeature> {
    info!("Agents feature installed");

    actions::install(app);
    wsl_agent_feature(app, &store)?;
    match providers::synthetic::requested() {
        Some(processes) => providers::synthetic::install(app, processes, &store)?,
        None => windows_agent_feature(app, &store)?,
    }

    Ok(AgentsFeature)
}

fn windows_agent_feature(
    app: &mut FeatureBuilder,
    store: &amethystate::Store,
) -> anyhow::Result<()> {
    let settings = store.try_settings::<AgentSettings>()?;
    let general = store.try_settings::<GeneralSettings>()?;
    let addr = app.spawn(GenericAgentActor::<WindowsBackend>::new(
        settings.connect_attempt_secs(),
        general.update_interval_ms(),
    ));

    app.every(settings.ping_period(), || Ping, addr.clone())
        .named("windows-agent-ping");

    addr.send(Init);

    Ok(())
}

fn wsl_agent_feature(app: &mut FeatureBuilder, store: &amethystate::Store) -> anyhow::Result<()> {
    let settings = store.try_settings::<AgentSettings>()?;
    let general = store.try_settings::<GeneralSettings>()?;
    let (distro, agent_path) = (settings.wsl_distro(), settings.wsl_agent_path());
    set_launch_config(move || (distro.get(), agent_path.get()));

    let addr = app.spawn(GenericAgentActor::<WslBackend>::new(
        settings.wsl_connect_timeout_secs(),
        general.update_interval_ms(),
    ));

    app.every(settings.ping_period(), || Ping, addr.clone())
        .named("wsl-agent-ping");

    addr.send(Init);

    Ok(())
}
