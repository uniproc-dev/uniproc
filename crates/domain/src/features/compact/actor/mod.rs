mod actions;
mod events;

use app_contracts::features::compact::{
    CompactState, RefreshCompactTable, SetCompactBehavior, SetCompactMonitor, SetCompactPosition,
    SetCompactShortcut, ToggleCompactView,
};
use guinea::hotkeys::{HotkeyEvent, HotkeyStatus};
use guinea::prelude::*;

use super::settings::CompactSettings;

#[derive(Debug)]
pub struct CompactActor {
    pub(super) push: Push<CompactState>,
    pub(super) settings: CompactSettings,
}

pub struct ShortcutPressed(pub HotkeyEvent);
pub struct ShortcutStatus(pub HotkeyStatus);

actor! {
    CompactActor {
        handlers { SetCompactPosition, SetCompactMonitor, SetCompactBehavior, SetCompactShortcut, RefreshCompactTable, ShortcutPressed, ShortcutStatus }
        publishes { ToggleCompactView }
    }
}
