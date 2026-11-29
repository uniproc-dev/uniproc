use super::*;
use app_contracts::features::agents::TemperatureCategory;
use app_contracts::features::performance::PerformanceSample;

#[handler]
fn on_windows_report(In(this, msg, cx): In<MetricsActor, WindowsReportMessage>) {
    let report = match msg {
        WindowsReportMessage::Report(report) => report,
        WindowsReportMessage::Unavailable(_) => {
            this.totals.clear();
            this.last_report = Weak::new();
            this.publish(MetricsMsg::Unavailable);
            this.rates.send(RateMetricsMsg::Unavailable);
            cx.publish(MetricsHistorySample::Unavailable);
            return;
        }
    };

    let identity = Arc::downgrade(&report);

    if Weak::ptr_eq(&this.last_report, &identity) {
        return;
    }

    this.last_report = identity;
    let machine = &report.machine;
    let memory_percent = if machine.total_physical_bytes > 0 {
        (machine.used_physical_bytes() as f32 / machine.total_physical_bytes as f32) * 100.0
    } else {
        f32::NAN
    };

    let at = this
        .clock
        .0
        .saturating_add(this.clock.1.elapsed().as_millis() as u64);
    this.publish(MetricsMsg::Machine {
        at,
        cpu: machine.cpu_percent,
        memory: memory_percent,
        gpu: machine.gpu_percent(),
        performance: PerformanceSample {
            cpu_package_power_watts: machine.cpu_package_power_watts,
            system_stats: machine.system_stats,
            cpu_inventory: machine.cpu_inventory.clone(),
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
            memory_details: machine.memory_details.clone(),
            temperatures: machine.temperatures.clone(),
            cores: super::super::cores::cores(&machine.temperatures),
        },
        machine: MachineSummary {
            cpu_percent: machine.cpu_percent,
            cpu_temperature: super::super::temperatures::reading(
                &machine.temperatures,
                TemperatureCategory::Cpu,
            ),
            gpu_temperature: super::super::temperatures::reading(
                &machine.temperatures,
                TemperatureCategory::Gpu,
            ),
            cpu_current_mhz: machine.cpu_current_mhz,
            cpu_max_mhz: machine.cpu_max_mhz,
            memory_used_bytes: machine.used_physical_bytes(),
            memory_total_bytes: machine.total_physical_bytes,
            gpu_percent: machine.gpu_percent(),
            gpu_memory_used_bytes: machine.gpu_dedicated_used_bytes(),
        },
    });

    cx.publish(MetricsHistorySample::Report { at, report });
}

#[handler]
fn on_machine_sample(In(this, sample, _): In<MetricsActor, WindowsMachineSample>) {
    let machine = &sample.machine;
    let totals = Totals {
        clock_100ns: sample.clock_100ns,
        disk_bytes: machine.disk_read_bytes + machine.disk_write_bytes,
        network_bytes: machine.net_rx_bytes + machine.net_tx_bytes,
    };

    let Some((disk, network)) = this.totals.push(totals) else {
        return;
    };

    this.rates.send(RateMetricsMsg::Sample {
        at: now_ms(),
        disk,
        network,
    });
}
