mod actions;
mod events;
mod tasks;

use super::favourites;
use super::install::SystemDeps;
use super::settings::{SystemSettings, ToolUse};
use super::tools;
use guinea::prelude::*;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use app_contracts::features::system::{
    ForgetTool, GetTool, OpenTool, PinTool, SystemMsg, SystemState, SystemTool,
};

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct Rescan;

enum Opened {
    Launched(SystemTool),
    Gone(SystemTool),
}

#[derive(Debug)]
pub struct SystemActor {
    push: Push<SystemState>,
    deps: SystemDeps,
    settings: SystemSettings,
}

impl SystemActor {
    pub fn new(push: Push<SystemState>, deps: SystemDeps, settings: SystemSettings) -> Self {
        Self {
            push,
            deps,
            settings,
        }
    }

    fn publish_favourites(&self) {
        let (pinned, frequent) = favourites(&self.settings);
        self.push.send(SystemMsg::Favourites { pinned, frequent });
    }
}

actor! {
    SystemActor {
        handlers {
            Rescan,
            OpenTool => { task Opened }
            Opened,
            GetTool,
            PinTool,
            ForgetTool,
        }
    }
}

pub(super) fn favourites(settings: &SystemSettings) -> (Rc<[SystemTool]>, Rc<[SystemTool]>) {
    let pinned = favourites::pinned(settings.pinned().entries());
    let frequent = favourites::frequent(settings.uses().entries(), &pinned, now_ms());
    (Rc::from(pinned), Rc::from(frequent))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}
