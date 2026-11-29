use std::any::Any;
use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::ptr::null_mut;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use app_contracts::features::compact::{CompactBehavior, CompactMonitor, CompactPosition};
use domain::features::compact::settings::CompactSettings;
use ui::theme::radius::Overlay;
use windows_core::{BOOL, Error, PWSTR, Result};
use windows_reactor::Callback;

use crate::window_press::bindings::{
    CWPSTRUCT, CallNextHookEx, CombineRgn, CreateRectRgn, CreateRoundRectRgn, DefSubclassProc,
    DeleteObject, GWL_EXSTYLE, GWL_STYLE, GetCurrentThreadId, GetDpiForMonitor,
    GetForegroundWindow, GetMonitorInfoW, GetWindowLongPtrW, GetWindowTextW, HCBT_ACTIVATE, HHOOK,
    HMONITOR, HRGN, HWND, HWND_TOPMOST, KillTimer, LPARAM, LRESULT, MDT_EFFECTIVE_DPI,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, RECT,
    RGN_AND, RemoveWindowSubclass, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SetWindowRgn, SetWindowSubclass, SetWindowsHookExW,
    ShowWindow, UnhookWindowsHookEx, WA_INACTIVE, WH_CALLWNDPROC, WH_CBT, WINDOWPOS, WM_ACTIVATE,
    WM_TIMER, WM_WINDOWPOSCHANGING, WPARAM, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE,
    WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

pub const TITLE: &str = "Processes";
pub const WIDTH: f64 = 600.0;
pub const HEIGHT: f64 = 500.0;
const GAP: f64 = 12.0;
const SUBCLASS: usize = 0x554e504c;
const MOTION_TIMER: usize = 0x554e5054;

thread_local! {
    static PENDING: Cell<Option<PendingPanel>> = const { Cell::new(None) };
    static INITIAL_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static PANEL: RefCell<Weak<Panel>> = const { RefCell::new(Weak::new()) };
}

#[derive(Clone, Copy)]
struct PendingPanel {
    placement: Placement,
    show: bool,
}

#[derive(Clone, Copy)]
struct Placement {
    monitor: HMONITOR,
    screen: RECT,
    work: RECT,
    edge: CompactPosition,
    shown: (i32, i32),
    hidden: (i32, i32),
    width: i32,
    height: i32,
    gap: i32,
    corner: i32,
}

impl Placement {
    fn capture(settings: &CompactSettings, current: HMONITOR) -> Result<Self> {
        let foreground = unsafe { GetForegroundWindow() };
        let monitor = if settings.monitor_choice() == CompactMonitor::Current && !current.is_null()
        {
            current
        } else {
            unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST as u32) }
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            monitor
        } else {
            let primary = unsafe { MonitorFromWindow(null_mut(), MONITOR_DEFAULTTOPRIMARY as u32) };
            unsafe { GetMonitorInfoW(primary, &mut info) }.ok()?;
            primary
        };

        let mut dpi_x = 96;
        let mut dpi_y = 96;
        let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        let pixels = |value: f64| (value * f64::from(dpi_x) / 96.0).round() as i32;
        let edge = settings.position_choice();
        Ok(Self {
            monitor,
            screen: info.rcMonitor,
            work: info.rcWork,
            edge,
            shown: (0, 0),
            hidden: (0, 0),
            width: pixels(WIDTH),
            height: pixels(HEIGHT),
            gap: pixels(GAP),
            corner: pixels(2.0 * Overlay),
        }
        .at_edge(edge))
    }

    fn at_edge(mut self, edge: CompactPosition) -> Self {
        let Self {
            work,
            width,
            height,
            gap,
            ..
        } = self;
        let center_x = work.left + (work.right - work.left - width) / 2;
        let center_y = work.top + (work.bottom - work.top - height) / 2;
        (self.shown, self.hidden) = match edge {
            CompactPosition::Top => ((center_x, work.top + gap), (center_x, work.top - height)),
            CompactPosition::Right => {
                ((work.right - width - gap, center_y), (work.right, center_y))
            }
            CompactPosition::Bottom => (
                (center_x, work.bottom - height - gap),
                (center_x, work.bottom),
            ),
            CompactPosition::Left => ((work.left + gap, center_y), (work.left - width, center_y)),
        };

        self.edge = edge;
        self
    }

    fn position(self, progress: f64) -> (i32, i32) {
        let lerp =
            |from: i32, to: i32| (f64::from(from) + f64::from(to - from) * progress).round() as i32;
        (
            lerp(self.hidden.0, self.shown.0),
            lerp(self.hidden.1, self.shown.1),
        )
    }

    fn place(self, hwnd: HWND, progress: f64, first: bool) -> Result<()> {
        let (x, y) = self.position(progress);
        let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        let flags = if first {
            flags | SWP_FRAMECHANGED
        } else {
            flags | SWP_NOSIZE
        };
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                self.screen.right - self.screen.left,
                self.screen.bottom - self.screen.top,
                flags as u32,
            )
        }
        .ok()?;

        let rounded = Region::new(unsafe {
            CreateRoundRectRgn(
                0,
                0,
                self.width + 1,
                self.height + 1,
                self.corner,
                self.corner,
            )
        })?;
        let clip = Region::new(unsafe {
            CreateRectRgn(
                self.work.left - x,
                self.work.top - y,
                self.work.right - x,
                self.work.bottom - y,
            )
        })?;
        if unsafe { CombineRgn(rounded.0, rounded.0, clip.0, RGN_AND) } == 0 {
            return Err(Error::from_thread());
        }
        rounded.apply(hwnd)
    }
}

struct Region(HRGN);

impl Region {
    fn new(region: HRGN) -> Result<Self> {
        if region.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(region))
        }
    }

    fn apply(mut self, hwnd: HWND) -> Result<()> {
        if unsafe { SetWindowRgn(hwnd, self.0, BOOL(1)) } == 0 {
            return Err(Error::from_thread());
        }
        self.0 = null_mut();
        Ok(())
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { DeleteObject(self.0.cast()) };
        }
    }
}

pub fn prepare(settings: &CompactSettings) -> Result<()> {
    let placement = Placement::capture(settings, null_mut())?;
    PENDING.set(Some(PendingPanel {
        placement,
        show: true,
    }));
    Ok(())
}

pub struct FirstShowHook(HHOOK, HHOOK);

pub fn install_first_show() -> Result<FirstShowHook> {
    let hook = unsafe {
        SetWindowsHookExW(
            WH_CALLWNDPROC,
            Some(first_show),
            null_mut(),
            GetCurrentThreadId(),
        )
    };
    if hook.is_null() {
        return Err(Error::from_thread());
    }
    let activation = unsafe {
        SetWindowsHookExW(
            WH_CBT,
            Some(suppress_first_activation),
            null_mut(),
            GetCurrentThreadId(),
        )
    };
    if activation.is_null() {
        let error = Error::from_thread();
        let _ = unsafe { UnhookWindowsHookEx(hook) };
        return Err(error);
    }
    Ok(FirstShowHook(hook, activation))
}

impl Drop for FirstShowHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.1);
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}

unsafe extern "system" fn first_show(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && PENDING.get().is_some() && INITIAL_HWND.get().is_null() {
        let message = unsafe { &*(lparam as *const CWPSTRUCT) };
        if message.message == WM_WINDOWPOSCHANGING as u32 {
            let position = unsafe { &*(message.lParam as *const WINDOWPOS) };
            if position.flags & SWP_SHOWWINDOW as u32 != 0 && is_panel(message.hwnd) {
                let hwnd = message.hwnd;
                INITIAL_HWND.set(hwnd);
                let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
                let extended = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
                let removed =
                    WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE;
                unsafe {
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        (style & !(WS_OVERLAPPEDWINDOW as isize)) | WS_POPUP as isize,
                    );
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_EXSTYLE,
                        (extended & !(removed as isize)) | WS_EX_TOOLWINDOW as isize,
                    );
                }
                if let Err(error) = Region::new(unsafe { CreateRectRgn(0, 0, 0, 0) })
                    .and_then(|region| region.apply(hwnd))
                {
                    tracing::warn!(%error, "could not clip the compact view before its first show");
                }
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn suppress_first_activation(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code == HCBT_ACTIVATE && PENDING.get().is_some() && is_panel(wparam as HWND) {
        return 1;
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn is_panel(hwnd: HWND) -> bool {
    let mut title = [0u16; 32];
    let len = unsafe { GetWindowTextW(hwnd, PWSTR(title.as_mut_ptr()), title.len() as i32) };
    title[..len.max(0) as usize]
        .iter()
        .copied()
        .eq(TITLE.encode_utf16())
}

struct Panel {
    hwnd: HWND,
    placement: Cell<Placement>,
    transient: Cell<bool>,
    desired: Cell<bool>,
    progress: Cell<f64>,
    motion: Cell<Option<Motion>>,
    frame: RefCell<Option<Box<dyn Any>>>,
}

#[derive(Clone, Copy)]
struct Motion {
    started: Instant,
    from: f64,
}

pub struct Attached(Rc<Panel>);

pub fn attach(hwnd: HWND) -> anyhow::Result<Attached> {
    let Some(PendingPanel { placement, show }) = PENDING.take() else {
        anyhow::bail!("The compact window has no pending placement");
    };
    INITIAL_HWND.set(null_mut());
    let panel = Rc::new(Panel {
        hwnd,
        placement: Cell::new(placement),
        transient: Cell::new(true),
        desired: Cell::new(false),
        progress: Cell::new(0.0),
        motion: Cell::new(None),
        frame: RefCell::new(None),
    });

    unsafe { SetWindowSubclass(hwnd, Some(messages), SUBCLASS, 0) }.ok()?;
    let attached = Attached(panel);
    PANEL.with_borrow_mut(|slot| *slot = Rc::downgrade(&attached.0));
    placement.place(hwnd, 0.0, true)?;
    if show {
        attached.0.show()?;
    } else {
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
    Ok(attached)
}

impl Drop for Attached {
    fn drop(&mut self) {
        PANEL.with_borrow_mut(|slot| *slot = Weak::new());
        unsafe {
            let _ = KillTimer(self.0.hwnd, MOTION_TIMER);
            let _ = RemoveWindowSubclass(self.0.hwnd, Some(messages), SUBCLASS);
        }
    }
}

fn panel() -> Option<Rc<Panel>> {
    PANEL.with_borrow(Weak::upgrade)
}

pub fn toggle(settings: &CompactSettings, open: &Callback<()>) -> Result<()> {
    let Some(panel) = panel() else {
        if let Some(mut pending) = PENDING.get() {
            pending.show = !pending.show;
            PENDING.set(Some(pending));
        } else {
            prepare(settings)?;
            open.call(());
        }
        return Ok(());
    };
    if panel.desired.get() {
        return panel.hide();
    }

    if panel.progress.get() == 0.0 {
        let placement = Placement::capture(settings, panel.placement.get().monitor)?;
        panel.placement.set(placement);
        placement.place(panel.hwnd, 0.0, true)?;
    }
    panel.show()
}

pub fn apply_settings(edge: CompactPosition, behavior: CompactBehavior) -> Result<()> {
    let Some(panel) = panel() else {
        return Ok(());
    };
    panel.transient.set(behavior == CompactBehavior::Transient);

    let placement = panel.placement.get();
    let progress = panel.progress.get();
    if placement.edge != edge {
        let placement = placement.at_edge(edge);
        if progress > 0.0 {
            placement.place(panel.hwnd, progress, false)?;
        }
        panel.placement.set(placement);
    }
    Ok(())
}

pub fn hide() -> Result<()> {
    match panel() {
        Some(panel) => panel.hide(),
        None => Ok(()),
    }
}

impl Panel {
    fn show(self: &Rc<Self>) -> Result<()> {
        if self.desired.replace(true) {
            return Ok(());
        }
        if self.progress.get() > 0.0 {
            let _ = unsafe { SetForegroundWindow(self.hwnd) };
            return self.start_motion();
        }

        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        let weak = Rc::downgrade(self);
        let frame = crate::frame_ready::after_restored(Box::new(move || {
            if let Some(panel) = weak.upgrade()
                && panel.desired.get()
            {
                crate::window_timing::mark("compact_xaml_rendered");
                let _ = unsafe { SetForegroundWindow(panel.hwnd) };
                if let Err(error) = panel.start_motion() {
                    panel.reset_hidden();
                    tracing::warn!(%error, "could not animate the compact view");
                }
            }
        }));
        self.frame.replace(Some(frame));
        Ok(())
    }

    fn hide(&self) -> Result<()> {
        if !self.desired.replace(false) {
            return Ok(());
        }
        self.frame.borrow_mut().take();
        if self.progress.get() == 0.0 {
            self.stop_motion();
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            Ok(())
        } else {
            self.start_motion()
        }
    }

    fn start_motion(&self) -> Result<()> {
        self.motion.set(Some(Motion {
            started: Instant::now(),
            from: self.progress.get(),
        }));
        if unsafe { SetTimer(self.hwnd, MOTION_TIMER, 15, None) } == 0 {
            return Err(Error::from_thread());
        }
        Ok(())
    }

    fn stop_motion(&self) {
        self.motion.set(None);
        let _ = unsafe { KillTimer(self.hwnd, MOTION_TIMER) };
    }

    fn reset_hidden(&self) {
        self.stop_motion();
        self.desired.set(false);
        self.progress.set(0.0);
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }

    fn tick(&self) -> Result<()> {
        let Some(motion) = self.motion.get() else {
            return Ok(());
        };
        let showing = self.desired.get();
        let duration = Duration::from_millis(if showing {
            333
        } else {
            167
        });
        let elapsed = (motion.started.elapsed().as_secs_f64() / duration.as_secs_f64()).min(1.0);
        let eased = if showing {
            1.0 - (1.0 - elapsed).powi(3)
        } else {
            elapsed.powi(3)
        };
        let target = if showing {
            1.0
        } else {
            0.0
        };
        let progress = motion.from + (target - motion.from) * eased;

        self.placement.get().place(self.hwnd, progress, false)?;
        self.progress.set(progress);
        if elapsed == 1.0 {
            self.stop_motion();
            if showing {
                crate::window_timing::mark("compact_animation_finished");
            } else {
                let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            }
        }
        Ok(())
    }
}

unsafe extern "system" fn messages(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if let Some(panel) = panel()
        && panel.hwnd == hwnd
    {
        if message == WM_TIMER as u32 && wparam == MOTION_TIMER {
            if let Err(error) = panel.tick() {
                panel.reset_hidden();
                tracing::warn!(%error, "could not move the compact view");
            }
            return 0;
        }
        if message == WM_ACTIVATE as u32
            && wparam & 0xffff == WA_INACTIVE as usize
            && panel.transient.get()
            && panel.progress.get() > 0.0
            && let Err(error) = panel.hide()
        {
            tracing::warn!(%error, "could not dismiss the compact view");
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}
