mod actions;
mod events;
use app_contracts::features::window::{
    SetWindowPresented, WindowPresentationChanged, WindowPresentationState,
};
use guinea::prelude::*;

#[derive(Debug)]
pub struct WindowPresentationActor {
    push: Push<WindowPresentationState>,
    presented: bool,
}
#[derive(Clone)]
pub struct Presented(pub bool);

impl WindowPresentationActor {
    pub fn new(push: Push<WindowPresentationState>) -> Self {
        Self {
            push,
            presented: true,
        }
    }
}

actor! { WindowPresentationActor {
    handlers { Presented, SetWindowPresented }
    publishes { WindowPresentationChanged }
} }
