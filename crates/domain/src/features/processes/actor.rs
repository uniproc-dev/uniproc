use app_contracts::machine::MachineSummary;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use futures::future::BoxFuture;

use app_contracts::features::agents::{
    ActionFailure, ActionOutcome, AgentConnectionState, AgentStateRequest, GpuEngineId, ProcessRunState, RemoteScanResult, SignatureStatus,
    WindowsAction, WindowsGpu, WindowsProcessStats, WindowsReport, WindowsReportMessage,
};
use app_contracts::features::processes::{
    Deselect, DismissFailure, GpuEngineLabel, HostedService, Owner, ProcessCategory, ProcessColumn, ProcessCommand,
    ProcessDetails, ProcessRow, ProcessStatus, ProcessesMsg, ProcessesState, RunImageCommand, RunProcessCommand,
    RunWindowCommand, Select, RunNewTask, SelectLinux, Sort, Terminate, GroupCommand, RunGroupCommand, WslEnvironment,
};
use app_contracts::features::window::PressedAway;
use guinea::prelude::*;
use tracing::instrument;
use uniproc_windows_agent::api::SERVICE_NAME;

use super::rates::IoRates;
use crate::features::agents::actions;
use crate::platform::shell::ShellRequest;
use super::windows_scan::AppWindows;
use super::wsl_rows::environments_from_scan;

#[derive(Clone, Debug)]
pub struct Woke;

pub struct Built {
    epoch: u64,
    rows: Vec<ProcessRow>,
    machine: MachineSummary,
    rates: IoRates,
}

pub struct Acted {
    action: WindowsAction,
    target: Arc<str>,
    outcome: ActionOutcome,
}

const CONSOLE_HOSTS: [&str; 2] = ["conhost.exe", "OpenConsole.exe"];
const SERVICE_HOST: &str = "svchost.exe";

#[derive(Debug)]
pub struct ProcessesActor {
    push: Push<ProcessesState>,
    rows: Rc<[ProcessRow]>,
    wsl: Rc<[WslEnvironment]>,
    machine_summary: MachineSummary,
    sort_column: ProcessColumn,
    descending: bool,
    selected: Option<u32>,
    selected_linux: Option<u32>,
    agent_state: AgentConnectionState,
    io_rates: IoRates,
    building: bool,
    pending: Option<Arc<WindowsReport>>,
    epoch: u64,
    linux_rates: IoRates,
    windows: fn() -> AppWindows,
    shell: fn(ShellRequest),
}

impl ProcessesActor {
    pub fn new(push: Push<ProcessesState>, windows: fn() -> AppWindows, shell: fn(ShellRequest)) -> Self {
        Self {
            push,
            windows,
            shell,
            rows: Rc::from(Vec::new()),
            wsl: Rc::from(Vec::new()),
            machine_summary: MachineSummary::default(),
            agent_state: AgentConnectionState::Disconnected,
            io_rates: IoRates::default(),
            building: false,
            pending: None,
            epoch: 0,
            linux_rates: IoRates::default(),
            sort_column: ProcessColumn::Cpu,
            descending: true,
            selected: None,
            selected_linux: None,
        }
    }

    fn selected_row(&self) -> Option<&ProcessRow> {
        let pid = self.selected?;
        self.rows.iter().find(|row| row.pid == pid)
    }

    fn select_windows(&mut self, pid: Option<u32>) {
        self.selected = pid;
        self.push.send(ProcessesMsg::SetSelected(pid));
        if self.selected_linux.take().is_some() {
            self.push.send(ProcessesMsg::SetSelectedLinux(None));
        }
    }

    fn clear_selection(&mut self) {
        self.select_windows(None);
    }

    fn publish_wsl(&mut self, environments: Vec<WslEnvironment>) {
        if *self.wsl == *environments {
            return;
        }
        self.wsl = Rc::from(environments);
        self.push.send(ProcessesMsg::SetWsl(self.wsl.clone()));
    }

    #[instrument(skip_all, level = "debug", fields(rows = self.rows.len()))]
    fn publish_rows(&self) {
        self.push.send(ProcessesMsg::SetRows {
            rows: self.rows.clone(),
            machine: self.machine_summary.clone(),
            agent_state: self.agent_state,
        });
    }
}

actor! {
    ProcessesActor {
        handlers {
            Sort,
            Select,
            SelectLinux,
            Deselect,
            Terminate => { task Acted }
            RunGroupCommand => { task Acted }
            RunNewTask,
            RunProcessCommand => { task Acted }
            RunImageCommand,
            RunWindowCommand,
            Built => { task Built loop }
            Woke,
            Acted,
            DismissFailure,
        }
        subscribes {
            WindowsReportMessage => { task Built }
            RemoteScanResult,
            PressedAway,
        }
        publishes { AgentStateRequest }
    }
}

#[handler]
fn sort(In(this, Sort(column), _): In<ProcessesActor, Sort>) {
    if this.sort_column == column {
        this.descending = !this.descending;
    } else {
        this.descending = !column.sorts_ascending_first();
        this.sort_column = column;
    }
    this.push.send(ProcessesMsg::SetSort {
        column: this.sort_column,
        descending: this.descending,
    });
}

#[handler]
fn select(In(this, Select(pid), _): In<ProcessesActor, Select>) {
    this.select_windows(Some(pid));
}

#[handler]
fn select_linux(In(this, SelectLinux(key), _): In<ProcessesActor, SelectLinux>) {
    if this.selected.take().is_some() {
        this.push.send(ProcessesMsg::SetSelected(None));
    }
    this.selected_linux = Some(key);
    this.push.send(ProcessesMsg::SetSelectedLinux(this.selected_linux));
}

#[handler]
fn deselect(In(this, _msg, _): In<ProcessesActor, Deselect>) {
    this.clear_selection();
}

#[handler]
fn terminate(In(this, _msg, cx): In<ProcessesActor, Terminate>) {
    let Some(row) = this.selected_row() else {
        return;
    };
    if !row.takes_actions() {
        tracing::debug!(pid = row.pid, "a kernel process or the monitor itself is not ended");
        return;
    }
    cx.task().spawn(act(WindowsAction::Kill { pid: row.pid }, row.display_name.clone(), cx.async_ctx()));
}

#[handler]
fn run_group_command(In(this, RunGroupCommand { pids, command }, cx): In<ProcessesActor, RunGroupCommand>) {
    for row in this.rows.iter().filter(|row| pids.contains(&row.pid)) {
        let pid = row.pid;
        if !row.takes_actions() {
            tracing::debug!(pid, ?command, "a kernel process or the monitor itself is left out of its group");
            continue;
        }
        let action = match command {
            GroupCommand::End => WindowsAction::Kill { pid },
            GroupCommand::Suspend => WindowsAction::Suspend { pid },
            GroupCommand::Resume => WindowsAction::Resume { pid },
        };
        cx.task().spawn(act(action, row.display_name.clone(), cx.async_ctx()));
    }
}

#[handler]
fn run_new_task(In(this, _msg, _): In<ProcessesActor, RunNewTask>) {
    (this.shell)(ShellRequest::RunNewTask);
}

#[handler]
fn run_process_command(In(this, RunProcessCommand(command), cx): In<ProcessesActor, RunProcessCommand>) {
    let Some(row) = this.selected_row() else {
        return;
    };
    let pid = row.pid;
    let action = match command {
        ProcessCommand::Suspend => Some(WindowsAction::Suspend { pid }),
        ProcessCommand::Resume => Some(WindowsAction::Resume { pid }),
        ProcessCommand::Priority(priority) => Some(WindowsAction::SetPriority { pid, priority }),
        ProcessCommand::OpenFileLocation | ProcessCommand::Properties | ProcessCommand::SearchOnline => None,
    };
    if let Some(action) = action {
        if row.takes_actions() {
            cx.task().spawn(act(action, row.display_name.clone(), cx.async_ctx()));
        } else {
            tracing::debug!(pid, ?command, "a kernel process or the monitor itself is left alone");
        }
        return;
    }
    if let Some(request) = image_request(command, &row.exe_path, &row.name) {
        (this.shell)(request);
    }
}

#[handler]
fn run_image_command(In(this, RunImageCommand { command, exe_path, name }, _): In<ProcessesActor, RunImageCommand>) {
    let exe_path: Arc<str> = Arc::from(exe_path);
    let name: Arc<str> = Arc::from(name);
    if let Some(request) = image_request(command, &exe_path, &name) {
        (this.shell)(request);
    }
}

#[handler]
fn run_window_command(In(this, RunWindowCommand { handle, command }, _): In<ProcessesActor, RunWindowCommand>) {
    (this.shell)(ShellRequest::Window { handle, command });
}

#[handler]
fn on_windows_report(In(this, msg, cx): In<ProcessesActor, WindowsReportMessage>) {
    match msg {
        WindowsReportMessage::Report(report) => {
            if let Some(work) = build(this, report) {
                cx.task().spawn(work);
            }
        }
        WindowsReportMessage::Unavailable(state) => {
            this.epoch += 1;
            this.pending = None;
            this.agent_state = state;
            this.publish_rows();
        }
    }
}

#[handler]
fn on_built(In(this, Built { epoch, rows, machine, rates }, cx): In<ProcessesActor, Built>) {
    this.building = false;
    if epoch == this.epoch {
        this.io_rates = rates;
        this.agent_state = AgentConnectionState::Connected;
        this.machine_summary = machine;
        this.rows = Rc::from(rows);
        this.publish_rows();
    }
    if let Some(report) = this.pending.take() {
        if let Some(work) = build(this, report) {
            cx.task().spawn(work);
        }
    }
}

#[handler]
fn on_linux_scan(In(this, msg, _): In<ProcessesActor, RemoteScanResult>) {
    let environments = match msg {
        RemoteScanResult::Scan(scan) => {
            environments_from_scan(&scan, &mut this.linux_rates, tokio::time::Instant::now())
        }
        RemoteScanResult::Unavailable(_) => {
            this.linux_rates = IoRates::default();
            Vec::new()
        }
    };
    this.publish_wsl(environments);
}

#[handler]
fn on_pressed_away(In(this, _msg, _): In<ProcessesActor, PressedAway>) {
    this.clear_selection();
}

#[handler]
fn on_woke(In(this, Woke, cx): In<ProcessesActor, Woke>) {
    this.epoch += 1;
    this.io_rates = IoRates::default();
    this.linux_rates = IoRates::default();
    cx.publish(AgentStateRequest);
}

#[handler]
fn on_acted(In(this, Acted { action, target, outcome }, _): In<ProcessesActor, Acted>) {
    if outcome == ActionOutcome::Done {
        return;
    }
    tracing::warn!(?action, ?outcome, "the action did not go through");
    this.push.send(ProcessesMsg::SetFailure(Some(ActionFailure { action, target, outcome })));
}

#[handler]
fn dismiss_failure(In(this, _msg, _): In<ProcessesActor, DismissFailure>) {
    this.push.send(ProcessesMsg::SetFailure(None));
}

fn shown_name(p: &WindowsProcessStats) -> Arc<str> {
    if p.display_name.is_empty() {
        p.name.clone()
    } else {
        p.display_name.clone()
    }
}

fn is_console_host(p: &WindowsProcessStats) -> bool {
    CONSOLE_HOSTS.iter().any(|host| p.name.eq_ignore_ascii_case(host))
}

fn console_owner<'a>(
    host: &WindowsProcessStats,
    clients: &HashMap<u32, Vec<&'a WindowsProcessStats>>,
    by_pid: &HashMap<u32, &'a WindowsProcessStats>,
) -> Option<&'a WindowsProcessStats> {
    let Some(clients) = clients.get(&host.pid) else {
        return by_pid
            .get(&host.parent_pid)
            .copied()
            .filter(|parent| host.start_time == 0 || parent.start_time <= host.start_time);
    };
    let is_client = |pid: u32| clients.iter().any(|c| c.pid == pid);
    clients
        .iter()
        .find(|c| c.pid == host.parent_pid)
        .or_else(|| clients.iter().find(|c| !is_client(c.parent_pid)))
        .or_else(|| clients.first())
        .copied()
}

fn is_service_host(p: &WindowsProcessStats) -> bool {
    p.name.eq_ignore_ascii_case(SERVICE_HOST)
}

#[instrument(skip_all, level = "debug", fields(processes = report.processes.len(), services = report.services.len()))]
pub fn rows_from_report(report: &WindowsReport, windows: &AppWindows) -> Vec<ProcessRow> {
    let has_console_hosts = report.processes.iter().any(is_console_host);
    let by_pid: HashMap<u32, &WindowsProcessStats> = if has_console_hosts {
        report.processes.iter().map(|p| (p.pid, p)).collect()
    } else {
        HashMap::new()
    };
    let mut console_clients: HashMap<u32, Vec<&WindowsProcessStats>> = HashMap::new();
    if has_console_hosts {
        for p in report.processes.iter().filter(|p| p.console_host_pid != 0) {
            console_clients.entry(p.console_host_pid).or_default().push(p);
        }
    }
    let mut known_signatures: HashMap<&str, SignatureStatus> = HashMap::new();
    for p in &report.processes {
        if p.signature != SignatureStatus::Unknown && !p.image_path.is_empty() {
            known_signatures.insert(&p.image_path, p.signature);
        }
    }
    let signature_of = |p: &WindowsProcessStats| match p.signature {
        SignatureStatus::Unknown => known_signatures
            .get(&*p.image_path)
            .copied()
            .unwrap_or(SignatureStatus::Unknown),
        known => known,
    };
    let mut hosted: HashMap<u32, Vec<HostedService>> = HashMap::new();
    for service in report.services.iter().filter(|s| s.pid != 0) {
        hosted.entry(service.pid).or_default().push(HostedService {
            name: service.name.clone(),
            display_name: service.display_name.clone(),
        });
    }
    let services: HashMap<u32, Arc<[HostedService]>> = hosted
        .into_iter()
        .map(|(pid, mut list)| {
            list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
            (pid, Arc::from(list))
        })
        .collect();
    let owner_of = |p: &WindowsProcessStats| {
        if is_console_host(p) {
            return console_owner(p, &console_clients, &by_pid).map(|owner| Owner {
                name: shown_name(owner),
                others: 0,
            });
        }
        if is_service_host(p) {
            return services.get(&p.pid).and_then(|list| {
                list.first().map(|first| Owner {
                    name: first.display_name.clone(),
                    others: list.len() - 1,
                })
            });
        }
        None
    };
    let service = report
        .services
        .iter()
        .find(|s| s.pid != 0 && *s.name == *SERVICE_NAME)
        .map(|s| s.pid);
    let is_monitor = |pid: u32| pid == std::process::id() || Some(pid) == service;

    report
        .processes
        .iter()
        .map(|p| ProcessRow {
            pid: p.pid,
            cpu_percent: p.cpu_percent,
            memory_bytes: p.memory_bytes(),
            disk_bytes: p.disk_read_bytes + p.disk_write_bytes,
            net_bytes: p.net_rx_bytes.saturating_add(p.net_tx_bytes),
            gpu_percent: p.gpu_percent,
            gpu_memory_bytes: p.gpu_dedicated_bytes,

            exe_path: if p.image_path.is_empty() {
                p.first_arg.clone()
            } else {
                p.image_path.clone()
            },
            category: ProcessCategory::classify(
                windows.contains(p.pid),
                p.is_kernel_process,
                p.is_service,
                signature_of(p) == SignatureStatus::Microsoft,
            ),

            display_name: shown_name(p),
            name: p.name.clone(),
            package_full_name: p.package_full_name.clone(),
            owner: owner_of(p),
            owner_pid: is_console_host(p)
                .then(|| console_owner(p, &console_clients, &by_pid))
                .flatten()
                .map(|owner| owner.pid),
            services: services.get(&p.pid).cloned(),
            windows: Some(windows.of(p.pid))
                .filter(|windows| !windows.is_empty())
                .map(Arc::from),
            details: Arc::new(details(p, &report.machine.gpus)),
            is_monitor: is_monitor(p.pid),
        })
        .collect()
}

fn status(state: &ProcessRunState) -> ProcessStatus {
    if state.suspended == Some(true) {
        ProcessStatus::Suspended
    } else if state.efficiency_mode == Some(true) {
        ProcessStatus::Efficiency
    } else {
        ProcessStatus::Running
    }
}

fn gpu_engine(engine: GpuEngineId, gpus: &[WindowsGpu]) -> Option<GpuEngineLabel> {
    let (adapter, gpu) = gpus.iter().enumerate().find(|(_, gpu)| gpu.luid == engine.adapter_luid)?;
    let name = gpu.engines.iter().find(|known| known.ordinal == engine.ordinal)?.name.clone();
    Some(GpuEngineLabel {
        adapter: adapter as u32,
        engine: name,
    })
}

fn details(p: &WindowsProcessStats, gpus: &[WindowsGpu]) -> ProcessDetails {
    ProcessDetails {
        status: status(&p.state),
        priority: p.state.base_priority,
        publisher: p.publisher.clone(),
        user: p.user.clone(),
        command_line: p.command_line.clone(),
        gpu_engine: p
            .gpu_engine
            .filter(|_| p.gpu_percent > 0.0)
            .and_then(|engine| gpu_engine(engine, gpus)),
        architecture: p.architecture,
        elevated: p.elevated,
        isolation: p.isolation,
    }
}

fn machine_summary(report: &WindowsReport) -> MachineSummary {
    let machine = &report.machine;
    MachineSummary {
        cpu_percent: machine.cpu_percent,
        cpu_current_mhz: machine.cpu_current_mhz,
        cpu_max_mhz: machine.cpu_max_mhz,
        memory_used_bytes: machine.used_physical_bytes(),
        memory_total_bytes: machine.total_physical_bytes,
        gpu_percent: machine.gpu_percent(),
        gpu_memory_used_bytes: machine.gpu_dedicated_used_bytes(),
        ..MachineSummary::default()
    }
}

fn build(this: &mut ProcessesActor, report: Arc<WindowsReport>) -> Option<BoxFuture<'static, Built>> {
    if this.building {
        this.pending = Some(report);
        return None;
    }
    this.building = true;
    let epoch = this.epoch;
    let windows = this.windows;
    let mut rates = std::mem::take(&mut this.io_rates);
    Some(Box::pin(async move {
        let mut rows = rows_from_report(&report, &windows());
        rates.apply(&mut rows, tokio::time::Instant::now());
        Built {
            epoch,
            rows,
            machine: machine_summary(&report),
            rates,
        }
    }))
}

async fn act(action: WindowsAction, target: Arc<str>, cx: AsyncContext<ProcessesActor>) -> Acted {
    let outcome = actions::request(cx, action.clone()).await;
    Acted { action, target, outcome }
}

fn image_request(command: ProcessCommand, exe_path: &Arc<str>, name: &Arc<str>) -> Option<ShellRequest> {
    match command {
        ProcessCommand::OpenFileLocation if !exe_path.is_empty() => Some(ShellRequest::RevealFile(exe_path.clone())),
        ProcessCommand::Properties if !exe_path.is_empty() => Some(ShellRequest::FileProperties(exe_path.clone())),
        ProcessCommand::SearchOnline => Some(ShellRequest::SearchOnline(name.clone())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(pid: u32, parent_pid: u32, name: &str, display_name: &str) -> WindowsProcessStats {
        WindowsProcessStats {
            pid,
            parent_pid,
            name: name.into(),
            display_name: display_name.into(),
            ..WindowsProcessStats::default()
        }
    }

    #[test]
    fn a_console_host_is_owned_by_the_process_that_started_it() {
        let report = WindowsReport {
            processes: vec![
                stats(10, 1, "cargo.exe", ""),
                stats(11, 10, "conhost.exe", "Console Window Host"),
                stats(12, 999, "conhost.exe", "Console Window Host"),
                stats(13, 10, "rustc.exe", ""),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid).map(|(name, _)| name);

        assert_eq!(owner(11), Some("cargo.exe"));
        assert_eq!(owner(12), None, "the parent is not in this report");
        assert_eq!(owner(13), None, "only console hosts get an owner");
        assert_eq!(owner(10), None);
    }

    #[test]
    fn a_console_host_is_not_owned_by_a_process_that_took_its_parents_pid_later() {
        let started = |p: WindowsProcessStats, start_time: u64| WindowsProcessStats { start_time, ..p };
        let report = WindowsReport {
            processes: vec![
                started(stats(500, 1234, "conhost.exe", "Console Window Host"), 100),
                started(stats(1234, 1, "chrome.exe", ""), 200),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());

        assert_eq!(owned_by(&rows, 500).map(|(name, _)| name), None);
    }

    #[test]
    fn a_row_carries_the_details_task_manager_shows() {
        let engine = |ordinal, name: &str| app_contracts::features::agents::WindowsGpuEngine {
            ordinal,
            name: name.into(),
            ..Default::default()
        };
        let gpus = [
            WindowsGpu {
                luid: 7,
                ..Default::default()
            },
            WindowsGpu {
                luid: 9,
                engines: Arc::from([engine(0, "3D"), engine(2, "Video Decode")]),
                ..Default::default()
            },
        ];
        let suspended = ProcessRunState {
            suspended: Some(true),
            efficiency_mode: Some(true),
            ..Default::default()
        };
        let report = WindowsReport {
            processes: vec![
                WindowsProcessStats {
                    state: suspended,
                    gpu_percent: 12.0,
                    gpu_engine: Some(GpuEngineId {
                        adapter_luid: 9,
                        ordinal: 2,
                    }),
                    publisher: "Contoso".into(),
                    ..stats(10, 1, "player.exe", "")
                },
                WindowsProcessStats {
                    gpu_engine: Some(GpuEngineId {
                        adapter_luid: 9,
                        ordinal: 0,
                    }),
                    ..stats(11, 1, "idle.exe", "")
                },
            ],
            machine: app_contracts::features::agents::WindowsMachineStats {
                gpus: Arc::from(gpus),
                ..Default::default()
            },
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let player = &rows[0].details;
        assert_eq!(player.status, ProcessStatus::Suspended, "suspended wins over efficiency mode");
        assert_eq!(&*player.publisher, "Contoso");
        assert_eq!(
            player.gpu_engine,
            Some(GpuEngineLabel {
                adapter: 1,
                engine: "Video Decode".into(),
            })
        );
        assert_eq!(rows[1].details.gpu_engine, None, "an engine that is not busy is not named");
        assert_eq!(rows[1].details.status, ProcessStatus::Running);
    }

    #[test]
    fn a_vm_host_counts_the_guest_memory_it_maps() {
        let sized = |pid: u32, vm_host: Option<bool>| WindowsProcessStats {
            working_set_bytes: 2_000,
            private_working_set_bytes: 300,
            state: ProcessRunState {
                vm_host,
                ..Default::default()
            },
            ..stats(pid, 1, "vmware-vmx.exe", "")
        };
        let report = WindowsReport {
            processes: vec![sized(1, Some(true)), sized(2, Some(false)), sized(3, None)],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let memory = |pid: u32| rows.iter().find(|r| r.pid == pid).unwrap().memory_bytes;

        assert_eq!(memory(1), 2_000, "the guest's RAM is mapped, the private set leaves it out");
        assert_eq!(memory(2), 300);
        assert_eq!(memory(3), 300, "not yet checked reads as an ordinary process");
    }

    fn owned_by(rows: &[ProcessRow], pid: u32) -> Option<(&str, usize)> {
        let owner = rows.iter().find(|r| r.pid == pid)?.owner.as_ref()?;
        Some((&*owner.name, owner.others))
    }

    fn client(pid: u32, parent_pid: u32, name: &str, console_host_pid: u32) -> WindowsProcessStats {
        WindowsProcessStats {
            console_host_pid,
            ..stats(pid, parent_pid, name, "")
        }
    }

    #[test]
    fn a_console_host_belongs_to_the_process_whose_console_it_serves() {
        let report = WindowsReport {
            processes: vec![
                stats(20, 999, "conhost.exe", "Console Window Host"),
                client(21, 999, "app.exe", 20),
                stats(30, 1, "cmd.exe", ""),
                stats(31, 30, "conhost.exe", "Console Window Host"),
                client(32, 30, "cmd.exe", 31),
                client(33, 32, "cargo.exe", 31),
                stats(40, 1, "OpenConsole.exe", ""),
                client(41, 1, "pwsh.exe", 40),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid).map(|(name, _)| name);

        assert_eq!(owner(20), Some("app.exe"), "its creator is gone, the client remains");
        let owner_pid = |pid: u32| rows.iter().find(|r| r.pid == pid).and_then(|r| r.owner_pid);
        assert_eq!(owner_pid(20), Some(21));
        assert_eq!(owner_pid(31), Some(32));
        assert_eq!(owner_pid(21), None, "only console hosts point at an owner");
        assert_eq!(owner(31), Some("cmd.exe"), "the root client, not the one it started");
        assert_eq!(owner(40), Some("pwsh.exe"), "OpenConsole is a console host too");
    }

    use app_contracts::features::agents::WindowsServiceStats;

    fn service(pid: u32, display_name: &str) -> WindowsServiceStats {
        WindowsServiceStats {
            pid,
            display_name: display_name.into(),
            ..WindowsServiceStats::default()
        }
    }

    #[test]
    fn a_service_host_is_named_after_the_services_it_runs() {
        let report = WindowsReport {
            processes: vec![
                stats(20, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(21, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(22, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(23, 1, "lsass.exe", "Local Security Authority Process"),
            ],
            services: vec![
                service(20, "Windows Audio"),
                service(21, "DCOM Server Process Launcher"),
                service(21, "RPC Endpoint Mapper"),
                service(21, "Power"),
                service(0, "Stopped Service"),
                service(23, "Security Accounts Manager"),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid);

        assert_eq!(owner(20), Some(("Windows Audio", 0)));
        assert_eq!(owner(21), Some(("DCOM Server Process Launcher", 2)));
        assert_eq!(owner(22), None, "no running service in this host");
        assert_eq!(owner(23), None, "only generic service hosts get a name");
    }

    fn at(pid: u32, path: &str, signature: SignatureStatus) -> WindowsProcessStats {
        WindowsProcessStats {
            pid,
            name: "conhost.exe".into(),
            image_path: path.into(),
            signature,
            ..WindowsProcessStats::default()
        }
    }

    #[test]
    fn a_process_not_yet_verified_takes_the_signature_of_its_image() {
        let conhost = r"C:\Windows\System32\conhost.exe";
        let report = WindowsReport {
            processes: vec![
                at(1, conhost, SignatureStatus::Microsoft),
                at(2, conhost, SignatureStatus::Unknown),
                at(3, r"C:\tools\fresh.exe", SignatureStatus::Unknown),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let category = |pid: u32| rows.iter().find(|r| r.pid == pid).unwrap().category;

        assert_eq!(category(2), ProcessCategory::BackgroundMicrosoft);
        assert_eq!(category(3), ProcessCategory::BackgroundThirdParty);
    }

}
