mod actions;
mod events;
mod tasks;

use super::actions::WindowsTransport;
use super::cpu::CpuTransport;
use super::backend::{AgentBackend, AgentEvent, InProcessError, Outdated};
use super::connection::*;
use amethystate::Field;
use app_contracts::features::agents::{
    AgentConnectionState, AgentStateRequest, RunWindowsAgentInProcess,
};
use app_contracts::features::agents::{
    RemoteScanResult, WindowsAgentInProcess, WindowsAgentRuntimeEvent, WindowsMachineSample,
    WindowsProcessEvents, WindowsReportMessage, WslAgentRuntimeEvent,
};
use futures::stream::{AbortHandle, BoxStream};
use futures::{StreamExt, future::BoxFuture};
use guinea::prelude::*;
use std::fmt::Debug;
use tracing::{info, warn};

#[derive(Clone, Debug)]
pub struct Init;

#[derive(Clone, Debug)]
pub struct Ping;

#[derive(Clone, Debug)]
pub struct StartConnect;

#[derive(Clone, Debug)]
pub struct TryConnectWithDelay {
    delay: std::time::Duration,
    epoch: u64,
}

#[derive(Clone, Debug)]
pub struct RetryTimerElapsed(u64);

#[derive(Clone, Debug)]
pub struct ConnectionLost;

#[derive(Clone, Debug)]
pub struct PingResult {
    generation: u64,
    ms: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct Streamed {
    generation: u64,
    ok: bool,
}

#[derive(Clone, Debug)]
pub struct ReconnectAfter {
    rest: std::time::Duration,
    epoch: u64,
}

#[derive(Clone, Debug)]
struct ReconnectDue(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Service,
    InProcess,
}

enum Refused {
    Failed,
    Outdated,
    InProcess(InProcessError),
}

struct ConnectResult<B: AgentBackend> {
    epoch: u64,
    result: Result<B::Client, Refused>,
}

#[derive(Debug)]
pub struct GenericAgentActor<B: AgentBackend> {
    client: Option<B::Client>,
    connection: ConnectionMachine,
    ping_in_flight: bool,
    attempt_secs: Field<u64>,
    update_interval_ms: Field<u64>,
    attempt_started: Option<tokio::time::Instant>,
    connected_at: Option<tokio::time::Instant>,
    source: Source,
    epoch: u64,
    stream: Option<(u64, Vec<AbortHandle>)>,
    generation: u64,
}

impl<B: AgentBackend> GenericAgentActor<B> {
    pub fn new(attempt_secs: Field<u64>, update_interval_ms: Field<u64>) -> Self {
        Self {
            client: None,
            connection: ConnectionMachine::new(),
            ping_in_flight: false,
            attempt_secs,
            update_interval_ms,
            attempt_started: None,
            connected_at: None,
            source: Source::Service,
            epoch: 0,
            stream: None,
            generation: 0,
        }
    }

    fn switch_to(&mut self, source: Source, cx: &AsyncContext<Self>) {
        self.source = source;
        self.epoch += 1;
        self.client = None;
        B::announce(None, cx);
        self.ping_in_flight = false;
        self.close_stream();
        self.connected_at = None;
        self.connection = ConnectionMachine::new();
    }

    fn open_stream(&mut self, cx: AsyncContext<Self>) -> Vec<BoxStream<'static, Streamed>> {
        let Some(client) = self.client.clone() else {
            return Vec::new();
        };
        self.close_stream();
        self.generation += 1;
        let generation = self.generation;
        let (streams, feeds) = tasks::streams::<B>(client, cx, generation);
        self.stream = Some((generation, feeds));
        streams
    }

    fn close_stream(&mut self) {
        if let Some((_, feeds)) = self.stream.take() {
            for feed in feeds {
                feed.abort();
            }
        }
    }

    fn attempt_window(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.attempt_secs.get())
    }

    fn apply(&mut self, event: ConnectionEvent) -> Option<Transition> {
        match self.connection.apply(event) {
            Ok(t) => Some(t),
            Err(err) => {
                warn!(
                    "[{}] FSM invalid: {:?} on {:?}",
                    B::NAME,
                    err.event,
                    err.state
                );
                None
            }
        }
    }

    fn publish_state(&self, latency_ms: Option<i32>, cx: &AsyncContext<Self>) {
        let state = self.connection.state();
        Self::publish(B::create_runtime_event(state, latency_ms).into(), cx);

        if !matches!(state, AgentConnectionState::Connected) {
            Self::publish(B::scan_unavailable(state).into(), cx);
        }
    }

    fn publish(event: AgentEvent, cx: &AsyncContext<Self>) {
        match event {
            AgentEvent::WindowsState(event) => cx.publish(event),
            AgentEvent::WslState(event) => cx.publish(event),
            AgentEvent::WindowsReport(event) => cx.publish(event),
            AgentEvent::WslReport(event) => cx.publish(event),
        }
    }

    fn connect(&mut self) -> BoxFuture<'static, ConnectResult<B>> {
        self.attempt_started = Some(tokio::time::Instant::now());
        let timeout = self.attempt_window();
        let update_interval_ms = self.update_interval_ms.clone();
        let epoch = self.epoch;
        tasks::connect::<B>(self.source, timeout, update_interval_ms, epoch)
    }
}

actor! {
    GenericAgentActor<B: AgentBackend> {
        handlers {
            Init => { send StartConnect }
            StartConnect => { task ConnectResult<B> }
            ConnectResult<B> => { send Ping, send StartConnect loop, send TryConnectWithDelay, task Streamed }
            Ping => { task PingResult }
            PingResult => { send ConnectionLost }
            Streamed => { send ConnectionLost }
            TryConnectWithDelay => { task RetryTimerElapsed }
            RetryTimerElapsed => { task ConnectResult<B> loop }
            ReconnectAfter => { task ReconnectDue }
            ReconnectDue => { send StartConnect loop }
            ConnectionLost => { send StartConnect loop, send ReconnectAfter }
        }
        subscribes {
            AgentStateRequest,
            RunWindowsAgentInProcess => { send StartConnect }
        }
        publishes { WindowsAgentRuntimeEvent, WslAgentRuntimeEvent, WindowsReportMessage, RemoteScanResult, WindowsMachineSample, WindowsProcessEvents, WindowsTransport, WindowsAgentInProcess, CpuTransport }
    }
}
