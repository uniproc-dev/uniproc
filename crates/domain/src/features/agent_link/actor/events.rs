use super::*;

#[handler]
fn request_state(In(_, _, cx): In<AgentLinkActor, AgentStateRequest>) {
    cx.publish(AgentStateRequest);
}

#[handler]
fn on_windows_agent(
    In(this, WindowsAgentRuntimeEvent { state, .. }, _): In<
        AgentLinkActor,
        WindowsAgentRuntimeEvent,
    >,
) {
    if this.last == Some(state) {
        return;
    }

    this.last = Some(state);
    this.push.send(AgentLinkMsg::Windows(state));
}

#[handler]
fn on_in_process(In(this, started, _): In<AgentLinkActor, WindowsAgentInProcess>) {
    this.set(match started {
        WindowsAgentInProcess::Running => InProcess::Running,
        WindowsAgentInProcess::NotElevated => InProcess::NotElevated,
        WindowsAgentInProcess::Failed => InProcess::Failed,
    });
}

#[handler]
fn on_relaunched(In(this, Relaunched(relaunched), _): In<AgentLinkActor, Relaunched>) {
    match relaunched {
        Ok(()) => {
            tracing::info!("uniproc restarts as administrator to monitor in process");
            (this.elevation.close)();
        }
        Err(RelaunchError::Refused) => this.set(InProcess::Off),
        Err(RelaunchError::Failed(error)) => {
            tracing::warn!(%error, "uniproc did not restart as administrator");
            this.set(InProcess::Failed);
        }
    }
}

#[handler]
fn offer_in_process_later(In(this, _, cx): In<AgentLinkActor, OfferInProcessLater>) {
    cx.task().pushing(this.push).spawn(async {
        tokio::time::sleep(Offer::InProcessAfter).await;
        AgentLinkMsg::OfferInProcess
    });
}
