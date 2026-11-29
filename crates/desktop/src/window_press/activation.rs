use std::rc::Rc;

use super::bindings;

pub(super) struct ActivationHook {
    window: bindings::HWND,
    publish: Box<Rc<dyn Fn()>>,
}

impl ActivationHook {
    const ID: usize = 0x554e4950;

    pub(super) fn attach(
        window: usize,
        publish: impl Fn() + 'static,
    ) -> windows_core::Result<Self> {
        let window = window as bindings::HWND;
        let hook = Self {
            window,
            publish: Box::new(Rc::new(publish)),
        };

        let data = &*hook.publish as *const Rc<dyn Fn()> as usize;
        unsafe { bindings::SetWindowSubclass(window, Some(activated), Self::ID, data) }.ok()?;
        tracing::debug!("watching window activation");

        Ok(hook)
    }
}

impl Drop for ActivationHook {
    fn drop(&mut self) {
        unsafe {
            let _ = bindings::RemoveWindowSubclass(self.window, Some(activated), Self::ID);
        }
    }
}

unsafe extern "system" fn activated(
    window: bindings::HWND,
    message: u32,
    wparam: bindings::WPARAM,
    lparam: bindings::LPARAM,
    _: usize,
    data: usize,
) -> bindings::LRESULT {
    if message == bindings::WM_ACTIVATE as u32 && wparam & 0xffff == bindings::WA_INACTIVE as usize
    {
        tracing::debug!("window deactivated");
        let publish = unsafe { &*(data as *const Rc<dyn Fn()>) }.clone();
        publish();
    }
    unsafe { bindings::DefSubclassProc(window, message, wparam, lparam) }
}
