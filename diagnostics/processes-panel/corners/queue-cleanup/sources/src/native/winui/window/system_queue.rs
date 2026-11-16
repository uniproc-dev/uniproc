use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::Arc,
};
use windows_core::{Error, HRESULT, Interface, Result};
use windows_future::{AsyncActionCompletedHandler, AsyncStatus, IAsyncAction};
use windows_sys::Win32::{Foundation::CloseHandle, UI::WindowsAndMessaging::*};

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    unused_unsafe
)]
#[path = "system_queue_bindings.rs"]
mod bindings;
use bindings::{DispatcherQueue, DispatcherQueueController};

#[repr(C)]
struct DispatcherQueueOptions {
    size: u32,
    thread_type: i32,
    apartment_type: i32,
}
windows_core::link!("CoreMessaging.dll" "system" fn CreateDispatcherQueueController(options: DispatcherQueueOptions, controller: *mut *mut core::ffi::c_void) -> HRESULT);
windows_core::link!("kernel32.dll" "system" fn CreateEventW(attributes: *const core::ffi::c_void, manual_reset: i32, initial: i32, name: *const u16) -> *mut core::ffi::c_void);
windows_core::link!("kernel32.dll" "system" fn SetEvent(event: *mut core::ffi::c_void) -> i32);

type ControllerSlot = RefCell<Option<DispatcherQueueController>>;
thread_local! { static OWNER: RefCell<Weak<ControllerSlot>> = const { RefCell::new(Weak::new()) }; }

pub(crate) struct RunQueue {
    controller: Rc<ControllerSlot>,
}

pub(super) fn enter() -> Result<RunQueue> {
    OWNER.with(|owner| {
        if owner.borrow().upgrade().is_some() {
            return Err(Error::from_hresult(HRESULT(0x8000FFFFu32 as i32)));
        }
        let controller = Rc::new(RefCell::new(None));
        *owner.borrow_mut() = Rc::downgrade(&controller);
        Ok(RunQueue { controller })
    })
}

unsafe fn queue_from_abi(
    status: HRESULT,
    raw: *mut core::ffi::c_void,
) -> Result<Option<DispatcherQueue>> {
    if status == HRESULT(0x80004003u32 as i32) {
        return Ok(None);
    }
    status.ok()?;
    if raw.is_null() {
        Ok(None)
    } else {
        Ok(Some(unsafe { DispatcherQueue::from_raw(raw) }))
    }
}

fn current_queue() -> Result<Option<DispatcherQueue>> {
    static FACTORY: windows_core::imp::FactoryCache<
        DispatcherQueue,
        bindings::IDispatcherQueueStatics,
    > = windows_core::imp::FactoryCache::new();
    FACTORY.call(|factory| unsafe {
        let mut raw = core::ptr::null_mut();
        let status = (factory.vtable().GetForCurrentThread)(factory.as_raw(), &mut raw);
        queue_from_abi(status, raw)
    })
}

fn create_controller() -> Result<DispatcherQueueController> {
    let mut raw = core::ptr::null_mut();
    unsafe {
        CreateDispatcherQueueController(
            DispatcherQueueOptions {
                size: size_of::<DispatcherQueueOptions>() as u32,
                thread_type: 2,
                apartment_type: 0,
            },
            &mut raw,
        )
        .ok()?;
        if raw.is_null() {
            return Err(Error::from_hresult(HRESULT(0x80004003u32 as i32)));
        }
        Ok(DispatcherQueueController::from_raw(raw))
    }
}

pub(super) fn ensure() -> Result<()> {
    if current_queue()?.is_some() {
        return Ok(());
    }
    let slot = OWNER
        .with(|owner| owner.borrow().upgrade())
        .ok_or_else(|| Error::from_hresult(HRESULT(0x8000FFFFu32 as i32)))?;
    if slot.borrow().is_some() {
        return Err(Error::from_hresult(HRESULT(0x8000FFFFu32 as i32)));
    }
    *slot.borrow_mut() = Some(create_controller()?);
    Ok(())
}

impl RunQueue {
    pub(crate) fn finish(self) -> Result<()> {
        let controller = self.controller.borrow_mut().take();
        if let Some(controller) = controller {
            pump_until_completed(&controller.ShutdownQueueAsync()?)?;
        }
        Ok(())
    }
}

struct CompletionEvent(usize);
impl CompletionEvent {
    fn new() -> Result<Self> {
        let raw = unsafe { CreateEventW(core::ptr::null(), 1, 0, core::ptr::null()) };
        if raw.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(raw as usize))
        }
    }
    fn raw(&self) -> *mut core::ffi::c_void {
        self.0 as _
    }
}
impl Drop for CompletionEvent {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.raw());
        }
    }
}

#[derive(Default)]
struct QuitMessage(Option<i32>);
impl Drop for QuitMessage {
    fn drop(&mut self) {
        if let Some(code) = self.0 {
            unsafe {
                PostQuitMessage(code);
            }
        }
    }
}

pub(super) fn pump_until_completed(action: &IAsyncAction) -> Result<()> {
    let event = Arc::new(CompletionEvent::new()?);
    let signal = Arc::clone(&event);
    action.SetCompleted(&AsyncActionCompletedHandler::new(move |_, _| {
        unsafe {
            SetEvent(signal.raw());
        }
        Ok(())
    }))?;
    let mut quit = QuitMessage::default();
    while action.Status()? == AsyncStatus::Started {
        let handle = event.raw();
        let wake = unsafe {
            MsgWaitForMultipleObjectsEx(1, &handle, u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        };
        if wake == u32::MAX {
            return Err(Error::from_thread());
        }
        let mut message = MSG::default();
        while action.Status()? == AsyncStatus::Started
            && unsafe { PeekMessageW(&mut message, core::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0
        {
            if message.message == WM_QUIT {
                quit.0.get_or_insert(message.wParam as i32);
            } else {
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
    action.GetResults()
}

#[cfg(test)]
pub(super) fn observe_shutdown(
    callback: impl Fn() + 'static,
) -> Result<windows_core::EventRevoker> {
    DispatcherQueue::GetForCurrentThread()?.ShutdownCompleted(move |_, _| callback())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindings::DispatcherQueueHandler;
    use std::sync::atomic::{AtomicBool, Ordering};

    windows_core::link!("combase.dll" "system" fn RoInitialize(kind: u32) -> HRESULT);
    windows_core::link!("combase.dll" "system" fn RoUninitialize());

    fn on_sta(test: impl FnOnce() + Send + 'static) {
        std::thread::spawn(move || {
            unsafe {
                RoInitialize(0).ok().unwrap();
            }
            test();
            unsafe {
                RoUninitialize();
            }
        })
        .join()
        .unwrap();
    }

    #[test]
    fn only_null_queue_is_missing() {
        assert!(
            unsafe { queue_from_abi(HRESULT(0), core::ptr::null_mut()) }
                .unwrap()
                .is_none()
        );
        assert!(
            unsafe { queue_from_abi(HRESULT(0x80004003u32 as i32), core::ptr::null_mut()) }
                .unwrap()
                .is_none()
        );
        let code = HRESULT(0x80070005u32 as i32);
        assert_eq!(
            unsafe { queue_from_abi(code, core::ptr::null_mut()) }
                .unwrap_err()
                .code(),
            code
        );
    }

    #[test]
    fn owned_queue_drains_and_preserves_quit() {
        on_sta(|| {
            let scope = enter().unwrap();
            ensure().unwrap();
            let queue = DispatcherQueue::GetForCurrentThread().unwrap();
            let drained = Arc::new(AtomicBool::new(false));
            let completed = Arc::new(AtomicBool::new(false));
            let work = Arc::clone(&drained);
            let queued = queue.clone();
            let _starting = queue
                .ShutdownStarting(move |_, _| {
                    let work = Arc::clone(&work);
                    let _ = queued.TryEnqueue(&DispatcherQueueHandler::new(move || {
                        work.store(true, Ordering::SeqCst);
                    }));
                })
                .unwrap();
            let done = Arc::clone(&completed);
            let _completed = queue
                .ShutdownCompleted(move |_, _| {
                    done.store(true, Ordering::SeqCst);
                })
                .unwrap();
            unsafe {
                PostQuitMessage(0x413);
            }
            scope.finish().unwrap();
            assert!(drained.load(Ordering::SeqCst));
            assert!(completed.load(Ordering::SeqCst));
            assert!(
                !queue
                    .TryEnqueue(&DispatcherQueueHandler::new(|| {}))
                    .unwrap()
            );
            let mut message = MSG::default();
            assert_ne!(
                unsafe {
                    PeekMessageW(
                        &mut message,
                        core::ptr::null_mut(),
                        WM_QUIT,
                        WM_QUIT,
                        PM_REMOVE,
                    )
                },
                0
            );
            assert_eq!(message.wParam, 0x413);
            eprintln!("OWNED queue completed, shutdown drain ran, WM_QUIT=0x413 preserved");
        });
    }

    #[test]
    fn external_queue_is_not_owned_or_stopped() {
        on_sta(|| {
            let external = create_controller().unwrap();
            let queue = external.DispatcherQueue().unwrap();
            let completed = Arc::new(AtomicBool::new(false));
            let done = Arc::clone(&completed);
            let _completed = queue
                .ShutdownCompleted(move |_, _| {
                    done.store(true, Ordering::SeqCst);
                })
                .unwrap();
            let scope = enter().unwrap();
            ensure().unwrap();
            assert!(scope.controller.borrow().is_none());
            scope.finish().unwrap();
            assert!(!completed.load(Ordering::SeqCst));
            let ran = Arc::new(AtomicBool::new(false));
            let work = Arc::clone(&ran);
            assert!(
                queue
                    .TryEnqueue(&DispatcherQueueHandler::new(move || {
                        work.store(true, Ordering::SeqCst);
                    }))
                    .unwrap()
            );
            pump_until_completed(&external.ShutdownQueueAsync().unwrap()).unwrap();
            assert!(ran.load(Ordering::SeqCst));
            assert!(completed.load(Ordering::SeqCst));
            eprintln!("EXTERNAL queue stayed alive, caller performed shutdown");
        });
    }
}
