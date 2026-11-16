use super::ROOTS;
use super::bindings::HWND;
use super::bindings::PostMessageW;
use super::bindings::WM_CLOSE;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows_reactor::Callback;

use app_contracts::features::window::{Deactivated, PressedAway};
use guinea::{actor::event_bus::EventBus, feature::Install, winui::WindowContextExt};

#[derive(Default)]
pub struct WindowInput {
    bus: Rc<RefCell<Option<Rc<EventBus>>>>,
    window: Rc<Cell<usize>>,
}

impl WindowInput {
    pub fn install(&self, cx: &Install) -> anyhow::Result<()> {
        let press = self.bus.clone();
        let inactive = self.bus.clone();
        let own_window = self.window.clone();
        let hooks = cx.with_native_window(move |native| {
            let window = native.as_raw() as usize;
            tracing::info!(root = %native.root_id(), window, "installed native window input hooks");
            own_window.set(window);
            let pressed = super::install_for(window, move || {
                if let Some(bus) = press.borrow().as_ref() { bus.publish(PressedAway); }
            });

            let deactivated = super::activation::install_deactivation_for(window, move || {
                if let Some(bus) = inactive.borrow().as_ref() { bus.publish(Deactivated); }
            })?;
            Ok::<_, windows_core::Error>((window, pressed, deactivated))
        }).transpose()?;
        let own_window = self.window.clone();
        cx.on_teardown(move || {
            own_window.set(0);

            if let Some((window, pressed, deactivated)) = hooks {
                drop((pressed, deactivated));
                ROOTS.with_borrow_mut(|roots| {
                    roots.remove(&window);
                });
            }
        });

        Ok(())
    }

    pub fn connect(&self, bus: Rc<EventBus>) {
        *self.bus.borrow_mut() = Some(bus);
    }

    pub fn hide(&self) -> Callback<()> {
        let window = self.window.clone();

        Callback::new(move |()| {
            if window.get() != 0 {
                if let Err(error) =
                    unsafe { PostMessageW(window.get() as HWND, WM_CLOSE as u32, 0, 0).ok() }
                {
                    tracing::warn!(%error, "could not hide the Processes panel");
                }
            }
        })
    }
}
