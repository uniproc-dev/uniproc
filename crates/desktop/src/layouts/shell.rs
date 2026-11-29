use std::cell::RefCell;
use std::rc::Rc;

use crate::route_memory::{self, RouteSettings};
use crate::routes::ServicesRoute;
use crate::xaml_resources::set_navigation_icon_size;
use amethystate::Store;
use app_contracts::features::settings::SettingsState;
use app_contracts::features::sidebar::{SetOpen, SetWidth, SidebarState};
use domain::features::metrics::MetricsFeature;
use domain::features::sidebar::SidebarFeature;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout, mount};
use ui::l10n::use_tr;
use ui::widgets::list_search::{
    ListSearch, SearchField, search_box, search_context, search_shortcut,
};
use ui::{ShellNav, ShellProps, shell_view};
use windows_reactor::{Border, Callback, ElementRef, Grid, View, keyed, provide};

use crate::layouts::SettingsArea;
use crate::layouts::{ActivityArea, ProcessesArea, ServicesArea, SystemArea};
use crate::pages::{Performance, Wsl};
use crate::parts::{Connecting, SidebarCharts};
use crate::routes::{
    ActivityRoute, OpenCompactSettings, ProcessesRoute, Route, SettingsRoute, SystemRoute,
};

#[derive(Default)]
pub struct Shell {
    last: RefCell<Vec<Route>>,
    routes: Option<RouteSettings>,
    queries: [Rc<str>; 2],
    search_field: SearchField,
    search_return_focus: ElementRef<Border>,
}

#[derive(Clone, Copy)]
pub enum SearchList {
    Processes,
    Services,
}

pub enum ShellMsg {
    Resize(f64),
    OpenChanged(bool),
    Search(SearchList, Rc<str>),
}

fn nav(route: &Route) -> ShellNav {
    match route {
        Route::Processes(_) => ShellNav::Processes,
        Route::Performance {} => ShellNav::Performance,
        Route::Activity(_) => ShellNav::Activity,
        Route::Services(_) => ShellNav::Services,
        Route::Wsl {} => ShellNav::Wsl,
        Route::System(_) => ShellNav::System,
        Route::Settings(_) => ShellNav::Settings,
    }
}

#[layout]
impl Layout for Shell {
    type Message = ShellMsg;

    fn install(cx: &Install, store: Store) -> anyhow::Result<Self> {
        cx.install::<SidebarFeature>(&())?;
        cx.install::<MetricsFeature>(&())?;

        Ok(Self {
            routes: Some(route_memory::open(&store)?),
            ..Self::default()
        })
    }

    fn update(&mut self, message: ShellMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            ShellMsg::Search(list, query) => self.queries[list as usize] = query,
            ShellMsg::Resize(width) => {
                let (_, dispatch) = cx.read::<SidebarState>();
                dispatch.emit(SetWidth(width.round() as u64));
            }
            ShellMsg::OpenChanged(open) => {
                let (sidebar, dispatch) = cx.read::<SidebarState>();

                if sidebar.open != open {
                    dispatch.emit(SetOpen(open));
                }
            }
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let (sidebar, _) = cx.read::<SidebarState>();
        let (settings, _) = cx.read::<SettingsState>();

        let task_manager_like = settings.monochrome_navigation;
        cx.use_effect(
            "uniproc::navigation_icon_size",
            task_manager_like,
            move || {
                if let Err(err) = set_navigation_icon_size(task_manager_like) {
                    tracing::warn!(%err, "could not set NavigationView icon size");
                }

                None
            },
        );

        let l10n = use_tr(cx);

        let navigate = cx.navigate::<Route>();
        let bus = cx.bus();
        let settings_navigation = navigate.clone();
        cx.use_effect_guard("uniproc::open_compact_settings", (), move || {
            bus.subscribe_fn(move |_: OpenCompactSettings| {
                let _ = settings_navigation.to(Route::Settings(SettingsRoute::Compact));
            })
        });

        let route = navigate.current();
        let search_list = match route.as_ref() {
            Some(Route::Processes(ProcessesRoute::Overview)) => Some(SearchList::Processes),
            Some(Route::Services(ServicesRoute::Overview)) => Some(SearchList::Services),
            _ => None,
        };
        let routes = self.routes.clone();
        let remembered_route = route.clone();
        cx.use_effect("uniproc::remember_route", route.clone(), move || {
            if let (Some(routes), Some(current)) = (&routes, &remembered_route) {
                route_memory::remember(routes, current);
            }

            None
        });

        let current = route.as_ref().map(nav);

        if let Some(route) = route {
            let mut last = self.last.borrow_mut();
            last.retain(|saved| nav(saved) != nav(&route));
            last.push(route);
        }

        let targets: Vec<_> = [
            (
                ShellNav::Processes,
                Route::Processes(ProcessesRoute::Overview),
            ),
            (ShellNav::Performance, Route::Performance {}),
            (ShellNav::Activity, Route::Activity(ActivityRoute::Overview)),
            (ShellNav::Services, Route::Services(ServicesRoute::Overview)),
            (ShellNav::Wsl, Route::Wsl {}),
            (ShellNav::System, Route::System(SystemRoute::Overview)),
            (ShellNav::Settings, Route::Settings(SettingsRoute::Overview)),
        ]
        .into_iter()
        .map(|(item, route)| {
            let remembered = self
                .last
                .borrow()
                .iter()
                .find(|saved| nav(saved) == item)
                .cloned();

            (item, remembered.unwrap_or(route))
        })
        .collect();
        let menu = targets
            .iter()
            .map(|(item, _)| (*item, current == Some(*item)))
            .collect();
        let to = navigate;
        let on_select = Callback::new(move |picked: ShellNav| {
            if let Some((_, route)) = targets.iter().find(|(item, _)| *item == picked) {
                let _ = to.to(route.clone());
            }
        });

        let pane_footer = cx.mount::<SidebarCharts>(&()).into();
        let overlay = cx.mount::<Connecting>(&()).into();

        let content: View = cx
            .outlet::<Route>(|route| match route {
                Route::Processes(_) => mount::<ProcessesArea>(()).keep(),
                Route::Performance {} => mount::<Performance>(()).keep(),
                Route::Activity(_) => mount::<ActivityArea>(()).keep(),
                Route::Services(_) => mount::<ServicesArea>(()).keep(),
                Route::Wsl {} => mount::<Wsl>(()).keep(),
                Route::System(_) => mount::<SystemArea>(()),
                Route::Settings(_) => mount::<SettingsArea>(()),
            })
            .into();

        let (search, list_search) = match search_list {
            Some(list) => {
                let query = self.queries[list as usize].clone();
                let changed = cx.on(move |query| ShellMsg::Search(list, query));
                let box_view = search_box(
                    query.clone(),
                    &l10n.shell_search(),
                    changed,
                    &self.search_field,
                    self.search_return_focus.clone(),
                )
                .width(240.0);
                let search = Grid::new()
                    .keyed_children([keyed(list as usize, box_view)])
                    .into();
                let list_search = ListSearch {
                    query,
                    field: Some(self.search_field.clone()),
                };

                (Some(search), list_search)
            }
            None => (None, ListSearch::default()),
        };
        let content = provide(search_context(), list_search, content);

        let shell = shell_view(ShellProps {
            l10n: &l10n,
            open: sidebar.open,
            monochrome_navigation: settings.monochrome_navigation,
            accent_navigation: settings.accent_navigation,
            width: sidebar.width as f64,
            menu,
            content,
            search,
            pane_footer,
            overlay,
            on_select,
            on_resize: cx.on(ShellMsg::Resize),
            on_open_changed: cx.on(ShellMsg::OpenChanged),
        });

        let root = Border::new().content(shell);

        match search_list {
            Some(_) => root
                .is_tab_stop(true)
                .element_ref(&self.search_return_focus)
                .on_preview_key_down(search_shortcut(self.search_field.clone()))
                .into(),
            None => root.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use app_contracts::features::activity::{ActivityState, Clock, Hover};
    use app_contracts::features::agent_link::{AgentLinkState, InProcess, StartInProcess};
    use app_contracts::features::agents::{
        ActionOutcome, AgentConnectionState, ProcessCame, ProcessEvent, ProcessInstance,
        WindowsAction, WindowsActionRequest, WindowsProcessEvents,
    };
    use domain::features::activity::{ActivityDeps, ActivityFeature};
    use domain::features::agent_link::AgentLinkFeature;
    use guinea::app::Harness;
    use guinea_plugin_store::{StoreConfig, StorePlugin};

    use crate::{
        platform::{Platform, PlatformDeps},
        test_agent,
    };

    const TICK: u64 = 10_000_000;
    const HOUR: u64 = 3600 * TICK;
    const INSTANCE: ProcessInstance = ProcessInstance {
        pid: 20,
        sequence: 9,
    };

    fn start(h: &mut Harness, agent_up: bool) {
        test_agent::reset(agent_up);
        h.app(|app| {
            app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
            app.install::<test_agent::FakeAgentFeature>()?;
            Ok(())
        })
        .unwrap();
    }

    fn install_activity(h: &mut Harness) {
        h.app(|app| {
            app.plugin::<Platform>(PlatformDeps {
                activity: ActivityDeps {
                    now: || 1000 * HOUR + HOUR - TICK,
                    clock: |_| Clock::default(),
                },
                ..Default::default()
            })?;
            app.install::<ActivityFeature>()?;
            Ok(())
        })
        .unwrap();
    }

    fn connect(h: &Harness) {
        h.install::<AgentLinkFeature>(&test_agent::agent_link())
            .unwrap();
        h.settled();
    }

    fn after(h: &Harness, seconds: u64) {
        h.advance(Duration::from_secs(seconds));
        h.settled();
    }

    fn start_in_process(h: &Harness) {
        after(h, 5);
        h.act::<AgentLinkState>(StartInProcess);
        // A failed start schedules service retries. Drain ready work and let the test advance time.
        h.settled();
    }

    fn answer_to_a_kill(h: &Harness) -> ActionOutcome {
        let scope = h.segment().scope();
        let answered = Arc::new(Mutex::new(None));
        let output = answered.clone();
        guinea::executor::spawn(async move {
            let response = scope
                .request(
                    WindowsActionRequest(WindowsAction::Kill { pid: 42 }),
                    Duration::from_secs(5),
                )
                .await;
            *output.lock().unwrap() = Some(response);
        });
        h.settled();
        after(h, 1);
        answered
            .lock()
            .unwrap()
            .take()
            .expect("the service answered the request")
            .unwrap()
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_first_service_answer_clears_the_startup_state(h: &mut Harness) {
        start(h, true);
        connect(h);

        let link = h.state::<AgentLinkState>();
        assert_eq!(link.windows, AgentConnectionState::Connected);
        assert!(!link.awaiting_first_connection());
        assert_eq!(test_agent::connects(), 1);
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn the_monitor_in_process_takes_over_from_the_service(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        connect(h);
        start_in_process(h);

        let link = h.state::<AgentLinkState>();
        assert_eq!(test_agent::in_process_starts(), 1);
        assert_eq!(link.in_process, InProcess::Running);
        assert_eq!(link.windows, AgentConnectionState::Connected);
        assert!(!link.awaiting_first_connection());

        let connects = test_agent::connects();
        after(h, 15);
        assert_eq!(test_agent::connects(), connects);
        assert_eq!(
            h.state::<AgentLinkState>().windows,
            AgentConnectionState::Connected
        );

        test_agent::set_up(true);
        after(h, 5);
        assert_eq!(test_agent::connects(), connects);

        let reports = test_agent::in_process_reports();
        after(h, 2);
        assert!(test_agent::in_process_reports() >= reports + 3);

        assert_eq!(answer_to_a_kill(h), ActionOutcome::Done);
        assert!(matches!(
            test_agent::in_process_actions().as_slice(),
            [WindowsAction::Kill { pid: 42 }]
        ));
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn an_elevated_restart_opens_the_monitor_in_process_at_once(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        test_agent::set_asked_at_start(true);
        connect(h);

        let link = h.state::<AgentLinkState>();
        assert!(link.elevated);
        assert_eq!(test_agent::in_process_starts(), 1);
        assert_eq!(link.in_process, InProcess::Running);
        assert!(!link.awaiting_first_connection());
        assert_eq!(test_agent::relaunches(), 0);
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_monitor_in_process_that_will_not_start_hands_back_to_the_service(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        test_agent::set_in_process_fails(true);
        connect(h);
        start_in_process(h);

        let link = h.state::<AgentLinkState>();
        assert_eq!(link.in_process, InProcess::Failed);
        assert!(link.awaiting_first_connection());

        let connects = test_agent::connects();
        after(h, 3);
        assert!(test_agent::connects() > connects);

        test_agent::set_up(true);
        after(h, 3);
        let link = h.state::<AgentLinkState>();
        assert_eq!(link.windows, AgentConnectionState::Connected);
        assert!(!link.awaiting_first_connection());
    }

    fn tell_start() {
        test_agent::tell(WindowsProcessEvents {
            history_from: Some(1000 * HOUR),
            events: Arc::from([ProcessEvent::Came(ProcessCame {
                instance: INSTANCE,
                at: 1000 * HOUR + 600 * TICK,
                image_path: r"C:\Tools\tool.exe".into(),
                ..ProcessCame::default()
            })]),
            lost: 0,
        });
    }

    fn logged(h: &Harness) -> bool {
        h.act::<ActivityState>(Hover(Some(INSTANCE))).settle();
        h.state::<ActivityState>()
            .hovered
            .as_ref()
            .is_some_and(|row| row.key() == INSTANCE)
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn starts_the_service_tells_reach_the_activity_log(h: &mut Harness) {
        start(h, true);
        install_activity(h);
        connect(h);
        after(h, 1);
        assert!(!logged(h));

        tell_start();
        after(h, 1);

        assert!(logged(h));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn starts_the_monitor_in_process_tells_reach_the_activity_log(h: &mut Harness) {
        start(h, false);
        install_activity(h);
        test_agent::set_elevated(true);
        connect(h);
        start_in_process(h);

        tell_start();
        after(h, 1);

        assert!(logged(h));
    }
}
