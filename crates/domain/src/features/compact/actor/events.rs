use app_contracts::features::compact::{CompactMsg, ToggleCompactView};
use guinea::hotkeys::HotKeyState;
use guinea::prelude::*;

use super::{CompactActor, ShortcutPressed, ShortcutStatus};

#[handler]
fn pressed(In(_, ShortcutPressed(event), cx): In<CompactActor, ShortcutPressed>) {
    if event.state == HotKeyState::Pressed {
        tracing::info!("compact shortcut received");
        cx.publish(ToggleCompactView);
    }
}

#[handler]
fn status(In(this, ShortcutStatus(status), _): In<CompactActor, ShortcutStatus>) {
    if let Some(error) = &status.error {
        tracing::warn!(%error, "could not register compact view shortcut");
    }

    this.push.send(CompactMsg::ShortcutStatus {
        effective: status.effective,
        failed: status.error.is_some(),
    });
}
