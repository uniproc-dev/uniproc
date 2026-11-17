use domain::features::activity::ActivityDeps;
use domain::features::agent_link::AgentLinkDeps;
use domain::features::compact::CompactDeps;
use domain::features::processes::ProcessesDeps;
use domain::features::services::ServicesDeps;
use domain::features::system::SystemDeps;
use domain::features::wsl::WslDeps;
use guinea::prelude::*;

#[derive(Clone, Copy, Default)]
pub struct PlatformDeps {
    pub processes: ProcessesDeps,
    pub services: ServicesDeps,
    pub system: SystemDeps,
    pub wsl: WslDeps,
    pub agent_link: AgentLinkDeps,
    pub activity: ActivityDeps,
    pub compact: CompactDeps,
}

plugin! {
    pub Platform {
        provides { ProcessesDeps, ServicesDeps, SystemDeps, WslDeps, AgentLinkDeps, ActivityDeps, CompactDeps }
    }
}

#[builds]
fn platform(_app: &mut PluginBuilder, deps: PlatformDeps) -> anyhow::Result<Platform> {
    Ok(Platform(
        deps.processes,
        deps.services,
        deps.system,
        deps.wsl,
        deps.agent_link,
        deps.activity,
        deps.compact,
    ))
}
