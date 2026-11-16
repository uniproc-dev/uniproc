#[derive(Clone, PartialEq, Debug, guinea::Routable)]
pub enum Route {
    Processes(ProcessesRoute),
    Performance {},
    Activity(ActivityRoute),
    Services(ServicesRoute),
    Wsl {},
    System(SystemRoute),
    Settings(SettingsRoute),
}

#[derive(Default, Clone, PartialEq, Debug, guinea::Routable)]
pub enum SettingsRoute {
    #[default]
    Overview,
    Compact,
}

#[derive(Clone, guinea::prelude::Event)]
pub struct OpenCompactSettings;

#[derive(Default, Clone, PartialEq, Debug, guinea::Routable)]
pub enum ServicesRoute {
    #[default]
    Overview,
    Settings,
}

#[derive(Default, Clone, PartialEq, Debug, guinea::Routable)]
pub enum ProcessesRoute {
    #[default]
    Overview,
    Settings,
}

#[derive(Default, Clone, PartialEq, Debug, guinea::Routable)]
pub enum ActivityRoute {
    #[default]
    Overview,
    Groups,
}

#[derive(Default, Clone, PartialEq, Debug, guinea::Routable)]
pub enum SystemRoute {
    #[default]
    Overview,
    Tools,
}

impl Route {
    pub fn save(&self) -> Option<String> {
        Some(
            match self {
                Self::Processes(ProcessesRoute::Overview) => "Processes",
                Self::Processes(ProcessesRoute::Settings) => "ProcessesSettings",
                Self::Performance {} => "Performance",
                Self::Activity(ActivityRoute::Overview) => "Activity",
                Self::Activity(ActivityRoute::Groups) => "ActivityGroups",
                Self::Services(ServicesRoute::Overview) => "Services",
                Self::Services(ServicesRoute::Settings) => "ServicesSettings",
                Self::Wsl {} => "Wsl",
                Self::System(SystemRoute::Overview) => "System",
                Self::System(SystemRoute::Tools) => "SystemTools",
                Self::Settings(SettingsRoute::Overview) => "Settings",
                Self::Settings(SettingsRoute::Compact) => "CompactSettings",
            }
            .to_owned(),
        )
    }

    pub fn restore(saved: &str) -> Option<Self> {
        Some(match saved {
            "Processes" => Self::Processes(ProcessesRoute::Overview),
            "ProcessesSettings" => Self::Processes(ProcessesRoute::Settings),
            "Performance" => Self::Performance {},
            "Activity" => Self::Activity(ActivityRoute::Overview),
            "ActivityGroups" => Self::Activity(ActivityRoute::Groups),
            "Services" => Self::Services(ServicesRoute::Overview),
            "ServicesSettings" => Self::Services(ServicesRoute::Settings),
            "Wsl" => Self::Wsl {},
            "System" => Self::System(SystemRoute::Overview),
            "SystemTools" => Self::System(SystemRoute::Tools),
            "Settings" => Self::Settings(SettingsRoute::Overview),
            "CompactSettings" => Self::Settings(SettingsRoute::Compact),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use app_contracts::features::agents::{
        AgentStateRequest, WindowsMachineSample, WindowsMachineStats, WindowsProcessStats, WindowsReport,
    };
    use guinea::observability::trace::Point;
    use domain::features::processes::windows_scan::AppWindows;
    use domain::features::processes::ProcessesDeps;
    use guinea::app::Harness;
    use guinea::winui::harness::{Mounted, Node};

    use super::*;
    use crate::layouts::ProcessesArea;
    use crate::pages::{Services, Settings};
    use crate::test_agent;

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn the_window_hook_pauses_page_and_sidebar_views_without_stopping_shared_history(h: &mut Harness) {
        use app_contracts::features::{agents::WindowsReportMessage, metrics::MetricsState};
        use guinea::app::{roots, windows::set_presentation};
        use std::{collections::HashSet, sync::Arc};
        start(h);
        serve("notepad.exe");
        let before: HashSet<_> = roots::opened().into_iter().map(|(id, _)| id).collect();
        let mut app = crate::test_support::mount_application(h, Route::Performance {}).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        app.click(ui::pages::performance::PerformanceMark::MemoryResource).settle();
        let application = h.application_scope();
        let mut opened = roots::opened().into_iter().filter(|(id, scope)| {
            !before.contains(id) && scope.parent() == Some(application)
        });
        let (_, window_scope) = opened.next().expect("MainWindow opened its root");
        assert!(opened.next().is_none());
        for (visible, minimized) in [(true, true), (false, false)] {
            set_presentation(window_scope, visible, minimized);
            app.settle();
            assert!(app.find(ui::pages::performance::PerformanceMark::Details).is_none());
            let update = h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
                machine: WindowsMachineStats { cpu_percent: 77.0, ..Default::default() },
                ..Default::default()
            })));
            update.settle();
            app.settle();
            assert_eq!(app.state::<MetricsState>().cpu_history.ready().unwrap().last().unwrap().1, 77.0);
            assert_eq!(update.chain().points().into_iter().filter(|point| {
                matches!(point, Point::Render { segment, .. } if segment.ends_with("Performance") || segment.ends_with("SidebarCharts"))
            }).count(), 0);
            assert!(app.is_mounted::<crate::pages::Performance>());
            set_presentation(window_scope, true, false);
            app.settle();
            assert!(app.find_text("In use").is_some());
        }
    }

    #[test]
    fn saved_routes_round_trip() {
        for route in [
            Route::Processes(ProcessesRoute::Overview),
            Route::Processes(ProcessesRoute::Settings),
            Route::Performance {},
            Route::Activity(ActivityRoute::Overview),
            Route::Activity(ActivityRoute::Groups),
            Route::Services(crate::routes::ServicesRoute::Overview),
            Route::Services(ServicesRoute::Settings),
            Route::Wsl {},
            Route::System(SystemRoute::Overview),
            Route::System(SystemRoute::Tools),
            Route::Settings(SettingsRoute::Overview),
            Route::Settings(SettingsRoute::Compact),
        ] {
            assert_eq!(Route::restore(&route.save().unwrap()), Some(route));
        }
        assert_eq!(Route::restore(""), None);
        assert_eq!(Route::restore("unknown"), None);
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn nested_deep_links_mount_their_page(h: &mut Harness) {
        start(h);
        for route in [
            Route::Processes(ProcessesRoute::Settings),
            Route::Activity(ActivityRoute::Groups),
            Route::System(SystemRoute::Tools),
            Route::Services(ServicesRoute::Settings),
            Route::Settings(SettingsRoute::Compact),
        ] {
            let mut app = crate::test_support::mount_application(h, route.clone()).unwrap();
            app.settle();
            assert_eq!(app.route(), route);
            assert_eq!(app.is_mounted::<crate::pages::ProcessesSettings>(), matches!(route, Route::Processes(_)));
            assert_eq!(app.is_mounted::<crate::pages::ActivityGroups>(), matches!(route, Route::Activity(_)));
            assert_eq!(app.is_mounted::<crate::pages::SystemTools>(), matches!(route, Route::System(_)));
            assert_eq!(app.is_mounted::<crate::pages::ServicesSettings>(), matches!(route, Route::Services(_)));
            assert_eq!(app.is_mounted::<crate::pages::CompactSettings>(), matches!(route, Route::Settings(SettingsRoute::Compact)));
        }
    }

    fn serve(name: &str) {
        test_agent::serve(WindowsReport {
            processes: vec![WindowsProcessStats { pid: 10, name: name.into(), ..Default::default() }],
            ..Default::default()
        });
    }

    fn says(node: &Node, wanted: &str) -> bool {
        node.text.as_deref() == Some(wanted) || node.children.iter().any(|child| says(child, wanted))
    }

    fn listed(app: &mut Mounted<'_, Route>, name: &str) -> bool {
        app.items().iter().any(|item| says(item, name))
    }

    fn start(h: &mut Harness) -> amethystate::Store {
        test_agent::reset(true);
        h.app(|app| crate::app::with_fakes(app, crate::platform::PlatformDeps {
            processes: ProcessesDeps {
                windows: AppWindows::default,
                shell: |_| {},
            },
            agent_link: test_agent::agent_link(),
            ..Default::default()
        })).unwrap()
    }

    fn sample(clock_100ns: u64) -> WindowsMachineSample {
        WindowsMachineSample {
            machine: std::sync::Arc::new(WindowsMachineStats::default()),
            clock_100ns,
        }
    }

    #[guinea::test(iterations = 1, exclusive = "agent")]
    #[ignore = "manual Activity navigation timing; UNIPROC_ACTIVITY_PROBE_EVENTS selects history size"]
    fn activity_navigation_probe(h: &mut Harness) {
        use app_contracts::features::activity::{ActivityState, ShowSeries};
        use app_contracts::features::agents::{ProcessCame, ProcessEvent, ProcessInstance, WindowsProcessEvents};
        use std::sync::Arc;
        use std::time::Instant;
        use guinea::prelude::Load;
        start(h);
        let h = &*h;
        let count = std::env::var("UNIPROC_ACTIVITY_PROBE_EVENTS").ok().and_then(|value| value.parse::<u32>().ok()).unwrap_or(10_000);
        let mut app = crate::test_support::mount_application(h, Route::Settings(SettingsRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        h.dispatch::<ActivityState>().emit(ShowSeries(false));
        h.settled();
        let now = (domain::features::activity::ActivityDeps::default().now)();
        let events: Vec<_> = (0..count).map(|index| ProcessEvent::Came(ProcessCame {
            instance: ProcessInstance { pid: 10_000 + index, sequence: 1 },
            at: now - 10_000_000 - u64::from(index % 180) * 10_000_000,
            image_path: format!(r"C:\Activity Fixture\process-{index}.exe").into(),
            ..Default::default()
        })).collect();
        let seed = Instant::now();
        h.publish(WindowsProcessEvents { events: Arc::from(events), ..Default::default() }).settle();
        println!("ACTIVITY_PROBE seed events={count} wall_ms={:.3}", seed.elapsed().as_secs_f64() * 1000.0);
        fn nodes(node: &Node) -> usize { 1 + node.children.iter().map(nodes).sum::<usize>() }
        for visit in 0..4 {
            let entered = Instant::now();
            let navigation = app.navigate(Route::Activity(ActivityRoute::Overview));
            app.settle();
            let elapsed = entered.elapsed();
            let tree = app.tree();
            let state = h.state::<ActivityState>();
            let (rows, dots) = match &state.view {
                Load::Ready(view) => (view.rows.len(), view.scatter.dots().count()),
                _ => (0, 0),
            };
            let renders = navigation.chain().points().into_iter().filter(|point| matches!(point,
                Point::Render { segment, .. } if segment.ends_with("Activity"))).count();
            println!("ACTIVITY_PROBE visit={visit} events={count} harness_ms={:.3} rows={rows} dots={dots} nodes={} activity_renders={renders}", elapsed.as_secs_f64() * 1000.0, nodes(&tree));
            app.navigate(Route::Settings(SettingsRoute::Overview));
            app.settle();
        }
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_machine_sample_redraws_the_sidebar_charts_and_not_the_shell_or_the_page(h: &mut Harness) {
        start(h);
        let h = &*h;
        serve("notepad.exe");
        let mut app = crate::test_support::mount_application(h, Route::Services(crate::routes::ServicesRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();

        h.publish(sample(0)).settle();
        app.settle();
        let act = h.publish(sample(10_000_000));
        act.settle();
        app.settle();
        let drawn: Vec<&str> = act
            .chain()
            .points()
            .into_iter()
            .filter_map(|point| match point {
                Point::Render { segment, .. } => Some(*segment),
                _ => None,
            })
            .collect();

        assert!(drawn.iter().any(|segment| segment.ends_with("SidebarCharts")), "{drawn:?}");
        assert!(!drawn.iter().any(|segment| segment.ends_with("Shell")), "{drawn:?}");
        assert!(!drawn.iter().any(|segment| segment.ends_with("Services")), "{drawn:?}");
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_page_left_with_a_redraw_pending_is_not_drawn_again(h: &mut Harness) {
        start(h);
        let h = &*h;
        serve("notepad.exe");
        let mut app = crate::test_support::mount_application(h, Route::Services(crate::routes::ServicesRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        serve("calc.exe");
        h.advance(Duration::from_secs(1));

        let left = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            app.navigate(Route::Settings(SettingsRoute::Overview));
            app.settle();
        }));

        assert!(left.is_ok(), "leaving Services with a redraw pending panicked");
        assert!(app.is_mounted::<Settings>());
        assert!(!app.is_mounted::<Services>());
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn a_press_that_leaves_activity_does_not_reach_the_page_it_left(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut app = crate::test_support::mount_application(h, Route::Activity(ActivityRoute::Overview)).unwrap();
        app.settle();

        let left = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            h.publish(app_contracts::features::window::PressedAway);
            app.navigate(Route::Services(crate::routes::ServicesRoute::Overview));
            app.settle();
        }));

        assert!(left.is_ok(), "a press away that left Activity panicked");
        assert!(app.is_mounted::<Services>());
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn processes_come_back_as_they_were_left_and_catch_up_after(h: &mut Harness) {
        start(h);
        let h = &*h;
        serve("notepad.exe");
        let mut app = crate::test_support::mount_application(h, Route::Processes(ProcessesRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        assert!(listed(&mut app, "notepad.exe"), "{:#?}", app.tree());

        app.navigate(Route::Services(crate::routes::ServicesRoute::Overview));
        assert!(!app.is_mounted::<ProcessesArea>());
        serve("calc.exe");
        h.advance(Duration::from_secs(1));
        app.settle();

        let back = app.navigate(Route::Processes(ProcessesRoute::Overview));
        assert!(back.chain().published::<AgentStateRequest>(), "{:#?}", back.chain());
        assert!(listed(&mut app, "notepad.exe"), "kept rows show at once: {:#?}", app.tree());
        assert!(!listed(&mut app, "calc.exe"), "a report sent while asleep is not applied");

        h.advance(Duration::from_secs(1));
        app.settle();
        assert!(listed(&mut app, "calc.exe"), "{:#?}", app.tree());
    }
    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn remembering_the_route_does_not_redraw_the_window(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        serve("notepad.exe");
        let mut app = crate::test_support::mount_application(h, Route::Services(crate::routes::ServicesRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        for route in [Route::Processes(ProcessesRoute::Overview), Route::Performance {}, Route::Settings(SettingsRoute::Overview), Route::Services(crate::routes::ServicesRoute::Overview)] {
            let navigation = app.navigate(route);
            navigation.settle();
            app.settle();
            let renders = navigation.chain().points().into_iter().filter_map(|point| match point {
                Point::Render { segment, .. } => Some(*segment), _ => None,
            }).collect::<Vec<_>>();
            assert!(renders.iter().any(|segment| segment.ends_with("::Shell")), "{renders:?}");
            assert!(!renders.iter().any(|segment| segment.ends_with("::MainWindow")), "{renders:?}");
        }
        use guinea_plugin_store::StoreAccess;
        let settings = store.try_settings::<domain::features::settings::settings::GeneralSettings>().unwrap();
        settings.start_page().set(app_contracts::features::settings::StartPage::LastOpened.id().to_string());
        assert_eq!(crate::route_memory::restore(&store).unwrap(), Route::Services(crate::routes::ServicesRoute::Overview));
        app.navigate(Route::Settings(SettingsRoute::Overview)).settle();
        app.settle();
        assert_eq!(crate::route_memory::restore(&store).unwrap(), Route::Services(crate::routes::ServicesRoute::Overview));
        app.navigate(Route::Settings(SettingsRoute::Compact)).settle();
        app.settle();
        assert_eq!(crate::route_memory::restore(&store).unwrap(), Route::Services(crate::routes::ServicesRoute::Overview));
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn activity_keeps_expanded_rows_and_catches_up_when_returning(h: &mut Harness) {
        use app_contracts::features::activity::{ActivityState, ShowSeries};
        use app_contracts::features::agents::{ProcessCame, ProcessEvent, ProcessInstance, WindowsProcessEvents};
        use guinea::prelude::Load;
        use std::sync::Arc;
        use ui::pages::activity::ActivityMark;
        start(h);
        let h = &*h;
        let mut app = crate::test_support::mount_application(h, Route::Activity(ActivityRoute::Overview)).unwrap();
        h.advance(Duration::from_secs(1));
        app.settle();
        h.dispatch::<ActivityState>().emit(ShowSeries(false));
        app.settle();
        let now = (domain::features::activity::ActivityDeps::default().now)();
        let event = |pid| ProcessEvent::Came(ProcessCame {
            instance: ProcessInstance { pid, sequence: 1 },
            at: now - 10_000_000,
            image_path: format!(r"C:\Activity Fixture\process-{pid}.exe").into(),
            command_line: format!("process-{pid}.exe --sample").into(),
            ..Default::default()
        });
        h.publish(WindowsProcessEvents { events: Arc::from([event(120_001)]), ..Default::default() }).settle();
        h.advance(Duration::from_secs(1));
        app.settle();
        app.item(0).click(ActivityMark::Row).settle();
        app.settle();
        assert!(app.items().iter().any(|item| item.find(ActivityMark::Facts).is_some()));
        app.navigate(Route::Settings(SettingsRoute::Overview)).settle();
        app.settle();
        h.publish(WindowsProcessEvents { events: Arc::from([event(120_002)]), ..Default::default() }).settle();
        h.advance(Duration::from_secs(6));
        app.settle();
        assert!(matches!(&h.state::<ActivityState>().view, Load::Ready(view) if view.rows.len() == 1), "hidden view: {:?}", h.state::<ActivityState>().view);
        app.navigate(Route::Activity(ActivityRoute::Overview)).settle();
        app.settle();
        assert!(matches!(&h.state::<ActivityState>().view, Load::Ready(view) if view.rows.len() == 2));
        assert!(app.items().iter().any(|item| item.find(ActivityMark::Facts).is_some()));
    }

}
