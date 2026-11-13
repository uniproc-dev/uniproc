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
fn bounded_runs_and_immutable_snapshots_keep_independent_values() {
    let mut book = Book::default();
    for at in 0..Limit::Runs as u64 + 10 {
        book.take(at, at + 1, vec![reading("a", Some((at % 2) as f32))]);
    }
    assert_eq!(book.slots[0].as_ref().unwrap().runs.len(), Limit::Runs);
    assert!(book.slots[0].as_ref().unwrap().trimmed);
    let snapshot = book.clone();
    book.take(5000, 6000, vec![reading("a", Some(20.0))]);
    assert_eq!(
        snapshot.slots[0].as_ref().unwrap().runs.back().unwrap().to,
        Limit::Runs as u64 + 10
    );
    assert_eq!(
        book.slots[0].as_ref().unwrap().runs.back().unwrap().to,
        6000
    );
}

#[test]
fn idle_is_compressed_and_invalid_samples_remain_unknown() {
    let mut book = Book::default();
    for at in 0..10000 {
        book.take(at, at + 1, vec![reading("a", Some(0.0))]);
    }
    assert_eq!(book.slots[0].as_ref().unwrap().runs.len(), 1);
    book.take(10000, 10001, vec![reading("a", Some(f32::NAN))]);
    assert_eq!(
        book.slots[0].as_ref().unwrap().runs.back().unwrap().value,
        None
    );
    book.disconnect();
    assert_eq!(book.cells()[0].as_ref().unwrap().percent, None);
}

#[test]
fn identity_survives_reports_and_expired_executables_release_their_storage() {
    let mut book = Book::default();
    book.take(
        0,
        1000,
        vec![reading("a", Some(1.0)), reading("b", Some(0.0))],
    );
    book.take(1000, 1000 + Limit::RetainMs, vec![reading("b", Some(0.0))]);
    assert!(book.cells()[0].is_none());
    assert_eq!(book.cells()[1].as_ref().unwrap().id, 2);
    book.take(
        1000 + Limit::RetainMs,
        2000 + Limit::RetainMs,
        vec![reading("b", Some(0.0)), reading("c", Some(1.0))],
    );
    assert_eq!(book.cells()[0].as_ref().unwrap().id, 3);
    assert_eq!(book.cells()[1].as_ref().unwrap().id, 2);
}

#[test]
fn restored_registry_does_not_restore_cpu_readings() {
    let mut book = Book::default();
    book.take(0, 1000, vec![reading("a", Some(1.0))]);
    let restored = Book::restore(book.saved(), 2000);
    assert_eq!(restored.cells()[0].as_ref().unwrap().percent, None);
    assert!(restored.totals.is_empty());
    assert!(restored.slots[0].as_ref().unwrap().runs.is_empty());
}
