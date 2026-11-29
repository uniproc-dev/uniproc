use std::sync::Arc;

use app_contracts::features::agents::WindowsMemoryDetails;
use uniproc_windows_agent::api::MachineMemory;

pub(super) fn details(sample: &MachineMemory) -> WindowsMemoryDetails {
    let details = sample.details.unwrap_or_default();
    let inventory = sample.inventory.as_deref();

    WindowsMemoryDetails {
        compressed_bytes: details.compressed,
        cached_bytes: details.cached,
        paged_pool_bytes: details.paged_pool,
        non_paged_pool_bytes: details.non_paged_pool,
        standby_bytes: details.standby,
        modified_bytes: details.modified,
        free_bytes: details.free,
        installed_bytes: details.installed,
        hardware_reserved_bytes: inventory.and_then(|value| value.hardware_reserved),
        memory_type: inventory
            .and_then(|value| value.memory_type)
            .and_then(memory_type)
            .map(Arc::from),
        speed_mt_s: inventory.and_then(|value| value.speed_mt_s),
        slots_used: inventory.and_then(|value| value.slots_used),
        slots_total: inventory.and_then(|value| value.slots_total),
        form_factor: inventory
            .and_then(|value| value.form_factor)
            .and_then(form_factor)
            .map(Arc::from),
    }
}

fn memory_type(code: u8) -> Option<&'static str> {
    Some(match code {
        0x0f => "SDRAM",
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1a => "DDR4",
        0x1b => "LPDDR",
        0x1c => "LPDDR2",
        0x1d => "LPDDR3",
        0x1e => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return None,
    })
}

fn form_factor(code: u8) -> Option<&'static str> {
    Some(match code {
        0x03 => "SIMM",
        0x09 => "DIMM",
        0x0a => "TSOP",
        0x0c => "RIMM",
        0x0d => "SODIMM",
        0x0e => "SRIMM",
        0x0f => "FB-DIMM",
        0x10 => "Die",
        _ => return None,
    })
}
