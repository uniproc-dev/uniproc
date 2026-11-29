use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use app_contracts::features::agents::{
    TemperatureCategory, TemperatureDevice, TemperatureSample, TemperatureSensor,
    TemperatureStatus, WindowsCpuInventory, WindowsMachineStats, WindowsMemoryDetails,
    WindowsProcessStats, WindowsProcessorStats, WindowsReport, WindowsSystemStats,
};

use crate::{platform::PlatformDeps, test_agent};

pub(super) fn configure(_deps: &mut PlatformDeps) {
    let script = std::env::var_os("UNIPROC_NATIVE_PERFORMANCE_STEP_FILE")
        .expect("Performance scenario requires its report control file");
    let script = PathBuf::from(script);
    test_agent::reset(true);

    // Start connected with no report. The scenario advances only after observing each update.
    std::thread::spawn(move || {
        let mut previous = String::new();
        loop {
            if let Ok(step) = std::fs::read_to_string(&script) {
                let step = step.trim();
                if step != previous && apply(step) {
                    previous = step.to_owned();
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}

fn apply(step: &str) -> bool {
    let mut report = report();
    match step {
        "base" => {}
        "inventory" => {
            report.machine.cpu_percent = 47.0;
            report.machine.cpu_current_mhz = 4010;
            report.machine.cpu_max_mhz = 4300;
            report.machine.system_stats = Some(WindowsSystemStats {
                process_count: 359,
                thread_count: 6519,
                handle_count: 162175,
                uptime_ms: (12 * 86400 + 3 * 3600 + 4 * 60 + 5) * 1000,
            });
            report.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
                active_package_count: Some(1),
                physical_core_count: Some(6),
                logical_processor_count: Some(12),
                base_mhz: Some(2900),
                l1_cache_bytes: Some(393216),
                l2_cache_bytes: Some(1572864),
                l3_cache_bytes: Some(12582912),
                virtualization_firmware_enabled: Some(true),
                ..Default::default()
            }));
        }
        "hypervisor" | "disabled" => {
            report.machine.system_stats = Some(WindowsSystemStats::default());
            report.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
                hypervisor_present: Some(step == "hypervisor"),
                virtualization_firmware_enabled: (step == "disabled").then_some(false),
                ..Default::default()
            }));
        }
        "power" => report.machine.cpu_package_power_watts = Some(45.5),
        "zero-power" => report.machine.cpu_package_power_watts = Some(0.0),
        "unavailable" => report.machine.temperatures.status = TemperatureStatus::Unavailable,
        "memory" => memory_report(&mut report),
        "navigation" => report.machine.cpu_percent = 66.0,
        "disconnect" => {
            test_agent::set_up(false);
            return true;
        }
        "reconnect" => report.machine.cpu_percent = 45.0,
        _ => return false,
    }
    test_agent::serve(report);
    test_agent::set_up(true);
    true
}

fn report() -> WindowsReport {
    WindowsReport {
        machine: WindowsMachineStats {
            cpu_name: Some("Fixture processor model".into()),
            cpu_percent: 25.0,
            cpu_current_mhz: 3200,
            processors: vec![WindowsProcessorStats::default(); 8].into(),
            total_physical_bytes: 8 << 30,
            available_physical_bytes: 3 << 30,
            committed_bytes: 9 << 30,
            commit_limit_bytes: 16 << 30,
            temperatures: TemperatureSample {
                status: TemperatureStatus::Available,
                devices: vec![TemperatureDevice {
                    category: TemperatureCategory::Cpu,
                    status: TemperatureStatus::Available,
                    name: "Fixture CPU".into(),
                    sensors: vec![
                        sensor("package", "Package", Some(51.5)),
                        sensor("core-1", "CPU Core #1", Some(48.0)),
                        sensor("core-2", "CPU Core #2", None),
                    ]
                    .into(),
                    ..Default::default()
                }]
                .into(),
                ..Default::default()
            },
            ..Default::default()
        },
        processes: (0..5)
            .map(|index| WindowsProcessStats {
                pid: 42 + index,
                name: format!("memory-example-{index}.exe").into(),
                cpu_percent: (5 - index) as f32,
                private_working_set_bytes: u64::from(5 - index) << 28,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn sensor(id: &str, name: &str, celsius: Option<f64>) -> TemperatureSensor {
    TemperatureSensor {
        id: id.into(),
        name: name.into(),
        celsius,
    }
}

fn memory_report(report: &mut WindowsReport) {
    let machine = &mut report.machine;
    machine.cpu_percent = 35.0;
    let mut devices = machine.temperatures.devices.to_vec();
    devices.push(TemperatureDevice {
        category: TemperatureCategory::Memory,
        status: TemperatureStatus::Available,
        name: "Fixture DIMM".into(),
        sensors: vec![sensor("dimm", "DIMM", Some(41.5))].into(),
        ..Default::default()
    });
    machine.temperatures.devices = devices.into();
    machine.memory_details = WindowsMemoryDetails {
        compressed_bytes: Some(0),
        cached_bytes: Some(2 << 30),
        paged_pool_bytes: Some(256 << 20),
        non_paged_pool_bytes: Some(128 << 20),
        installed_bytes: Some(9 << 30),
        hardware_reserved_bytes: Some(1 << 30),
        memory_type: Some("DDR4".into()),
        speed_mt_s: Some(2666),
        slots_used: Some(1),
        slots_total: Some(2),
        form_factor: Some("SODIMM".into()),
        standby_bytes: Some(2 << 30),
        modified_bytes: Some(128 << 20),
        free_bytes: Some(1 << 30),
    };
}
