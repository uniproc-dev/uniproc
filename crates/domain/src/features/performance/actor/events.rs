use super::*;

#[handler]
fn started(In(_, Started, cx): In<PerformanceActor, Started>) {
    cx.publish(AgentStateRequest);
}

#[handler]
fn reported(In(this, message, _): In<PerformanceActor, WindowsReportMessage>) {
    let WindowsReportMessage::Report(report) = message else {
        this.push.send(PerformanceMsg::Unavailable);
        return;
    };
    let machine = &report.machine;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64);
    this.push.send(PerformanceMsg::Sample {
        at,
        sample: PerformanceSample {
            cpu_name: machine.cpu_name.clone(),
            cpu_percent: machine.cpu_percent,
            user_percent: machine.cpu_user_percent,
            kernel_percent: machine.cpu_kernel_percent,
            current_mhz: machine.cpu_current_mhz,
            max_mhz: machine.cpu_max_mhz,
            logical_processors: machine.processors.len(),
            total_bytes: machine.total_physical_bytes,
            available_bytes: machine.available_physical_bytes,
            committed_bytes: machine.committed_bytes,
            commit_limit_bytes: machine.commit_limit_bytes,
            temperatures: machine.temperatures.clone(),
            cores: super::super::temperatures::cores(&machine.temperatures),
        },
    });
}
