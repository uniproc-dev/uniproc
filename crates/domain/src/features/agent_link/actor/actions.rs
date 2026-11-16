use super::*;

#[handler]
fn start_in_process(In(this, _, cx): In<AgentLinkActor, StartInProcess>) {
    if matches!(
        this.in_process,
        InProcess::Starting | InProcess::Elevating | InProcess::Running
    ) {
        return;
    }

    if !this.elevated {
        this.set(InProcess::Elevating);
        let relaunch = this.elevation.relaunch;
        cx.task().spawn(async move { Relaunched(relaunch().await) });
        return;
    }

    this.set(InProcess::Starting);
    cx.publish(RunWindowsAgentInProcess);
}
