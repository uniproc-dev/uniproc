use app_contracts::machine::MachineSummary;
use std::collections::HashMap;
use std::sync::Arc;

use app_contracts::features::agents::{
    GpuEngineId, ProcessRunState, SignatureStatus, WindowsGpu, WindowsProcessStats, WindowsReport,
};
use app_contracts::features::processes::{
    GpuEngineLabel, HostedService, Owner, ProcessCategory, ProcessDetails, ProcessRow,
    ProcessStatus,
};
use tracing::instrument;
use uniproc_windows_agent::api::SERVICE_NAME;

use super::windows_scan::AppWindows;

const CONSOLE_HOSTS: [&str; 2] = ["conhost.exe", "OpenConsole.exe"];
const SERVICE_HOST: &str = "svchost.exe";

fn shown_name(p: &WindowsProcessStats) -> Arc<str> {
    if p.display_name.is_empty() {
        p.name.clone()
    } else {
        p.display_name.clone()
    }
}

fn is_console_host(p: &WindowsProcessStats) -> bool {
    CONSOLE_HOSTS
        .iter()
        .any(|host| p.name.eq_ignore_ascii_case(host))
}

fn console_owner<'a>(
    host: &WindowsProcessStats,
    clients: &HashMap<u32, Vec<&'a WindowsProcessStats>>,
    by_pid: &HashMap<u32, &'a WindowsProcessStats>,
) -> Option<&'a WindowsProcessStats> {
    let Some(clients) = clients.get(&host.pid) else {
        return by_pid
            .get(&host.parent_pid)
            .copied()
            .filter(|parent| host.start_time == 0 || parent.start_time <= host.start_time);
    };

    let is_client = |pid: u32| clients.iter().any(|c| c.pid == pid);
    clients
        .iter()
        .find(|c| c.pid == host.parent_pid)
        .or_else(|| clients.iter().find(|c| !is_client(c.parent_pid)))
        .or_else(|| clients.first())
        .copied()
}

fn is_service_host(p: &WindowsProcessStats) -> bool {
    p.name.eq_ignore_ascii_case(SERVICE_HOST)
}

#[instrument(skip_all, level = "debug", fields(processes = report.processes.len(), services = report.services.len()))]
pub fn rows_from_report(report: &WindowsReport, windows: &AppWindows) -> Vec<ProcessRow> {
    let has_console_hosts = report.processes.iter().any(is_console_host);
    let by_pid: HashMap<u32, &WindowsProcessStats> = if has_console_hosts {
        report.processes.iter().map(|p| (p.pid, p)).collect()
    } else {
        HashMap::new()
    };

    let mut console_clients: HashMap<u32, Vec<&WindowsProcessStats>> = HashMap::new();

    if has_console_hosts {
        for p in report.processes.iter().filter(|p| p.console_host_pid != 0) {
            console_clients
                .entry(p.console_host_pid)
                .or_default()
                .push(p);
        }
    }

    let mut known_signatures: HashMap<&str, SignatureStatus> = HashMap::new();

    for p in &report.processes {
        if p.signature != SignatureStatus::Unknown && !p.image_path.is_empty() {
            known_signatures.insert(&p.image_path, p.signature);
        }
    }

    let signature_of = |p: &WindowsProcessStats| match p.signature {
        SignatureStatus::Unknown => known_signatures
            .get(&*p.image_path)
            .copied()
            .unwrap_or(SignatureStatus::Unknown),
        known => known,
    };

    let mut hosted: HashMap<u32, Vec<HostedService>> = HashMap::new();

    for service in report.services.iter().filter(|s| s.pid != 0) {
        hosted.entry(service.pid).or_default().push(HostedService {
            name: service.name.clone(),
            display_name: service.display_name.clone(),
        });
    }

    let services: HashMap<u32, Arc<[HostedService]>> = hosted
        .into_iter()
        .map(|(pid, mut list)| {
            list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
            (pid, Arc::from(list))
        })
        .collect();
    let owner_of = |p: &WindowsProcessStats| {
        if is_console_host(p) {
            return console_owner(p, &console_clients, &by_pid).map(|owner| Owner {
                name: shown_name(owner),
                others: 0,
            });
        }

        if is_service_host(p) {
            return services.get(&p.pid).and_then(|list| {
                list.first().map(|first| Owner {
                    name: first.display_name.clone(),
                    others: list.len() - 1,
                })
            });
        }
        None
    };

    let service = report
        .services
        .iter()
        .find(|s| s.pid != 0 && *s.name == *SERVICE_NAME)
        .map(|s| s.pid);
    let is_monitor = |pid: u32| pid == std::process::id() || Some(pid) == service;

    report
        .processes
        .iter()
        .map(|p| ProcessRow {
            pid: p.pid,
            cpu_percent: p.cpu_percent,
            memory_bytes: p.memory_bytes(),
            disk_bytes: p.disk_read_bytes + p.disk_write_bytes,
            net_bytes: p.net_rx_bytes.saturating_add(p.net_tx_bytes),
            gpu_percent: p.gpu_percent,
            gpu_memory_bytes: p.gpu_dedicated_bytes,

            exe_path: if p.image_path.is_empty() {
                p.first_arg.clone()
            } else {
                p.image_path.clone()
            },
            category: ProcessCategory::classify(
                windows.contains(p.pid),
                p.is_kernel_process,
                p.is_service,
                signature_of(p) == SignatureStatus::Microsoft,
            ),

            display_name: shown_name(p),
            name: p.name.clone(),
            package_full_name: p.package_full_name.clone(),
            owner: owner_of(p),
            owner_pid: is_console_host(p)
                .then(|| console_owner(p, &console_clients, &by_pid))
                .flatten()
                .map(|owner| owner.pid),
            services: services.get(&p.pid).cloned(),
            windows: Some(windows.of(p.pid))
                .filter(|windows| !windows.is_empty())
                .map(Arc::from),
            details: Arc::new(details(p, &report.machine.gpus)),
            is_monitor: is_monitor(p.pid),
        })
        .collect()
}

fn status(state: &ProcessRunState) -> ProcessStatus {
    if state.suspended == Some(true) {
        ProcessStatus::Suspended
    } else if state.efficiency_mode == Some(true) {
        ProcessStatus::Efficiency
    } else {
        ProcessStatus::Running
    }
}

fn gpu_engine(engine: GpuEngineId, gpus: &[WindowsGpu]) -> Option<GpuEngineLabel> {
    let (adapter, gpu) = gpus
        .iter()
        .enumerate()
        .find(|(_, gpu)| gpu.luid == engine.adapter_luid)?;
    let name = gpu
        .engines
        .iter()
        .find(|known| known.ordinal == engine.ordinal)?
        .name
        .clone();

    Some(GpuEngineLabel {
        adapter: adapter as u32,
        engine: name,
    })
}

fn details(p: &WindowsProcessStats, gpus: &[WindowsGpu]) -> ProcessDetails {
    ProcessDetails {
        parent_pid: (p.parent_pid != 0 && p.parent_pid != p.pid).then_some(p.parent_pid),
        started_at: p.start_time,
        status: status(&p.state),
        priority: p.state.base_priority,
        publisher: p.publisher.clone(),
        user: p.user.clone(),
        command_line: p.command_line.clone(),
        gpu_engine: p
            .gpu_engine
            .filter(|_| p.gpu_percent > 0.0)
            .and_then(|engine| gpu_engine(engine, gpus)),
        architecture: p.architecture,
        elevated: p.elevated,
        isolation: p.isolation,
    }
}

pub(super) fn machine_summary(report: &WindowsReport) -> MachineSummary {
    let machine = &report.machine;
    MachineSummary {
        cpu_percent: machine.cpu_percent,
        cpu_current_mhz: machine.cpu_current_mhz,
        cpu_max_mhz: machine.cpu_max_mhz,
        memory_used_bytes: machine.used_physical_bytes(),
        memory_total_bytes: machine.total_physical_bytes,
        gpu_percent: machine.gpu_percent(),
        gpu_memory_used_bytes: machine.gpu_dedicated_used_bytes(),
        ..MachineSummary::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(pid: u32, parent_pid: u32, name: &str, display_name: &str) -> WindowsProcessStats {
        WindowsProcessStats {
            pid,
            parent_pid,
            name: name.into(),
            display_name: display_name.into(),
            ..WindowsProcessStats::default()
        }
    }

    #[test]
    fn a_console_host_is_owned_by_the_process_that_started_it() {
        let report = WindowsReport {
            processes: vec![
                stats(10, 1, "cargo.exe", ""),
                stats(11, 10, "conhost.exe", "Console Window Host"),
                stats(12, 999, "conhost.exe", "Console Window Host"),
                stats(13, 10, "rustc.exe", ""),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid).map(|(name, _)| name);

        assert_eq!(owner(11), Some("cargo.exe"));
        assert_eq!(owner(12), None, "the parent is not in this report");
        assert_eq!(owner(13), None, "only console hosts get an owner");
        assert_eq!(owner(10), None);
    }

    #[test]
    fn a_console_host_is_not_owned_by_a_process_that_took_its_parents_pid_later() {
        let started =
            |p: WindowsProcessStats, start_time: u64| WindowsProcessStats { start_time, ..p };
        let report = WindowsReport {
            processes: vec![
                started(stats(500, 1234, "conhost.exe", "Console Window Host"), 100),
                started(stats(1234, 1, "chrome.exe", ""), 200),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());

        assert_eq!(owned_by(&rows, 500).map(|(name, _)| name), None);
    }

    #[test]
    fn a_row_carries_the_details_task_manager_shows() {
        let engine = |ordinal, name: &str| app_contracts::features::agents::WindowsGpuEngine {
            ordinal,
            name: name.into(),
            ..Default::default()
        };
        let gpus = [
            WindowsGpu {
                luid: 7,
                ..Default::default()
            },
            WindowsGpu {
                luid: 9,
                engines: Arc::from([engine(0, "3D"), engine(2, "Video Decode")]),
                ..Default::default()
            },
        ];
        let suspended = ProcessRunState {
            suspended: Some(true),
            efficiency_mode: Some(true),
            ..Default::default()
        };
        let report = WindowsReport {
            processes: vec![
                WindowsProcessStats {
                    state: suspended,
                    gpu_percent: 12.0,
                    gpu_engine: Some(GpuEngineId {
                        adapter_luid: 9,
                        ordinal: 2,
                    }),
                    publisher: "Contoso".into(),
                    ..stats(10, 1, "player.exe", "")
                },
                WindowsProcessStats {
                    gpu_engine: Some(GpuEngineId {
                        adapter_luid: 9,
                        ordinal: 0,
                    }),
                    ..stats(11, 1, "idle.exe", "")
                },
            ],
            machine: app_contracts::features::agents::WindowsMachineStats {
                gpus: Arc::from(gpus),
                ..Default::default()
            },
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let player = &rows[0].details;
        assert_eq!(
            player.status,
            ProcessStatus::Suspended,
            "suspended wins over efficiency mode"
        );
        assert_eq!(&*player.publisher, "Contoso");
        assert_eq!(
            player.gpu_engine,
            Some(GpuEngineLabel {
                adapter: 1,
                engine: "Video Decode".into(),
            })
        );
        assert_eq!(
            rows[1].details.gpu_engine, None,
            "an engine that is not busy is not named"
        );
        assert_eq!(rows[1].details.status, ProcessStatus::Running);
    }

    #[test]
    fn a_vm_host_without_an_estimate_keeps_its_raw_working_set() {
        let sized = |pid: u32, vm_host: Option<bool>| WindowsProcessStats {
            working_set_bytes: 2_000,
            private_working_set_bytes: 300,
            state: ProcessRunState {
                vm_host,
                ..Default::default()
            },
            ..stats(pid, 1, "vmware-vmx.exe", "")
        };
        let report = WindowsReport {
            processes: vec![sized(1, Some(true)), sized(2, Some(false)), sized(3, None)],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let memory = |pid: u32| rows.iter().find(|r| r.pid == pid).unwrap().memory_bytes;

        assert_eq!(
            memory(1),
            2_000,
            "the guest's RAM is mapped, the private set leaves it out"
        );
        assert_eq!(memory(2), 300);
        assert_eq!(
            memory(3),
            300,
            "not yet checked reads as an ordinary process"
        );
    }

    #[test]
    fn only_vm_hosts_use_the_reported_vm_working_set_including_zero() {
        let cases = [
            (Some(true), Some(1_200), 1_200),
            (Some(true), Some(0), 0),
            (Some(true), None, 2_000),
            (Some(false), Some(1_200), 300),
            (None, Some(1_200), 300),
        ];
        let report = WindowsReport {
            processes: cases
                .iter()
                .enumerate()
                .map(|(index, &(vm_host, vm_working_set_bytes, _))| WindowsProcessStats {
                    working_set_bytes: 2_000,
                    vm_working_set_bytes,
                    private_working_set_bytes: 300,
                    state: ProcessRunState { vm_host, ..Default::default() },
                    ..stats(index as u32 + 1, 1, "vmware-vmx.exe", "")
                })
                .collect(),
            ..WindowsReport::default()
        };
        let rows = rows_from_report(&report, &AppWindows::default());
        for (index, &(_, _, expected)) in cases.iter().enumerate() {
            let pid = index as u32 + 1;
            assert_eq!(rows.iter().find(|row| row.pid == pid).unwrap().memory_bytes, expected);
            assert_eq!(report.processes[index].working_set_bytes, 2_000);
        }
    }

    fn owned_by(rows: &[ProcessRow], pid: u32) -> Option<(&str, usize)> {
        let owner = rows.iter().find(|r| r.pid == pid)?.owner.as_ref()?;
        Some((&*owner.name, owner.others))
    }

    fn client(pid: u32, parent_pid: u32, name: &str, console_host_pid: u32) -> WindowsProcessStats {
        WindowsProcessStats {
            console_host_pid,
            ..stats(pid, parent_pid, name, "")
        }
    }

    #[test]
    fn a_console_host_belongs_to_the_process_whose_console_it_serves() {
        let report = WindowsReport {
            processes: vec![
                stats(20, 999, "conhost.exe", "Console Window Host"),
                client(21, 999, "app.exe", 20),
                stats(30, 1, "cmd.exe", ""),
                stats(31, 30, "conhost.exe", "Console Window Host"),
                client(32, 30, "cmd.exe", 31),
                client(33, 32, "cargo.exe", 31),
                stats(40, 1, "OpenConsole.exe", ""),
                client(41, 1, "pwsh.exe", 40),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid).map(|(name, _)| name);

        assert_eq!(
            owner(20),
            Some("app.exe"),
            "its creator is gone, the client remains"
        );
        let owner_pid = |pid: u32| rows.iter().find(|r| r.pid == pid).and_then(|r| r.owner_pid);
        assert_eq!(owner_pid(20), Some(21));
        assert_eq!(owner_pid(31), Some(32));
        assert_eq!(owner_pid(21), None, "only console hosts point at an owner");
        assert_eq!(
            owner(31),
            Some("cmd.exe"),
            "the root client, not the one it started"
        );
        assert_eq!(
            owner(40),
            Some("pwsh.exe"),
            "OpenConsole is a console host too"
        );
    }

    use app_contracts::features::agents::WindowsServiceStats;

    fn service(pid: u32, display_name: &str) -> WindowsServiceStats {
        WindowsServiceStats {
            pid,
            display_name: display_name.into(),
            ..WindowsServiceStats::default()
        }
    }

    #[test]
    fn a_service_host_is_named_after_the_services_it_runs() {
        let report = WindowsReport {
            processes: vec![
                stats(20, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(21, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(22, 1, "svchost.exe", "Host Process for Windows Services"),
                stats(23, 1, "lsass.exe", "Local Security Authority Process"),
            ],
            services: vec![
                service(20, "Windows Audio"),
                service(21, "DCOM Server Process Launcher"),
                service(21, "RPC Endpoint Mapper"),
                service(21, "Power"),
                service(0, "Stopped Service"),
                service(23, "Security Accounts Manager"),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let owner = |pid: u32| owned_by(&rows, pid);

        assert_eq!(owner(20), Some(("Windows Audio", 0)));
        assert_eq!(owner(21), Some(("DCOM Server Process Launcher", 2)));
        assert_eq!(owner(22), None, "no running service in this host");
        assert_eq!(owner(23), None, "only generic service hosts get a name");
    }

    fn at(pid: u32, path: &str, signature: SignatureStatus) -> WindowsProcessStats {
        WindowsProcessStats {
            pid,
            name: "conhost.exe".into(),
            image_path: path.into(),
            signature,
            ..WindowsProcessStats::default()
        }
    }

    #[test]
    fn a_process_not_yet_verified_takes_the_signature_of_its_image() {
        let conhost = r"C:\Windows\System32\conhost.exe";
        let report = WindowsReport {
            processes: vec![
                at(1, conhost, SignatureStatus::Microsoft),
                at(2, conhost, SignatureStatus::Unknown),
                at(3, r"C:\tools\fresh.exe", SignatureStatus::Unknown),
            ],
            ..WindowsReport::default()
        };

        let rows = rows_from_report(&report, &AppWindows::default());
        let category = |pid: u32| rows.iter().find(|r| r.pid == pid).unwrap().category;

        assert_eq!(category(2), ProcessCategory::BackgroundMicrosoft);
        assert_eq!(category(3), ProcessCategory::BackgroundThirdParty);
    }
    #[test]
    fn process_rows_carry_service_parent_identity_and_start_time() {
        let mut parent = stats(10,0,"launcher.exe",""); parent.start_time = 100;
        let mut child = stats(11,10,"worker.exe",""); child.start_time = 200;
        let rows = rows_from_report(&WindowsReport { processes: vec![parent,child], ..Default::default() }, &AppWindows::default());
        assert_eq!(rows[0].details.parent_pid,None);
        assert_eq!(rows[1].details.parent_pid,Some(10));
        assert_eq!(rows[1].details.started_at,200);
    }

}
