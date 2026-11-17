mod actions;
mod events;
mod tasks;

use super::rates::IoRates;
use super::rows::{machine_summary, rows_from_report};
use super::windows_scan::AppWindows;
use super::wsl_rows::environments_from_scan;
use crate::features::agents::actions as windows_actions;
use crate::platform::shell::ShellRequest;
use app_contracts::features::window::PressedAway;
use app_contracts::machine::MachineSummary;
use futures::future::BoxFuture;
use guinea::prelude::*;
use std::rc::Rc;
use std::sync::Arc;
use tasks::act;
use tracing::instrument;

use app_contracts::features::agents::{
    ActionFailure, ActionOutcome, AgentConnectionState, AgentStateRequest, RemoteScanResult,
    WindowsAction, WindowsReport, WindowsReportMessage,
};
use app_contracts::features::processes::{
    Deselect, DismissFailure, GroupCommand, ProcessColumn, ProcessCommand, ProcessRow,
    ProcessesMsg, ProcessesState, RunGroupCommand, RunImageCommand, RunNewTask, RunProcessCommand,
    RunProcessesCommand, RunWindowCommand, Select, SelectLinux, SelectMany, Sort, Terminate,
    WslEnvironment,
};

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
    selection_epoch: u64,
}

pub struct ReleaseTerminated {
    pid: u32,
    selection_epoch: u64,
}

#[derive(Debug)]
pub struct ProcessesActor {
    push: Push<ProcessesState>,
    rows: Rc<[ProcessRow]>,
    wsl: Rc<[WslEnvironment]>,
    machine_summary: MachineSummary,
    sort_column: ProcessColumn,
    descending: bool,
    selected: Option<u32>,
    selected_pids: Vec<u32>,
    selected_linux: Option<u32>,
    selected_linux_pids: Vec<u32>,
    selection_epoch: u64,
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
    pub fn new(
        push: Push<ProcessesState>,
        windows: fn() -> AppWindows,
        shell: fn(ShellRequest),
    ) -> Self {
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
            selected_pids: Vec::new(),
            selected_linux: None,
            selected_linux_pids: Vec::new(),
            selection_epoch: 0,
        }
    }

    fn set_selection(
        &mut self,
        pids: Vec<u32>,
        primary: Option<u32>,
        linux_pids: Vec<u32>,
        primary_linux: Option<u32>,
    ) {
        self.selection_epoch = self.selection_epoch.wrapping_add(1);
        self.selected = primary;
        self.selected_linux = primary_linux;
        self.selected_pids = pids;
        self.selected_linux_pids = linux_pids;
        self.publish_selection();
    }

    fn publish_selection(&mut self) {
        self.selected = self
            .selected
            .filter(|pid| self.selected_pids.contains(pid))
            .or_else(|| self.selected_pids.last().copied());
        self.selected_linux = self
            .selected_linux
            .filter(|pid| self.selected_linux_pids.contains(pid))
            .or_else(|| self.selected_linux_pids.last().copied());
        self.push.send(ProcessesMsg::SetSelection {
            pids: self.selected_pids.clone(),
            primary: self.selected,
            linux_pids: self.selected_linux_pids.clone(),
            primary_linux: self.selected_linux,
        });
    }

    fn select_windows(&mut self, pid: Option<u32>) {
        self.set_selection(pid.into_iter().collect(), pid, Vec::new(), None);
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
            SelectMany,
            RunProcessesCommand => { task Acted }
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
            Acted => { task ReleaseTerminated }
            ReleaseTerminated,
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

fn build(
    this: &mut ProcessesActor,
    report: Arc<WindowsReport>,
) -> Option<BoxFuture<'static, Built>> {
    if this.building {
        this.pending = Some(report);
        return None;
    }

    this.building = true;
    let epoch = this.epoch;
    let windows = this.windows;
    let rates = std::mem::take(&mut this.io_rates);

    Some(Box::pin(tasks::build(report, windows, rates, epoch)))
}
