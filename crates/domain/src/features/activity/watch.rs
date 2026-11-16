use super::actor::{Flush, Refresh};
use guinea::prelude::*;
use std::time::Duration;

struct Pace;

#[expect(non_upper_case_globals)]
impl Pace {
    const Refresh: Duration = Duration::from_secs(5);
    const Flush: Duration = Duration::from_millis(250);
}

feature! { pub ActivityWatchFeature {} }

#[installs]
fn activity_watch(cx: &Install) -> anyhow::Result<ActivityWatchFeature> {
    watch(cx);

    Ok(ActivityWatchFeature)
}

fn watch(cx: &Install) {
    let clock = cx.spawn(ActivityClock);
    clock.send(Refresh);
    let wake = clock.clone();
    cx.on_wake(move || wake.send(Refresh));
    cx.every(Pace::Refresh, || Refresh, clock.clone())
        .named("activity-refresh");
    cx.every(Pace::Flush, || Flush, clock.clone())
        .named("activity-flush");
}

#[derive(Debug)]
struct ActivityClock;

actor! {
    ActivityClock {
        handlers { Refresh, Flush }
        publishes { Refresh, Flush }
    }
}

#[handler]
fn refresh(In(_, _, cx): In<ActivityClock, Refresh>) {
    cx.publish(Refresh);
}

#[handler]
fn flush(In(_, _, cx): In<ActivityClock, Flush>) {
    cx.publish(Flush);
}
