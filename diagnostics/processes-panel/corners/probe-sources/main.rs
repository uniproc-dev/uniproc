use guinea::winui::{Page, PageCx, Install, Window, WindowContextExt, PanelHost, PanelMaterial, page};
use std::time::Duration;
static CLICK_ACTIVATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SHADOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
use windows_reactor::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::{Foundation::{HWND, POINT, RECT}, Graphics::Gdi::{CreateRectRgn, DeleteObject, GetWindowRgn, GetRgnBox, MonitorFromWindow, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO}, UI::HiDpi::GetDpiForWindow};

#[derive(Default)]
struct Root;
#[page]
impl Page for Root {
    fn install(cx: &Install) -> anyhow::Result<Self> {
        let hidden = cx.with_native_window(|window| unsafe { IsWindowVisible(window.as_raw()) == 0 });
        cx.with_native_window(|window| unsafe {
            windows_sys::Win32::UI::Shell::SetWindowSubclass(window.as_raw(),Some(observe_activation),0x707,0);
        });
        anyhow::ensure!(hidden == Some(true), "panel must remain hidden until the actual page installs");
        eprintln!("page installed before first native show");
        Ok(Self)
    }
    fn view(&self, _: &mut PageCx<'_, '_, Self>) -> View {
        View::component::<Probe>(())
    }
}

struct Probe { _timers: Vec<ComponentTimer>, hwnd: Option<usize> }
enum Message { Hide, Show, Close, Inspected, Check(bool), Checked(usize, bool, bool, bool) }
impl Component for Probe {
    type Input = ();
    type Message = Message;
    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let inspect = std::env::args().any(|arg| arg == "--inspect");
        let stress = std::env::args().any(|arg| arg == "--stress");
        let delay = if inspect { 30000 } else { 0 };
        let plan = if stress { vec![
            (1000, Message::Check(true)),
            (2000, Message::Hide), (2050, Message::Show),
            (2700, Message::Check(true)),
            (3000, Message::Hide), (3500, Message::Check(false)),
            (4000, Message::Show), (5000, Message::Check(true)),
            (6000, Message::Close),
        ] } else { vec![
            (1000, Message::Check(true)),
            (2000 + delay, Message::Hide), (3000 + delay, Message::Check(false)),
            (4000 + delay, Message::Show), (5000 + delay, Message::Check(true)),
            (6000 + delay, Message::Close),
        ] };
        Self { hwnd: None, _timers: plan.into_iter().map(|(ms, message)| cx.set_timeout(Duration::from_millis(ms), message)).collect() }
    }
    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        match message {
            Message::Hide => { assert!(cx.run_window(|window| {
                unsafe { PostMessageW(window.as_raw(), WM_CLOSE, 0, 0); }
                eprintln!("hide requested"); Message::Inspected
            })); }
            Message::Show => { CLICK_ACTIVATED.store(false,std::sync::atomic::Ordering::Relaxed); eprintln!("reopen requested"); assert!(cx.activate_window()); }
            Message::Close => { eprintln!("terminal close requested"); assert!(cx.close_window()); }
            Message::Check(expected) => { assert!(cx.run_window(move |window| {
                let hwnd = window.as_raw();
                if std::panic::catch_unwind(|| inspect_native_geometry(hwnd, expected)).is_err() { FAILED.store(true, std::sync::atomic::Ordering::Relaxed); }
                Message::Checked(hwnd as usize, unsafe { IsWindowVisible(hwnd) != 0 }, expected, unsafe { GetForegroundWindow() == hwnd })
            })); }
            Message::Checked(hwnd, visible, expected, foreground) => {
                eprintln!("native check visible={visible} expected={expected} foreground={foreground} hwnd={hwnd}");
                assert_eq!(visible, expected);
                if foreground && !CLICK_ACTIVATED.load(std::sync::atomic::Ordering::Relaxed) {
                    FAILED.store(true,std::sync::atomic::Ordering::Relaxed);
                    eprintln!("unexpected automatic foreground activation");
                }
                assert_eq!(*self.hwnd.get_or_insert(hwnd), hwnd, "reopen must retain the native host");
            }
            Message::Inspected => {}
        }
    }
    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        let mut visuals = WindowVisuals::new().theme(if std::env::var_os("CORNER_LIGHT").is_some() { WindowTheme::Light } else { WindowTheme::Dark });
        if std::env::args().any(|arg| arg == "--hotkey") { visuals = visuals.panel_hotkey(3, 0x50); }
        cx.window_visuals(visuals
            .constraints(WindowConstraints { min_width: Some(400.), min_height: Some(320.), ..Default::default() }));
        Border::new().background(Color::transparent()).content(
            StackPanel::new().children((
                TextBlock::new().text("Native panel · existing Guinea View"),
                TextBlock::new().text(""),
            ))
        ).into()
    }
}
fn main() -> anyhow::Result<()> {
    if std::env::args().any(|arg| arg == "--check-hotkey") {
        use windows_sys::Win32::{Foundation::GetLastError, UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey}};
        for (label, modifiers, key) in [("Ctrl+Alt+P", 3, 0x50), ("Ctrl+Alt+Shift+P", 7, 0x50)] {
            let registered = unsafe { RegisterHotKey(std::ptr::null_mut(), 0x361, modifiers | 0x4000, key) } != 0;
            if registered {
                let released = unsafe { UnregisterHotKey(std::ptr::null_mut(), 0x361) } != 0;
                println!("hotkey {label}: available=true released={released}");
                anyhow::ensure!(released, "failed to release test registration");
            } else {
                println!("hotkey {label}: available=false win32_error={}", unsafe { GetLastError() });
            }
        }
        return Ok(());
    }
    guinea::winui::run(|_| Ok(Window::of::<Root>().named("process-panel").host(PanelHost::new(if std::env::var_os("CORNER_SMALL").is_some() {240.} else {600.},if std::env::var_os("CORNER_SMALL").is_some() {200.} else {500.}).bottom_centered(12.).material(PanelMaterial::Acrylic).corner_radius(probe_radius()).noise_opacity(0.02).shade_opacity(0.08).shadow(!std::env::args().any(|a| a == "--no-shadow")).border(true)).title("Guinea early panel probe")))?;
    anyhow::ensure!(!FAILED.load(std::sync::atomic::Ordering::Relaxed), "native geometry assertions failed");
    let shadow = SHADOW.load(std::sync::atomic::Ordering::Relaxed) as HWND;
    anyhow::ensure!(if std::env::args().any(|a| a == "--no-shadow") { shadow.is_null() } else { !shadow.is_null() && unsafe { IsWindow(shadow) } == 0 },"shadow lifetime");
    eprintln!("shadow lifetime ended with owner");
    eprintln!("native panel probe exited");
    Ok(())
}

fn inspect_native_geometry(hwnd: HWND, visible: bool) {
    unsafe {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        assert_ne!(GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info), 0);
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
        assert_eq!((bounds.left, bounds.top, bounds.right, bounds.bottom), (info.rcMonitor.left, info.rcMonitor.top, info.rcMonitor.right, info.rcMonitor.bottom));
        let region = CreateRectRgn(0, 0, 0, 0);
        assert!(!region.is_null());
        assert_ne!(GetWindowRgn(hwnd, region), 0);
        let mut body = RECT::default();
        assert_ne!(GetRgnBox(region, &mut body), 0);
        DeleteObject(region);
        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut shadow: HWND = std::ptr::null_mut();
        EnumThreadWindows(GetWindowThreadProcessId(hwnd,std::ptr::null_mut()),Some(find_shadow), &mut shadow as *mut HWND as isize);
        if std::env::args().any(|a| a == "--no-shadow") { assert!(shadow.is_null()); } else {
        assert!(!shadow.is_null(), "owned shadow must exist");
        let old = SHADOW.swap(shadow as usize,std::sync::atomic::Ordering::Relaxed);
        assert!(old == 0 || old == shadow as usize,"shadow host must be retained");
        assert_eq!(IsWindowVisible(shadow) != 0,visible);
        assert_ne!(GetForegroundWindow(),shadow);
        let style = GetWindowLongPtrW(shadow,GWL_EXSTYLE);
        assert_eq!(style & (WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE) as isize,(WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE) as isize);
        let mut halo=RECT::default(); GetWindowRect(shadow,&mut halo);
        assert_eq!((halo.right-halo.left,halo.bottom-halo.top),((696.*dpi as f32/96.).ceil() as i32,(596.*dpi as f32/96.).ceil() as i32));
        if visible {
            let point=POINT { x:bounds.left+body.left-3,y:bounds.top+(body.top+body.bottom)/2 };
            let target=GetAncestor(WindowFromPoint(point),GA_ROOT);
            assert_ne!(target,shadow,"halo must pass clicks through");
            assert_ne!(target,hwnd,"panel region must stay tight");
            let region=CreateRectRgn(0,0,0,0);GetWindowRgn(shadow,region);
            let mut clip=RECT::default();GetRgnBox(region,&mut clip);DeleteObject(region);
            assert!(halo.top+clip.top >= info.rcWork.top && halo.top+clip.bottom <= info.rcWork.bottom);
            eprintln!("native shadow: visible=true halo_hit=other no_activate=true clip=workarea cached={}x{}",halo.right-halo.left,halo.bottom-halo.top);
        } else { eprintln!("native shadow: visible=false"); }

        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let edges = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        assert_ne!(style & WS_POPUP as isize, 0);
        assert_eq!(style & WS_OVERLAPPEDWINDOW as isize, 0);
        assert_eq!(edges & (WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE) as isize, 0);
        if visible {
            use windows_sys::Win32::Graphics::Gdi::PtInRegion;
            let clipped = CreateRectRgn(0,0,0,0);
            GetWindowRgn(hwnd,clipped);
            assert_eq!(PtInRegion(clipped,body.left,body.top) != 0,probe_radius() <= 0.,"corner hit mask");
            assert_ne!(PtInRegion(clipped,(body.left+body.right)/2,(body.top+body.bottom)/2),0);
            assert_eq!(GetAncestor(WindowFromPoint(POINT { x: bounds.left+body.left, y: bounds.top+body.top }),GA_ROOT) == hwnd,probe_radius() <= 0.,"corner input policy");
            DeleteObject(clipped);
            eprintln!("native rounded corner excluded: radius=8 DIP");
            assert_ne!(GetWindowLongPtrW(hwnd,GWL_EXSTYLE) & WS_EX_TOPMOST as isize,0,"panel body must stay topmost too");
            let work = info.rcWork;
            assert_eq!(bounds.left + (body.left+body.right)/2, (work.left+work.right)/2);
            assert_eq!(bounds.top + body.bottom, work.bottom - (12. * dpi as f32 / 96.) as i32);
            assert_eq!(body.right - body.left, (600. * dpi as f32 / 96.).ceil() as i32);
            assert_eq!(body.bottom - body.top, (500. * dpi as f32 / 96.).ceil() as i32);
            let inside = WindowFromPoint(POINT { x: bounds.left + (body.left + body.right) / 2, y: bounds.top + (body.top + body.bottom) / 2 });
            eprintln!("native body target={inside:?} root={:?} host={hwnd:?} enabled={} visible={} style={:x} exstyle={:x}", GetAncestor(inside, GA_ROOT), IsWindowEnabled(hwnd), IsWindowVisible(hwnd), GetWindowLongPtrW(hwnd,GWL_STYLE), GetWindowLongPtrW(hwnd,GWL_EXSTYLE));
            assert_eq!(GetAncestor(inside, GA_ROOT), hwnd, "visible body must receive hit testing");
        } else { assert_eq!(body.right - body.left, 0); }
        let outside = WindowFromPoint(POINT { x: bounds.right - 5, y: bounds.bottom - 5 });
        assert_ne!(GetAncestor(outside, GA_ROOT), hwnd, "empty host must pass hit testing to the window underneath");
        eprintln!("native geometry host={}x{} region={}x{} outside_hit=other body_hit={} dpi={dpi}", bounds.right - bounds.left, bounds.bottom - bounds.top, body.right-body.left, body.bottom-body.top, visible);
    }
}


unsafe extern "system" fn find_shadow(hwnd: HWND, data: isize) -> i32 {
    unsafe {
        let mut name=[0u16;64];let count=GetClassNameW(hwnd,name.as_mut_ptr(),64);
        if String::from_utf16_lossy(&name[..count as usize]) == "GuineaPanelShadowPreview" {
            *(data as *mut HWND)=hwnd; return 0;
        }
        1
    }
}

unsafe extern "system" fn observe_activation(hwnd: HWND,msg:u32,w:usize,l:isize,_:usize,_:usize)->isize {
    if msg == WM_ACTIVATE && w & 0xffff == WA_CLICKACTIVE as usize {
        CLICK_ACTIVATED.store(true,std::sync::atomic::Ordering::Relaxed);
        eprintln!("probe manually activated by a mouse click");
    }
    unsafe { windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd,msg,w,l) }
}

fn probe_radius() -> f64 { std::env::args().find_map(|a| a.strip_prefix("--radius=").and_then(|s|s.parse().ok())).unwrap_or(8.) }
