use std::{cell::RefCell, rc::Rc};

use super::bindings;

struct ActivationHook {
    window: bindings::HWND,
    publish: Box<Rc<dyn Fn()>>,
}

impl ActivationHook {
    const ID: usize = 0x554e4950;

    fn attach(publish: Rc<dyn Fn()>) -> windows_core::Result<Option<Self>> {
        let window = unsafe { bindings::GetActiveWindow() };
        if window.is_null() { return Ok(None); }
        let hook = Self { window, publish: Box::new(publish) };
        let data = &*hook.publish as *const Rc<dyn Fn()> as usize;
        unsafe { bindings::SetWindowSubclass(window, Some(activated), Self::ID, data) }.ok()?;
        tracing::debug!("watching window activation");
        Ok(Some(hook))
    }
}

impl Drop for ActivationHook {
    fn drop(&mut self) {
        unsafe { let _ = bindings::RemoveWindowSubclass(self.window, Some(activated), Self::ID); }
    }
}

pub struct ActivationWatch {
    _focus: windows_core::EventRevoker,
    _hook: Rc<RefCell<Option<ActivationHook>>>,
}

pub fn install_deactivation(publish: impl Fn() + 'static) -> Option<ActivationWatch> {
    let publish: Rc<dyn Fn()> = Rc::new(publish);
    let hook = Rc::new(RefCell::new(ActivationHook::attach(publish.clone()).ok().flatten()));
    let pending = hook.clone();
    let focus = bindings::FocusManager::GotFocus(move |_, _| {
        if pending.borrow().is_none() {
            match ActivationHook::attach(publish.clone()) {
                Ok(hook) => *pending.borrow_mut() = hook,
                Err(err) => tracing::warn!(%err, "could not watch window deactivation"),
            }
        }
    }).ok()?;
    Some(ActivationWatch { _focus: focus, _hook: hook })
}

unsafe extern "system" fn activated(
    window: bindings::HWND, message: u32, wparam: bindings::WPARAM,
    lparam: bindings::LPARAM, _: usize, data: usize,
) -> bindings::LRESULT {
    if message == bindings::WM_ACTIVATE as u32 && wparam & 0xffff == bindings::WA_INACTIVE as usize {
        tracing::debug!("window deactivated");
        let publish = unsafe { &*(data as *const Rc<dyn Fn()>) }.clone();
        publish();
    }
    unsafe { bindings::DefSubclassProc(window, message, wparam, lparam) }
}
