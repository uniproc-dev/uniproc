use super::*;
use guinea::app::Harness;

fn install(h: &mut Harness) {
    h.app(|app| {
        app.plugin::<guinea_plugin_store::StorePlugin>(
            guinea_plugin_store::StoreConfig::in_memory(),
        )?;
        app.install::<super::super::ProcessChartFeature>()
    })
    .unwrap();
}

fn sample(epoch: u64, from: u64, to: u64, percent: f32) -> Streamed {
    Streamed::Sample {
        epoch,
        batch: Batch {
            from,
            to,
            readings: vec![super::super::book::Reading {
                key: "fixture".into(),
                name: "fixture.exe".into(),
                image: "C:\\fixture.exe".into(),
                processes: 1,
                percent: Some(percent),
            }],
        },
    }
}

#[guinea::test(iterations = 4)]
fn changing_interval_rejects_old_replies_and_keeps_the_existing_slot(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 100, 10.0));
    h.settled();
    let id = h.state::<ProcessChartState>().cells[0].as_ref().unwrap().id;
    dispatch.emit(SetCpuInterval(500));
    h.settled();
    assert_eq!(h.state::<ProcessChartState>().interval_ms, 500);
    dispatch.emit(sample(0, 100, 200, 99.0));
    h.settled();
    assert_eq!(
        h.state::<ProcessChartState>().cells[0]
            .as_ref()
            .unwrap()
            .percent,
        Some(10.0)
    );
    dispatch.emit(sample(1, 200, 300, 20.0));
    h.settled();
    let state = h.state::<ProcessChartState>();
    assert_eq!(state.cells[0].as_ref().unwrap().id, id);
    assert_eq!(state.cells[0].as_ref().unwrap().percent, Some(20.0));
    drop(state);
    dispatch.emit(SelectCpuCells(vec![id, id]));
    h.settled();
    assert_eq!(&*h.state::<ProcessChartState>().selected, &[id]);
    assert_eq!(
        h.state::<ProcessChartState>()
            .inspection
            .statistics
            .unwrap()
            .average,
        15.0
    );
}

#[guinea::test(iterations = 4)]
fn selecting_a_period_keeps_the_entire_available_graph_and_lifetime_values(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 9800, 0.0));
    dispatch.emit(sample(0, 9800, 10000, 50.0));
    h.settled();
    let id = h.state::<ProcessChartState>().cells[0].as_ref().unwrap().id;
    dispatch.emit(SelectCpuCells(vec![id]));
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod {
        from: 9800,
        to: 10000,
    })));
    h.settled();
    let state = h.state::<ProcessChartState>();
    assert_eq!(state.inspection.statistics.unwrap().average, 50.0);
    assert_eq!(state.inspection.consumers[0].lifetime.unwrap().average, 1.0);
    assert_eq!(state.inspection.segments[0].first().unwrap().0, 0);
}

#[guinea::test(iterations = 4)]
fn a_completed_calculation_for_an_old_selection_cannot_replace_the_current_one(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 1000, 10.0));
    dispatch.emit(SelectCpuCells(vec![1]));
    h.settled();
    dispatch.emit(SelectCpuCells(Vec::new()));
    h.settled();
    dispatch.emit(Inspected {
        epoch: 1,
        selected: vec![1],
        inspection: CpuInspection::default(),
        history: Default::default(),
    });
    h.settled();
    assert!(h.state::<ProcessChartState>().selected.is_empty());
    assert!(
        h.state::<ProcessChartState>()
            .inspection
            .consumers
            .is_empty()
    );
}

#[guinea::test(iterations = 4)]
fn grid_history_is_published_without_selecting_cells_and_keeps_idle_samples(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 9500, 0.0));
    h.settled();
    dispatch.emit(sample(0, 9500, 10000, 50.0));
    h.settled();
    let state = h.state::<ProcessChartState>();
    assert!(state.selected.is_empty());
    let stats = state.history.get(&1).unwrap();
    assert_eq!((stats.average, stats.median, stats.p99), (2.5, 0.0, 50.0));
}
