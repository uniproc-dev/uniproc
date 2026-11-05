use super::MetricsFeature;
use app_contracts::features::agents::{AgentConnectionState, WindowsReport, WindowsReportMessage};
use app_contracts::features::metrics::MetricsState;
use guinea::app::Harness;
use std::sync::Arc;

#[guinea::test(iterations = 4)]
fn report_replays_do_not_duplicate_points_and_disconnect_resets_shared_data(h: &mut Harness) {
    h.install::<MetricsFeature>(&()).unwrap();
    let mut report = WindowsReport::default();
    report.machine.cpu_percent = 25.0;
    report.machine.total_physical_bytes = 8 << 30;
    report.machine.available_physical_bytes = 3 << 30;
    let report = Arc::new(report);
    h.publish(WindowsReportMessage::Report(report.clone()))
        .settle();
    h.publish(WindowsReportMessage::Report(report.clone()))
        .settle();
    assert_eq!(
        h.state::<MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .count(),
        1
    );
    assert_eq!(
        h.state::<MetricsState>()
            .memory_history
            .ready()
            .unwrap()
            .last()
            .unwrap()
            .1,
        62.5
    );
    assert_eq!(
        h.state::<MetricsState>()
            .performance
            .sample
            .as_ref()
            .unwrap()
            .cpu_percent,
        25.0
    );
    h.publish(WindowsReportMessage::Report(Arc::new((*report).clone())))
        .settle();
    assert_eq!(
        h.state::<MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .count(),
        2
    );
    h.publish(WindowsReportMessage::Unavailable(
        AgentConnectionState::Disconnected,
    ))
    .settle();
    assert_eq!(*h.state::<MetricsState>(), MetricsState::default());
    h.publish(WindowsReportMessage::Report(report)).settle();
    assert_eq!(
        h.state::<MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .count(),
        1
    );
}
