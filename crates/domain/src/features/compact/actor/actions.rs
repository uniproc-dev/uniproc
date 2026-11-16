use app_contracts::features::compact::{
    CompactMsg, RefreshCompactTable, SetCompactBehavior, SetCompactPosition,
};
use guinea::prelude::*;

use super::CompactActor;

#[handler]
fn position(In(this, SetCompactPosition(position), _): In<CompactActor, SetCompactPosition>) {
    this.settings.position().set(position.id().to_owned());
    this.push.send(CompactMsg::Position(position));
}

#[handler]
fn behavior(In(this, SetCompactBehavior(behavior), _): In<CompactActor, SetCompactBehavior>) {
    this.settings.behavior().set(behavior.id().to_owned());
    this.push.send(CompactMsg::Behavior(behavior));
}

#[handler]
fn refresh_table(In(this, RefreshCompactTable, _): In<CompactActor, RefreshCompactTable>) {
    this.push.send(CompactMsg::TableChanged);
}
