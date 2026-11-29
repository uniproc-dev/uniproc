use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use app_contracts::features::agents::{
    WindowsAction, WindowsMachineStats, WindowsProcessStats, WindowsProcessorStats, WindowsReport,
};
use app_contracts::features::process_chart::{
    CpuPeriod, ProcessChartMsg, ProcessChartState, SelectCpuPeriod,
};
use app_contracts::features::processes::{ParticipantFailure, ParticipantProcesses};
use app_contracts::features::window::{Deactivated, PressedAway, WindowPresentationChanged};
use domain::features::agents::actions::{ActsOnWindows, WindowsTransport};
use futures::future::BoxFuture;
use guinea::prelude::{Dispatch, FeatureBuilder};

use super::record_action;
use crate::{platform::PlatformDeps, test_agent};

pub(super) fn configure_participants(deps: &mut PlatformDeps) {
    deps.processes.shell = |request| record_action(format_args!("shell\t{request:?}"));
    test_agent::serve(participant_report("group"));
}

pub(super) fn observe(app: &FeatureBuilder) {
    let Some(control) = std::env::var_os("UNIPROC_NATIVE_PERFORMANCE_CONTROL_FILE") else {
        return;
    };
    let control = PathBuf::from(control);
    let scope = app.__scope();
    let bus = scope.bus();
    let dispatch = Dispatch::owning::<ProcessChartState>(scope);
    let period = Rc::new(Cell::new(None::<CpuPeriod>));
    let current = period.clone();
    let mut previous = String::new();
    app.repeat(Duration::from_millis(25), move || {
        let Ok(command) = std::fs::read_to_string(&control) else {
            return;
        };
        let command = command.trim();
        if command == previous {
            return;
        }
        match command {
            "away" => bus.publish(PressedAway),
            "commands" => bus.publish(WindowsTransport::Connected(Arc::new(RecordingTransport))),
            "exited" | "single" => test_agent::serve(participant_report(command)),
            "freeze" => {
                let Some(visible) = current.get() else {
                    return;
                };
                dispatch.emit(SelectCpuPeriod(Some(visible)));
            }
            _ => return,
        }
        record_action(format_args!("step\t{command}"));
        previous = command.to_owned();
    });

    let initial = app.read::<ProcessChartState>().unwrap();
    record_action(format_args!("demand\t{}", initial.active));
    let composed_period = Cell::new(initial.composition.period);
    app.observe::<ProcessChartState>(move |update| match update {
        ProcessChartMsg::Active(active) => record_action(format_args!("demand\t{active}")),
        ProcessChartMsg::Composition(composition) => {
            let mut points = composition.total.iter().flat_map(|segment| segment.iter());
            if let Some(&(from, _)) = points.next()
                && let Some(&(to, _)) = points.last()
                && from < to
            {
                period.set(Some(CpuPeriod { from, to }));
            }
            if composed_period.replace(composition.period) != composition.period {
                record_action(format_args!("period\t{:?}", composition.period));
            }
        }
        _ => {}
    });
    let previous_phase = Cell::new(None);
    app.observe::<ParticipantProcesses>(move |event| {
        if let Some(report) = &event.0
            && let Some(phase) = report.processes.iter().find(|row| row.pid == 10)
            && let Some(phase) = match phase.name.as_ref() {
                "fixture-reused.exe" => Some("exited"),
                "fixture-worker.exe" if report.processes.len() == 1 => Some("single"),
                _ => None,
            }
            && previous_phase.replace(Some(phase)) != Some(phase)
        {
            record_action(format_args!("report\t{phase}"));
        }
    });
    app.observe::<ParticipantFailure>(|event| {
        if let Some(failure) = &event.0 {
            record_action(format_args!("failure\t{:?}", failure.outcome));
        }
    });
    app.subscribe(|_: Deactivated| record_action(format_args!("window\tdeactivated")));
    app.subscribe(|WindowPresentationChanged(presented)| {
        record_action(format_args!("window\tpresented\t{presented}"));
    });
}

struct RecordingTransport;

impl ActsOnWindows for RecordingTransport {
    fn act(&self, action: WindowsAction) -> BoxFuture<'static, u32> {
        record_action(format_args!("rpc\t{action:?}"));
        let status = if matches!(action, WindowsAction::Kill { .. }) {
            5 // ERROR_ACCESS_DENIED
        } else {
            0
        };
        Box::pin(async move { status })
    }
}

fn participant_report(phase: &str) -> WindowsReport {
    let worker = (
        10,
        "fixture-worker.exe",
        r"C:\fixture\fixture-worker.exe",
        false,
    );
    let other = (
        12,
        "fixture-other.exe",
        r"C:\other\fixture-other.exe",
        false,
    );
    let processes = match phase {
        "group" => vec![
            worker,
            (11, worker.1, r"c:\FIXTURE\FIXTURE-WORKER.EXE", false),
            other,
            (13, worker.1, worker.2, true),
        ],
        "exited" => vec![
            (10, "fixture-reused.exe", r"C:\fixture-reused.exe", false),
            other,
        ],
        "single" => vec![worker],
        _ => unreachable!(),
    };
    WindowsReport {
        machine: WindowsMachineStats {
            cpu_name: Some("Performance input fixture".into()),
            cpu_percent: 35.0,
            cpu_kernel_percent: 12.0,
            processors: vec![WindowsProcessorStats::default(); 4].into(),
            ..Default::default()
        },
        processes: processes
            .into_iter()
            .map(|(pid, name, path, kernel)| WindowsProcessStats {
                pid,
                name: name.into(),
                image_path: path.into(),
                cpu_percent: 5.0,
                is_kernel_process: kernel,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}
