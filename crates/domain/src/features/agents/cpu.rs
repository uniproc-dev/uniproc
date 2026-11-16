use guinea::prelude::*;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::fmt::Result;
use uniproc_windows_agent::agent::Agent;

#[derive(Clone, Event)]
pub enum CpuTransport {
    Connected(Agent),
    Lost,
}

impl Debug for CpuTransport {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Connected(_) => "CPU transport connected",
            Self::Lost => "CPU transport lost",
        })
    }
}
