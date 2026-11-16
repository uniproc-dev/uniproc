mod actions;
mod events;

use super::elevation::{Elevation, RelaunchError};
use app_contracts::features::agent_link::{
    AgentLinkMsg, AgentLinkState, InProcess, StartInProcess,
};
use guinea::prelude::*;
use std::fmt::Formatter;
use std::time::Duration;

use app_contracts::features::agents::{
    AgentConnectionState, AgentStateRequest, RunWindowsAgentInProcess, WindowsAgentInProcess,
    WindowsAgentRuntimeEvent,
};

pub struct Offer;

#[expect(non_upper_case_globals)]
impl Offer {
    pub const InProcessAfter: Duration = Duration::from_secs(5);
}

#[derive(Clone, Debug)]
pub struct OfferInProcessLater;

struct Relaunched(Result<(), RelaunchError>);

pub struct AgentLinkActor {
    push: Push<AgentLinkState>,
    elevation: Elevation,
    elevated: bool,
    in_process: InProcess,
    last: Option<AgentConnectionState>,
}

impl std::fmt::Debug for AgentLinkActor {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentLinkActor")
            .field("elevated", &self.elevated)
            .field("in_process", &self.in_process)
            .field("last", &self.last)
            .finish()
    }
}

impl AgentLinkActor {
    pub fn new(push: Push<AgentLinkState>, elevation: Elevation) -> Self {
        let elevated = (elevation.elevated)();
        push.send(AgentLinkMsg::Elevated(elevated));
        Self {
            push,
            elevation,
            elevated,
            in_process: InProcess::Off,
            last: None,
        }
    }

    fn set(&mut self, in_process: InProcess) {
        self.in_process = in_process;
        self.push.send(AgentLinkMsg::InProcess(in_process));
    }
}

actor! {
    AgentLinkActor {
        handlers {
            StartInProcess => { task Relaunched }
            Relaunched,
            OfferInProcessLater,
            AgentStateRequest,
        }
        subscribes { WindowsAgentRuntimeEvent, WindowsAgentInProcess }
        publishes { RunWindowsAgentInProcess, AgentStateRequest }
    }
}
