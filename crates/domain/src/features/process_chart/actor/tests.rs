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
            total: Some(percent),
            capacity_ms: Some((to - from) as f64 * 12.0),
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
fn persistent_composition_tracks_live_history_and_resumes_after_a_brush(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(PresentProcessChart(true));
    h.settled();
    dispatch.emit(SetPersistentCpuComposition(true));
    dispatch.emit(sample(1, 0, 1000, 20.0));
    h.settled();
    assert!(h.state::<ProcessChartState>().persistent);
    assert_eq!(h.state::<ProcessChartState>().selected_period, None);
    assert_eq!(h.state::<ProcessChartState>().composition.rows[0].average, Some(20.0));
    dispatch.emit(sample(1, 1000, 2000, 80.0));
    h.settled();
    assert_eq!(h.state::<ProcessChartState>().composition.window.unwrap().to, 2000);
    assert_eq!(h.state::<ProcessChartState>().composition.rows[0].average, Some(50.0));
    let selected = CpuPeriod { from: 200, to: 800 };
    dispatch.emit(SelectCpuPeriod(Some(selected)));
    h.settled();
    let frozen = h.state::<ProcessChartState>().composition.clone();
    dispatch.emit(sample(1, 2000, 3000, 50.0));
    h.settled();
    assert!(Arc::ptr_eq(&frozen, &h.state::<ProcessChartState>().composition));
    dispatch.emit(SelectCpuPeriod(None));
    h.settled();
    assert_eq!(h.state::<ProcessChartState>().selected_period, None);
    assert_eq!(h.state::<ProcessChartState>().composition.window.unwrap().to, 3000);
    assert!(!h.state::<ProcessChartState>().composition.rows.is_empty());
    dispatch.emit(SetPersistentCpuComposition(false));
    h.settled();
    assert!(h.state::<ProcessChartState>().composition.rows.is_empty());
}

#[guinea::test(iterations = 4)]
fn persistent_composition_is_restored_from_settings(h: &mut Harness) {
    use guinea_plugin_store::StoreAccess;
    let store = h.app(|app| {
        let guinea_plugin_store::StorePlugin(store, _) = app.plugin::<guinea_plugin_store::StorePlugin>(
            guinea_plugin_store::StoreConfig::in_memory(),
        )?;
        store.try_settings::<ProcessChartSettings>()?.persistent().set(true);
        app.install::<super::super::ProcessChartFeature>()?;
        Ok(store)
    }).unwrap();
    assert!(h.state::<ProcessChartState>().persistent);
    h.dispatch::<ProcessChartState>().emit(SetPersistentCpuComposition(false));
    h.settled();
    assert!(!store.try_settings::<ProcessChartSettings>().unwrap().persistent().get());
}

#[guinea::test(iterations = 4)]
fn range_selection_freezes_the_display_but_recording_continues_until_cleared(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 1000, 30.0));
    h.settled();
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod { from: 200, to: 800 })));
    h.settled();
    let frozen = h.state::<ProcessChartState>().composition.clone();
    assert_eq!(frozen.average, Some(30.0));
    dispatch.emit(sample(0, 1000, 2000, 90.0));
    h.settled();
    assert!(Arc::ptr_eq(
        &h.state::<ProcessChartState>().composition,
        &frozen
    ));
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod { from: 100, to: 600 })));
    h.settled();
    assert_eq!(
        h.state::<ProcessChartState>()
            .composition
            .window
            .unwrap()
            .to,
        1000
    );
    dispatch.emit(SelectCpuPeriod(None));
    h.settled();
    let live = &h.state::<ProcessChartState>().composition;
    assert_eq!(live.window.unwrap().to, 2000);
    assert!(live.rows.is_empty() && live.layers.is_empty());
}

#[guinea::test(iterations = 4)]
fn changing_interval_rejects_old_replies_without_resetting_history(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 1000, 10.0));
    h.settled();
    dispatch.emit(SetCpuInterval(500));
    h.settled();
    assert_eq!(h.state::<ProcessChartState>().interval_ms, 500);
    dispatch.emit(sample(0, 1000, 2000, 99.0));
    h.settled();
    assert_eq!(
        h.state::<ProcessChartState>()
            .composition
            .window
            .unwrap()
            .to,
        1000
    );
    dispatch.emit(sample(1, 1000, 2000, 20.0));
    h.settled();
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod { from: 0, to: 2000 })));
    h.settled();
    let state = h.state::<ProcessChartState>();
    assert_eq!(state.composition.rows[0].average, Some(15.0));
    assert_eq!(state.composition.rows[0].id, 1);
}

#[guinea::test(iterations = 4)]
fn completed_work_for_an_old_period_cannot_restore_a_cleared_selection(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 1000, 10.0));
    h.settled();
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod { from: 0, to: 1000 })));
    h.settled();
    let selected = (*h.state::<ProcessChartState>().composition).clone();
    dispatch.emit(SelectCpuPeriod(None));
    h.settled();
    dispatch.emit(Inspected {
        epoch: 1,
        composition: selected,
    });
    h.settled();
    assert!(h.state::<ProcessChartState>().composition.period.is_none());
    assert!(h.state::<ProcessChartState>().composition.rows.is_empty());
}

#[guinea::test(iterations = 4)]
fn brush_uses_the_painted_window_even_if_newer_samples_have_arrived(h: &mut Harness) {
    install(h);
    let dispatch = h.dispatch::<ProcessChartState>();
    dispatch.emit(sample(0, 0, 1000, 20.0));
    h.settled();
    dispatch.emit(sample(0, 1000, 2000, 90.0));
    h.settled();
    dispatch.emit(FreezeCpuWindow(CpuPeriod { from: 0, to: 1000 }));
    dispatch.emit(sample(0, 2000, 3000, 50.0));
    dispatch.emit(SelectCpuPeriod(Some(CpuPeriod { from: 200, to: 800 })));
    h.settled();
    {
        let state = h.state::<ProcessChartState>();
        let view = &state.composition;
        assert_eq!(view.window, Some(CpuPeriod { from: 0, to: 1000 }));
        assert_eq!(view.total[0].last().unwrap().0, 1000);
        assert_eq!(view.average, Some(20.0));
    }
    dispatch.emit(SelectCpuPeriod(None));
    h.settled();
    assert_eq!(
        h.state::<ProcessChartState>()
            .composition
            .window
            .unwrap()
            .to,
        3000
    );
}
