use super::{CompactBehavior, CompactMonitor, CompactPosition};
use guinea::hotkeys::HotKey;

#[derive(Clone, Copy, Debug)]
pub enum CompactMsg {
    Position(CompactPosition),
    Monitor(CompactMonitor),
    Behavior(CompactBehavior),
    TableChanged,
    Shortcut(HotKey),
    ShortcutStatus {
        effective: Option<HotKey>,
        failed: bool,
    },
}

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactPosition(pub CompactPosition);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactMonitor(pub CompactMonitor);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactBehavior(pub CompactBehavior);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct RefreshCompactTable;

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactShortcut(pub HotKey);

#[derive(Clone, Debug, guinea::Event)]
pub struct ToggleCompactView;
