use super::*;

fn reading(name: &str, percent: Option<f32>) -> Reading {
    Reading {
        key: name.into(),
        name: name.into(),
        image: name.into(),
        processes: 1,
        percent,
    }
}

#[test]
fn elapsed_time_weights_statistics_instead_of_the_number_of_reports() {
    let mut book = Book::default();
    book.take(0, 9800, vec![reading("a", Some(0.0))]);
    book.take(9800, 10000, vec![reading("a", Some(50.0))]);
    let result = book.inspect(&[1], None);
    let stats = result.statistics.unwrap();
    assert_eq!(
        (stats.average, stats.median, stats.p99, stats.measured_ms),
        (1.0, 0.0, 50.0, 10000)
    );
    let selected = book.inspect(
        &[1],
        Some(CpuPeriod {
            from: 9800,
            to: 10000,
        }),
    );
    assert_eq!(selected.statistics.unwrap().median, 50.0);
}

#[test]
fn group_percentiles_are_computed_after_summing_synchronized_loads() {
    let mut book = Book::default();
    book.take(
        0,
        1000,
        vec![reading("a", Some(40.0)), reading("b", Some(0.0))],
    );
    book.take(
        1000,
        2000,
        vec![reading("a", Some(0.0)), reading("b", Some(40.0))],
    );
    let result = book.inspect(&[1, 2, 1], None);
    assert_eq!(result.statistics.unwrap().p99, 40.0);
    assert_eq!(result.statistics.unwrap().median, 40.0);
    assert_eq!(result.consumers.len(), 2);
}

#[test]
fn missing_samples_and_disconnected_time_are_not_idle_cpu() {
    let mut book = Book::default();
    book.take(0, 1000, vec![reading("a", Some(20.0))]);
    book.take(1000, 2000, vec![reading("a", None)]);
    book.disconnect();
    book.take(5000, 6000, vec![reading("a", Some(20.0))]);
    assert_eq!(
        book.inspect(&[1], None).statistics.unwrap().measured_ms,
        2000
    );
    assert_eq!(book.inspect(&[1], None).statistics.unwrap().average, 20.0);
}

#[test]
fn expired_slots_are_reused_without_moving_survivors_or_reusing_their_identity() {
    let mut book = Book::default();
    book.take(
        0,
        1000,
        vec![reading("a", Some(1.0)), reading("b", Some(2.0))],
    );
    let later = Limit::RetainMs + 1000;
    book.take(later - 1, later, vec![reading("b", Some(2.0))]);
    assert!(book.cells()[0].is_none());
    assert_eq!(book.cells()[1].as_ref().unwrap().id, 2);
    book.take(
        later,
        later + 1,
        vec![reading("b", Some(0.0)), reading("c", Some(3.0))],
    );
    assert_eq!(book.cells()[0].as_ref().unwrap().id, 3);
    assert_eq!(book.cells()[1].as_ref().unwrap().id, 2);
    assert_eq!(book.cells()[1].as_ref().unwrap().percent, Some(0.0));
}

#[test]
fn detailed_history_is_bounded_but_lifetime_statistics_keep_the_whole_recording() {
    let mut book = Book::default();
    for at in 0..Limit::Runs as u64 + 10 {
        book.take(
            at,
            at + 1,
            vec![reading("a", Some(if at % 2 == 0 { 0.0 } else { 10.0 }))],
        );
    }
    let record = book.slots[0].as_ref().unwrap();
    assert_eq!(record.runs.len(), Limit::Runs);
    let result = book.inspect(&[1], None);
    assert_eq!(
        result.consumers[0].lifetime.unwrap().measured_ms,
        Limit::Runs as u64 + 10
    );
    assert_eq!(result.available.unwrap().from, 10);
}

#[test]
fn idle_history_compresses_and_invalid_values_stay_unavailable() {
    let mut book = Book::default();
    for at in 0..10000 {
        book.take(at, at + 1, vec![reading("a", Some(0.0))]);
    }
    assert_eq!(book.slots[0].as_ref().unwrap().runs.len(), 1);
    book.take(10000, 10001, vec![reading("a", Some(f32::NAN))]);
    assert_eq!(book.cells()[0].as_ref().unwrap().percent, None);
    assert_eq!(
        book.inspect(&[1], None).statistics.unwrap().measured_ms,
        10000
    );
}

#[test]
fn a_new_executable_does_not_hide_the_older_members_recording() {
    let mut book = Book::default();
    book.take(0, 1000, vec![reading("a", Some(10.0))]);
    book.take(
        1000,
        2000,
        vec![reading("a", Some(10.0)), reading("b", Some(10.0))],
    );
    let inspected = book.inspect(&[1, 2], None);
    assert_eq!(inspected.available, Some(CpuPeriod { from: 0, to: 2000 }));
    assert_eq!(inspected.statistics.unwrap().average, 15.0);
    let selected = book.inspect(
        &[1, 2],
        Some(CpuPeriod {
            from: 1000,
            to: 2000,
        }),
    );
    assert_eq!(selected.statistics.unwrap().average, 20.0);
    assert_eq!(selected.segments[0].first().unwrap().0, 0);
}

#[test]
fn restored_positions_survive_restart_without_restoring_stale_cpu_or_history() {
    let mut before = Book::default();
    before.take(
        0,
        1000,
        vec![reading("b", Some(5.0)), reading("a", Some(7.0))],
    );
    let saved = before.saved();
    let mut after = Book::restore(saved, 2000);
    assert!(after.cells()[0].as_ref().unwrap().percent.is_none());
    assert!(after.inspect(&[1], None).statistics.is_none());
    after.take(
        2000,
        3000,
        vec![reading("a", Some(0.0)), reading("b", Some(1.0))],
    );
    assert_eq!(&*after.cells()[0].as_ref().unwrap().name, "b");
    assert_eq!(&*after.cells()[1].as_ref().unwrap().name, "a");
    let expired = Book::restore(after.saved(), 3000 + Limit::RetainMs);
    assert!(expired.cells().iter().all(Option::is_none));
}

#[test]
fn small_loads_are_summed_before_any_percentile_rounding() {
    let mut book = Book::default();
    let readings = (0..500)
        .map(|id| reading(&format!("fixture-{id}"), Some(0.04)))
        .collect();
    book.take(0, 1000, readings);
    let ids: Vec<_> = book.cells().iter().flatten().map(|cell| cell.id).collect();
    let stats = book.inspect(&ids, None).statistics.unwrap();
    assert!((stats.average - 20.0).abs() < 0.0001);
    assert!((stats.p99 - 20.0).abs() < 0.0001);
    assert!(std::mem::size_of::<Run>() <= 32);
}

#[test]
#[ignore]
fn measure_full_map_inspection() {
    let mut book = Book::default();
    let readings: Vec<_> = (0..500)
        .map(|id| reading(&format!("fixture-{id}"), Some(0.04)))
        .collect();
    for tick in 0..4096 {
        let mut sample = readings.clone();
        for (id, reading) in sample.iter_mut().enumerate() {
            reading.percent = Some(((tick + id as u64) % 10) as f32 / 100.0);
        }
        book.take(tick * 100, (tick + 1) * 100, sample);
    }
    let ids: Vec<_> = book.cells().iter().flatten().map(|cell| cell.id).collect();
    for count in [1, 10, 100, 500] {
        let started = std::time::Instant::now();
        let inspection = book.inspect(&ids[..count], None);
        eprintln!(
            "{count} selected, 4096 changes each: {:?}, {} segments",
            started.elapsed(),
            inspection.segments.len()
        );
        assert!(inspection.statistics.is_some());
    }
    let started = std::time::Instant::now();
    let snapshot = book.clone();
    eprintln!("Snapshot: {:?}", started.elapsed());
    let started = std::time::Instant::now();
    book.take(409600, 409700, readings);
    eprintln!(
        "First ingestion while snapshot is held: {:?}",
        started.elapsed()
    );
    assert_eq!(
        snapshot.inspect(&ids[..1], None).available.unwrap().to,
        409600
    );
    let bytes: usize = book
        .slots
        .iter()
        .flatten()
        .map(|r| r.runs.len() * std::mem::size_of::<Run>() + std::mem::size_of_val(&*r.lifetime))
        .sum();
    eprintln!(
        "Detailed run payload and lifetime counters, excluding collection overhead: {bytes} bytes"
    );
}

#[test]
fn a_background_snapshot_keeps_its_readings_while_new_samples_arrive() {
    let mut book = Book::default();
    book.take(
        0,
        1000,
        vec![reading("a", Some(10.0)), reading("b", Some(5.0))],
    );
    let mut snapshot = book.clone();
    snapshot.retain_snapshot(&[1]);
    book.take(1000, 2000, vec![reading("a", Some(20.0))]);
    let old = snapshot.inspect(&[1], None);
    assert_eq!(old.available, Some(CpuPeriod { from: 0, to: 1000 }));
    assert_eq!(old.consumers.len(), 1);
    assert_eq!(old.consumers[0].lifetime.unwrap().average, 10.0);
    assert_eq!(
        book.inspect(&[1], None).consumers[0]
            .lifetime
            .unwrap()
            .average,
        15.0
    );
}
