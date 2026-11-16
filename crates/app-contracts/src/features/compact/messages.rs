use super::{CompactBehavior, CompactPosition};

#[derive(Clone, Copy, Debug)]
pub enum CompactMsg {
    Position(CompactPosition),
    Behavior(CompactBehavior),
    TableChanged,
}

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactPosition(pub CompactPosition);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetCompactBehavior(pub CompactBehavior);

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct RefreshCompactTable;
