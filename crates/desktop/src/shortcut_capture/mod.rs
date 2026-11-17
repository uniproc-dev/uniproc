#[allow(clippy::all, dead_code, non_snake_case, non_camel_case_types)]
mod bindings;

use std::cell::RefCell;
use std::collections::HashSet;
use std::ptr::null_mut;
use std::rc::Rc;

use windows_core::{Error, PCWSTR, Result};
use windows_reactor::{InputModifiers, KeyEventInfo, PhysicalKeyStatus, VirtualKey};

use bindings::{
    CallNextHookEx, GetAsyncKeyState, GetForegroundWindow, GetModuleHandleW, HHOOK,
    KBDLLHOOKSTRUCT, LPARAM, LRESULT, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WPARAM,
};

struct Capture {
    window: usize,
    pressed: HashSet<u32>,
    entered_windows: HashSet<u32>,
    publish: Rc<dyn Fn(KeyEventInfo)>,
}

thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

pub struct CaptureGuard(HHOOK);

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        if let Err(error) = unsafe { UnhookWindowsHookEx(self.0) }.ok() {
            tracing::warn!(%error, "could not release shortcut capture");
        }
        CAPTURE.with_borrow_mut(|capture| *capture = None);
    }
}

pub fn install(window: usize, publish: impl Fn(KeyEventInfo) + 'static) -> Result<CaptureGuard> {
    assert!(
        CAPTURE.with_borrow(Option::is_none),
        "a shortcut recorder is already active"
    );
    let entered_windows = [0x5b, 0x5c]
        .into_iter()
        .filter(|key| unsafe { GetAsyncKeyState(*key as i32) } < 0)
        .collect();
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) };
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0) };
    if hook.is_null() {
        return Err(Error::from_thread());
    }
    CAPTURE.with_borrow_mut(|capture| {
        *capture = Some(Capture {
            window,
            pressed: HashSet::new(),
            entered_windows,
            publish: Rc::new(publish),
        });
    });
    Ok(CaptureGuard(hook))
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let next = || unsafe { CallNextHookEx(null_mut(), code, message, data) };
    if code < 0 {
        return next();
    }

    let packet = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
    let down = matches!(message as i32, WM_KEYDOWN | WM_SYSKEYDOWN);
    if !down && !matches!(message as i32, WM_KEYUP | WM_SYSKEYUP) {
        return next();
    }

    let outcome = CAPTURE.with_borrow_mut(|capture| {
        let capture = capture.as_mut()?;
        if unsafe { GetForegroundWindow() } as usize != capture.window {
            return None;
        }
        let key = packet.vkCode;
        let windows = matches!(key, 0x5b | 0x5c);
        let modifier = windows || matches!(key, 0x10..=0x12 | 0xa0..=0xa5);
        let repeated = if down {
            !capture.pressed.insert(key)
        } else {
            !capture.pressed.remove(&key)
        };
        if !down && repeated && !capture.entered_windows.contains(&key) {
            return None;
        }

        let mut modifiers = InputModifiers::NONE;
        for (virtual_key, flag) in [
            (0x10, InputModifiers::SHIFT),
            (0x11, InputModifiers::CONTROL),
            (0x12, InputModifiers::ALT),
        ] {
            if unsafe { GetAsyncKeyState(virtual_key) } < 0 {
                modifiers |= flag;
            }
        }
        if capture
            .pressed
            .iter()
            .chain(capture.entered_windows.iter())
            .any(|key| matches!(*key, 0x5b | 0x5c))
        {
            modifiers |= InputModifiers::WINDOWS;
        }
        if down {
            match key {
                0x10 | 0xa0 | 0xa1 => modifiers |= InputModifiers::SHIFT,
                0x11 | 0xa2 | 0xa3 => modifiers |= InputModifiers::CONTROL,
                0x12 | 0xa4 | 0xa5 => modifiers |= InputModifiers::ALT,
                _ => {}
            }
        }

        let navigation = key == 0x09
            && !modifiers.contains(InputModifiers::CONTROL)
            && !modifiers.contains(InputModifiers::ALT)
            && !modifiers.contains(InputModifiers::WINDOWS);
        if navigation || (key == 0x0d && modifiers == InputModifiers::NONE) {
            return None;
        }
        let pass = if windows {
            !down && capture.entered_windows.remove(&key)
        } else {
            modifier
        };
        let event = (down && !repeated).then(|| KeyEventInfo {
            key: VirtualKey(key),
            original_key: VirtualKey(key),
            modifiers,
            status: PhysicalKeyStatus {
                scan_code: packet.scanCode,
                repeat_count: 1,
                ..Default::default()
            },
        });
        Some((capture.publish.clone(), event, !pass))
    });

    if let Some((publish, event, handled)) = outcome {
        if let Some(event) = event {
            publish(event);
        }
        if handled {
            return 1;
        }
    }
    next()
}
