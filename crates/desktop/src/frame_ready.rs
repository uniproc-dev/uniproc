#[allow(
    clippy::all,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code
)]
#[path = "frame_ready/bindings.rs"]
mod bindings;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows_reactor::Callback;

pub struct Subscription(Rc<RefCell<Option<windows_core::EventRevoker>>>);

impl Drop for Subscription {
    fn drop(&mut self) {
        self.0.borrow_mut().take();
    }
}

pub fn once(callback: Callback<()>) -> windows_core::Result<Subscription> {
    let held = Rc::new(RefCell::new(None));
    let weak = Rc::downgrade(&held);
    let event = bindings::CompositionTarget::Rendered(move |_, _| {
        if let Some(held) = weak.upgrade() {
            let event = held.borrow_mut().take();

            if event.is_some() {
                drop(event);
                callback.call(());
            }
        }
    })?;
    *held.borrow_mut() = Some(event);

    Ok(Subscription(held))
}

struct Pending {
    frame: Option<Subscription>,
    enabled: Rc<Cell<bool>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.enabled.set(false);
        self.frame.take();
    }
}

pub fn schedule(callback: Callback<()>) -> Box<dyn Any> {
    let enabled = Rc::new(Cell::new(true));
    let current = enabled.clone();
    let next = callback.clone();
    let pending = bindings::DispatcherQueue::GetForCurrentThread().and_then(|queue| {
        once(Callback::new(move |()| {
            let enabled = current.clone();
            let callback = next.clone();
            let handler = bindings::DispatcherQueueHandler::new(move || {
                if enabled.get() {
                    callback.call(());
                }
            });

            match queue.TryEnqueueWithPriority(bindings::DispatcherQueuePriority::Low, &handler) {
                Ok(true) => {}
                Ok(false) => tracing::debug!("the UI queue is closing before the deferred chart"),
                Err(err) => tracing::warn!(%err, "could not queue the deferred chart"),
            }
        }))
    });

    match pending {
        Ok(frame) => Box::new(Pending {
            frame: Some(frame),
            enabled,
        }),
        Err(err) => {
            tracing::warn!(%err, "could not defer chart until the next rendered frame");
            callback.call(());

            Box::new(())
        }
    }
}
