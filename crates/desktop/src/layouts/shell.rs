use std::cell::RefCell;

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
use ui::{ShellNav, ShellProps, shell_view};
use windows_reactor::{Callback, View};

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
}

pub enum ShellMsg {
    Resize(f64),
    OpenChanged(bool),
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

        let content = cx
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

        shell_view(ShellProps {
            l10n: &l10n,
            open: sidebar.open,
            monochrome_navigation: settings.monochrome_navigation,
            accent_navigation: settings.accent_navigation,
            width: sidebar.width as f64,
            menu,
            content,
            pane_footer,
            overlay,
            on_select,
            on_resize: cx.on(ShellMsg::Resize),
            on_open_changed: cx.on(ShellMsg::OpenChanged),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use guinea::app::Harness;
    use guinea::winui::harness::{Mounted, Node, PropertyId, PropertyValue};
    use domain::features::agents::providers::windows::SERVICE_DISPLAY_NAME;
    use domain::features::agents::settings::AgentSettings;
    use domain::features::system::SystemDeps;
    use domain::features::processes::{windows_scan::AppWindows, ProcessesDeps};
    use guinea_plugin_store::StoreAccess;

    use std::sync::{Arc, Mutex};

    use app_contracts::features::activity::{ActivityState, Clock, Hover};
    use app_contracts::features::agent_link::{AgentLinkState, InProcess};
    use app_contracts::features::agents::{ProcessCame, ProcessEvent, ProcessInstance, WindowsProcessEvents};
    use domain::features::activity::ActivityDeps;
    use app_contracts::features::settings::{SettingsState, SidebarChart};
    use app_contracts::features::agents::{
        ActionOutcome, AgentConnectionState, RunWindowsAgentInProcess, WindowsAction, WindowsActionRequest, WindowsMachineSample,
        WindowsMachineStats, WindowsReport, WindowsReportMessage,
    };

    use super::*;
    use crate::pages::Services;
    use crate::test_agent;

    fn mount(h: &Harness) -> Mounted<'_, Route> {
        crate::test_support::mount_application(h, Route::Services(crate::routes::ServicesRoute::Overview)).unwrap()
    }

    fn splash_shown(page: &Mounted<'_, Route>) -> bool {
        page.find(ui::SplashMark::Splash).is_some()
    }

    fn content_shown(page: &Mounted<'_, Route>) -> bool {
        !splash_shown(page) && page.is_mounted::<Services>()
    }

    fn agent(page: &Mounted<'_, Route>) -> AgentConnectionState {
        page.state::<AgentLinkState>().windows
    }

    fn start(h: &mut Harness, agent_up: bool) -> amethystate::Store {
        test_agent::reset(agent_up);
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps {
            activity: ActivityDeps {
                now: || 1000 * HOUR + HOUR - TICK,
                clock: |_| Clock::default(),
            },
            processes: ProcessesDeps {
                windows: AppWindows::default,
                shell: |_| {},
            },
            agent_link: test_agent::agent_link(),
            system: SystemDeps {
                locate: |_| None,
                launch: |_| {},
            },
            ..Default::default()
        })).unwrap()
    }

    fn answer_to_a_kill(h: &Harness, page: &mut Mounted<'_, Route>) -> ActionOutcome {
        let scope = h.segment().scope();
        let answered = Arc::new(Mutex::new(None));
        let output = answered.clone();
        guinea::executor::spawn(async move {
            let response = scope.request(
                WindowsActionRequest(WindowsAction::Kill { pid: 42 }),
                Duration::from_secs(5),
            ).await;
            *output.lock().unwrap() = Some(response);
        });
        h.settled();
        after(h, page, 1);
        answered.lock().unwrap().take().expect("the service answered the request").unwrap()
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn an_action_with_no_service_and_no_monitor_in_process_says_not_connected(h: &mut Harness) {
        start(h, false);
        let h = &*h;
        let mut page = mount(h);

        assert_eq!(answer_to_a_kill(h, &mut page), ActionOutcome::NotConnected);
        assert!(test_agent::in_process_actions().is_empty());
    }

    fn after(h: &Harness, page: &mut Mounted<'_, Route>, seconds: u64) {
        h.advance(Duration::from_secs(seconds));
        page.settle();
    }

    #[guinea::test(iterations = 16, exclusive = "agent")]
    fn the_splash_gives_up_after_five_attempts_and_keeps_trying(h: &mut Harness) {
        start(h, false);
        let h = &*h;
        let mut page = mount(h);
        assert!(splash_shown(&page), "{:#?}", page.tree());
        assert_eq!(test_agent::connects(), 1);

        after(h, &mut page, 9);
        assert_eq!(test_agent::connects(), 4);
        assert_ne!(agent(&page), AgentConnectionState::GaveUp);
        assert!(splash_shown(&page), "{:#?}", page.tree());
        assert!(page.find(ui::SplashMark::Unreachable).is_none(), "not given up yet");

        after(h, &mut page, 3);
        assert_eq!(test_agent::connects(), 5, "one attempt per three-second window");
        assert_eq!(agent(&page), AgentConnectionState::GaveUp);
        assert!(splash_shown(&page), "{:#?}", page.tree());
        assert!(page.find(ui::SplashMark::Unreachable).is_some(), "{:#?}", page.tree());

        after(h, &mut page, 3);
        assert_eq!(test_agent::connects(), 6, "giving up does not stop the attempts");
        assert_eq!(agent(&page), AgentConnectionState::GaveUp);

        test_agent::set_up(true);
        after(h, &mut page, 3);
        assert!(!splash_shown(&page), "{:#?}", page.tree());
        assert!(content_shown(&page), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_shorter_ping_interval_takes_effect_at_once(h: &mut Harness) {
        let store = start(h, true);
        let h = &*h;
        let mut page = mount(h);
        let interval = store.try_settings::<AgentSettings>().expect("open test settings").ping_interval_ms();
        interval.set(60_000);
        after(h, &mut page, 5);
        let before = test_agent::pings();

        interval.set(1_000);
        after(h, &mut page, 2);

        assert!(test_agent::pings() > before, "a minute-long wait is not sat out after the interval shrank");
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_settings_item_opens_the_settings_page(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);

        page.click_text("Settings").settle();
        page.settle();

        assert_eq!(page.route(), Route::Settings(SettingsRoute::Overview));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_activity_item_opens_the_activity_page(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        assert!(page.find_text("Activity").is_some(), "the sidebar lists Activity");

        page.click_text("Activity").settle();
        page.settle();

        assert_eq!(page.route(), Route::Activity(ActivityRoute::Overview));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_system_item_opens_the_system_page(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);

        page.click_text("System").settle();
        page.settle();

        assert_eq!(page.route(), Route::System(SystemRoute::Overview));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn returning_to_a_sidebar_group_restores_its_nested_page(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);

        for (route, label) in [
            (Route::Processes(ProcessesRoute::Settings), "Processes"),
            (Route::Activity(ActivityRoute::Groups), "Activity"),
            (Route::System(SystemRoute::Tools), "System"),
        ] {
            page.navigate(route.clone());
            page.settle();
            page.click_text("Services").settle();
            page.settle();
            assert_eq!(page.route(), Route::Services(crate::routes::ServicesRoute::Overview));

            page.click_text(label).settle();
            page.settle();
            assert_eq!(page.route(), route);
        }
    }

    fn unreachable_line(page: &Mounted<'_, Route>) -> Option<String> {
        page.tree()
            .find(ui::SplashMark::Unreachable)
            .and_then(|node| node.text.clone())
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn the_splash_names_the_service_it_cannot_reach(h: &mut Harness) {
        start(h, false);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 9);
        assert_ne!(agent(&page), AgentConnectionState::GaveUp);
        assert_eq!(unreachable_line(&page), None, "slow is not unreachable yet");

        after(h, &mut page, 3);
        assert_eq!(agent(&page), AgentConnectionState::GaveUp);
        let line = unreachable_line(&page).unwrap_or_else(|| panic!("{:#?}", page.tree()));
        assert_eq!(
            line,
            format!("Can’t connect to the “\u{2068}{SERVICE_DISPLAY_NAME}\u{2069}” service")
        );

        after(h, &mut page, 3);
        assert!(unreachable_line(&page).is_some(), "still named while it keeps trying");

        test_agent::set_up(true);
        after(h, &mut page, 3);
        assert_eq!(unreachable_line(&page), None, "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn the_splash_says_the_service_is_older_than_uniproc_and_keeps_trying(h: &mut Harness) {
        start(h, false);
        test_agent::set_outdated(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 6);
        assert_eq!(agent(&page), AgentConnectionState::Outdated);
        let line = page
            .tree()
            .find(ui::SplashMark::Outdated)
            .and_then(|node| node.text.clone())
            .unwrap_or_else(|| panic!("{:#?}", page.tree()));
        assert_eq!(
            line,
            format!("The “\u{2068}{SERVICE_DISPLAY_NAME}\u{2069}” service is older than this Uniproc. Update it.")
        );
        assert!(page.find(ui::SplashMark::Unreachable).is_none(), "it answered; it is not unreachable");
        assert!(test_agent::connects() >= 2, "still tried: {}", test_agent::connects());

        test_agent::set_outdated(false);
        test_agent::set_up(true);
        after(h, &mut page, 3);
        assert!(!splash_shown(&page), "an updated service is picked up: {:#?}", page.tree());
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_service_that_drops_every_connection_at_once_is_not_hammered(h: &mut Harness) {
        start(h, true);
        test_agent::set_drops(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 9);
        assert!(
            test_agent::connects() <= 4,
            "one connection per three-second window, not a reconnect loop: {}",
            test_agent::connects()
        );
        assert!(test_agent::connects() >= 3, "still reconnecting: {}", test_agent::connects());
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_splash_is_gone_as_soon_as_the_agent_answers(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let page = mount(h);

        assert!(content_shown(&page), "{:#?}", page.tree());
        assert_eq!(test_agent::connects(), 1);
    }

    fn in_process(page: &Mounted<'_, Route>) -> InProcess {
        page.state::<AgentLinkState>().in_process
    }

    fn in_process_error(page: &Mounted<'_, Route>) -> Option<String> {
        page.tree()
            .find(ui::SplashMark::InProcessError)
            .and_then(|node| node.text.clone())
    }

    fn start_in_process(page: &mut Mounted<'_, Route>) {
        let _ = page.click(ui::SplashMark::OpenInProcess);
        page.settle();
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_splash_offers_the_monitor_in_process_after_five_seconds(h: &mut Harness) {
        start(h, false);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 4);
        assert!(page.find(ui::SplashMark::OpenInProcess).is_none(), "not offered yet");
        assert!(page.find_text("Starting is taking longer than usual").is_none());

        after(h, &mut page, 1);
        assert!(page.find_text("Starting is taking longer than usual").is_some(), "{:#?}", page.tree());
        assert!(page.find_text("Open monitor in process").is_some(), "{:#?}", page.tree());
        assert_eq!(test_agent::in_process_starts(), 0, "offered, not started");
        assert_eq!(in_process(&page), InProcess::Off);
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn the_monitor_in_process_takes_over_from_the_service(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 5);
        start_in_process(&mut page);

        assert_eq!(test_agent::in_process_starts(), 1);
        assert_eq!(in_process(&page), InProcess::Running);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        assert!(!splash_shown(&page), "{:#?}", page.tree());
        assert!(content_shown(&page), "{:#?}", page.tree());

        let connects = test_agent::connects();
        after(h, &mut page, 15);
        assert_eq!(test_agent::connects(), connects, "the service is left alone");
        assert_eq!(agent(&page), AgentConnectionState::Connected, "no give-up from the dormant service");

        test_agent::set_up(true);
        after(h, &mut page, 5);
        assert_eq!(test_agent::connects(), connects, "not even once it is up");

        let reports = test_agent::in_process_reports();
        after(h, &mut page, 2);
        assert!(test_agent::in_process_reports() >= reports + 3, "the in-process agent reports without a tick");

        assert_eq!(answer_to_a_kill(h, &mut page), ActionOutcome::Done, "the in-process agent answers");
        assert!(
            matches!(test_agent::in_process_actions().as_slice(), [WindowsAction::Kill { pid: 42 }]),
            "{:?}",
            test_agent::in_process_actions()
        );
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_ping_to_the_lost_service_does_not_end_the_monitor_in_process(h: &mut Harness) {
        start(h, true);
        test_agent::set_elevated(true);
        test_agent::set_slow_ping(true);
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(agent(&page), AgentConnectionState::Connected);

        test_agent::set_up(false);
        after(h, &mut page, 1);
        assert_ne!(agent(&page), AgentConnectionState::Connected);
        h.publish(RunWindowsAgentInProcess).settle();
        assert_eq!(in_process(&page), InProcess::Running);

        after(h, &mut page, 12);
        assert_eq!(test_agent::in_process_starts(), 1, "the in-process connection was never lost");
        assert_eq!(agent(&page), AgentConnectionState::Connected);
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_lost_connection_lets_go_of_a_feed_that_never_answers(h: &mut Harness) {
        start(h, true);
        test_agent::set_silent_events(true);
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        assert_eq!(test_agent::waiting_for_events(), 1);

        test_agent::set_up(false);
        after(h, &mut page, 1);
        assert_ne!(agent(&page), AgentConnectionState::Connected);
        assert_eq!(test_agent::waiting_for_events(), 0, "nothing waits on the lost connection");

        test_agent::set_up(true);
        after(h, &mut page, 4);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        assert_eq!(test_agent::waiting_for_events(), 1, "only the new connection's feed waits");
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_report_the_service_had_not_sent_yet_is_dropped_with_it(h: &mut Harness) {
        start(h, true);
        test_agent::set_elevated(true);
        test_agent::set_late_reports(true);
        test_agent::serve(WindowsReport::default());
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        h.advance(Duration::from_millis(500));
        page.settle();

        h.publish(RunWindowsAgentInProcess).settle();
        assert_eq!(in_process(&page), InProcess::Running);
        after(h, &mut page, 3);

        assert_eq!(test_agent::service_reports(), 0, "nothing from the service once the monitor in process took over");
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn without_admin_rights_the_button_restarts_uniproc_elevated(h: &mut Harness) {
        start(h, false);
        let h = &*h;
        let mut page = mount(h);
        assert!(!page.state::<AgentLinkState>().elevated);

        after(h, &mut page, 5);
        start_in_process(&mut page);

        assert_eq!(test_agent::relaunches(), 1);
        assert_eq!(test_agent::in_process_starts(), 0, "the elevated copy starts it, not this one");
        assert_eq!(test_agent::closes(), 1, "this copy makes way for the elevated one");
        assert_eq!(in_process(&page), InProcess::Elevating);
        assert_eq!(in_process_error(&page), None, "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_refused_elevation_leaves_uniproc_as_it_was(h: &mut Harness) {
        start(h, false);
        test_agent::set_relaunch_refused(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 5);
        start_in_process(&mut page);

        assert_eq!(test_agent::relaunches(), 1);
        assert_eq!(test_agent::closes(), 0);
        assert_eq!(in_process(&page), InProcess::Off);
        assert_eq!(in_process_error(&page), None, "{:#?}", page.tree());
        assert!(splash_shown(&page), "{:#?}", page.tree());

        start_in_process(&mut page);
        assert_eq!(test_agent::relaunches(), 2, "the button stays usable after a refusal");
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn an_elevated_restart_opens_the_monitor_in_process_at_once(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        test_agent::set_asked_at_start(true);
        let h = &*h;
        let mut page = mount(h);
        page.settle();

        assert!(page.state::<AgentLinkState>().elevated);
        assert_eq!(test_agent::in_process_starts(), 1, "no click and no five-second wait");
        assert_eq!(in_process(&page), InProcess::Running);
        assert!(!splash_shown(&page), "{:#?}", page.tree());
        assert_eq!(test_agent::relaunches(), 0);
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_copy_asked_to_start_it_but_not_elevated_does_not_restart_again(h: &mut Harness) {
        start(h, false);
        test_agent::set_asked_at_start(true);
        let h = &*h;
        let mut page = mount(h);
        after(h, &mut page, 1);

        assert_eq!(test_agent::relaunches(), 0);
        assert_eq!(test_agent::closes(), 0);
        assert_eq!(test_agent::in_process_starts(), 0);
        assert_eq!(in_process(&page), InProcess::Off);
    }

    #[guinea::test(iterations = 8, exclusive = "agent")]
    fn a_monitor_in_process_that_will_not_start_hands_back_to_the_service(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        test_agent::set_in_process_fails(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 5);
        start_in_process(&mut page);
        assert_eq!(in_process(&page), InProcess::Failed);
        assert!(splash_shown(&page), "{:#?}", page.tree());

        let connects = test_agent::connects();
        after(h, &mut page, 3);
        assert!(test_agent::connects() > connects, "the service is tried again");

        test_agent::set_up(true);
        after(h, &mut page, 3);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        assert!(!splash_shown(&page), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_service_still_wins_after_the_elevation_was_refused(h: &mut Harness) {
        start(h, false);
        test_agent::set_relaunch_refused(true);
        let h = &*h;
        let mut page = mount(h);

        after(h, &mut page, 5);
        start_in_process(&mut page);
        assert_eq!(in_process(&page), InProcess::Off);

        test_agent::set_up(true);
        after(h, &mut page, 3);
        assert_eq!(agent(&page), AgentConnectionState::Connected);
        assert!(!splash_shown(&page), "{:#?}", page.tree());
    }

    fn open_pane(page: &mut Mounted<'_, Route>) {
        page.dispatch::<SidebarState>().emit(SetOpen(true));
        page.settle();
    }

    fn of_kind<'n>(node: &'n Node, kind: &str) -> Option<&'n Node> {
        if node.kind == kind {
            return Some(node);
        }
        node.children.iter().find_map(|child| of_kind(child, kind))
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_stored_pane_width_out_of_range_is_drawn_inside_it(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        open_pane(&mut page);

        page.dispatch::<SidebarState>().emit(SetWidth(5000));
        page.settle();

        let tree = page.tree();
        let navigation = of_kind(&tree, "NavigationView").unwrap_or_else(|| panic!("{tree:#?}"));
        assert_eq!(
            page.property(navigation.at, PropertyId::OpenPaneLength),
            Some(&PropertyValue::F64(500.0))
        );
    }

    fn tile_shown(page: &Mounted<'_, Route>, chart: SidebarChart) -> bool {
        page.find(ui::SidebarMark::tile(chart)).is_some()
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_hidden_chart_leaves_the_pane_and_comes_back(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        open_pane(&mut page);
        for chart in SidebarChart::ALL {
            assert!(tile_shown(&page, chart), "{chart:?}: {:#?}", page.tree());
        }
        assert!(page.find(ui::SidebarMark::Charts).is_some(), "the menu that picks them");

        page.click(ui::SidebarMark::show(SidebarChart::Disk)).settle();
        page.settle();
        assert!(!tile_shown(&page, SidebarChart::Disk), "{:#?}", page.tree());
        assert!(tile_shown(&page, SidebarChart::Network));
        assert!(!page.state::<SettingsState>().sidebar_charts.shows(SidebarChart::Disk));

        page.click(ui::SidebarMark::show(SidebarChart::Disk)).settle();
        page.settle();
        assert!(tile_shown(&page, SidebarChart::Disk), "{:#?}", page.tree());
        assert!(page.state::<SettingsState>().sidebar_charts.shows(SidebarChart::Disk));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn rate_charts_name_the_top_of_their_scale(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        open_pane(&mut page);
        after(h, &mut page, 1);

        let tree = page.tree();
        let scale = |chart: SidebarChart, top: &str| {
            tree.find(ui::SidebarMark::tile(chart))
                .unwrap_or_else(|| panic!("{chart:?}: {tree:#?}"))
                .find_text(top)
                .is_some()
        };
        assert!(scale(SidebarChart::Disk, "100 KB/s"), "{tree:#?}");
        assert!(scale(SidebarChart::Network, "100 Kbps"), "{tree:#?}");
        assert!(!scale(SidebarChart::Cpu, "100 KB/s"), "a percent chart needs no scale");
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_cpu_chart_names_its_frequency_where_rate_charts_name_their_scale(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        open_pane(&mut page);
        after(h, &mut page, 1);
        h.publish(WindowsReportMessage::Report(std::sync::Arc::new(WindowsReport {
            machine: WindowsMachineStats {
                cpu_current_mhz: 3_800,
                cpu_max_mhz: 2_900,
                ..WindowsMachineStats::default()
            },
            ..WindowsReport::default()
        })))
        .settle();
        page.settle();

        let tree = page.tree();
        let cpu = tree
            .find(ui::SidebarMark::tile(SidebarChart::Cpu))
            .unwrap_or_else(|| panic!("{tree:#?}"));
        fn texts(node: &guinea::winui::harness::Node, out: &mut Vec<String>) {
            out.extend(node.text.as_deref().map(|text| text.replace(['\u{2068}', '\u{2069}'], "")));
            for child in &node.children {
                texts(child, out);
            }
        }
        let mut shown = Vec::new();
        texts(cpu, &mut shown);
        assert!(shown.contains(&"3.8 GHz".to_string()), "{shown:?}");
        assert!(!shown.iter().any(|text| text.contains('/') || text.contains("2.9")), "{shown:?}");
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn disk_and_network_rates_come_from_the_machine_samples(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        open_pane(&mut page);

        let sample = |clock_100ns, bytes| WindowsMachineSample {
            machine: std::sync::Arc::new(WindowsMachineStats {
                disk_read_bytes: bytes,
                net_rx_bytes: bytes / 2,
                ..WindowsMachineStats::default()
            }),
            clock_100ns,
        };
        h.publish(sample(0, 0));
        h.publish(sample(10_000_000, 2 << 20));
        page.settle();

        let tree = page.tree();
        let reads = |chart: SidebarChart, rate: &str| {
            tree.find(ui::SidebarMark::tile(chart))
                .unwrap_or_else(|| panic!("{chart:?}: {tree:#?}"))
                .find_text(rate)
                .is_some()
        };
        assert!(reads(SidebarChart::Disk, "2.0 MB/s"), "{tree:#?}");
        assert!(reads(SidebarChart::Network, "8.4 Mbps"), "{tree:#?}");
    }

    const TICK: u64 = 10_000_000;
    const HOUR: u64 = 3600 * TICK;

    fn a_start() -> WindowsProcessEvents {
        WindowsProcessEvents {
            history_from: Some(1000 * HOUR),
            events: Arc::from([ProcessEvent::Came(ProcessCame {
                instance: ProcessInstance { pid: 20, sequence: 9 },
                at: 1000 * HOUR + 600 * TICK,
                image_path: r"C:\Tools\tool.exe".into(),
                ..ProcessCame::default()
            })]),
            lost: 0,
        }
    }

    fn logged(h: &Harness) -> usize {
        h.act::<ActivityState>(Hover(Some(ProcessInstance { pid: 20, sequence: 9 })))
            .settle();
        usize::from(h.state::<ActivityState>().hovered.is_some())
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn starts_the_service_tells_reach_the_activity_log(h: &mut Harness) {
        start(h, true);
        let h = &*h;
        let mut page = mount(h);
        after(h, &mut page, 1);
        assert_eq!(logged(h), 0);

        test_agent::tell(a_start());
        after(h, &mut page, 1);

        assert_eq!(logged(h), 1);
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn starts_the_monitor_in_process_tells_reach_the_activity_log(h: &mut Harness) {
        start(h, false);
        test_agent::set_elevated(true);
        let h = &*h;
        let mut page = mount(h);
        after(h, &mut page, 5);
        start_in_process(&mut page);

        test_agent::tell(a_start());
        after(h, &mut page, 1);

        assert_eq!(logged(h), 1);
    }
}
