#[allow(
    clippy::all,
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals
)]
mod native {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

#[path = "../../../crates/desktop/src/frame_ready.rs"]
mod frame_ready;

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows_core::{Interface, Result};
use windows_reactor::{
    App, Application, ApplicationContext, ApplicationView, ApplicationViewContext,
};

type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Message {
    hwnd: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    x: i32,
    y: i32,
    private: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn PeekMessageW(message: *mut Message, hwnd: Hwnd, first: u32, last: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn SetWindowPos(
        hwnd: Hwnd,
        after: Hwnd,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

windows_core::imp::define_interface!(
    WindowNative,
    WindowNativeVtbl,
    0xeecdbf0e_bae9_4cb6_a68e_9598e1cb57bb
);

#[repr(C)]
pub struct WindowNativeVtbl {
    base: windows_core::IUnknown_Vtbl,
    handle: unsafe extern "system" fn(*mut c_void, *mut Hwnd) -> windows_core::HRESULT,
}

fn handle(window: &native::Window) -> Result<Hwnd> {
    let interface = window.cast::<WindowNative>()?;
    let mut hwnd = null_mut();
    unsafe { (interface.vtable().handle)(interface.as_raw(), &mut hwnd).ok()? };
    Ok(hwnd)
}

fn pump(duration: Duration, hwnd: Hwnd) {
    let until = Instant::now() + duration;
    while Instant::now() < until {
        let mut message = Message::default();
        for _ in 0..128 {
            if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, 1) } == 0 {
                break;
            }
            assert_ne!(message.message, 0x12);
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        assert_ne!(
            unsafe { GetForegroundWindow() },
            hwnd,
            "probe must not take foreground"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn inspect(
    window: &native::Window,
    root: &native::UIElement,
    start: Instant,
    stage: &str,
) -> Result<()> {
    let current = window.Content()?;
    let element = root.cast::<native::FrameworkElement>()?;
    println!(
        "{} stage={stage} same_content={} root={}x{} children={}",
        start.elapsed().as_micros(),
        current == *root,
        element.ActualWidth()?,
        element.ActualHeight()?,
        native::VisualTreeHelper::GetChildrenCount(&root.cast::<native::DependencyObject>()?)?
    );
    Ok(())
}

fn probe() -> Result<()> {
    let mica = std::env::var("RESTORE_MICA").is_ok_and(|value| value == "1");
    let transparent = std::env::var("RESTORE_TRANSPARENT").is_ok_and(|value| value == "1");
    let titlebar = std::env::var("RESTORE_TITLEBAR").is_ok_and(|value| value == "1");
    let empty_leaf = std::env::var("RESTORE_LEAF_EMPTY").is_ok_and(|value| value == "1");
    println!("mica={mica} transparent={transparent} titlebar={titlebar} empty_leaf={empty_leaf}");
    let window: native::Window =
        windows_core::factory::<native::Window, windows_core::imp::IGenericFactory>()?
            .ActivateInstance()?;
    window.SetTitle("Uniproc native restore probe")?;
    println!("created");
    window
        .cast::<native::IWindow2>()?
        .AppWindow()?
        .Resize(native::SizeInt32 {
            width: 640,
            height: 480,
        })?;
    let markup = "<Grid xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' RequestedTheme='Dark' Background='#FF202020'><StackPanel Margin='32' Spacing='16'><TextBlock Text='RESTORE PROBE' FontSize='28' Foreground='White'/><Border Height='70' Background='#FF127AAB'/><TextBlock Text='No process data, no Guinea, no presentation guards' Foreground='White'/><Button Content='Native content'/><Border Height='70' Background='#FFAB4230'/></StackPanel></Grid>";
    let markup = if transparent {
        markup.replace("Background='#FF202020'", "Background='Transparent'")
    } else {
        markup.to_owned()
    };
    let root: native::UIElement = native::XamlReader::Load(&markup)?.cast()?;
    if mica {
        let mica: native::MicaBackdrop = native::XamlReader::Load(
            "<MicaBackdrop xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'/>",
        )?
        .cast()?;
        window
            .cast::<native::IWindow2>()?
            .SetSystemBackdrop(&mica)?;
        println!("backdrop attached");
    }
    if titlebar {
        window.SetExtendsContentIntoTitleBar(true)?;
    }
    window.SetContent(&root)?;
    if titlebar {
        window.SetTitleBar(&root)?;
        println!("titlebar attached");
    }
    let stack = native::VisualTreeHelper::GetChild(&root.cast::<native::DependencyObject>()?, 0)?
        .cast::<native::Panel>()?;
    let children = stack.Children()?;
    let leaf = children.GetAt(1)?;
    let empty: native::UIElement = native::XamlReader::Load(
        "<Grid xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' Height='70'/>",
    )?
    .cast()?;
    let hwnd = handle(&window)?;
    unsafe {
        let style = GetWindowLongPtrW(hwnd, -20);
        SetWindowLongPtrW(hwnd, -20, style | 0x08000000);
        SetWindowPos(hwnd, null_mut(), 48, 48, 640, 480, 0x0010);
    }
    let start = Instant::now();
    let loaded = root
        .cast::<native::FrameworkElement>()?
        .Loaded(move |_, _| {
            println!("{} loaded", start.elapsed().as_micros());
        })?;
    let unloaded = root
        .cast::<native::FrameworkElement>()?
        .Unloaded(move |_, _| {
            println!("{} unloaded", start.elapsed().as_micros());
        })?;
    let frame = native::CompositionTarget::Rendered(move |_, _| {
        println!("{} rendered", start.elapsed().as_micros());
    })?;
    unsafe { ShowWindow(hwnd, 4) };
    pump(Duration::from_millis(1500), hwnd);
    inspect(&window, &root, start, "shown")?;
    for cycle in 0..4 {
        println!("{} minimize={cycle}", start.elapsed().as_micros());
        unsafe { ShowWindow(hwnd, 7) };
        if empty_leaf {
            children.SetAt(1, &empty)?;
        }
        pump(Duration::from_millis(600), hwnd);
        inspect(&window, &root, start, "minimized")?;
        println!("{} restore={cycle}", start.elapsed().as_micros());
        unsafe { ShowWindow(hwnd, 4) };
        if empty_leaf {
            children.SetAt(1, &leaf)?;
        }
        inspect(&window, &root, start, "restore-returned")?;
        pump(Duration::from_millis(1000), hwnd);
        inspect(&window, &root, start, "restored")?;
    }
    drop((loaded, unloaded, frame));
    window.Close()?;
    Ok(())
}

struct Probe;

fn check_watchdog() -> Result<()> {
    let fired = Rc::new(Cell::new(false));
    let recorded = fired.clone();
    let elapsed = Rc::new(Cell::new(None));
    let measured = elapsed.clone();
    let began = Instant::now();
    let guard = frame_ready::after_restored(Box::new(move || {
        println!("watchdog completed at {}ms", began.elapsed().as_millis());
        measured.set(Some(began.elapsed()));
        recorded.set(true);
    }));
    pump(Duration::from_millis(600), null_mut());
    assert!(fired.get(), "missing frame must not leave projection asleep");
    assert!(elapsed.get().unwrap() >= Duration::from_millis(200));
    drop(guard);

    let cancelled = Rc::new(Cell::new(false));
    let recorded = cancelled.clone();
    let guard = frame_ready::after_restored(Box::new(move || recorded.set(true)));
    drop(guard);
    pump(Duration::from_millis(400), null_mut());
    assert!(!cancelled.get(), "closing the scope must cancel pending projection");
    println!("watchdog cancellation passed");
    Ok(())
}

impl Application for Probe {
    type Input = Rc<Cell<bool>>;
    type Message = ();

    fn create(passed: &Self::Input, cx: &ApplicationContext<Self>) -> Self {
        let result = if std::env::var_os("RESTORE_WATCHDOG_PROBE").is_some() {
            check_watchdog()
        } else {
            probe()
        };
        match result {
            Ok(()) => passed.set(true),
            Err(error) => eprintln!("{error:?}"),
        }
        cx.exit();
        Self
    }

    fn update(&mut self, _: (), _: &ApplicationContext<Self>) {}

    fn view(&self, _: &Self::Input, _: &ApplicationViewContext<Self>) -> ApplicationView {
        ApplicationView::new()
    }
}

fn main() -> Result<()> {
    let passed = Rc::new(Cell::new(false));
    App::run_application::<Probe>(passed.clone())?;
    if !passed.get() {
        std::process::exit(1);
    }
    Ok(())
}
