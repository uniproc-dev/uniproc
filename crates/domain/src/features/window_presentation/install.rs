use super::actor::{Presented, WindowPresentationActor};
use app_contracts::features::window::WindowPresentationState;
use guinea::prelude::*;

#[derive(Clone, Copy, Debug)]
pub enum WindowPresentationSource {
    Native,
    Manual,
}

feature! { pub WindowPresentationFeature { exports { WindowPresentationState } } }

#[installs]
fn window_presentation(
    cx: &Install<WindowPresentationSource>,
) -> anyhow::Result<WindowPresentationFeature> {
    let (state, actor) = cx
        .state::<WindowPresentationState>()
        .driven_by(WindowPresentationActor::new);
    if matches!(cx.params(), WindowPresentationSource::Native) {
        cx.on_window_presented(move |shown| actor.send(Presented(shown)));
    }
    Ok(WindowPresentationFeature(state))
}
