mod actions;
mod events;
use app_contracts::features::window::{
    SetWindowPresented, WindowPresentationState,
};
use guinea::prelude::*;
use super::application::ApplicationPresentation;

pub struct WindowPresentationActor {
    push: Push<WindowPresentationState>,
    presented: bool,
    id: u64,
    application: ApplicationPresentation,
}
#[derive(Clone)]
pub struct Presented(pub bool);
#[derive(Clone)]
pub struct Registered;

impl WindowPresentationActor {
    pub fn new(push: Push<WindowPresentationState>, id: u64, application: ApplicationPresentation) -> Self {
        Self {
            push,
            presented: true,
            id,
            application,
        }
    }
}

impl std::fmt::Debug for WindowPresentationActor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowPresentationActor").field("id", &self.id).field("presented", &self.presented).finish()
    }
}

impl Drop for WindowPresentationActor {
    fn drop(&mut self) {
        self.application.update(self.id, false);
    }
}

actor! { WindowPresentationActor {
    handlers { Presented, SetWindowPresented, Registered }
} }
