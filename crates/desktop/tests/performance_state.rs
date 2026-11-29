use std::sync::Arc;
use std::time::Duration;

use app_contracts::features::agents::{
    WindowsProcessStats, WindowsProcessorStats, WindowsReport, WindowsReportMessage,
};
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::process_chart::{PresentProcessChart, ProcessChartState};
use app_contracts::features::window::WindowPresentationChanged;
use domain::features::metrics::MetricsFeature;
use domain::features::process_chart::ProcessChartFeature;
use guinea::app::Harness;
use guinea_plugin_store::{StoreConfig, StorePlugin};

#[guinea::test(iterations = 4)]
fn live_cpu_composition_keeps_the_same_points_as_shared_history(h: &mut Harness) {
    h.app(|app| {
        app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
        app.install::<ProcessChartFeature>()?;
        Ok(())
    })
    .unwrap();
    h.install::<MetricsFeature>(&()).unwrap();

    let mut sample = WindowsReport::default();
    sample.machine.processors = vec![WindowsProcessorStats::default(); 8].into();
    sample.processes.push(WindowsProcessStats {
        pid: 42,
        name: "fixture.exe".into(),
        image_path: "C:\\fixtures\\fixture.exe".into(),
        cpu_percent: 12.0,
        ..Default::default()
    });
    let mut report = |cpu| {
        // MetricsActor timestamps reports with the system monotonic clock.
        std::thread::sleep(Duration::from_millis(3));
        sample.machine.cpu_percent = cpu;
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone())))
            .settle();
        h.settled();
    };
    for cpu in [20.0, 20.0] {
        report(cpu);
    }
    assert!(!h.state::<ProcessChartState>().active);
    let end = h
        .state::<MetricsState>()
        .cpu_history
        .ready()
        .unwrap()
        .last()
        .unwrap()
        .0;

    h.act::<ProcessChartState>(PresentProcessChart(true))
        .settle();
    h.settled();
    assert!(h.state::<ProcessChartState>().active);
    for cpu in [35.0, 50.0, 65.0] {
        report(cpu);
    }

    let state = h.state::<ProcessChartState>();
    assert!(state.composition.window.unwrap().to > end);
    assert!(
        state
            .composition
            .rows
            .iter()
            .any(|row| &*row.name == "fixture.exe"),
        "composition window {:?}, rows {:?}, total {:?}",
        state.composition.window,
        state.composition.rows,
        state.composition.total
    );
    let history: Vec<_> = h
        .state::<MetricsState>()
        .cpu_history
        .ready()
        .unwrap()
        .iter()
        .copied()
        .collect();
    assert_eq!(&*state.composition.total[0], history.as_slice());

    h.act::<ProcessChartState>(PresentProcessChart(false))
        .settle();
    assert!(!h.state::<ProcessChartState>().active);
}

#[guinea::test(iterations = 4)]
fn shared_cpu_history_keeps_sampling_while_the_window_is_hidden(h: &mut Harness) {
    h.install::<MetricsFeature>(&()).unwrap();
    let publish = |cpu_percent| {
        let mut sample = WindowsReport::default();
        sample.machine.cpu_percent = cpu_percent;
        h.publish(WindowsReportMessage::Report(Arc::new(sample)))
            .settle();
    };

    publish(42.0);
    let before = cpu_history(h);
    assert!(!before.is_empty());
    h.publish(WindowPresentationChanged(false)).settle();
    for cpu in [66.0, 77.0] {
        h.advance(Duration::from_secs(1));
        publish(cpu);
    }
    let hidden = cpu_history(h);
    assert!(hidden.starts_with(&before));
    assert_eq!(
        hidden[before.len()..]
            .iter()
            .map(|point| point.1)
            .collect::<Vec<_>>(),
        [66.0, 77.0]
    );

    h.publish(WindowPresentationChanged(true)).settle();
    assert_eq!(cpu_history(h), hidden);
}

fn cpu_history(h: &Harness) -> Vec<(u64, f32)> {
    h.state::<MetricsState>()
        .cpu_history
        .ready()
        .unwrap()
        .iter()
        .copied()
        .collect()
}

#[guinea::test(iterations = 4)]
fn sleeping_performance_scope_reads_the_accumulated_shared_history_on_wake(h: &mut Harness) {
    // Model Shell owning sampling above the kept Performance route.
    h.install::<MetricsFeature>(&()).unwrap();
    let performance = h.child();
    let publish = |cpu_percent| {
        h.advance(Duration::from_secs(1));
        let mut report = WindowsReport::default();
        report.machine.cpu_percent = cpu_percent;
        h.publish(WindowsReportMessage::Report(Arc::new(report)))
            .settle();
    };

    publish(42.0);
    let before = performance.state::<MetricsState>();
    let history = before.cpu_history.ready().unwrap();
    assert_eq!(history.last().unwrap().1, 42.0);

    performance.scope().sleep();
    publish(66.0);
    let while_asleep = h.state::<MetricsState>();
    let updated = while_asleep.cpu_history.ready().unwrap();
    let points: Vec<_> = updated.iter().copied().collect();
    assert!(points.starts_with(&history.iter().copied().collect::<Vec<_>>()));
    assert_eq!(points.len(), history.iter().count() + 1);
    assert_eq!(points.last().unwrap().1, 66.0);

    performance.scope().wake();
    h.settled();
    assert!(std::rc::Rc::ptr_eq(
        &performance.state::<MetricsState>(),
        &while_asleep
    ));
}
