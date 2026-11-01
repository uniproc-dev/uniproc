mod actions;
mod events;

use super::settings::SidebarSettings;
use app_contracts::features::sidebar::{SetOpen, SetWidth, SidebarMsg, SidebarState, Toggle};
use guinea::prelude::*;

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct Refresh;

#[derive(Debug)]
pub struct SidebarActor {
    push: Push<SidebarState>,
    settings: SidebarSettings,
}

impl SidebarActor {
    pub fn new(push: Push<SidebarState>, settings: SidebarSettings) -> Self {
        Self { push, settings }
    }

    fn publish(&self) {
        let open = self.settings.open().get();
        let width = self.settings.width().get();
        tracing::debug!(open, width, "sidebar publish");
        self.push.send(SidebarMsg::Set { open, width });
    }
}

actor! {
    SidebarActor {
        handlers {
            Toggle,
            SetOpen,
            SetWidth,
            Refresh,
        }
    }
}
