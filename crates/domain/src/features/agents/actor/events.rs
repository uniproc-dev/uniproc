use super::*;
use std::time::Duration;

#[handler]
fn init<B: AgentBackend>(In(this, _msg, cx): In<GenericAgentActor<B>, Init>) {
    info!("[{}] Actor init", B::NAME);
    this.publish_state(None, &cx.async_ctx());
    cx.send(StartConnect);
}

#[handler]
fn start_connect<B: AgentBackend>(In(this, _msg, cx): In<GenericAgentActor<B>, StartConnect>) {
    if let Some(t) = this.apply(ConnectionEvent::BeginConnect)
        && t.to == AgentConnectionState::Connecting
    {
        this.publish_state(None, &cx.async_ctx());
        cx.task().spawn(this.connect());
    }
}

#[handler]
fn on_connect_result<B: AgentBackend>(
    In(this, ConnectResult { epoch, result }, cx): In<GenericAgentActor<B>, ConnectResult<B>>,
) {
    if epoch != this.epoch {
        return;
    }

    let event = match result {
        Ok(client) => {
            if this.apply(ConnectionEvent::ConnectSucceeded).is_some() {
                info!("[{}] Connected ({:?})", B::NAME, this.source);

                if this.source == Source::InProcess {
                    B::in_process_started(Ok(()), &cx.async_ctx());
                }

                B::announce(Some(&client), &cx.async_ctx());
                this.client = Some(client);
                this.connected_at = Some(tokio::time::Instant::now());
                this.ping_in_flight = false;
                this.publish_state(None, &cx.async_ctx());
                cx.send(Ping);

                for (lane, stream) in this.open_stream(cx.async_ctx()).into_iter().enumerate() {
                    cx.task()
                        .latest()
                        .keyed(lane)
                        .pour(stream, std::convert::identity);
                }
            }

            return;
        }
        Err(Refused::InProcess(error)) => {
            warn!(agent = B::NAME, %error, "back to the service");

            B::in_process_started(Err(&error), &cx.async_ctx());
            this.switch_to(Source::Service, &cx.async_ctx());
            cx.send(StartConnect);
            return;
        }
        Err(Refused::Failed) => ConnectionEvent::ConnectFailed,
        Err(Refused::Outdated) => ConnectionEvent::ConnectOutdated,
    };

    if let Some(t) = this.apply(event) {
        this.client = None;

        B::announce(None, &cx.async_ctx());
        this.publish_state(None, &cx.async_ctx());

        if t.effect == TransitionEffect::ScheduleRetry {
            let spent = this
                .attempt_started
                .map_or(Duration::ZERO, |started| started.elapsed());
            cx.send(TryConnectWithDelay {
                delay: retry_in(this.attempt_window(), spent),
                epoch: this.epoch,
            });
        }
    }
}

#[handler]
fn ping<B: AgentBackend>(In(this, _msg, cx): In<GenericAgentActor<B>, Ping>) {
    if !matches!(this.connection.state(), AgentConnectionState::Connected) || this.ping_in_flight {
        return;
    }

    let Some(client) = this.client.clone() else {
        return;
    };

    this.ping_in_flight = true;
    let generation = this.generation;
    cx.task().spawn(async move {
        let ms = match B::ping(&client).await {
            Ok(ms) => Some(ms),
            Err(err) => {
                warn!("[{}] Ping failed: {err}", B::NAME);
                None
            }
        };
        PingResult { generation, ms }
    });
}

#[handler]
fn on_ping_result<B: AgentBackend>(
    In(this, PingResult { generation, ms }, cx): In<GenericAgentActor<B>, PingResult>,
) {
    if !this.ping_in_flight || generation != this.generation {
        return;
    }

    this.ping_in_flight = false;

    match ms {
        Some(ms) => this.publish_state(Some(ms), &cx.async_ctx()),
        None => cx.send(ConnectionLost),
    }
}

#[handler]
fn on_streamed<B: AgentBackend>(
    In(this, Streamed { generation, ok }, cx): In<GenericAgentActor<B>, Streamed>,
) {
    if ok
        || this
            .stream
            .as_ref()
            .is_none_or(|(current, _)| *current != generation)
    {
        return;
    }

    this.close_stream();
    cx.send(ConnectionLost);
}

#[handler]
fn schedule_retry<B: AgentBackend>(
    In(_, TryConnectWithDelay { delay, epoch }, cx): In<GenericAgentActor<B>, TryConnectWithDelay>,
) {
    cx.task().spawn(async move {
        tokio::time::sleep(delay).await;

        RetryTimerElapsed(epoch)
    });
}

#[handler]
fn on_retry_elapsed<B: AgentBackend>(
    In(this, RetryTimerElapsed(epoch), cx): In<GenericAgentActor<B>, RetryTimerElapsed>,
) {
    if epoch != this.epoch {
        return;
    }

    if let Some(t) = this.apply(ConnectionEvent::RetryDelayElapsed)
        && t.to == AgentConnectionState::Connecting
    {
        this.publish_state(None, &cx.async_ctx());
        cx.task().spawn(this.connect());
    }
}

#[handler]
fn reconnect_after<B: AgentBackend>(
    In(_, ReconnectAfter { rest, epoch }, cx): In<GenericAgentActor<B>, ReconnectAfter>,
) {
    cx.task().spawn(async move {
        tokio::time::sleep(rest).await;

        ReconnectDue(epoch)
    });
}

#[handler]
fn reconnect_due<B: AgentBackend>(
    In(this, ReconnectDue(epoch), cx): In<GenericAgentActor<B>, ReconnectDue>,
) {
    if epoch == this.epoch {
        cx.send(StartConnect);
    }
}

#[handler]
fn on_connection_lost<B: AgentBackend>(
    In(this, _msg, cx): In<GenericAgentActor<B>, ConnectionLost>,
) {
    if this.apply(ConnectionEvent::ConnectionLost).is_none() {
        return;
    }
    warn!("[{}] Connection lost", B::NAME);
    this.client = None;

    B::announce(None, &cx.async_ctx());
    this.ping_in_flight = false;
    this.close_stream();
    this.publish_state(None, &cx.async_ctx());
    let lasted = this
        .connected_at
        .take()
        .map_or(Duration::MAX, |at| at.elapsed());

    match retry_in(this.attempt_window(), lasted) {
        Duration::ZERO => cx.send(StartConnect),
        rest => {
            warn!(
                "[{}] the connection lasted {lasted:?}; reconnecting in {rest:?}",
                B::NAME
            );

            cx.send(ReconnectAfter {
                rest,
                epoch: this.epoch,
            });
        }
    }
}

#[handler]
fn on_state_request<B: AgentBackend>(
    In(this, _msg, cx): In<GenericAgentActor<B>, AgentStateRequest>,
) {
    this.publish_state(None, &cx.async_ctx());
}
