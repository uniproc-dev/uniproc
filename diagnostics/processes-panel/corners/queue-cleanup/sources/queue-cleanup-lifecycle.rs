use std::{cell::RefCell, sync::atomic::{AtomicBool, AtomicUsize, Ordering}, time::Duration};
use windows_core::Interface;
use windows_reactor::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[allow(dead_code, non_snake_case, non_camel_case_types, non_upper_case_globals, unused_unsafe)]
#[path = "cleanup_probe_bindings.rs"]
mod bindings;
use bindings::{DispatcherQueue, DispatcherQueueHandler, DispatcherQueueController};
#[allow(dead_code, non_snake_case)]
#[path = "../agent-corner-reactor/src/native/winui/window/system_queue.rs"]
mod queue_pump;
thread_local! { static SHUTDOWN: RefCell<Option<windows_core::EventRevoker>> = const { RefCell::new(None) }; }
static COMPLETED: AtomicBool = AtomicBool::new(false);

static FAILED: AtomicBool = AtomicBool::new(false);
static CALLBACKS: AtomicUsize = AtomicUsize::new(0);

#[link(name = "kernel32")]
unsafe extern "system" { fn GetCurrentThreadId() -> u32; }

fn check(ok: bool, message: &str) {
    if !ok { FAILED.store(true, Ordering::SeqCst); eprintln!("FAIL {message}"); }
}

fn policy(id: u32) -> WindowPolicy {
    WindowPolicy::new().title(format!("Own queue lifecycle {id}"))
        .theme(WindowTheme::Dark)
        .panel_host(PanelHost::new(320.,180.).bottom_centered(12. + (id - 1) as f64 * 210.)
            .material(PanelMaterial::Acrylic).corner_radius(8.).noise_opacity(0.02).border(true))
}

enum Message { Tick, Open(u32), Hide, Show, Close, Inspect(&'static str, bool), Done }
struct Probe { id: u32, tick: usize, timers: Vec<ComponentTimer> }
impl Component for Probe {
    type Input = u32;
    type Message = Message;
    fn create(id: &u32, cx: &ComponentContext<Self>) -> Self {
        let plan = match id {
            1 => vec![(500,Message::Inspect("first-alone",true)), (1000,Message::Open(2)), (2500,Message::Close)],
            2 => vec![(500,Message::Inspect("two-alive",true)), (2200,Message::Inspect("first-dropped",true)),
                (2700,Message::Hide),(3200,Message::Inspect("second-hidden",false)),(3500,Message::Show),
                (4200,Message::Inspect("second-reopened",true)),(4500,Message::Open(3)),(6000,Message::Close)],
            _ => vec![(500,Message::Inspect("third-created",true)),(1000,Message::Hide),
                (1400,Message::Inspect("third-hidden",false)),(1700,Message::Show),
                (2400,Message::Inspect("third-after-second-drop",true)),
                (3200,Message::Inspect("third-still-rendering",true)),(3800,Message::Close)],
        };
        let mut timers: Vec<_> = plan.into_iter().map(|(ms,m)| cx.set_timeout(Duration::from_millis(ms),m)).collect();
        timers.push(cx.set_timeout(Duration::from_millis(200),Message::Tick));
        Self {id:*id,tick:0,timers}
    }
    fn update(&mut self, m: Message, cx: &ComponentContext<Self>) {
        match m {
            Message::Tick => {self.tick+=1;self.timers.push(cx.set_timeout(Duration::from_millis(200),Message::Tick));}
            Message::Open(id) => {eprintln!("OPEN id={id}");check(cx.open_window_with_policy::<Probe>(id,policy(id)),"open panel");}
            Message::Hide => {check(cx.run_window(|w| {unsafe{PostMessageW(w.as_raw(),WM_CLOSE,0,0);}Message::Done}),"hide");}
            Message::Show => {check(cx.activate_window(),"show");}
            Message::Close => {eprintln!("CLOSE id={}",self.id);check(cx.close_window(),"close");}
            Message::Inspect(tag, expected) => {
                let id=self.id;let tick=self.tick;
                check(cx.run_window(move |w| {
                    let hwnd=w.as_raw();
                    let visible=unsafe{IsWindowVisible(hwnd)!=0};
                    let foreground=unsafe{GetForegroundWindow()==hwnd};
                    check(visible==expected,"visibility");check(!foreground,"foreground activation");
                    match DispatcherQueue::GetForCurrentThread() {
                        Ok(queue) => {
                            if id == 1 {
                                let observer = queue.ShutdownCompleted(|_, _| {
                                    COMPLETED.store(true, Ordering::SeqCst);
                                    eprintln!("QueueShutdownCompleted tid={}", unsafe { GetCurrentThreadId() });
                                });
                                check(observer.is_ok(), "subscribe shutdown");
                                SHUTDOWN.with(|slot| *slot.borrow_mut() = observer.ok());
                            }
                            let identity=queue.cast::<windows_core::IUnknown>().map(|q|q.as_raw() as usize);
                            let handler=DispatcherQueueHandler::new(move || {
                                CALLBACKS.fetch_add(1,Ordering::SeqCst);
                                eprintln!("WUI_CALLBACK id={id} tag={tag} tid={}",unsafe{GetCurrentThreadId()});
                            });
                            let enqueued=queue.TryEnqueue(&handler);
                            check(matches!(enqueued,Ok(true)),"WUI TryEnqueue");
                            eprintln!("INSPECT id={id} tag={tag} hwnd={} tid={} visible={visible} expected={expected} foreground={foreground} tick={tick} queue={identity:?} access={:?} enqueued={enqueued:?}",hwnd as usize,unsafe{GetCurrentThreadId()},queue.cast::<bindings::IDispatcherQueue2>().and_then(|q| q.HasThreadAccess()));
                        }
                        Err(e)=>{check(false,"WUI queue absent");eprintln!("QUEUE_ERROR id={id} tag={tag} error={e:?}");}
                    }
                    Message::Done
                }),"inspect");
            }
            Message::Done => {}
        }
    }
    fn view(&self,_:&u32,cx:&mut ViewContext<Self>)->View {
        cx.window_visuals(WindowVisuals::new().theme(WindowTheme::Dark));
        let color=if self.tick%2==0 {Color::rgb(36,130,190)}else{Color::rgb(45,190,130)};
        Border::new().background(color).content(TextBlock::new().text(format!("Panel {} / tick {}",self.id,self.tick))).into()
    }
}
impl Drop for Probe {fn drop(&mut self){eprintln!("COMPONENT_DROP id={} tick={}",self.id,self.tick);}}

#[repr(C)]
struct QueueOptions { size:u32,thread_type:i32,apartment:i32 }
windows_core::link!("CoreMessaging.dll" "system" fn CreateDispatcherQueueController(options:QueueOptions, controller:*mut *mut core::ffi::c_void)->windows_core::HRESULT);
windows_core::link!("combase.dll" "system" fn RoInitialize(kind:u32)->windows_core::HRESULT);
windows_core::link!("combase.dll" "system" fn RoUninitialize());

fn main()->anyhow::Result<()> {
    let external_mode=std::env::args().any(|a|a=="--external");
    let external=if external_mode {
        unsafe {
            RoInitialize(0).ok()?;
            let mut raw=core::ptr::null_mut();
            CreateDispatcherQueueController(QueueOptions{size:size_of::<QueueOptions>() as u32,thread_type:2,apartment:0},&mut raw).ok()?;
            Some(DispatcherQueueController::from_raw(raw))
        }
    } else { None };
    App::run_component_with_policy::<Probe>(1,policy(1))?;
    eprintln!("APP_RETURN external={external_mode} callbacks={} shutdown_completed={} failed={}",CALLBACKS.load(Ordering::SeqCst),COMPLETED.load(Ordering::SeqCst),FAILED.load(Ordering::SeqCst));
    anyhow::ensure!(!FAILED.load(Ordering::SeqCst),"lifecycle failure");
    anyhow::ensure!(CALLBACKS.load(Ordering::SeqCst)==9,"missing queue callbacks");
    anyhow::ensure!(COMPLETED.load(Ordering::SeqCst)!=external_mode,"queue ownership failure");
    if let Some(controller)=external {
        let queue=DispatcherQueue::GetForCurrentThread()?;
        anyhow::ensure!(queue.TryEnqueue(&DispatcherQueueHandler::new(||eprintln!("EXTERNAL_CALLBACK after common run")))?,"external queue stopped");
        eprintln!("EXTERNAL alive after common run, caller begins shutdown");
        queue_pump::pump_until_completed(&controller.ShutdownQueueAsync()?)?;
        anyhow::ensure!(COMPLETED.load(Ordering::SeqCst),"external owner shutdown not completed");
        eprintln!("EXTERNAL caller shutdown completed");
        SHUTDOWN.with(|slot|drop(slot.borrow_mut().take()));
        drop(queue);drop(controller);
        unsafe { RoUninitialize(); }
    }
    Ok(())
}
