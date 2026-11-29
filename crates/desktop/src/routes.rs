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
    use std::cell::Cell;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use app_contracts::features::activity::{ActivityState, ShowSeries};
    use app_contracts::features::agents::{
        AgentStateRequest, ProcessCame, ProcessEvent, ProcessInstance, WindowsProcessEvents,
        WindowsProcessStats, WindowsReport, WindowsReportMessage,
    };
    use app_contracts::features::processes::ProcessesState;
    use app_contracts::features::settings::StartPage;
    use domain::features::activity::{ActivityDeps, ActivityFeature, ActivityWatchFeature};
    use domain::features::processes::{ProcessesDeps, ProcessesFeature, windows_scan::AppWindows};
    use domain::features::settings::settings::GeneralSettings;
    use guinea::app::{Harness, Segment};
    use guinea_plugin_store::StoreAccess;

    use super::*;
    use crate::{route_memory, test_support};

    #[test]
    fn saved_routes_round_trip() {
        for route in [
            Route::Processes(ProcessesRoute::Overview),
            Route::Processes(ProcessesRoute::Settings),
            Route::Performance {},
            Route::Activity(ActivityRoute::Overview),
            Route::Activity(ActivityRoute::Groups),
            Route::Services(ServicesRoute::Overview),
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

    #[guinea::test(iterations = 4)]
    fn visiting_settings_does_not_replace_the_remembered_route(h: &mut Harness) {
        let store = test_support::install(h);
        let saved = route_memory::open(&store).unwrap();
        store
            .try_settings::<GeneralSettings>()
            .unwrap()
            .start_page()
            .set(StartPage::LastOpened.id().to_owned());
        for route in [
            Route::Processes(ProcessesRoute::Overview),
            Route::Performance {},
            Route::Services(ServicesRoute::Overview),
        ] {
            route_memory::remember(&saved, &route);
            assert_eq!(route_memory::restore(&store).unwrap(), route);
        }
        for settings in [SettingsRoute::Overview, SettingsRoute::Compact] {
            route_memory::remember(&saved, &Route::Settings(settings));
            assert_eq!(
                route_memory::restore(&store).unwrap(),
                Route::Services(ServicesRoute::Overview)
            );
        }
    }

    #[guinea::test(iterations = 4)]
    fn processes_hold_their_rows_while_asleep_and_request_current_state_on_wake(h: &mut Harness) {
        test_support::install(h);
        let requested = std::rc::Rc::new(Cell::new(0));
        let count = requested.clone();
        let _subscription = h
            .bus()
            .subscribe_fn(move |_: AgentStateRequest| count.set(count.get() + 1));
        let area = h.child();
        area.install::<ProcessesFeature>(&ProcessesDeps {
            windows: AppWindows::default,
            shell: |_| {},
        })
        .unwrap();
        h.settled();

        let send = |name: &str| {
            h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
                processes: vec![WindowsProcessStats {
                    pid: 10,
                    name: name.into(),
                    ..Default::default()
                }],
                ..Default::default()
            })))
            .settle();
        };
        let assert_row = |name: &str| {
            let state = area.state::<ProcessesState>();
            let names: Vec<_> = state.rows().iter().map(|row| row.name.as_ref()).collect();
            assert_eq!(names, [name]);
        };

        send("notepad.exe");
        assert_row("notepad.exe");
        let before_sleep = requested.get();

        area.scope().sleep();
        send("calc.exe");
        assert_row("notepad.exe");

        area.scope().wake();
        h.settled();
        assert_eq!(requested.get(), before_sleep + 1);
        assert_row("notepad.exe");

        send("calc.exe");
        assert_row("calc.exe");
    }

    const SECOND: u64 = 10_000_000;

    fn start_activity(h: &mut Harness) {
        test_support::install(h);
        h.app(|app| app.install::<ActivityFeature>()).unwrap();
        h.act::<ActivityState>(ShowSeries(false)).settle();
    }

    fn watch_activity(h: &Harness) -> Segment<'_> {
        let area = h.child();
        area.install::<ActivityWatchFeature>(&()).unwrap();
        h.settled();
        area
    }

    fn event(now: u64, index: u32) -> ProcessEvent {
        ProcessEvent::Came(ProcessCame {
            instance: ProcessInstance {
                pid: 10_000 + index,
                sequence: 1,
            },
            at: now - SECOND - u64::from(index % 180) * SECOND,
            image_path: format!(r"C:\Activity Fixture\process-{index}.exe").into(),
            command_line: format!("process-{index}.exe --sample").into(),
            ..Default::default()
        })
    }

    fn tell(h: &Harness, events: Vec<ProcessEvent>) {
        h.publish(WindowsProcessEvents {
            events: events.into(),
            ..Default::default()
        })
        .settle();
    }

    #[guinea::test(iterations = 4)]
    fn activity_flushes_the_missed_events_when_its_scope_wakes(h: &mut Harness) {
        start_activity(h);
        let area = watch_activity(h);
        let now = (ActivityDeps::default().now)();
        tell(h, vec![event(now, 1)]);
        h.advance(Duration::from_secs(1));
        let before = h.state::<ActivityState>();
        assert_eq!(before.view.ready().unwrap().rows.len(), 1);

        area.scope().sleep();
        tell(h, vec![event(now, 2)]);
        h.advance(Duration::from_secs(6));
        assert_eq!(h.state::<ActivityState>().view, before.view);

        area.scope().wake();
        h.settled();
        let restored = h.state::<ActivityState>();
        assert_eq!(restored.view.ready().unwrap().rows.len(), 2);
    }

    #[guinea::test(iterations = 1)]
    #[ignore = "manual Activity projection timing; UNIPROC_ACTIVITY_PROBE_EVENTS selects history size"]
    fn activity_navigation_probe(h: &mut Harness) {
        start_activity(h);
        let count = std::env::var("UNIPROC_ACTIVITY_PROBE_EVENTS")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(10_000);
        let now = (ActivityDeps::default().now)();
        let events = (0..count).map(|index| event(now, index)).collect();
        let seed = Instant::now();
        tell(h, events);
        println!(
            "ACTIVITY_PROBE seed events={count} wall_ms={:.3}",
            seed.elapsed().as_secs_f64() * 1000.0
        );

        let first = Instant::now();
        let area = watch_activity(h);
        let mut elapsed = first.elapsed();
        for visit in 0..4 {
            let state = h.state::<ActivityState>();
            let view = state
                .view
                .ready()
                .expect("Activity has projected its history");
            let (rows, dots) = (view.rows.len(), view.scatter.dots().count());
            println!(
                "ACTIVITY_PROBE visit={visit} events={count} projection_ms={:.3} rows={rows} dots={dots}",
                elapsed.as_secs_f64() * 1000.0
            );
            if visit < 3 {
                area.scope().sleep();
                let entered = Instant::now();
                area.scope().wake();
                h.settled();
                elapsed = entered.elapsed();
            }
        }
    }
}
