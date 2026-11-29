use std::sync::Arc;

use guinea::prelude::*;

pub use crate::features::performance::{
    OTHER_PROCESSES_LAYER as MEMORY_OTHER_LAYER, UNATTRIBUTED_LAYER as MEMORY_REMAINDER_LAYER,
};

#[derive(Clone, Debug, PartialEq)]
pub struct MemoryProcessRow {
    pub id: u64,
    pub layer: u64,
    pub name: Arc<str>,
    pub image: Arc<str>,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemoryLayer {
    pub id: u64,
    pub points: Vec<(u64, f32, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemoryProcessComposition {
    pub total: Vec<(u64, f32)>,
    pub layers: Vec<MemoryLayer>,
    pub rows: Vec<MemoryProcessRow>,
    pub capacity_bytes: u64,
    pub other_process_bytes: u64,
    pub other_memory_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemoryProcessesState {
    pub sample: Option<Arc<MemoryProcessComposition>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemoryProcessesMsg(pub Option<Arc<MemoryProcessComposition>>);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct PresentMemoryProcesses(pub bool);

#[reducer]
fn memory_processes(state: &mut MemoryProcessesState, msg: MemoryProcessesMsg) {
    state.sample = msg.0;
}
