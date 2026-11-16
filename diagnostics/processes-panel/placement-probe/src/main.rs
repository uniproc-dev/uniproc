use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use guinea::winui::{Page, PageCx, PanelHost, PanelMaterial, Window, page};
use windows_reactor::*;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateRectRgn, DeleteObject, GetMonitorInfoW, GetRgnBox, GetWindowRgn,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static FAILED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Root;

#[page]
impl Page for Root {
    fn view(&self, _: &mut PageCx<'_, '_, Self>) -> View {
        View::component::<Probe>(())
    }
}

struct Probe {
    edge: PanelEdge,
    auto_hide: bool,
    _timers: Vec<ComponentTimer>,
}

enum Message {
    Edge(PanelEdge),
    AutoHide(bool),
    Native(u32, usize),
    Show,
    Check(bool),
    Done,
    Close,
}

impl Component for Probe {
    type Input = ();
    type Message = Message;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let plan = [
            (800, Message::Check(true)),
            (1000, Message::Edge(PanelEdge::Top)),
            (1300, Message::Check(true)),
            (1500, Message::Native(WM_ACTIVATE, 0)),
            (1850, Message::Check(false)),
            (2000, Message::Show),
            (2450, Message::Check(true)),
            (2600, Message::AutoHide(false)),
            (2800, Message::Native(WM_ACTIVATE, 0)),
            (3100, Message::Check(true)),
            (3300, Message::Native(WM_CLOSE, 0)),
            (3600, Message::Check(true)),
            (3800, Message::Native(WM_HOTKEY, 0x361)),
            (4150, Message::Check(false)),
            (4300, Message::Show),
            (4750, Message::Check(true)),
            (4900, Message::Edge(PanelEdge::Right)),
            (5200, Message::Check(true)),
            (5400, Message::Edge(PanelEdge::Bottom)),
            (5700, Message::Check(true)),
            (5900, Message::Edge(PanelEdge::Left)),
            (6200, Message::Check(true)),
            (6400, Message::Native(WM_HOTKEY, 0x361)),
            (6500, Message::Edge(PanelEdge::Bottom)),
            (6900, Message::Check(false)),
            (7100, Message::AutoHide(true)),
            (7300, Message::Show),
            (7800, Message::Check(true)),
            (8000, Message::Native(WM_HOTKEY, 0x361)),
            (8050, Message::Show),
            (8550, Message::Check(true)),
            (8800, Message::Close),
        ];

        Self {
            edge: PanelEdge::Bottom,
            auto_hide: true,
            _timers: plan
                .into_iter()
                .map(|(ms, message)| cx.set_timeout(Duration::from_millis(ms), message))
                .collect(),
        }
    }

    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        match message {
            Message::Edge(edge) => self.edge = edge,
            Message::AutoHide(enabled) => self.auto_hide = enabled,
            Message::Native(message, wparam) => {
                assert!(cx.run_window(move |window| {
                    unsafe {
                        PostMessageW(window.as_raw(), message, wparam, 0);
                    }
                    Message::Done
                }));
            }
            Message::Show => {
                assert!(cx.activate_window());
            }
            Message::Close => {
                assert!(cx.close_window());
            }
            Message::Check(visible) => {
                let edge = self.edge;
                assert!(cx.run_window(move |window| {
                    if let Err(error) = check(window.as_raw(), visible, edge) {
                        FAILED.store(true, Ordering::Relaxed);
                        eprintln!("FAILED {error:#}");
                    }
                    Message::Done
                }));
            }
            Message::Done => {}
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new()
                .theme(WindowTheme::Dark)
                .panel_position(self.edge)
                .panel_auto_hide(self.auto_hide),
        );

        TextBlock::new()
            .text("Compact placement and visibility probe")
            .into()
    }
}

fn check(hwnd: HWND, visible: bool, edge: PanelEdge) -> anyhow::Result<()> {
    unsafe {
        anyhow::ensure!(
            (IsWindowVisible(hwnd) != 0) == visible,
            "visibility edge={edge:?} expected={visible}"
        );
        anyhow::ensure!(
            GetForegroundWindow() != hwnd,
            "the probe took foreground focus"
        );

        if !visible {
            eprintln!("PASS hidden edge={edge:?}");
            return Ok(());
        }

        let scale = GetDpiForWindow(hwnd).max(96) as f64 / 96.;
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        anyhow::ensure!(
            GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                &mut monitor
            ) != 0,
            "monitor info"
        );
        let mut bounds = RECT::default();
        anyhow::ensure!(GetWindowRect(hwnd, &mut bounds) != 0, "window bounds");
        let region = CreateRectRgn(0, 0, 0, 0);
        anyhow::ensure!(!region.is_null(), "create region");
        let kind = GetWindowRgn(hwnd, region);
        let mut body = RECT::default();
        let box_kind = GetRgnBox(region, &mut body);
        DeleteObject(region);
        anyhow::ensure!(kind != 0 && box_kind > 1, "visible region");
        let (left, top, right, bottom) = (
            bounds.left + body.left,
            bounds.top + body.top,
            bounds.left + body.right,
            bounds.top + body.bottom,
        );
        let work = monitor.rcWork;
        anyhow::ensure!(
            ((right - left) as f64 - 600. * scale).abs() <= 1.
                && ((bottom - top) as f64 - 500. * scale).abs() <= 1.,
            "body size"
        );
        let (gap, centered) = match edge {
            PanelEdge::Top => (
                (top - work.top) as f64,
                (left + right - work.left - work.right).abs() <= 2,
            ),
            PanelEdge::Bottom => (
                (work.bottom - bottom) as f64,
                (left + right - work.left - work.right).abs() <= 2,
            ),
            PanelEdge::Left => (
                (left - work.left) as f64,
                (top + bottom - work.top - work.bottom).abs() <= 2,
            ),
            PanelEdge::Right => (
                (work.right - right) as f64,
                (top + bottom - work.top - work.bottom).abs() <= 2,
            ),
        };
        anyhow::ensure!(
            (gap - 12. * scale).abs() <= 1. && centered,
            "placement edge={edge:?} gap={gap} centered={centered}"
        );
        eprintln!(
            "PASS visible edge={edge:?} dpi={} body=({left},{top})-({right},{bottom}) gap={gap}",
            GetDpiForWindow(hwnd)
        );
    }

    Ok(())
}

fn main() -> anyhow::Result<()> {
    guinea::winui::run(|_| {
        Ok(Window::of::<Root>()
            .named("compact-native-probe")
            .title("Compact native probe")
            .host(
                PanelHost::new(600., 500.)
                    .edge_centered(PanelEdge::Bottom, 12.)
                    .material(PanelMaterial::Acrylic)
                    .corner_radius(8.)
                    .border(true)
                    .shadow(true),
            ))
    })?;

    anyhow::ensure!(
        !FAILED.load(Ordering::Relaxed),
        "native compact probe failed"
    );
    Ok(())
}
