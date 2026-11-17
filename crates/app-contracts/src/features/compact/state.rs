use guinea::prelude::*;

use super::{
    CompactBehavior, CompactMonitor, CompactMsg, CompactPosition, default_compact_shortcut,
};
use guinea::hotkeys::HotKey;

#[derive(Clone, Debug, PartialEq)]
pub struct CompactState {
    pub position: CompactPosition,
    pub monitor: CompactMonitor,
    pub behavior: CompactBehavior,
    pub table_revision: u64,
    pub shortcut: HotKey,
    pub effective_shortcut: Option<HotKey>,
    pub shortcut_failed: bool,
}

impl Default for CompactState {
    fn default() -> Self {
        Self {
            position: CompactPosition::default(),
            monitor: CompactMonitor::default(),
            behavior: CompactBehavior::default(),
            table_revision: 0,
            shortcut: default_compact_shortcut(),
            effective_shortcut: None,
            shortcut_failed: false,
        }
    }
}

#[reducer]
fn compact(this: &mut CompactState, message: CompactMsg) {
    match message {
        CompactMsg::Position(position) => this.position = position,
        CompactMsg::Monitor(monitor) => this.monitor = monitor,
        CompactMsg::Behavior(behavior) => this.behavior = behavior,
        CompactMsg::TableChanged => this.table_revision = this.table_revision.wrapping_add(1),
        CompactMsg::Shortcut(shortcut) => this.shortcut = shortcut,
        CompactMsg::ShortcutStatus { effective, failed } => {
            this.effective_shortcut = effective;
            this.shortcut_failed = failed;
        }
    }
}
