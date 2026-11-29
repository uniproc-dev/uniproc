use super::*;
use app_contracts::features::agents::{
    ActionOutcome, WindowsAction, WindowsActionRequest, WindowsMachineStats, WindowsProcessStats,
    WindowsProcessorStats, WindowsReport, WindowsReportMessage,
};
use domain::platform::shell::ShellRequest;
use guinea::app::Harness;
use guinea_plugin_store::StoreAccess;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! { static SHELL: RefCell<Vec<ShellRequest>> = const { RefCell::new(Vec::new()) }; }

fn shell(request: ShellRequest) {
    SHELL.with_borrow_mut(|calls| calls.push(request));
}

fn report() -> WindowsReport {
    WindowsReport {
        machine: WindowsMachineStats {
            cpu_percent: 30.0,
            processors: vec![WindowsProcessorStats::default(); 4].into(),
            ..Default::default()
        },
        processes: [
            (10, "C:\\fixture\\worker.exe", false),
            (11, "c:\\FIXTURE\\WORKER.EXE", false),
            (12, "C:\\other\\worker.exe", false),
            (13, "C:\\fixture\\worker.exe", true),
        ]
        .into_iter()
        .map(|(pid, path, kernel)| WindowsProcessStats {
            pid,
            name: "worker.exe".into(),
            image_path: path.into(),
            cpu_percent: 5.0,
            is_kernel_process: kernel,
            ..Default::default()
        })
        .collect(),
        ..Default::default()
    }
}

fn install_participant_actor(h: &mut Harness) -> amethystate::Store {
    use crate::platform::{Platform, PlatformDeps};
    use domain::features::processes::{ParticipantProcessesFeature, ProcessesDeps};
    use guinea_plugin_store::{StoreConfig, StorePlugin};

    SHELL.with_borrow_mut(Vec::clear);
    h.app(|app| {
        app.plugin::<Platform>(PlatformDeps {
            processes: ProcessesDeps {
                windows: domain::features::processes::windows_scan::AppWindows::default,
                shell,
            },
            ..Default::default()
        })?;
        let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
        app.install::<ParticipantProcessesFeature>()?;
        Ok(store)
    })
    .unwrap()
}

fn worker_menu() -> ParticipantMenu {
    ParticipantMenu::new(
        "worker.exe".into(),
        "C:\\fixture\\worker.exe".into(),
        40.0,
        60.0,
    )
}

#[guinea::test(iterations = 4)]
fn participant_commands_only_target_eligible_instances_of_the_executable(h: &mut Harness) {
    use app_contracts::features::agents::ProcessPriority;

    let store = install_participant_actor(h);
    let pins = crate::pages::processes::open_settings(&store).unwrap().pins;
    h.publish(WindowsReportMessage::Report(Arc::new(report())))
        .settle();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let calls = asked.clone();
    let _service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
        calls.borrow_mut().push(action);
        ActionOutcome::Done
    });

    let menu = worker_menu();
    let dispatch = h.dispatch::<ParticipantFailure>();
    let state = h.state::<ParticipantProcesses>();
    execute(
        &menu,
        MenuCommand::Group(GroupCommand::Suspend),
        &state,
        &dispatch,
        &pins,
    );
    h.settled();
    let mut suspended: Vec<_> = asked
        .borrow_mut()
        .drain(..)
        .map(|action| match action {
            WindowsAction::Suspend { pid } => pid,
            other => panic!("{other:?}"),
        })
        .collect();
    suspended.sort_unstable();
    assert_eq!(suspended, [10, 11]);

    execute(
        &menu,
        MenuCommand::Process(
            app_contracts::features::processes::ProcessCommand::Priority(ProcessPriority::High),
        ),
        &state,
        &dispatch,
        &pins,
    );
    h.settled();
    let mut prioritized: Vec<_> = asked
        .borrow()
        .iter()
        .map(|action| match action {
            WindowsAction::SetPriority {
                pid,
                priority: ProcessPriority::High,
            } => *pid,
            other => panic!("{other:?}"),
        })
        .collect();
    prioritized.sort_unstable();
    assert_eq!(prioritized, [10, 11]);
}

#[guinea::test(iterations = 4)]
fn exited_participant_resolves_file_actions_and_pins_by_image_without_reused_pid(h: &mut Harness) {
    use app_contracts::features::processes::ProcessCommand;

    let store = install_participant_actor(h);
    let pins = crate::pages::processes::open_settings(&store).unwrap().pins;
    let settings = store
        .try_settings::<domain::features::processes::settings::ProcessesSettings>()
        .unwrap();
    let mut exited = report();
    exited.processes.retain(|row| row.pid == 12);
    exited.processes.push(WindowsProcessStats {
        pid: 10,
        name: "unrelated.exe".into(),
        image_path: "C:\\unrelated.exe".into(),
        ..Default::default()
    });
    h.publish(WindowsReportMessage::Report(Arc::new(exited)))
        .settle();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let calls = asked.clone();
    let _service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
        calls.borrow_mut().push(action);
        ActionOutcome::Done
    });

    let menu = worker_menu();
    let dispatch = h.dispatch::<ParticipantFailure>();
    let state = h.state::<ParticipantProcesses>();
    assert!(members(&menu, &state).is_empty());
    execute(
        &menu,
        MenuCommand::Process(ProcessCommand::Properties),
        &state,
        &dispatch,
        &pins,
    );
    h.settled();
    assert!(asked.borrow().is_empty());
    SHELL.with_borrow(|calls| assert!(matches!(calls.as_slice(),
        [ShellRequest::FileProperties(path)] if path.eq_ignore_ascii_case("C:\\fixture\\worker.exe"))));

    let key = "worker.exe".to_string();
    execute(&menu, MenuCommand::TogglePin, &state, &dispatch, &pins);
    assert!(settings.grouping().pins().get(&key).is_some());
    assert!(pinned(&menu, &pins));
    execute(&menu, MenuCommand::TogglePin, &state, &dispatch, &pins);
    assert!(settings.grouping().pins().get(&key).is_none());
    assert!(!pinned(&menu, &pins));
}

#[guinea::test(iterations = 4)]
fn denied_participant_end_and_deactivation_preserve_the_selected_period(h: &mut Harness) {
    use app_contracts::features::metrics::MetricsHistorySample;
    use app_contracts::features::process_chart::{CpuPeriod, ProcessChartState, SelectCpuPeriod};
    use app_contracts::features::window::Deactivated;
    use domain::features::process_chart::ProcessChartFeature;
    use std::cell::Cell;

    let store = install_participant_actor(h);
    h.app(|app| app.install::<ProcessChartFeature>()).unwrap();
    let pins = crate::pages::processes::open_settings(&store).unwrap().pins;
    let mut single = report();
    single.processes.retain(|row| row.pid == 10);
    let single = Arc::new(single);
    h.publish(WindowsReportMessage::Report(single.clone()))
        .settle();
    let period = CpuPeriod {
        from: 1_000,
        to: 2_000,
    };
    for at in [period.from, period.to] {
        h.publish(MetricsHistorySample::Report {
            at,
            report: single.clone(),
        })
        .settle();
    }
    h.act::<ProcessChartState>(SelectCpuPeriod(Some(period)))
        .settle();
    h.settled();
    assert_eq!(
        h.state::<ProcessChartState>().composition.period,
        Some(period)
    );
    let asked = Rc::new(RefCell::new(Vec::new()));
    let calls = asked.clone();
    let _service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
        calls.borrow_mut().push(action);
        ActionOutcome::Denied
    });

    let menu = worker_menu();
    let state = h.state::<ParticipantProcesses>();
    let dispatch = h.dispatch::<ParticipantFailure>();
    execute(&menu, MenuCommand::EndTask, &state, &dispatch, &pins);
    h.settled();
    assert_eq!(*asked.borrow(), [WindowsAction::Kill { pid: 10 }]);
    let feedback = h.state::<ParticipantFailure>();
    let failure = feedback.0.as_ref().unwrap();
    assert_eq!(failure.action, WindowsAction::Kill { pid: 10 });
    assert_eq!(failure.outcome, ActionOutcome::Denied);
    assert_eq!(
        h.state::<ProcessChartState>().composition.period,
        Some(period)
    );

    // Use the same dismissal subscription as Cpu. Popup animation requires XAML.
    let dismissed = Rc::new(Cell::new(false));
    let close = dismissed.clone();
    let _table_events = crate::table_events::subscribe(
        h.bus(),
        Some(Callback::new(move |()| close.set(true))),
        None,
    );
    h.publish(Deactivated).settle();
    assert!(dismissed.get());
    let chart = h.state::<ProcessChartState>();
    assert_eq!(chart.selected_period, Some(period));
    assert_eq!(chart.composition.period, Some(period));
}
