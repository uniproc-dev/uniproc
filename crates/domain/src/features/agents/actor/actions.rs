use super::*;

#[handler]
fn run_in_process<B: AgentBackend>(
    In(this, _msg, cx): In<GenericAgentActor<B>, RunWindowsAgentInProcess>,
) {
    if !B::SUPPORTS_IN_PROCESS || this.source == Source::InProcess {
        return;
    }
    info!(
        "[{}] monitoring in process instead of through the service",
        B::NAME
    );

    this.switch_to(Source::InProcess, &cx.async_ctx());
    cx.send(StartConnect);
}
