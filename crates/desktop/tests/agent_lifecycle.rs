use std::sync::{Arc, Mutex};
use std::time::Duration;

use amethystate::Store;
use app_contracts::features::agent_link::{AgentLinkState, InProcess, StartInProcess};
use app_contracts::features::agents::{
    ActionOutcome, AgentConnectionState, RunWindowsAgentInProcess, WindowsAction,
    WindowsActionRequest, WindowsReport,
};
use domain::features::agent_link::AgentLinkFeature;
use domain::features::agents::settings::AgentSettings;
use guinea::app::Harness;
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};

#[allow(dead_code)]
#[path = "../src/test_agent.rs"]
mod test_agent;

fn start(h: &mut Harness, up: bool) -> Store {
    test_agent::reset(up);

    h.app(|app| {
        let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
        app.install::<test_agent::FakeAgentFeature>()?;
        Ok(store)
    })
    .unwrap()
}

fn connect(h: &Harness) {
    h.install::<AgentLinkFeature>(&test_agent::agent_link())
        .unwrap();
    h.settled();
}

fn after(h: &Harness, seconds: u64) {
    h.advance(Duration::from_secs(seconds));
    h.settled();
}

fn agent(h: &Harness) -> AgentConnectionState {
    h.state::<AgentLinkState>().windows
}

#[guinea::test(iterations = 16, exclusive = "agent")]
fn the_service_connection_keeps_retrying_after_giving_up(h: &mut Harness) {
    start(h, false);
    connect(h);
    assert_eq!(test_agent::connects(), 1);
    assert!(h.state::<AgentLinkState>().awaiting_first_connection());

    after(h, 9);
    assert_eq!(test_agent::connects(), 4);
    assert_ne!(agent(h), AgentConnectionState::GaveUp);

    after(h, 3);
    assert_eq!(test_agent::connects(), 5);
    assert_eq!(agent(h), AgentConnectionState::GaveUp);
    assert!(h.state::<AgentLinkState>().awaiting_first_connection());

    after(h, 3);
    assert_eq!(test_agent::connects(), 6);
    assert_eq!(agent(h), AgentConnectionState::GaveUp);

    test_agent::set_up(true);
    after(h, 3);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    assert!(!h.state::<AgentLinkState>().awaiting_first_connection());
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn an_outdated_service_is_retried_and_an_updated_one_connects(h: &mut Harness) {
    start(h, false);
    test_agent::set_outdated(true);
    connect(h);
    after(h, 6);
    assert_eq!(agent(h), AgentConnectionState::Outdated);
    assert!(test_agent::connects() >= 2);

    test_agent::set_outdated(false);
    test_agent::set_up(true);
    after(h, 3);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    assert!(!h.state::<AgentLinkState>().awaiting_first_connection());
}

#[guinea::test(iterations = 4, exclusive = "agent")]
fn the_in_process_monitor_is_offered_after_five_seconds(h: &mut Harness) {
    start(h, false);
    connect(h);
    after(h, 4);
    assert!(!h.state::<AgentLinkState>().in_process_offered);
    after(h, 1);
    assert!(h.state::<AgentLinkState>().in_process_offered);
    assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Off);
    assert_eq!(test_agent::in_process_starts(), 0);
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn an_elevation_request_closes_only_the_copy_that_is_being_replaced(h: &mut Harness) {
    start(h, false);
    connect(h);
    assert!(!h.state::<AgentLinkState>().elevated);
    after(h, 5);

    h.act::<AgentLinkState>(StartInProcess).settle();
    assert_eq!(test_agent::relaunches(), 1);
    assert_eq!(test_agent::in_process_starts(), 0);
    assert_eq!(test_agent::closes(), 1);
    assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Elevating);
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn refusing_elevation_keeps_the_offer_and_the_connection_attempts(h: &mut Harness) {
    start(h, false);
    test_agent::set_relaunch_refused(true);
    connect(h);
    after(h, 5);

    for attempts in 1..=2 {
        h.act::<AgentLinkState>(StartInProcess).settle();
        assert_eq!(test_agent::relaunches(), attempts);
        assert_eq!(test_agent::closes(), 0);
        assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Off);
        assert!(h.state::<AgentLinkState>().awaiting_first_connection());
    }

    test_agent::set_up(true);
    after(h, 3);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    assert!(!h.state::<AgentLinkState>().awaiting_first_connection());
}

#[guinea::test(iterations = 4, exclusive = "agent")]
fn an_action_with_no_service_and_no_monitor_in_process_says_not_connected(h: &mut Harness) {
    start(h, false);
    connect(h);

    let scope = h.segment().scope();
    let answered = Arc::new(Mutex::new(None));
    let output = answered.clone();
    guinea::executor::spawn(async move {
        let response = scope
            .request(
                WindowsActionRequest(WindowsAction::Kill { pid: 42 }),
                Duration::from_secs(5),
            )
            .await;
        *output.lock().unwrap() = Some(response);
    });
    h.settled();
    after(h, 1);

    let outcome = answered
        .lock()
        .unwrap()
        .take()
        .expect("the service answered the request")
        .unwrap();
    assert_eq!(outcome, ActionOutcome::NotConnected);
    assert!(test_agent::in_process_actions().is_empty());
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn a_shorter_ping_interval_takes_effect_at_once(h: &mut Harness) {
    let store = start(h, true);
    connect(h);

    let interval = store
        .try_settings::<AgentSettings>()
        .unwrap()
        .ping_interval_ms();
    interval.set(60_000);
    after(h, 5);
    let before = test_agent::pings();

    interval.set(1_000);
    after(h, 2);
    assert!(
        test_agent::pings() > before,
        "a minute-long wait is not sat out after the interval shrank"
    );
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn a_service_that_drops_every_connection_at_once_is_not_hammered(h: &mut Harness) {
    start(h, true);
    test_agent::set_drops(true);
    connect(h);

    after(h, 9);
    assert!(
        test_agent::connects() <= 4,
        "one connection per three-second window, not a reconnect loop: {}",
        test_agent::connects()
    );
    assert!(
        test_agent::connects() >= 3,
        "still reconnecting: {}",
        test_agent::connects()
    );
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn a_ping_to_the_lost_service_does_not_end_the_monitor_in_process(h: &mut Harness) {
    start(h, true);
    test_agent::set_elevated(true);
    test_agent::set_slow_ping(true);
    connect(h);
    assert_eq!(agent(h), AgentConnectionState::Connected);

    test_agent::set_up(false);
    after(h, 1);
    assert_ne!(agent(h), AgentConnectionState::Connected);
    h.publish(RunWindowsAgentInProcess).settle();
    assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Running);

    after(h, 12);
    assert_eq!(
        test_agent::in_process_starts(),
        1,
        "the in-process connection was never lost"
    );
    assert_eq!(agent(h), AgentConnectionState::Connected);
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn a_lost_connection_lets_go_of_a_feed_that_never_answers(h: &mut Harness) {
    start(h, true);
    test_agent::set_silent_events(true);
    connect(h);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    assert_eq!(test_agent::waiting_for_events(), 1);

    test_agent::set_up(false);
    after(h, 1);
    assert_ne!(agent(h), AgentConnectionState::Connected);
    assert_eq!(
        test_agent::waiting_for_events(),
        0,
        "nothing waits on the lost connection"
    );

    test_agent::set_up(true);
    after(h, 4);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    assert_eq!(
        test_agent::waiting_for_events(),
        1,
        "only the new connection's feed waits"
    );
}

#[guinea::test(iterations = 8, exclusive = "agent")]
fn a_report_the_service_had_not_sent_yet_is_dropped_with_it(h: &mut Harness) {
    start(h, true);
    test_agent::set_elevated(true);
    test_agent::set_late_reports(true);
    test_agent::serve(WindowsReport::default());
    connect(h);
    assert_eq!(agent(h), AgentConnectionState::Connected);
    h.advance(Duration::from_millis(500));
    h.settled();

    h.publish(RunWindowsAgentInProcess).settle();
    assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Running);
    after(h, 3);
    assert_eq!(
        test_agent::service_reports(),
        0,
        "nothing from the service once the monitor in process took over"
    );
}

#[guinea::test(iterations = 4, exclusive = "agent")]
fn a_copy_asked_to_start_it_but_not_elevated_does_not_restart_again(h: &mut Harness) {
    start(h, false);
    test_agent::set_asked_at_start(true);
    connect(h);

    after(h, 1);
    assert_eq!(test_agent::relaunches(), 0);
    assert_eq!(test_agent::closes(), 0);
    assert_eq!(h.state::<AgentLinkState>().in_process, InProcess::Off);
}
