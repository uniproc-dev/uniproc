use super::*;

#[handler]
fn on_windows_report(In(this, msg, cx): In<ProcessesActor, WindowsReportMessage>) {
    match msg {
        WindowsReportMessage::Report(report) => {
            if let Some(work) = build(this, report) {
                cx.task().spawn(work);
            }
        }
        WindowsReportMessage::Unavailable(state) => {
            this.epoch += 1;
            this.pending = None;
            this.agent_state = state;
            this.publish_rows();
        }
    }
}

#[handler]
fn on_built(
    In(
        this,
        Built {
            epoch,
            rows,
            machine,
            rates,
        },
        cx,
    ): In<ProcessesActor, Built>,
) {
    this.building = false;

    if epoch == this.epoch {
        this.io_rates = rates;
        this.agent_state = AgentConnectionState::Connected;
        this.machine_summary = machine;
        this.rows = Rc::from(rows);
        this.publish_rows();
    }

    if let Some(report) = this.pending.take() {
        if let Some(work) = build(this, report) {
            cx.task().spawn(work);
        }
    }
}

#[handler]
fn on_linux_scan(In(this, msg, _): In<ProcessesActor, RemoteScanResult>) {
    let environments = match msg {
        RemoteScanResult::Scan(scan) => {
            environments_from_scan(&scan, &mut this.linux_rates, tokio::time::Instant::now())
        }
        RemoteScanResult::Unavailable(_) => {
            this.linux_rates = IoRates::default();

            Vec::new()
        }
    };

    this.publish_wsl(environments);
}

#[handler]
fn on_pressed_away(In(this, _msg, _): In<ProcessesActor, PressedAway>) {
    this.clear_selection();
}

#[handler]
fn on_woke(In(this, Woke, cx): In<ProcessesActor, Woke>) {
    this.epoch += 1;
    this.io_rates = IoRates::default();
    this.linux_rates = IoRates::default();
    cx.publish(AgentStateRequest);
}

#[handler]
fn on_acted(
    In(
        this,
        Acted {
            action,
            target,
            outcome,
        },
        _,
    ): In<ProcessesActor, Acted>,
) {
    if outcome == ActionOutcome::Done {
        return;
    }
    tracing::warn!(?action, ?outcome, "the action did not go through");
    this.push.send(ProcessesMsg::SetFailure(Some(ActionFailure {
        action,
        target,
        outcome,
    })));
}
