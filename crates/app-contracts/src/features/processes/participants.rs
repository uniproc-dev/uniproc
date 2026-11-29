use std::sync::Arc;

use guinea::prelude::*;

use crate::features::agents::{ActionFailure, WindowsReport};

use super::{GroupCommand, ProcessCommand};

#[derive(Clone, Debug, Default)]
pub struct ParticipantProcesses(pub Option<Arc<WindowsReport>>);

impl PartialEq for ParticipantProcesses {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ParticipantReport(pub Option<Arc<WindowsReport>>);

#[reducer]
fn participant_processes(state: &mut ParticipantProcesses, report: ParticipantReport) {
    state.0 = report.0;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParticipantFailure(pub Option<ActionFailure>);

#[derive(Clone, Debug)]
pub struct ParticipantFailureMsg(pub Option<ActionFailure>);

#[reducer]
fn participant_failure(state: &mut ParticipantFailure, msg: ParticipantFailureMsg) {
    state.0 = msg.0;
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub enum ParticipantCommand {
    Group(GroupCommand),
    Process(ProcessCommand),
}

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct RunParticipantCommand {
    pub name: Arc<str>,
    pub image: Arc<str>,
    pub command: ParticipantCommand,
}
