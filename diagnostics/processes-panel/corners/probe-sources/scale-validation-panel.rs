//! Experimental native panel host. The existing XAML graph remains the content.
use super::*;
use std::rc::Weak;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::{Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, CombineRgn, OffsetRgn, RGN_COPY, RGN_OR, RGN_AND, DeleteObject, SetWindowRgn, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST}, UI::HiDpi::GetDpiForWindow};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_numerics::{Vector2, Vector3};
use windows_sys::Win32::{Foundation::{HWND, LPARAM, LRESULT, WPARAM}, UI::{Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*}};

#[allow(dead_code, non_snake_case, non_camel_case_types, unused_unsafe, non_upper_case_globals)]
#[path = "panel_bindings.rs"]
mod api;

mod shadow;
#[allow(dead_code, non_snake_case, non_camel_case_types, unused_unsafe, non_upper_case_globals)]
#[path = "panel/transparency_bindings.rs"]
mod transparency;
#[allow(dead_code, non_snake_case, non_camel_case_types, unused_unsafe, non_upper_case_globals)]
#[path = "panel/aa_bindings.rs"]
mod aa;

#[repr(C)]
struct DispatcherQueueOptions { size: u32, thread_type: i32, apartment_type: i32 }
#[link(name = "CoreMessaging")]
unsafe extern "system" {
    fn CreateDispatcherQueueController(options: DispatcherQueueOptions, controller: *mut *mut core::ffi::c_void) -> i32;
}

#[allow(dead_code, non_snake_case, non_camel_case_types, unused_unsafe, non_upper_case_globals)]
#[path = "D:/projects/uniproc/target/corner-probe/scale_bindings.rs"]
mod scale_probe;

const HIDE: u32 = WM_APP + 0x618;
const HOTKEY: i32 = 0x361;
const REGION_TIMER: usize = 0x362;
const FINISHED: u32 = WM_APP + 0x619;

pub(super) struct Panel {
    window: api::AppWindow,
    width: f32,
    height: f32,
    scale: f32,
    radius: f32,
    _noise: Option<NoiseSurface>,
    shadow: Option<shadow::Shadow>,
    started: Cell<Option<std::time::Instant>>,
    duration: Cell<f32>,
    from_x: Cell<f32>,
    current_x: Cell<f32>,
    generation: Cell<usize>,
    screen_origin: (i32, i32),
    native_delta: Cell<(i32, i32)>,
    hotkey: Cell<Option<(u32,u32)>>,
    vertical: bool,
    origin_x: f32,
    shown_offset: f32,
    hidden_offset: f32,
    work_clip: (f32,f32,f32,f32),
    escape: RefCell<Option<windows_core::EventRevoker>>,
    hwnd: HWND,
    visual: api::Visual,
    _queue: Option<windows_core::IUnknown>,
    _scale_source: Option<scale_probe::Microsoft::UI::Xaml::Hosting::DesktopWindowXamlSource>,
    transition: Cell<super::panel_state::Transition>,
    weak: RefCell<Option<Box<Weak<Panel>>>>,
}

impl Panel {
    pub fn install(state: &NativeWindowState, size: (f64, f64), hotkey: Option<(u32, u32)>, backdrop: WindowBackdrop, host: Option<&PanelHost>) -> windows_core::Result<Rc<Self>> {
        let window = state.window.cast::<native::IWindow2>()?.AppWindow()?;
        window.Presenter()?.cast::<api::OverlappedPresenter>()?.SetBorderAndTitleBar(false, false)?;
        window.cast::<api::AppWindow>()?.SetIsShownInSwitchers(false)?;
        state.surface.cast::<native::FrameworkElement>()?.SetStyle(None::<&native::Style>)?;
        let surface = state.surface.cast::<native::FrameworkElement>()?;
        surface.SetWidth(size.0)?;
        surface.SetHeight(size.1)?;
        surface.SetHorizontalAlignment(native::HorizontalAlignment::Left)?;
        surface.SetVerticalAlignment(native::VerticalAlignment::Top)?;
        // Detach before reparenting. The fullscreen viewport is separate from content.
        state.window.SetContent(None::<&native::UIElement>)?;
        let viewport = native::Grid::new()?;
        viewport.cast::<native::Panel>()?.Children()?.Append(&state.surface)?;
        state.window.SetContent(&viewport)?;
        let radius = host.map_or(0., |host| host.corner_radius);
        let opacity = host.map_or(0., |host| host.noise_opacity);
        // Clip the content group, leaving the stroke outside that clip so
        // its own antialiased coverage is not multiplied by the same mask.
        let mut rounded_content = state.surface.cast::<native::UIElement>()?;
        let mut noise = None;
        if backdrop == WindowBackdrop::Acrylic {
            let markup = format!("<SystemBackdropElement xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' CornerRadius='{radius}'><SystemBackdropElement.SystemBackdrop><DesktopAcrylicBackdrop/></SystemBackdropElement.SystemBackdrop></SystemBackdropElement>");
            let material = native::XamlReader::Load(&markup)?.cast::<native::UIElement>()?;
            let content = state.root_element.cast::<native::UIElement>()?;
            state.surface.SetChild(None::<&native::UIElement>)?;
            let body = native::Grid::new()?.cast::<native::Panel>()?;
            let children = body.Children()?;
            children.Append(&material)?;
            let shade = host.map_or(0., |host| host.shade_opacity);
            if shade > 0. {
                let alpha = (shade*255.).round() as u8;
                let tint = native::XamlReader::Load(&format!("<Border xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' Background='#{alpha:02X}000000' IsHitTestVisible='False'/>"))?.cast::<native::UIElement>()?;
                children.Append(&tint)?;
            }
            eprintln!("panel neutral shade={shade} under noise");
            if opacity > 0. {
                let hwnd = unsafe { state.window.cast::<native::IWindowNative>()?.WindowHandle()? }.cast();
                let scale = std::env::var("CORNER_XAML_SCALE").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.);
                let surface = NoiseSurface::new(size, scale, opacity)?;
                children.Append(&surface.element)?;
                noise = Some(surface);
            }
            children.Append(&content)?;
            rounded_content = body.cast::<native::UIElement>()?;
            let surface = native::Grid::new()?;
            let layers = surface.cast::<native::Panel>()?.Children()?;
            layers.Append(&rounded_content)?;
            if host.is_some_and(|host| host.border) {
                let resources = native::Application::Current()?.Resources()?.cast::<windows_collections::IMap<windows_core::IInspectable,windows_core::IInspectable>>()?;
                let key: windows_core::IInspectable = windows_reference::IReference::from("SurfaceStrokeColorDefaultBrush").into();
                let themed = resources.HasKey(&key)?;
                let brush = if themed { "{ThemeResource SurfaceStrokeColorDefaultBrush}" } else { "#66757575" };
                let frame = native::XamlReader::Load(&format!("<Border xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' CornerRadius='{radius}' BorderThickness='1' BorderBrush='{brush}' IsHitTestVisible='False'/>"))?.cast::<native::UIElement>()?;
                layers.Append(&frame)?;
                eprintln!("panel native frame: overlay=true hit-test=false thickness=1DIP theme-resource={themed}");
            }
            state.surface.SetChild(&surface)?;
            eprintln!("material acrylic=unchanged corner-radius={radius} noise-opacity={opacity} content={}x{}", size.0, size.1);
        }
        let element = state.surface.cast::<api::UIElement>()?;
        let visual = api::ElementCompositionPreview::GetElementVisual(&element)?;
        let queue = if transparency::Windows::System::DispatcherQueue::GetForCurrentThread().is_err() {
            let mut controller = core::ptr::null_mut();
            unsafe {
                windows_core::HRESULT(CreateDispatcherQueueController(DispatcherQueueOptions { size: size_of::<DispatcherQueueOptions>() as u32, thread_type: 2, apartment_type: 0 }, &mut controller)).ok()?;
                Some(windows_core::IUnknown::from_raw(controller))
            }
        } else { None };
        let compositor = windows_core::imp::FactoryCache::<transparency::Windows::UI::Composition::Compositor, windows_core::imp::IGenericFactory>::new().call(|factory| factory.ActivateInstance::<transparency::Windows::UI::Composition::Compositor>())?;
        let transparent = compositor.CreateColorBrush()?;
        transparent.SetColor(transparency::Windows::UI::Color::default())?;
        state.window.cast::<transparency::Microsoft::UI::Composition::ICompositionSupportsSystemBackdrop>()?.SetSystemBackdrop(&transparent)?;
        if radius > 0. {
            let element = rounded_content.cast::<aa::UIElement>()?;
            let rendered = aa::ElementCompositionPreview::GetElementVisual(&element)?;
            let compositor = rendered.cast::<aa::CompositionObject>()?.Compositor()?;
            let clip = compositor.cast::<aa::ICompositor7>()?.CreateRectangleClip()?;
            clip.SetLeft(0.)?; clip.SetTop(0.)?;
            clip.SetRight(size.0 as f32)?; clip.SetBottom(size.1 as f32)?;
            let rounded = Vector2 { x:radius as f32,y:radius as f32 };
            clip.SetTopLeftRadius(rounded)?; clip.SetTopRightRadius(rounded)?;
            clip.SetBottomLeftRadius(rounded)?; clip.SetBottomRightRadius(rounded)?;
            rendered.SetClip(&clip)?;
            eprintln!("panel rounded visual clip: composition RectangleClip radius={radius}; native AA fringe=1physicalpx");
        }
        let hwnd = unsafe { state.window.cast::<native::IWindowNative>()?.WindowHandle()? }.cast();
        let requested_scale = std::env::var("CORNER_XAML_SCALE").ok().and_then(|s| s.parse::<f32>().ok());
        let mut scale_source = None;
        if let Some(requested) = requested_scale {
            type Source = scale_probe::Microsoft::UI::Xaml::Hosting::DesktopWindowXamlSource;
            eprintln!("root source QI={:?}", state.window.cast::<Source>().map(|_| ()));
            let source = Source::new()?;
            let id = state.window.cast::<native::IWindow2>()?.AppWindow()?.cast::<scale_probe::Microsoft::UI::Windowing::AppWindow>()?.Id()?;
            source.Initialize(id)?;
            source.cast::<transparency::Microsoft::UI::Composition::ICompositionSupportsSystemBackdrop>()?.SetSystemBackdrop(&transparent)?;
            state.window.SetContent(None::<&native::UIElement>)?;
            source.SetContent(&viewport.cast::<scale_probe::Microsoft::UI::Xaml::UIElement>()?)?;
            let bridge = source.SiteBridge()?;
            bridge.cast::<scale_probe::Microsoft::UI::Content::IContentSiteBridge>()?.SetOverrideScale(requested)?;
            eprintln!("child source override={} readback={:?}", requested, bridge.cast::<scale_probe::Microsoft::UI::Content::IContentSiteBridge>()?.OverrideScale());
            scale_source = Some(source);
        }
        let scale = requested_scale.unwrap_or(unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) } == 0 { return Err(windows_core::Error::from_thread()); }
        let screen = info.rcMonitor;
        let viewport_width = (screen.right - screen.left) as f32 / scale;
        let viewport_height = (screen.bottom - screen.top) as f32 / scale;
        let vertical = host.is_some();
        let origin_x = if vertical { ((info.rcWork.left + info.rcWork.right) as f32 / 2. - screen.left as f32) / scale - size.0 as f32 / 2. } else { 0. };
        let shown_offset = if let Some(host) = host { (info.rcWork.bottom - screen.top) as f32 / scale - host.bottom_gap as f32 - size.1 as f32 } else { 0. };
        let hidden_offset = if vertical { viewport_height + 1. } else { -(size.0 as f32) };
        let work_clip = if vertical { ((info.rcWork.left-screen.left) as f32/scale, (info.rcWork.top-screen.top) as f32/scale, (info.rcWork.right-screen.left) as f32/scale, (info.rcWork.bottom-screen.top) as f32/scale) } else { (0.,0.,viewport_width,viewport_height) };
        let shadow = if host.is_some_and(|host| host.shadow) {
            Some(shadow::Shadow::new(hwnd, size, radius, scale, screen, info.rcWork)?)
        } else { None };
        let panel = Rc::new(Self { shadow, work_clip, vertical, origin_x, shown_offset, hidden_offset, window: window.cast()?, width: size.0 as f32, height: size.1 as f32, scale, radius: radius as f32, _noise: noise, started: Cell::new(None), duration: Cell::new(1.), from_x: Cell::new(hidden_offset), current_x: Cell::new(hidden_offset), generation: Cell::new(0), screen_origin: (screen.left, screen.top), native_delta: Cell::new((0,0)), hotkey: Cell::new(None), escape: RefCell::new(None), hwnd, visual, _queue: queue, _scale_source: scale_source, transition: Cell::new(super::panel_state::Transition::default()), weak: RefCell::new(None) });
        let weak = Box::new(Rc::downgrade(&panel));
        let address = &*weak as *const Weak<Panel> as usize;
        if unsafe { SetWindowSubclass(hwnd, Some(subclass), address, address) } == 0 { return Err(windows_core::Error::from_thread()); }
        *panel.weak.borrow_mut() = Some(weak);
        if let Some(key) = hotkey { panel.register_hotkey(key)?; }
        let raw = hwnd as usize;
        *panel.escape.borrow_mut() = Some(state.surface.cast::<native::UIElement>()?.PreviewKeyDown(move |_, args| {
            if let Some(args) = args.as_ref() {
                if args.Key().ok() == Some(native::VirtualKey::Escape) {
                    let _ = args.SetHandled(true);
                    unsafe { PostMessageW(raw as HWND, HIDE, 0, 0); }
                }
            }
        })?);
        // Tool-window policy belongs to this native host, not consumer code.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (style | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize));
            let rect = screen;
            if SetWindowPos(hwnd, HWND_TOPMOST, rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, SWP_NOACTIVATE | SWP_FRAMECHANGED) == 0 { return Err(windows_core::Error::from_thread()); }
            eprintln!("panel monitor host={}x{} content={}x{} dpi={}", rect.right - rect.left, rect.bottom - rect.top, size.0, size.1, GetDpiForWindow(hwnd));
        }
        if let Some(source) = &panel._scale_source {
            let bridge = source.SiteBridge()?.cast::<scale_probe::Microsoft::UI::Content::DesktopSiteBridge>()?;
            bridge.MoveAndResize(scale_probe::Windows::Graphics::RectInt32 { x: 0, y: 0, width: screen.right-screen.left, height: screen.bottom-screen.top })?;
            bridge.Show()?;
            let root = state.surface.cast::<scale_probe::Microsoft::UI::Xaml::UIElement>()?.XamlRoot()?;
            eprintln!("REAL child XAML RasterizationScale={:?}; native HWND dpi={}", root.RasterizationScale(), unsafe { GetDpiForWindow(hwnd) });
        }
        panel.prepare_frame()?;
        panel.visual.SetOffset(panel.position(panel.shown_offset))?;
        panel.region(panel.hidden_offset)?;
        eprintln!("panel placement target=({},{}) hidden={} axis={} work-bottom={} gap={}", panel.origin_x, panel.shown_offset, panel.hidden_offset, if vertical { "y" } else { "x" }, info.rcWork.bottom, host.map_or(0., |host| host.bottom_gap));
        Ok(panel)
    }

    pub fn register_hotkey(&self, key: (u32,u32)) -> windows_core::Result<()> {
        if self.hotkey.get() == Some(key) { return Ok(()); }
        if self.hotkey.get().is_some() { return Err(windows_core::Error::from_hresult(windows_core::HRESULT(0x80070057u32 as i32))); }
        if unsafe { RegisterHotKey(self.hwnd, HOTKEY, key.0 | 0x4000, key.1) } == 0 { return Err(windows_core::Error::from_thread()); }
        self.hotkey.set(Some(key)); Ok(())
    }

    fn prepare_frame(&self) -> windows_core::Result<()> {
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            SetWindowLongPtrW(self.hwnd, GWL_STYLE, (style & !(WS_OVERLAPPEDWINDOW as isize)) | WS_POPUP as isize);
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !((WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE) as isize));
            let region = CreateRectRgn(-1, -1, 0, 0);
            if region.is_null() { return Err(windows_core::Error::from_thread()); }
            let blur = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: 1, hRgnBlur: region, fTransitionOnMaximized: 0 };
            let result = DwmEnableBlurBehindWindow(self.hwnd, &blur);
            DeleteObject(region);
            windows_core::HRESULT(result).ok()?;
            let policy = DWMNCRP_DISABLED;
            let disabled: i32 = 1;
            let corners = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_NCRENDERING_POLICY as u32, &policy as *const _ as _, size_of_val(&policy) as u32);
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, &disabled as *const _ as _, size_of_val(&disabled) as u32);
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &corners as *const _ as _, size_of_val(&corners) as u32);
            if SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED) == 0 { return Err(windows_core::Error::from_thread()); }
        }
        Ok(())
    }
    fn position(&self, offset: f32) -> Vector3 {
        if self.vertical { Vector3 { x: self.origin_x, y: offset, z: 0. } } else { Vector3 { x: offset, y: 0., z: 0. } }
    }
    pub fn show(&self) -> windows_core::Result<()> {
        self.prepare_frame()?;
        self.region(self.current_x.get())?;
        self.window.ShowWithActivation(false)?;
        if let Some(shadow) = &self.shadow { shadow.show(); }
        self.animate(true)
    }

    pub fn animate(&self, show: bool) -> windows_core::Result<()> {
        self.sync_region()?;
        let mut transition = self.transition.get();
        let Some(generation) = transition.request(show) else { return Ok(()); };
        self.transition.set(transition);
        eprintln!("panel animation show={show} generation={generation}");
        self.from_x.set(self.current_x.get());
        self.generation.set(generation);
        let duration = if show { 333 } else { 167 };
        self.duration.set(duration as f32 / 1000.);
        self.started.set(Some(std::time::Instant::now()));
        if unsafe { SetTimer(self.hwnd, REGION_TIMER, 8, None) } == 0 { return Err(windows_core::Error::from_thread()); }
        Ok(())
    }

    fn region(&self, x: f32) -> windows_core::Result<()> {
        let position = self.position(x);
        let target = self.position(self.shown_offset);
        let dx = ((position.x-target.x)*self.scale).round() as i32;
        let dy = ((position.y-target.y)*self.scale).round() as i32;
        let previous = self.native_delta.get();
        unsafe {
            let region = motion_region(target.x, target.y, self.width, self.height, self.scale, self.radius, self.work_clip, (dx,dy))?;
            let old = motion_region(target.x, target.y, self.width, self.height, self.scale, self.radius, self.work_clip, previous)?;
            let merged=CombineRgn(region,region,old,RGN_AND);
            DeleteObject(old);
            if merged==0 { let error=windows_core::Error::from_thread(); DeleteObject(region); return Err(error); }
            // USER32 takes ownership only on success. The bounding HWND remains fullscreen.
            if SetWindowRgn(self.hwnd, region, 0) == 0 { let error = windows_core::Error::from_thread(); DeleteObject(region); return Err(error); }
            let shadow = self.shadow.as_ref().map(|shadow| shadow.prepare_position(target.x,target.y,(dx,dy),previous)).transpose()?.flatten();
            let mut batch = BeginDeferWindowPos(if shadow.is_some() { 2 } else { 1 });
            if batch.is_null() { return Err(windows_core::Error::from_thread()); }
            batch = DeferWindowPos(batch, self.hwnd, HWND_TOPMOST, self.screen_origin.0+dx, self.screen_origin.1+dy, 0, 0, SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOOWNERZORDER);
            if batch.is_null() { return Err(windows_core::Error::from_thread()); }
            if let Some((hwnd,left,top)) = shadow {
                batch = DeferWindowPos(batch,hwnd,HWND_TOPMOST,left,top,0,0,SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOOWNERZORDER);
                if batch.is_null() { return Err(windows_core::Error::from_thread()); }
            }
            if EndDeferWindowPos(batch) == 0 { return Err(windows_core::Error::from_thread()); }
            self.native_delta.set((dx,dy));
            self.current_x.set(x);
            let region=motion_region(target.x,target.y,self.width,self.height,self.scale,self.radius,self.work_clip,(dx,dy))?;
            if SetWindowRgn(self.hwnd,region,0)==0 { let error=windows_core::Error::from_thread(); DeleteObject(region); return Err(error); }
            if let (Some(surface),Some((_,left,top)))=(&self.shadow,shadow) { surface.finish_position(left,top)?; }
        }
        Ok(())
    }

    fn sync_region(&self) -> windows_core::Result<()> {
        let Some(started) = self.started.get() else { return Ok(()); };
        let progress = (started.elapsed().as_secs_f32() / self.duration.get()).clamp(0., 1.);
        let show = self.transition.get().desired;
        let (a, b) = if show { ((0.1, 0.9), (0.2, 1.)) } else { ((0.7, 0.), (1., 0.5)) };
        let eased = cubic(progress, a, b);

        let to = if show { self.shown_offset } else { self.hidden_offset };
        self.region(self.from_x.get() + (to - self.from_x.get()) * eased)?;
        if progress >= 1. {
            unsafe { KillTimer(self.hwnd, REGION_TIMER); }
            self.started.set(None);
            if unsafe { PostMessageW(self.hwnd, FINISHED, self.generation.get(), 0) } == 0 { return Err(windows_core::Error::from_thread()); }
        }
        Ok(())
    }

    pub fn close(&self) { self.started.set(None); unsafe { KillTimer(self.hwnd, REGION_TIMER); } if let Some(shadow) = &self.shadow { shadow.destroy(); } let mut state = self.transition.get(); state.closed = true; self.transition.set(state); }
}

unsafe extern "system" fn subclass(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, data: usize) -> LRESULT {
    let weak = unsafe { &*(data as *const Weak<Panel>) };
    let Some(panel) = weak.upgrade() else { return unsafe { DefSubclassProc(hwnd, message, w, l) }; };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        match message {
            WM_TIMER if w == REGION_TIMER => { if let Err(error) = panel.sync_region() { eprintln!("panel region: {error}"); } return Some(0); }
            WM_SHOWWINDOW if w == 0 => { if let Some(shadow) = &panel.shadow { shadow.hide(); } }
            WM_SHOWWINDOW if w != 0 => {
                let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
                let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
                eprintln!("panel before-show popup={} frame={} windowedge={}", style & WS_POPUP as isize != 0, style & WS_OVERLAPPEDWINDOW as isize != 0, ex & (WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE) as isize != 0);
            }
            WM_HOTKEY if w == HOTKEY as usize => {
                if panel.transition.get().desired { let _ = panel.animate(false); }
                else { let _ = panel.show(); unsafe { SetForegroundWindow(hwnd); } }
                return Some(0);
            }
            HIDE => { let _ = panel.animate(false); return Some(0); }
            WM_ACTIVATE if w & 0xffff == WA_INACTIVE as usize => { let _ = panel.animate(false); }
            WM_CLOSE if !panel.transition.get().closed => { let _ = panel.animate(false); return Some(0); }
            FINISHED => {
                eprintln!("panel completed generation={w}");
                if panel.transition.get().is_current(w) {
                    unsafe { KillTimer(hwnd, REGION_TIMER); }
                    panel.started.set(None);
                    let x = if panel.transition.get().desired { panel.shown_offset } else { panel.hidden_offset };
                    let _ = panel.region(x);
                }
                if panel.transition.get().should_hide(w) { eprintln!("panel completed hide generation={w}"); if let Some(shadow) = &panel.shadow { shadow.hide(); } unsafe { ShowWindow(hwnd, SW_HIDE); if SetWindowPos(hwnd, HWND_TOPMOST, panel.screen_origin.0, panel.screen_origin.1, 0, 0, SWP_NOSIZE|SWP_NOACTIVATE|SWP_NOOWNERZORDER)!=0 { panel.native_delta.set((0,0)); } } }
                return Some(0);
            }
            _ => {}
        }
        None
    }));
    if let Ok(Some(result)) = result { return result; }
    unsafe { DefSubclassProc(hwnd, message, w, l) }
}

struct NoiseSurface {
    element: native::UIElement,
    _source: Rc<super::super::images::NativeImageSource>,
    _opened: windows_core::EventRevoker,
    _failed: windows_core::EventRevoker,
}
impl NoiseSurface {
    fn new(size: (f64,f64), scale: f64, opacity: f64) -> windows_core::Result<Self> {
        let tile = 256. / scale;
        let (columns, rows) = noise_tiles(size, scale);
        let mut markup = format!("<Canvas xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' IsHitTestVisible='False' Width='{}' Height='{}' Opacity='{opacity}' HorizontalAlignment='Left' VerticalAlignment='Top'>", size.0,size.1);
        for y in 0..rows { for x in 0..columns {
            markup.push_str(&format!("<Image Width='{tile}' Height='{tile}' Stretch='Fill' Canvas.Left='{}' Canvas.Top='{}'/>", x as f64 * tile, y as f64 * tile));
        }}
        markup.push_str("</Canvas>");
        let element = native::XamlReader::Load(&markup)?.cast::<native::UIElement>()?;
        let source = Rc::new(super::super::images::NativeImageSource::new(&ImageSourceValue::Encoded(EncodedImage::from_static(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/NoiseAsset_256X256_PNG.png")))))?);
        let tiles = element.cast::<native::Panel>()?.Children()?;
        for index in 0..tiles.Size()? { tiles.GetAt(index)?.cast::<native::Image>()?.SetSource(&source.value)?; }
        let first = tiles.GetAt(0)?;
        let image = first.cast::<native::Image>()?;
        let opened = image.ImageOpened(local::handler(move |_,_| { eprintln!("panel noise decoded: Microsoft PNG 256x256 physical pixels; tiles={columns}x{rows}; opacity={opacity}; scale={scale}"); }))?;
        let failed = image.ImageFailed(local::handler(move |_,_| { eprintln!("PANEL NOISE DECODE FAILED"); }))?;
        source.attach(&first)?;
        Ok(Self { element, _source: source, _opened: opened, _failed: failed })
    }
}
fn noise_tiles(size: (f64,f64), scale: f64) -> (usize,usize) {
    ((size.0*scale/256.).ceil().max(1.) as usize, (size.1*scale/256.).ceil().max(1.) as usize)
}

fn shifted_clip(clip: (f32,f32,f32,f32), dx: i32, dy: i32, scale: f32) -> (f32,f32,f32,f32) {
    let x = dx as f32 / scale;
    let y = dy as f32 / scale;
    (clip.0-x,clip.1-y,clip.2-x,clip.3-y)
}

fn motion_region(x: f32, y: f32, width: f32, height: f32, scale: f32, radius: f32, clip: (f32,f32,f32,f32), delta: (i32,i32)) -> windows_core::Result<*mut core::ffi::c_void> {
    let region=panel_region(x,y,width,height,scale,radius,shifted_clip(clip,delta.0,delta.1,scale))?;
    unsafe {
        let work=CreateRectRgn((clip.0*scale).round() as i32-delta.0,(clip.1*scale).round() as i32-delta.1,(clip.2*scale).round() as i32-delta.0,(clip.3*scale).round() as i32-delta.1);
        if work.is_null() { let error=windows_core::Error::from_thread(); DeleteObject(region); return Err(error); }
        let result=CombineRgn(region,region,work,RGN_AND);
        DeleteObject(work);
        if result==0 { let error=windows_core::Error::from_thread(); DeleteObject(region); return Err(error); }
    }
    Ok(region)
}

fn panel_region(x: f32, y: f32, width: f32, height: f32, scale: f32, radius: f32, clip: (f32,f32,f32,f32)) -> windows_core::Result<*mut core::ffi::c_void> {
    let (l,t,r,b) = clipped_region(x,y,width,height,scale,clip);
    unsafe {
        let clipped = CreateRectRgn(l,t,r,b);
        if clipped.is_null() { return Err(windows_core::Error::from_thread()); }
        if radius <= 0. { return Ok(clipped); }
        let diameter = (radius.min(width/2.).min(height/2.) * scale * 2.).round() as i32;
        let rounded = CreateRoundRectRgn((x*scale).floor() as i32, (y*scale).floor() as i32, ((x+width)*scale).ceil() as i32 + 1, ((y+height)*scale).ceil() as i32 + 1, diameter, diameter);
        if rounded.is_null() { let error = windows_core::Error::from_thread(); DeleteObject(clipped); return Err(error); }
        // The HRGN is only a conservative input/draw envelope. Keep the
        // compositor's fractional corner coverage instead of cutting it off.
        let expanded = CreateRectRgn(0,0,0,0);
        let sample = CreateRectRgn(0,0,0,0);
        if expanded.is_null() || sample.is_null() {
            let error=windows_core::Error::from_thread();
            if !expanded.is_null() { DeleteObject(expanded); }
            if !sample.is_null() { DeleteObject(sample); }
            DeleteObject(rounded); DeleteObject(clipped); return Err(error);
        }
        let mut failed = false;
        for dy in -1..=1 { for dx in -1..=1 {
            failed |= CombineRgn(sample,rounded,rounded,RGN_COPY) == 0;
            failed |= OffsetRgn(sample,dx,dy) == 0;
            failed |= CombineRgn(expanded,expanded,sample,RGN_OR) == 0;
        }}
        if failed {
            let error=windows_core::Error::from_thread();
            DeleteObject(sample);DeleteObject(expanded);DeleteObject(rounded);DeleteObject(clipped);return Err(error);
        }
        let result = CombineRgn(rounded,expanded,clipped,RGN_AND);
        DeleteObject(sample);DeleteObject(expanded);
        DeleteObject(clipped);
        if result == 0 { let error = windows_core::Error::from_thread(); DeleteObject(rounded); return Err(error); }
        Ok(rounded)
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe { KillTimer(self.hwnd, REGION_TIMER); }
        if self.hotkey.get().is_some() { unsafe { UnregisterHotKey(self.hwnd, HOTKEY); } }
        self.escape.get_mut().take();
        if let Some(weak) = self.weak.get_mut().take() { unsafe { RemoveWindowSubclass(self.hwnd, Some(subclass), &*weak as *const Weak<Panel> as usize); } }
    }
}

fn cubic(progress: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    if progress <= 0. { return 0.; }
    if progress >= 1. { return 1.; }
    let sample = |t: f32, p: f32, q: f32| 3. * (1. - t).powi(2) * t * p + 3. * (1. - t) * t * t * q + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..20 { let mid = (lo + hi) / 2.; if sample(mid, a.0, b.0) < progress { lo = mid; } else { hi = mid; } }
    sample((lo + hi) / 2., a.1, b.1)
}

pub(super) fn show_without_activation(state: &NativeWindowState) -> windows_core::Result<()> {
    state.window.cast::<native::IWindow2>()?.AppWindow()?.cast::<api::AppWindow>()?.ShowWithActivation(false)
}

#[cfg(test)]
fn region_bounds(width: f32, height: f32, scale: f32, x: f32) -> (i32, i32) {
    (((width + x).clamp(0., width) * scale).ceil() as i32, (height * scale).ceil() as i32)
}

fn clipped_region(x: f32, y: f32, width: f32, height: f32, scale: f32, clip: (f32,f32,f32,f32)) -> (i32,i32,i32,i32) {
    let (l,t,r,b) = clip;
    ((x.clamp(l,r)*scale).floor() as i32, (y.clamp(t,b)*scale).floor() as i32,
     ((x+width).clamp(l,r)*scale).ceil() as i32, ((y+height).clamp(t,b)*scale).ceil() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_origin_motion_keeps_the_workarea_edge_and_reaches_full_height() {
        use windows_sys::Win32::Graphics::Gdi::{GetRgnBox, PtInRegion};
        for scale in [1.,1.25,1.5,2.] {
            for step in 0..=100 {
                let y=1081.-561.*step as f32/100.;
                let dy=((y-520.)*scale).round() as i32;
                let region=motion_region(660.,520.,600.,500.,scale,8.,(0.,0.,1920.,1032.),(0,dy)).unwrap();
                unsafe {
                    assert_eq!(PtInRegion(region,(960.*scale) as i32,(1032.*scale) as i32-dy),0);
                    let mut bounds=windows_sys::Win32::Foundation::RECT::default();
                    let kind=GetRgnBox(region,&mut bounds);
                    if kind != windows_sys::Win32::Graphics::Gdi::NULLREGION {
                        assert!(bounds.bottom+dy <= (1032.*scale) as i32);
                        assert_eq!(bounds.bottom+dy,((1020.*scale) as i32+dy).min((1032.*scale) as i32));
                    }
                    DeleteObject(region);
                }
            }
            let shown=motion_region(660.,520.,600.,500.,scale,8.,(0.,0.,1920.,1032.),(0,0)).unwrap();
            unsafe {
                let mut bounds=windows_sys::Win32::Foundation::RECT::default();
                GetRgnBox(shown,&mut bounds);
                assert_eq!(bounds.bottom-bounds.top,(500.*scale) as i32);
                DeleteObject(shown);
            }
        }
    }
    #[test]
    fn native_region_keeps_fractional_corner_coverage() {
        use windows_sys::Win32::Graphics::Gdi::PtInRegion;
        for scale in [1.,1.25,1.5,2.] {
            let size=(40.*scale) as i32;
            let radius=(8.*scale) as i32;
            let coverage=shadow::coverage_mask((size,size),windows_sys::Win32::Foundation::RECT{left:0,top:0,right:size,bottom:size},radius).unwrap();
            let region=panel_region(0.,0.,40.,40.,scale,8.,(0.,0.,40.,40.)).unwrap();
            let original=unsafe { CreateRoundRectRgn(0,0,size+1,size+1,radius*2,radius*2) };
            let mut old_cut=0;
            for y in 0..size { for x in 0..size {
                if coverage.get_pixel(x as u32,y as u32).0[0] > 0 {
                    if unsafe { PtInRegion(original,x,y) } == 0 { old_cut+=1; }
                    assert_ne!(unsafe { PtInRegion(region,x,y) },0,"AA coverage clipped at ({x},{y}) scale={scale}");
                }
            }}
            assert!(old_cut > 0,"test must exercise the old binary-mask failure");
            unsafe { DeleteObject(region);DeleteObject(original); }
        }
    }
    #[test]
    fn rounded_region_cuts_corners_and_keeps_workarea_clip() {
        use windows_sys::Win32::Graphics::Gdi::{PtInRegion, GetRgnBox};
        for scale in [1.,1.25,1.5,2.] {
            let region = panel_region(660.,520.,600.,500.,scale,8.,(0.,0.,1920.,1032.)).unwrap();
            unsafe {
                assert_eq!(PtInRegion(region,(660.*scale) as i32,(520.*scale) as i32),0);
                assert_ne!(PtInRegion(region,(960.*scale) as i32,(520.*scale) as i32+1),0);
                assert_ne!(PtInRegion(region,(660.*scale) as i32+1,(770.*scale) as i32),0);
                let mut box_ = windows_sys::Win32::Foundation::RECT::default();
                GetRgnBox(region,&mut box_);
                assert_eq!((box_.right-box_.left,box_.bottom-box_.top),((600.*scale) as i32,(500.*scale) as i32));
                DeleteObject(region);
            }
            for step in 0..=100 {
                let y = 1081. - (1081.-520.)*step as f32/100.;
                let region = panel_region(660.,y,600.,500.,scale,8.,(0.,0.,1920.,1032.)).unwrap();
                unsafe {
                    assert_eq!(PtInRegion(region,(960.*scale) as i32,(1032.*scale) as i32),0);
                    DeleteObject(region);
                }
            }
        }
    }
    #[test]
    fn noise_tiles_preserve_physical_pixel_size() {
        assert_eq!(noise_tiles((600.,500.),1.),(3,2));
        assert_eq!(noise_tiles((600.,500.),1.5),(4,3));
        assert_eq!(noise_tiles((600.,500.),2.),(5,4));
    }
    #[test]
    fn bottom_panel_never_covers_taskbar_during_animation() {
        for scale in [1., 1.25, 1.5, 2.] {
            for step in 0..=100 {
                let y = 1081. - (1081.-620.) * step as f32/100.;
                let (l,t,r,b) = clipped_region(660.,y,600.,400.,scale,(0.,0.,1920.,1032.));
                assert!(l >= 0 && t >= 0 && r <= (1920.*scale) as i32 && b <= (1032.*scale) as i32);
            }
            assert_eq!(clipped_region(660.,1081.,600.,400.,scale,(0.,0.,1920.,1032.)).1, (1032.*scale) as i32);
        }
    }
    #[test]
    fn clipping_respects_left_and_top_taskbars() {
        assert_eq!(clipped_region(10.,20.,600.,400.,1.5,(40.,60.,1920.,1080.)), (60,90,915,630));
    }
    #[test]
    fn curves_keep_screen_edge_endpoints_and_order() {
        for (a,b) in [((0.1,0.9),(0.2,1.)),((0.7,0.),(1.,0.5))] {
            assert!(cubic(0.,a,b).abs() < 0.00001);
            assert!((cubic(1.,a,b)-1.).abs() < 0.00001);
            let mut previous = 0.;
            for step in 1..=100 { let current = cubic(step as f32 / 100.,a,b); assert!(current >= previous && current <= 1.); previous=current; }
        }
        assert!(cubic(0.5,(0.1,0.9),(0.2,1.)) > 0.5);
        assert!(cubic(0.5,(0.7,0.),(1.,0.5)) < 0.5);
    }
    #[test]
    fn physical_clip_and_input_region_follow_content_at_non_default_dpi() {
        assert_eq!(region_bounds(600.,400.,1.5,-600.), (0,600));
        assert_eq!(region_bounds(600.,400.,1.5,-450.), (225,600));
        assert_eq!(region_bounds(600.,400.,1.5,0.), (900,600));
        assert_eq!(region_bounds(600.,400.,1.5,10.), (900,600));
        assert_eq!(region_bounds(600.,400.,1.5,-610.), (0,600));
    }
}
