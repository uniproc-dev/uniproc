use super::MetricsFeature;
use app_contracts::features::agents::{
    AgentConnectionState, WindowsMachineSample, WindowsMachineStats, WindowsProcessStats,
    WindowsReport, WindowsReportMessage,
};
use app_contracts::features::metrics::{
    MEMORY_OTHER_LAYER, MEMORY_REMAINDER_LAYER, MemoryProcessesState, MetricsState,
    PresentMemoryProcesses, RateMetricsState,
};
use guinea::app::Harness;
use std::sync::Arc;

#[guinea::test(iterations = 4)]
fn report_replays_do_not_duplicate_points_and_disconnect_resets_shared_data(h: &mut Harness) {
    h.install::<MetricsFeature>(&()).unwrap();
    let mut report = WindowsReport::default();
    report.machine.cpu_percent = 25.0;
    report.machine.total_physical_bytes = 8 << 30;
    report.machine.available_physical_bytes = 3 << 30;
    report.processes = vec![
        WindowsProcessStats {
            pid: 10,
            name: "sample.exe".into(),
            image_path: "C:\\sample.exe".into(),
            private_working_set_bytes: 1 << 30,
            working_set_bytes: 4 << 30,
            ..Default::default()
        },
        WindowsProcessStats {
            pid: 11,
            name: "SAMPLE.EXE".into(),
            image_path: "c:\\SAMPLE.EXE".into(),
            private_working_set_bytes: 1 << 30,
            ..Default::default()
        },
    ];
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
    let metrics = h.state::<MetricsState>();
    let (at, total) = metrics.memory_history.ready().unwrap().last().unwrap();
    assert!(h.state::<MemoryProcessesState>().sample.is_none());
    h.act::<MemoryProcessesState>(PresentMemoryProcesses(true)).settle();
    let memory = h.state::<MemoryProcessesState>();
    let memory = memory.sample.as_ref().unwrap();
    assert_eq!(memory.rows.len(), 1);
    assert_eq!(memory.rows[0].bytes, 2 << 30);
    assert_eq!(memory.other_process_bytes, 0);
    assert_eq!(memory.other_memory_bytes, 3 << 30);
    assert_eq!(memory.layers[0].points, [(at, 0.0, 25.0)]);
    assert_eq!(memory.layers[1].id, MEMORY_OTHER_LAYER);
    assert_eq!(memory.layers[1].points, [(at, 25.0, 25.0)]);
    assert_eq!(memory.layers[2].id, MEMORY_REMAINDER_LAYER);
    assert_eq!(memory.layers[2].points, [(at, 25.0, total)]);
    h.act::<MemoryProcessesState>(PresentMemoryProcesses(false)).settle();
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
    let previous = h.state::<MemoryProcessesState>();
    assert!(Arc::ptr_eq(memory, previous.sample.as_ref().unwrap()));
    h.act::<MemoryProcessesState>(PresentMemoryProcesses(true)).settle();
    assert!(!Arc::ptr_eq(memory, h.state::<MemoryProcessesState>().sample.as_ref().unwrap()));
    h.publish(WindowsReportMessage::Unavailable(
        AgentConnectionState::Disconnected,
    ))
    .settle();
    assert_eq!(*h.state::<MetricsState>(), MetricsState::default());
    assert!(h.state::<MemoryProcessesState>().sample.is_none());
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

#[guinea::test(iterations = 4)]
fn io_rates_do_not_publish_a_cpu_or_memory_update(h: &mut Harness) {
    h.install::<MetricsFeature>(&()).unwrap();
    h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport::default()))).settle();
    let slow = h.state::<MetricsState>();

    for (clock_100ns, disk_read_bytes) in [(10_000_000, 0), (20_000_000, 4_096)] {
        h.publish(WindowsMachineSample {
            machine: Arc::new(WindowsMachineStats { disk_read_bytes, ..Default::default() }),
            clock_100ns,
        }).settle();
    }

    assert!(std::rc::Rc::ptr_eq(&slow, &h.state::<MetricsState>()));
    assert_eq!(h.state::<RateMetricsState>().disk_history.ready().unwrap().last().unwrap().1, 4_096.0);
}
