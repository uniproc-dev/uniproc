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

use send_wrapper::SendWrapper;
use windows_reactor::Callback;
use windows_time::TimeSpan;

pub struct Subscription(Rc<RefCell<Option<windows_core::EventRevoker>>>);

impl Drop for Subscription {
    fn drop(&mut self) {
        self.0.borrow_mut().take();
    }
}

pub fn once(callback: Callback<()>) -> windows_core::Result<Subscription> {
    let held = Rc::new(RefCell::new(None));
    let frame = SendWrapper::new((Rc::downgrade(&held), callback));
    let event = bindings::CompositionTarget::Rendered(move |_, _| {
        if !frame.valid() {
            return;
        }
        let (weak, callback) = &*frame;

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
            let next_frame = SendWrapper::new((current.clone(), next.clone()));
            let handler = bindings::DispatcherQueueHandler::new(move || {
                if !next_frame.valid() {
                    return;
                }
                let (enabled, callback) = &*next_frame;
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

struct Restored {
    timer: bindings::DispatcherQueueTimer,
    _tick: windows_core::EventRevoker,
    _frame: Box<dyn Any>,
}

impl Drop for Restored {
    fn drop(&mut self) {
        let _ = self.timer.Stop();
    }
}

fn restored(callback: Rc<RefCell<Option<Box<dyn FnOnce()>>>>) -> windows_core::Result<Restored> {
    let timer = bindings::DispatcherQueue::GetForCurrentThread()?.CreateTimer()?;
    timer.SetInterval(TimeSpan::from_millis(250))?;
    timer.SetIsRepeating(false)?;
    let expired = SendWrapper::new(callback.clone());
    let tick = timer.Tick(move |_, _| {
        if !expired.valid() {
            return;
        }
        let callback = expired.borrow_mut().take();
        if let Some(callback) = callback {
            tracing::warn!("restored window did not render before its deadline");
            callback();
        }
    })?;
    timer.Start()?;

    let stop = timer.clone();
    let frame = schedule(Callback::new(move |()| {
        let _ = stop.Stop();
        let callback = callback.borrow_mut().take();
        if let Some(callback) = callback {
            callback();
        }
    }));

    Ok(Restored {
        timer,
        _tick: tick,
        _frame: frame,
    })
}

pub fn after_restored(callback: Box<dyn FnOnce()>) -> Box<dyn Any> {
    let callback = Rc::new(RefCell::new(Some(callback)));
    match restored(callback.clone()) {
        Ok(pending) => Box::new(pending),
        Err(error) => {
            tracing::warn!(%error, "could not defer restored window updates");
            let callback = callback.borrow_mut().take();
            if let Some(callback) = callback {
                callback();
            }
            Box::new(())
        }
    }
}
