use super::*;

pub(super) async fn act(
    action: WindowsAction,
    target: Arc<str>,
    cx: AsyncContext<ProcessesActor>,
) -> Acted {
    let outcome = windows_actions::request(cx, action.clone()).await;
    Acted {
        action,
        target,
        outcome,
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
