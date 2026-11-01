use std::rc::Rc;

use app_contracts::features::agents::AgentConnectionState;
use app_contracts::features::processes::{
    ProcessCategory, ProcessColumn, ProcessRow, ProcessesState,
};
use app_contracts::machine::MachineSummary;
use guinea::prelude::Load;

pub fn rows(count: usize, group_size: usize, tick: usize) -> Rc<[ProcessRow]> {
    (0..count)
        .map(|index| {
            let group = index / group_size;
            let name = format!("Fixture {group:05}");
            ProcessRow {
                pid: 1000 + index as u32,
                name: name.clone().into(),
                display_name: name.into(),
                cpu_percent: ((index * 7 + tick) % 100) as f32 / 10.0,
                memory_bytes: 1_000_000 + index as u64 * 37_111 + tick as u64 * 4096,
                disk_bytes: (index as u64 * 13 + tick as u64) % 50_000,
                net_bytes: (index as u64 * 17 + tick as u64) % 70_000,
                gpu_percent: ((index * 3 + tick) % 50) as f32 / 10.0,
                gpu_memory_bytes: index as u64 * 19_001 % 300_000_000,
                exe_path: "".into(),
                package_full_name: "".into(),
                owner: None,
                owner_pid: None,
                category: ProcessCategory::ORDER[group % ProcessCategory::ORDER.len()],
                services: None,
                windows: None,
                details: Default::default(),
                is_monitor: false,
            }
        })
        .collect()
}

pub fn state(rows: Rc<[ProcessRow]>) -> ProcessesState {
    ProcessesState {
        rows: Load::Ready(rows),
        selected: Some(1010),
        sort_column: if std::env::var("UNIPROC_PROFILE_SORT").is_ok_and(|value| value == "pid") {
            ProcessColumn::Pid
        } else {
            ProcessColumn::Cpu
        },
        descending: true,
        agent_state: AgentConnectionState::Connected,
        machine_summary: Load::Ready(MachineSummary {
            cpu_percent: 12.5,
            cpu_current_mhz: 3200,
            cpu_max_mhz: 4800,
            memory_used_bytes: 12_000_000_000,
            memory_total_bytes: 32_000_000_000,
            gpu_percent: 7.5,
            gpu_memory_used_bytes: 1_500_000_000,
            ..Default::default()
        }),
        ..Default::default()
    }
}
