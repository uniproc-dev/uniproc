use super::ApplicationPresentation;
use super::actor::{Presented, Registered, WindowPresentationActor};
use app_contracts::features::window::WindowPresentationState;
use guinea::prelude::*;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, Debug)]
pub enum WindowPresentationSource {
    Native,
    AfterFrame(fn(Box<dyn FnOnce()>) -> Box<dyn Any>),
    Manual,
}

feature! { pub WindowPresentationFeature { exports { WindowPresentationState } } }

#[installs]
fn window_presentation(
    cx: &Install<WindowPresentationSource>,
    application: ApplicationPresentation,
) -> anyhow::Result<WindowPresentationFeature> {
    static NEXT_ROOT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
    let (state, actor) = cx
        .state::<WindowPresentationState>()
        .driven_by(move |push| WindowPresentationActor::new(push, id, application));
    actor.send(Registered);

    match *cx.params() {
        WindowPresentationSource::Native => {
            cx.on_window_presented(move |shown| actor.send(Presented(shown)));
        }
        WindowPresentationSource::AfterFrame(defer) => {
            cx.on_window_presented(restored(defer, move |shown| actor.send(Presented(shown))));
        }
        WindowPresentationSource::Manual => {}
    }

    Ok(WindowPresentationFeature(state))
}

fn restored(
    defer: impl Fn(Box<dyn FnOnce()>) -> Box<dyn Any>,
    notify: impl Fn(bool) + 'static,
) -> impl Fn(bool) {
    let seen = Cell::new(false);
    let last = Cell::new(None);
    let epoch = Rc::new(Cell::new(0_u64));
    let pending = RefCell::new(None);
    let notify = Rc::new(notify);

    move |shown| {
        if last.replace(Some(shown)) == Some(shown) {
            return;
        }
        let generation = epoch.get().wrapping_add(1);
        epoch.set(generation);
        pending.borrow_mut().take();

        if shown && seen.replace(true) {
            let current = epoch.clone();
            let notify = notify.clone();
            *pending.borrow_mut() = Some(defer(Box::new(move || {
                if current.get() == generation {
                    notify(true);
                }
            })));
        } else {
            notify(shown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_show_is_immediate_and_restore_waits_for_a_frame() {
        let queued = Rc::new(RefCell::new(Vec::new()));
        let events = Rc::new(RefCell::new(Vec::new()));
        let pending = queued.clone();
        let observed = events.clone();
        let change = restored(
            move |callback| {
                pending.borrow_mut().push(callback);
                Box::new(())
            },
            move |shown| observed.borrow_mut().push(shown),
        );

        change(false);
        change(true);
        assert_eq!(&*events.borrow(), &[false, true]);
        assert!(queued.borrow().is_empty());
        change(false);
        change(true);
        change(true);
        assert_eq!(&*events.borrow(), &[false, true, false]);
        assert_eq!(queued.borrow().len(), 1);
        let callback = queued.borrow_mut().pop().unwrap();
        callback();
        assert_eq!(&*events.borrow(), &[false, true, false, true]);
    }

    #[test]
    fn a_frame_queued_before_another_hide_cannot_restore_the_window() {
        let queued = Rc::new(RefCell::new(Vec::new()));
        let events = Rc::new(RefCell::new(Vec::new()));
        let pending = queued.clone();
        let observed = events.clone();
        let change = restored(
            move |callback| {
                pending.borrow_mut().push(callback);
                Box::new(())
            },
            move |shown| observed.borrow_mut().push(shown),
        );

        change(true);
        change(false);
        change(true);
        change(false);
        change(true);
        let mut callbacks = queued.borrow_mut().drain(..).collect::<Vec<_>>();
        callbacks.remove(0)();
        assert_eq!(&*events.borrow(), &[true, false, false]);
        callbacks.remove(0)();
        assert_eq!(&*events.borrow(), &[true, false, false, true]);
    }
}
