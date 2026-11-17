use super::*;
use std::time::Duration;
use tokio::time::sleep;

pub(super) async fn act(
    action: WindowsAction,
    target: Arc<str>,
    selection_epoch: u64,
    cx: AsyncContext<ProcessesActor>,
) -> Acted {
    let outcome = windows_actions::request(cx, action.clone()).await;
    Acted {
        action,
        target,
        outcome,
        selection_epoch,
    }
}

pub(super) async fn release_terminated(pid: u32, selection_epoch: u64) -> ReleaseTerminated {
    sleep(Duration::from_secs(1)).await;

    ReleaseTerminated {
        pid,
        selection_epoch,
    }
}

pub(super) async fn build(
    report: Arc<WindowsReport>,
    windows: fn() -> AppWindows,
    mut rates: IoRates,
    epoch: u64,
) -> Built {
    let mut rows = rows_from_report(&report, &windows());
    rates.apply(&mut rows, tokio::time::Instant::now());
    Built {
        epoch,
        rows,
        machine: machine_summary(&report),
        rates,
    }
}
