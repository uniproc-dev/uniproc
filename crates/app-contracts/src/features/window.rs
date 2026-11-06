use guinea::prelude::Event;
use serde::Deserialize;

#[derive(Clone, Debug, Event, Deserialize, guinea::Remote)]
#[remote(event)]
pub struct PressedAway;

#[derive(Clone, Debug, Event, Deserialize, guinea::Remote)]
#[remote(event)]
pub struct Deactivated;

#[derive(Clone, Debug, PartialEq)]
pub struct WindowPresentationState {
    pub presented: bool,
}

impl Default for WindowPresentationState {
    fn default() -> Self {
        Self { presented: true }
    }
}

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct SetWindowPresented(pub bool);

#[derive(Clone, Debug, Event)]
pub struct WindowPresentationChanged(pub bool);

#[guinea::prelude::reducer]
fn window_presentation(this: &mut WindowPresentationState, presented: bool) {
    this.presented = presented;
}
