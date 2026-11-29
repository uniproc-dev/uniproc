use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use app_contracts::features::agents::{
    ActionOutcome, AgentConnectionState, EnvironmentKind, LinuxEnvironmentInfo, LinuxProcessStats,
    ProcessPriority, RemoteScan, RemoteScanResult, SignatureStatus, WindowsAction,
    WindowsActionRequest, WindowsProcessStats, WindowsReport, WindowsReportMessage,
};
use app_contracts::features::processes::{
    DismissFailure, GroupCommand, ProcessColumn, ProcessCommand, ProcessesState, RunGroupCommand,
    RunNewTask, RunProcessCommand, RunProcessesCommand, Select, SelectLinux, SelectMany, Sort,
    Terminate,
};
use app_contracts::features::window::{PressedAway, SetWindowPresented, WindowPresentationState};
use domain::features::processes::{ProcessesDeps, ProcessesFeature, windows_scan::AppWindows};
use domain::features::window_presentation::{
    ApplicationPresentationPlugin, WindowPresentationFeature, WindowPresentationSource,
};
use domain::platform::shell::ShellRequest;
use guinea::actor::event_bus::RpcRequest;
use guinea::app::Harness;

#[path = "../src/pages/processes/retained_table.rs"]
mod retained_table;

const NOTEPAD: u32 = 10;
const NOTEPAD_PATH: &str = r"C:\Windows\notepad.exe";
const CHROME: [u32; 3] = [21, 22, 23];
const SVCHOST: u32 = 30;
const CMD: u32 = 40;
const CONHOST: u32 = 41;
const IDLE: u32 = 50;
const BROKER: u32 = 60;
const VM: u32 = 70;

thread_local! {
    static SHELL: RefCell<Vec<ShellRequest>> = const { RefCell::new(Vec::new()) };
}

fn start_actor(h: &Harness) {
    SHELL.with_borrow_mut(Vec::clear);
    h.install::<ProcessesFeature>(&ProcessesDeps {
        windows: || {
            let mut windows = AppWindows::default();
            windows.add(NOTEPAD, 0, "Untitled - Notepad".into());
            windows
        },
        shell: |request| SHELL.with_borrow_mut(|requests| requests.push(request)),
    })
    .unwrap();
    report(h, machine());
}

fn shell_requests() -> Vec<ShellRequest> {
    SHELL.with_borrow(Clone::clone)
}

fn fake_service(h: &Harness) -> (impl Sized, Rc<RefCell<Vec<WindowsAction>>>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = asked.clone();
    let service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
        heard.borrow_mut().push(action);
        ActionOutcome::Done
    });
    (service, asked)
}

fn report(h: &Harness, processes: Vec<WindowsProcessStats>) {
    h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
        processes,
        ..Default::default()
    })))
    .settle();
}

fn process(pid: u32, name: &str, cpu: f32) -> WindowsProcessStats {
    WindowsProcessStats {
        pid,
        name: name.into(),
        cpu_percent: cpu,
        private_working_set_bytes: 1_024_000 * u64::from(pid),
        signature: SignatureStatus::ThirdParty,
        ..Default::default()
    }
}

fn machine() -> Vec<WindowsProcessStats> {
    let mut svchost = process(SVCHOST, "svchost.exe", 0.5);
    svchost.is_service = true;
    svchost.signature = SignatureStatus::Microsoft;
    let mut cmd = process(CMD, "cmd.exe", 0.2);
    cmd.console_host_pid = CONHOST;
    let mut conhost = process(CONHOST, "conhost.exe", 0.1);
    conhost.parent_pid = CMD;
    let mut broker = process(BROKER, "RuntimeBroker.exe", 0.3);
    broker.signature = SignatureStatus::Microsoft;

    let mut notepad = process(NOTEPAD, "notepad.exe", 5.0);
    notepad.image_path = NOTEPAD_PATH.into();

    vec![
        broker,
        notepad,
        process(CHROME[0], "chrome.exe", 3.0),
        process(CHROME[1], "chrome.exe", 2.0),
        process(CHROME[2], "chrome.exe", 1.0),
        svchost,
        cmd,
        conhost,
        process(IDLE, "idle.exe", 0.0),
    ]
}

fn without(gone: &[u32]) -> Vec<WindowsProcessStats> {
    machine()
        .into_iter()
        .filter(|p| !gone.contains(&p.pid))
        .collect()
}

const KERNEL: u32 = 4;

fn with_kernel() -> Vec<WindowsProcessStats> {
    let mut system = process(KERNEL, "System", 0.4);
    system.is_kernel_process = true;
    system.signature = SignatureStatus::Microsoft;
    let mut rows = machine();
    rows.push(system);
    rows
}

fn with_vm() -> Vec<WindowsProcessStats> {
    let mut rows = machine();
    rows.push(process(VM, "vmmemWSL", 1.5));
    rows
}

fn linux(global_pid: u32, local_pid: u32, mnt_ns: u64, name: &str) -> LinuxProcessStats {
    LinuxProcessStats {
        global_pid,
        local_pid,
        mnt_ns,
        pid_ns: 1,
        name: name.into(),
        ..Default::default()
    }
}

fn mounts(mnt_ns: u64, kind: EnvironmentKind, name: &str) -> LinuxEnvironmentInfo {
    LinuxEnvironmentInfo {
        mnt_ns,
        pid_ns: 1,
        kind,
        name: name.into(),
    }
}

fn linux_report(h: &Harness) {
    h.publish(RemoteScanResult::Scan(RemoteScan {
        schema_id: "wsl",
        processes: vec![
            linux(NOTEPAD, 1, 1, "init"),
            linux(90, 2, 1, "bash"),
            linux(95, 3, 2, "cupsd"),
        ],
        machine: Default::default(),
        environments: vec![
            mounts(2, EnvironmentKind::Unknown, ""),
            mounts(1, EnvironmentKind::CurrentDistro, "Ubuntu"),
        ],
        docker_containers: Vec::new(),
    }))
    .settle();
}

fn selected_pids(h: &Harness) -> Vec<u32> {
    let mut pids = h.state::<ProcessesState>().selected_pids.clone();
    pids.sort_unstable();
    pids
}

#[guinea::test(iterations = 32)]
fn the_latest_report_wins_when_two_arrive_before_settlement(h: &mut Harness) {
    start_actor(h);
    assert!(
        h.state::<ProcessesState>()
            .rows()
            .iter()
            .any(|row| row.pid == NOTEPAD)
    );

    let message = |processes| {
        WindowsReportMessage::Report(Arc::new(WindowsReport {
            processes,
            ..Default::default()
        }))
    };
    h.publish(message(without(&[IDLE])));
    h.publish(message(without(&[IDLE, NOTEPAD]))).settle();

    let state = h.state::<ProcessesState>();
    assert!(state.rows().iter().any(|row| row.pid == CMD));
    assert!(
        !state
            .rows()
            .iter()
            .any(|row| row.pid == NOTEPAD || row.pid == IDLE)
    );
}

#[guinea::test(iterations = 4)]
fn run_new_task_requests_the_shell_without_a_selection(h: &mut Harness) {
    start_actor(h);
    assert_eq!(h.state::<ProcessesState>().selected, None);

    h.act::<ProcessesState>(RunNewTask).settle();

    assert_eq!(shell_requests(), [ShellRequest::RunNewTask]);
}

#[guinea::test(iterations = 4)]
fn selected_processes_get_each_command_and_protected_processes_are_skipped(h: &mut Harness) {
    start_actor(h);
    let (_service, asked) = fake_service(h);
    let targets = [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]];
    h.act::<ProcessesState>(SelectMany {
        pids: targets.to_vec(),
        primary: Some(NOTEPAD),
        linux_pids: Vec::new(),
        primary_linux: None,
    })
    .settle();

    let assert_actions = |expected: Vec<WindowsAction>| {
        let mut actual = asked.take();
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for action in expected {
            let index = actual
                .iter()
                .position(|sent| *sent == action)
                .unwrap_or_else(|| panic!("missing {action:?}; remaining {actual:?}"));
            actual.swap_remove(index);
        }
    };
    h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::Suspend))
        .settle();
    assert_actions(targets.map(|pid| WindowsAction::Suspend { pid }).to_vec());
    h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::Priority(
        ProcessPriority::High,
    )))
    .settle();
    assert_actions(
        targets
            .map(|pid| WindowsAction::SetPriority {
                pid,
                priority: ProcessPriority::High,
            })
            .to_vec(),
    );
    h.act::<ProcessesState>(Terminate);
    h.settled();
    assert_actions(targets.map(|pid| WindowsAction::Kill { pid }).to_vec());

    let monitor = std::process::id();
    let mut protected = with_kernel();
    protected.push(process(monitor, "uniproc.exe", 0.1));
    report(h, protected);
    h.act::<ProcessesState>(SelectMany {
        pids: vec![NOTEPAD, NOTEPAD, KERNEL, monitor],
        primary: Some(NOTEPAD),
        linux_pids: Vec::new(),
        primary_linux: None,
    })
    .settle();
    h.act::<ProcessesState>(Terminate);
    h.settled();
    assert_actions(vec![WindowsAction::Kill { pid: NOTEPAD }]);
}

#[guinea::test(iterations = 4)]
fn file_actions_reach_each_selected_process_even_with_repeated_image_paths(h: &mut Harness) {
    start_actor(h);
    const CHROME_PATH: &str = r"C:\Apps\chrome.exe";
    let mut processes = machine();
    for process in &mut processes {
        if CHROME.contains(&process.pid) {
            process.image_path = CHROME_PATH.into();
        }
    }
    report(h, processes);
    h.act::<ProcessesState>(SelectMany {
        pids: std::iter::once(NOTEPAD).chain(CHROME).collect(),
        primary: Some(NOTEPAD),
        linux_pids: Vec::new(),
        primary_linux: None,
    })
    .settle();

    for command in [
        ProcessCommand::OpenFileLocation,
        ProcessCommand::SearchOnline,
        ProcessCommand::Properties,
    ] {
        h.act::<ProcessesState>(RunProcessCommand(command)).settle();
    }
    let mut remaining = shell_requests();
    for (path, name) in [
        (NOTEPAD_PATH, "notepad.exe"),
        (CHROME_PATH, "chrome.exe"),
        (CHROME_PATH, "chrome.exe"),
        (CHROME_PATH, "chrome.exe"),
    ] {
        for expected in [
            ShellRequest::RevealFile(path.into()),
            ShellRequest::SearchOnline(name.into()),
            ShellRequest::FileProperties(path.into()),
        ] {
            let index = remaining
                .iter()
                .position(|request| *request == expected)
                .unwrap_or_else(|| panic!("missing {expected:?}; remaining {remaining:?}"));
            remaining.swap_remove(index);
        }
    }
    assert!(remaining.is_empty(), "unexpected requests: {remaining:?}");
}

#[guinea::test(iterations = 4)]
fn an_individually_selected_kernel_or_monitor_process_rejects_commands(h: &mut Harness) {
    use app_contracts::features::agents::WindowsServiceStats;
    use domain::features::agents::providers::windows::SERVICE_NAME;

    start_actor(h);
    let (_service, asked) = fake_service(h);
    let monitor_pid = std::process::id();
    let agent_pid = monitor_pid + 1;
    let mut processes = with_kernel();
    processes.push(process(monitor_pid, "uniproc.exe", 0.1));
    processes.push(process(agent_pid, "uniproc-windows-agent.exe", 0.1));
    h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
        processes,
        services: vec![WindowsServiceStats {
            name: SERVICE_NAME.into(),
            pid: agent_pid,
            ..Default::default()
        }]
        .into(),
        ..Default::default()
    })))
    .settle();

    for pid in [KERNEL, monitor_pid, agent_pid] {
        h.act::<ProcessesState>(Select(pid)).settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(pid));
        h.act::<ProcessesState>(Terminate).settle();
        h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::Suspend))
            .settle();
        h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::Priority(
            ProcessPriority::High,
        )))
        .settle();
        assert!(
            asked.borrow().is_empty(),
            "protected PID {pid}: {:?}",
            asked.borrow()
        );
    }

    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::Suspend))
        .settle();
    assert_eq!(*asked.borrow(), [WindowsAction::Suspend { pid: NOTEPAD }]);
}

#[guinea::test(iterations = 4)]
fn an_absent_image_uses_its_saved_path_without_acting_on_the_selected_process(h: &mut Harness) {
    use app_contracts::features::processes::RunImageCommand;

    start_actor(h);
    let (_service, asked) = fake_service(h);
    h.act::<ProcessesState>(Select(CHROME[0])).settle();
    report(h, without(&[NOTEPAD]));

    for command in [
        ProcessCommand::OpenFileLocation,
        ProcessCommand::Properties,
        ProcessCommand::SearchOnline,
    ] {
        h.act::<ProcessesState>(RunImageCommand {
            command,
            exe_path: NOTEPAD_PATH.into(),
            name: "notepad.exe".into(),
        })
        .settle();
    }
    assert_eq!(
        shell_requests(),
        [
            ShellRequest::RevealFile(NOTEPAD_PATH.into()),
            ShellRequest::FileProperties(NOTEPAD_PATH.into()),
            ShellRequest::SearchOnline("notepad.exe".into()),
        ]
    );
    assert_eq!(h.state::<ProcessesState>().selected, Some(CHROME[0]));
    assert!(asked.borrow().is_empty());
}

#[guinea::test(iterations = 4)]
fn a_denied_termination_retains_selection_and_failure_until_dismissed(h: &mut Harness) {
    start_actor(h);
    let _service = h
        .bus()
        .answer_fn(|_: WindowsActionRequest| ActionOutcome::Denied);
    assert_eq!(h.state::<ProcessesState>().failure, None);
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    let end = h.act::<ProcessesState>(Terminate);
    h.settled();
    assert!(end.chain().published::<RpcRequest<WindowsActionRequest>>());
    let state = h.state::<ProcessesState>();
    let failure = state
        .failure
        .as_ref()
        .expect("the denied action is reported");
    assert_eq!(failure.action, WindowsAction::Kill { pid: NOTEPAD });
    assert_eq!(failure.target.as_ref(), "notepad.exe");
    assert_eq!(failure.outcome, ActionOutcome::Denied);

    h.advance(Duration::from_secs(2));
    assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
    assert_eq!(h.state::<ProcessesState>().failure.as_ref(), Some(failure));
    h.act::<ProcessesState>(DismissFailure).settle();
    assert_eq!(h.state::<ProcessesState>().failure, None);
}

#[guinea::test(iterations = 4)]
fn windows_and_linux_selections_keep_their_namespaces(h: &mut Harness) {
    start_actor(h);
    report(h, with_vm());
    linux_report(h);
    assert!(h.state::<ProcessesState>().linux_process(NOTEPAD).is_some());

    h.act::<ProcessesState>(SelectLinux(NOTEPAD)).settle();
    let state = h.state::<ProcessesState>();
    assert_eq!(
        (state.selected, state.selected_linux),
        (None, Some(NOTEPAD))
    );
    assert_eq!(state.selected_linux_pids, [NOTEPAD]);
    assert!(state.selected_pids.is_empty());

    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    let state = h.state::<ProcessesState>();
    assert_eq!(
        (state.selected, state.selected_linux),
        (Some(NOTEPAD), None)
    );
    assert_eq!(state.selected_pids, [NOTEPAD]);
    assert!(state.selected_linux_pids.is_empty());

    h.act::<ProcessesState>(SelectMany {
        pids: vec![NOTEPAD, NOTEPAD],
        primary: Some(NOTEPAD),
        linux_pids: vec![NOTEPAD, NOTEPAD],
        primary_linux: Some(NOTEPAD),
    })
    .settle();
    let state = h.state::<ProcessesState>();
    assert_eq!(
        (state.selected, state.selected_linux),
        (Some(NOTEPAD), Some(NOTEPAD))
    );
    assert_eq!(state.selected_pids, [NOTEPAD]);
    assert_eq!(state.selected_linux_pids, [NOTEPAD]);

    h.publish(PressedAway).settle();
    let state = h.state::<ProcessesState>();
    assert_eq!((state.selected, state.selected_linux), (None, None));
    assert!(state.selected_pids.is_empty());
    assert!(state.selected_linux_pids.is_empty());
}

#[guinea::test(iterations = 4)]
fn termination_releases_only_successful_targets_after_one_second(h: &mut Harness) {
    start_actor(h);
    let _service = h
        .bus()
        .answer_fn(|WindowsActionRequest(action)| match action {
            WindowsAction::Kill { pid } if pid == CHROME[0] => ActionOutcome::Denied,
            WindowsAction::Kill { .. } => ActionOutcome::Done,
            other => panic!("unexpected Windows action: {other:?}"),
        });
    h.act::<ProcessesState>(SelectMany {
        pids: CHROME.to_vec(),
        primary: Some(CHROME[0]),
        linux_pids: Vec::new(),
        primary_linux: None,
    })
    .settle();
    h.act::<ProcessesState>(Terminate);
    // Keep the release timers pending while the ready RPC work completes.
    h.settled();
    report(h, without(&CHROME[1..]));

    h.advance(Duration::from_millis(999));
    assert_eq!(selected_pids(h), CHROME);
    h.advance(Duration::from_millis(1));
    assert_eq!(selected_pids(h), [CHROME[0]]);
    assert_eq!(h.state::<ProcessesState>().selected, Some(CHROME[0]));
}

#[guinea::test(iterations = 4)]
fn termination_timer_preserves_a_later_selection_of_the_same_pid(h: &mut Harness) {
    start_actor(h);
    let (_service, asked) = fake_service(h);
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    h.act::<ProcessesState>(Terminate);
    h.settled();
    assert_eq!(*asked.borrow(), [WindowsAction::Kill { pid: NOTEPAD }]);
    h.advance(Duration::from_millis(500));
    assert_eq!(selected_pids(h), [NOTEPAD]);
    h.act::<ProcessesState>(Select(IDLE)).settle();
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    h.advance(Duration::from_secs(2));

    assert_eq!(selected_pids(h), [NOTEPAD]);
    assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
}

#[guinea::test(iterations = 4)]
fn successful_single_end_retains_the_selected_pid_for_exactly_one_second(h: &mut Harness) {
    start_actor(h);
    let (_service, asked) = fake_service(h);
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    let end = h.act::<ProcessesState>(Terminate);
    h.settled();
    assert!(end.chain().published::<RpcRequest<WindowsActionRequest>>());
    assert_eq!(asked.take(), [WindowsAction::Kill { pid: NOTEPAD }]);

    report(h, without(&[NOTEPAD]));
    h.advance(Duration::from_millis(999));
    assert_eq!(selected_pids(h), [NOTEPAD]);
    h.advance(Duration::from_millis(1));
    assert!(selected_pids(h).is_empty());
    assert!(h.state::<ProcessesState>().selected.is_none());
}

#[guinea::test(iterations = 4)]
fn commands_for_an_open_group_target_its_members_independently_of_selection(h: &mut Harness) {
    start_actor(h);
    let (_service, asked) = fake_service(h);
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    for command in [GroupCommand::Suspend, GroupCommand::End] {
        h.act::<ProcessesState>(RunGroupCommand {
            pids: CHROME.to_vec(),
            command,
        })
        .settle();
        let actual = asked.take();
        assert_eq!(actual.len(), CHROME.len());
        for pid in CHROME {
            let expected = match command {
                GroupCommand::Suspend => WindowsAction::Suspend { pid },
                GroupCommand::End => WindowsAction::Kill { pid },
                GroupCommand::Resume => unreachable!(),
            };
            assert!(actual.contains(&expected), "{actual:?}");
        }
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
    }
    h.act::<ProcessesState>(RunProcessCommand(ProcessCommand::SearchOnline))
        .settle();
    h.act::<ProcessesState>(RunProcessesCommand {
        pids: CHROME.to_vec(),
        command: ProcessCommand::SearchOnline,
    })
    .settle();
    assert_eq!(
        shell_requests(),
        [
            ShellRequest::SearchOnline("notepad.exe".into()),
            ShellRequest::SearchOnline("chrome.exe".into()),
            ShellRequest::SearchOnline("chrome.exe".into()),
            ShellRequest::SearchOnline("chrome.exe".into()),
        ]
    );
}

#[guinea::test(iterations = 4)]
fn hidden_processes_accept_reports_and_keep_the_selection(h: &mut Harness) {
    h.plugin::<ApplicationPresentationPlugin>(()).unwrap();
    h.install::<WindowPresentationFeature>(&WindowPresentationSource::Manual)
        .unwrap();
    start_actor(h);
    h.act::<ProcessesState>(Select(NOTEPAD)).settle();
    h.act::<WindowPresentationState>(SetWindowPresented(false))
        .settle();
    assert!(!h.state::<WindowPresentationState>().presented);

    let mut updated = machine();
    updated.push(process(999, "hidden-update.exe", 0.0));
    report(h, updated);
    let state = h.state::<ProcessesState>();
    assert!(state.rows().iter().any(|row| row.pid == 999));
    assert_eq!(state.selected, Some(NOTEPAD));

    h.act::<WindowPresentationState>(SetWindowPresented(true))
        .settle();
    assert!(h.state::<WindowPresentationState>().presented);
    assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
}

#[test]
fn an_initially_hidden_full_window_defers_building_the_table() {
    use app_contracts::features::compact::ProcessTableProfile::Full;
    use windows_reactor::{Grid, TextBlock, View};

    assert_eq!(
        retained_table::while_hidden(Full, None),
        Some(Grid::new().into())
    );
    let rendered: View = Grid::new()
        .children((TextBlock::new().text("Notepad"),))
        .into();
    assert_eq!(
        retained_table::while_hidden(Full, Some(&rendered)),
        Some(rendered)
    );
}

#[guinea::test(iterations = 4)]
fn a_report_drops_exited_rows_without_clearing_the_selected_pid(h: &mut Harness) {
    start_actor(h);
    h.act::<ProcessesState>(Select(IDLE)).settle();
    report(h, without(&[NOTEPAD, CHROME[1], IDLE]));

    let state = h.state::<ProcessesState>();
    assert_eq!(state.selected_pids, [IDLE]);
    assert!(
        !state
            .rows()
            .iter()
            .any(|row| [NOTEPAD, CHROME[1], IDLE].contains(&row.pid))
    );
    assert_eq!(
        state
            .rows()
            .iter()
            .filter(|row| CHROME.contains(&row.pid))
            .count(),
        2
    );
    h.advance(Duration::from_secs(2));
    assert_eq!(h.state::<ProcessesState>().selected, Some(IDLE));
    h.act::<ProcessesState>(Select(CMD)).settle();
    assert_eq!(h.state::<ProcessesState>().selected_pids, [CMD]);
}

#[guinea::test(iterations = 4)]
fn losing_the_service_keeps_the_last_rows_until_a_new_report(h: &mut Harness) {
    start_actor(h);
    let connected = h.state::<ProcessesState>();
    let previous = connected.rows.ready().unwrap();
    for agent in [
        AgentConnectionState::WaitingRetry,
        AgentConnectionState::GaveUp,
    ] {
        h.publish(WindowsReportMessage::Unavailable(agent)).settle();
        let state = h.state::<ProcessesState>();
        assert_eq!(state.agent_state, agent);
        assert!(Rc::ptr_eq(state.rows.ready().unwrap(), previous));
    }
    report(h, without(&[NOTEPAD]));
    let recovered = h.state::<ProcessesState>();
    assert_eq!(recovered.agent_state, AgentConnectionState::Connected);
    assert!(!recovered.rows().iter().any(|row| row.pid == NOTEPAD));
}

#[guinea::test(iterations = 4)]
fn sort_columns_start_in_their_preferred_direction_and_repeat_reverses_it(h: &mut Harness) {
    start_actor(h);
    h.act::<ProcessesState>(Sort(ProcessColumn::Memory))
        .settle();
    let state = h.state::<ProcessesState>();
    assert_eq!(state.sort_column, ProcessColumn::Memory);
    assert!(state.descending);
    h.act::<ProcessesState>(Sort(ProcessColumn::Memory))
        .settle();
    assert!(!h.state::<ProcessesState>().descending);

    h.act::<ProcessesState>(Sort(ProcessColumn::Pid)).settle();
    let state = h.state::<ProcessesState>();
    assert_eq!(state.sort_column, ProcessColumn::Pid);
    assert!(!state.descending);
    h.act::<ProcessesState>(Sort(ProcessColumn::Pid)).settle();
    assert!(h.state::<ProcessesState>().descending);
}

#[guinea::test(iterations = 4)]
fn linux_disconnect_clears_environments_and_keeps_the_windows_vm(h: &mut Harness) {
    start_actor(h);
    report(h, with_vm());
    linux_report(h);
    assert!(!h.state::<ProcessesState>().wsl.is_empty());

    h.publish(RemoteScanResult::Unavailable(
        AgentConnectionState::Disconnected,
    ))
    .settle();
    let state = h.state::<ProcessesState>();
    assert!(state.wsl.is_empty());
    assert!(
        state
            .rows()
            .iter()
            .any(|row| row.name.as_ref() == "vmmemWSL")
    );
}
