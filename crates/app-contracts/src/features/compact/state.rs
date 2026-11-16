use guinea::prelude::*;

use super::{CompactBehavior, CompactMsg, CompactPosition};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CompactState {
    pub position: CompactPosition,
    pub behavior: CompactBehavior,
    pub table_revision: u64,
}

#[reducer]
fn compact(this: &mut CompactState, message: CompactMsg) {
    match message {
        CompactMsg::Position(position) => this.position = position,
        CompactMsg::Behavior(behavior) => this.behavior = behavior,
        CompactMsg::TableChanged => this.table_revision = this.table_revision.wrapping_add(1),
    }
}
