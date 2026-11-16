use super::actor::{Presented, Registered, WindowPresentationActor};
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
    application: super::ApplicationPresentation,
) -> anyhow::Result<WindowPresentationFeature> {
    static NEXT_ROOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT_ROOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (state, actor) = cx
        .state::<WindowPresentationState>()
        .driven_by(move |push| WindowPresentationActor::new(push, id, application));
    actor.send(Registered);
    if matches!(cx.params(), WindowPresentationSource::Native) {
        cx.on_window_presented(move |shown| actor.send(Presented(shown)));
    }
    Ok(WindowPresentationFeature(state))
}
