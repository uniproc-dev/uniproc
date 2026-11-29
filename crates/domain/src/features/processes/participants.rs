use std::collections::HashSet;
use std::sync::Arc;

use app_contracts::features::agents::{
    ActionFailure, ActionOutcome, SignatureStatus, WindowsAction, WindowsProcessStats,
    WindowsReport, WindowsReportMessage,
};
use app_contracts::features::processes::{
    DismissFailure, ParticipantCommand, ParticipantFailure, ParticipantFailureMsg,
    ParticipantProcesses, ParticipantReport, ProcessCategory, ProcessDetails, ProcessRow,
    RunParticipantCommand,
};
use guinea::prelude::*;

use super::ProcessesDeps;
use super::commands::{group_action, image_request, process_action};
use super::rows::{executable_path, monitor_service_pid, shown_name, status};
use crate::features::agents::actions::request;
use crate::platform::shell::ShellRequest;

fn members<'a>(
    report: &'a WindowsReport,
    name: &'a str,
    image: &'a str,
) -> impl Iterator<Item = &'a WindowsProcessStats> {
    report.processes.iter().filter(move |process| {
        let path = executable_path(process);
        if image.is_empty() {
            path.is_empty() && process.name.eq_ignore_ascii_case(name)
        } else {
            path.eq_ignore_ascii_case(image)
        }
    })
}

pub fn participant_rows(report: &WindowsReport, name: &str, image: &str) -> Vec<ProcessRow> {
    let service = monitor_service_pid(report);
    members(report, name, image)
        .map(|process| ProcessRow {
            pid: process.pid,
            name: process.name.clone(),
            display_name: shown_name(process),
            exe_path: executable_path(process).clone(),
            package_full_name: process.package_full_name.clone(),
            cpu_percent: 0.0,
            memory_bytes: 0,
            disk_bytes: 0,
            net_bytes: 0,
            gpu_percent: 0.0,
            gpu_memory_bytes: 0,
            owner: None,
            owner_pid: None,
            category: ProcessCategory::classify(
                false,
                process.is_kernel_process,
                process.is_service,
                process.signature == SignatureStatus::Microsoft,
            ),
            services: None,
            windows: None,
            details: Arc::new(ProcessDetails {
                priority: process.state.base_priority,
                status: status(&process.state),
                ..Default::default()
            }),
            is_monitor: process.pid == std::process::id() || Some(process.pid) == service,
        })
        .collect()
}

struct ParticipantActor {
    snapshot: Push<ParticipantProcesses>,
    feedback: Push<ParticipantFailure>,
    latest: Option<Arc<WindowsReport>>,
    shell: fn(ShellRequest),
}

actor! {
    ParticipantActor {
        handlers {
            RunParticipantCommand => { task ActionFailure }
            ActionFailure,
            DismissFailure,
        }
        subscribes { WindowsReportMessage }
    }
}

#[handler]
fn report(In(this, message, _): In<ParticipantActor, WindowsReportMessage>) {
    let latest = match message {
        WindowsReportMessage::Report(report) => Some(report),
        WindowsReportMessage::Unavailable(_) => None,
    };
    match (&latest, &this.latest) {
        (None, None) => return,
        (Some(next), Some(previous)) if Arc::ptr_eq(next, previous) => return,
        _ => {}
    }
    this.latest = latest.clone();
    this.snapshot.send(ParticipantReport(latest));
}

#[handler]
fn command(In(this, message, cx): In<ParticipantActor, RunParticipantCommand>) {
    let rows = this.latest.as_ref().map_or_else(Vec::new, |report| {
        participant_rows(report, &message.name, &message.image)
    });
    if rows.is_empty()
        && let ParticipantCommand::Process(command) = message.command
        && let Some(shell) = image_request(command, &message.image, &message.name)
    {
        (this.shell)(shell);
        return;
    }

    let mut seen = HashSet::new();
    for row in rows.into_iter().filter(|row| seen.insert(row.pid)) {
        let action = match message.command {
            ParticipantCommand::Group(command) => Some(group_action(command, row.pid)),
            ParticipantCommand::Process(command) => {
                let action = process_action(command, row.pid);
                if action.is_none()
                    && let Some(shell) = image_request(command, &row.exe_path, &row.name)
                {
                    (this.shell)(shell);
                }
                action
            }
        };
        if row.takes_actions()
            && let Some(action) = action
        {
            cx.task().spawn(act(cx.async_ctx(), action, row.display_name));
        }
    }
}

async fn act(cx: AsyncContext<ParticipantActor>, action: WindowsAction, target: Arc<str>) -> ActionFailure {
    let outcome = request(cx, action.clone()).await;
    ActionFailure { action, target, outcome }
}

#[handler]
fn acted(In(this, failure, _): In<ParticipantActor, ActionFailure>) {
    if failure.outcome != ActionOutcome::Done {
        tracing::warn!(action = ?failure.action, outcome = ?failure.outcome, "the action did not go through");
        this.feedback.send(ParticipantFailureMsg(Some(failure)));
    }
}

#[handler]
fn dismiss(In(this, _, _): In<ParticipantActor, DismissFailure>) {
    this.feedback.send(ParticipantFailureMsg(None));
}

feature! {
    pub ParticipantProcessesFeature {
        exports { ParticipantProcesses, ParticipantFailure }
    }
}

#[installs]
fn participants(app: &mut FeatureBuilder, deps: ProcessesDeps) -> anyhow::Result<ParticipantProcessesFeature> {
    let snapshot = app.state::<ParticipantProcesses>().plain();
    let (feedback, _) = app.state::<ParticipantFailure>().driven_by(move |feedback| ParticipantActor {
        snapshot: snapshot.pusher(),
        feedback,
        latest: None,
        shell: deps.shell,
    });

    Ok(ParticipantProcessesFeature(snapshot, feedback))
}
