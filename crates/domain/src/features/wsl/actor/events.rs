use super::*;

#[handler]
fn on_scan_result(In(this, msg, _): In<WslActor, ScanResult>) {
    this.scanning = false;
    let ScanResult::Distros(mut distros) = msg else {
        return;
    };

    this.carry_known_metrics(&mut distros);
    this.distros = Rc::from(distros);
    this.apply_presence();
    this.publish();
}

#[handler]
fn on_remote_scan(In(this, msg, _): In<WslActor, RemoteScanResult>) {
    match msg {
        RemoteScanResult::Scan(scan) => {
            let sample = CpuSample {
                busy_ns: scan.machine.busy_ns,
                at_ns: scan.machine.last_tsc,
            };

            let known_percent = this.machine.as_ref().and_then(|m| m.cpu_percent);
            let percent =
                cpu_percent(this.previous_cpu, sample, scan.machine.cpu_count).or(known_percent);
            this.previous_cpu = Some(sample);

            let m = &scan.machine;
            this.machine = Some(LinuxMachineSummary {
                cpu_percent: percent,
                memory_used_bytes: m.used_kb * 1024,
                memory_total_bytes: m.total_kb * 1024,
                disk_bytes: m.disk_read_bytes + m.disk_write_bytes,
                net_bytes: m.tcp_rx_remote_bytes
                    + m.tcp_tx_remote_bytes
                    + m.udp_rx_remote_bytes
                    + m.udp_tx_remote_bytes,
                process_count: scan.processes.len(),
                container_count: scan.docker_containers.len(),
            });
        }
        RemoteScanResult::Unavailable(_) => {
            this.machine = None;
            this.previous_cpu = None;
            this.forget_metrics();
        }
    }

    this.apply_presence();
    this.publish();
}
