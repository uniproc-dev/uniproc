use app_contracts::features::compact::{
    CompactMsg, RefreshCompactTable, SetCompactBehavior, SetCompactMonitor, SetCompactPosition,
    SetCompactShortcut,
};
use guinea::prelude::*;

use super::CompactActor;

#[handler]
fn position(In(this, SetCompactPosition(position), _): In<CompactActor, SetCompactPosition>) {
    this.settings.position().set(position.id().to_owned());
    this.push.send(CompactMsg::Position(position));
}

#[handler]
fn monitor(In(this, SetCompactMonitor(monitor), _): In<CompactActor, SetCompactMonitor>) {
    this.settings.monitor().set(monitor.id().to_owned());
    this.push.send(CompactMsg::Monitor(monitor));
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

#[handler]
fn shortcut(In(this, SetCompactShortcut(shortcut), _): In<CompactActor, SetCompactShortcut>) {
    this.settings.shortcut().set(Some(shortcut));
    this.push.send(CompactMsg::Shortcut(shortcut));
}
