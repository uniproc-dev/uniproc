use guinea::prelude::*;
use uniproc_windows_agent::agent::Agent;

#[derive(Clone, Event)]
pub enum CpuTransport {
    Connected(Agent),
    Lost,
}

impl std::fmt::Debug for CpuTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Connected(_) => "CPU transport connected",
            Self::Lost => "CPU transport lost",
        })
    }
}
