mod actions;

use app_contracts::features::compact::{
    CompactState, RefreshCompactTable, SetCompactBehavior, SetCompactPosition,
};
use guinea::prelude::*;

use super::settings::CompactSettings;

#[derive(Debug)]
pub struct CompactActor {
    pub(super) push: Push<CompactState>,
    pub(super) settings: CompactSettings,
}

actor! {
    CompactActor {
        handlers { SetCompactPosition, SetCompactBehavior, RefreshCompactTable }
    }
}
