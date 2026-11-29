use windows_reactor::{Grid, GridLength, View};

use super::super::resource::ResourceProps;
use crate::format;
use crate::theme::Palette;
use crate::theme::space;
use crate::widgets::text::{caption, text};

pub(super) fn hardware(props: &ResourceProps<'_>) -> View {
    let Some(sample) = props.state.sample.as_ref() else {
        return text(props.l10n.performance_waiting()).into();
    };

    let l10n = props.l10n;
    let unavailable = || l10n.performance_unavailable();
    let inventory = sample.cpu_inventory.as_deref();
    let number = |value: Option<u32>| {
        value
            .map(|value| value.to_string())
            .unwrap_or_else(unavailable)
    };

    let cache = |value: Option<u64>| {
        value
            .map(|value| format::bytes(props.units, value))
            .unwrap_or_else(unavailable)
    };

    let virtualization = match inventory {
        Some(value) if value.hypervisor_present == Some(true) => {
            l10n.performance_virtualization_enabled()
        }
        Some(value) => match value.virtualization_firmware_enabled {
            Some(true) => l10n.performance_virtualization_enabled(),
            Some(false) => l10n.performance_virtualization_disabled(),
            None if value.virtualization_hardware_supported == Some(false) => {
                l10n.performance_virtualization_unsupported()
            }
            None => unavailable(),
        },
        None => unavailable(),
    };

    let hardware = [
        (
            l10n.performance_base_speed(),
            inventory
                .and_then(|value| value.base_mhz)
                .map(|mhz| l10n.performance_frequency(format::ghz_precise(u64::from(mhz))))
                .unwrap_or_else(unavailable),
        ),
        (
            l10n.performance_sockets(),
            number(inventory.and_then(|value| value.active_package_count)),
        ),
        (
            l10n.performance_cores(),
            number(inventory.and_then(|value| value.physical_core_count)),
        ),
        (
            l10n.performance_logical_processors(),
            inventory
                .and_then(|value| value.logical_processor_count)
                .map(|value| value.to_string())
                .or_else(|| {
                    (sample.logical_processors > 0).then(|| sample.logical_processors.to_string())
                })
                .unwrap_or_else(unavailable),
        ),
        (l10n.performance_virtualization(), virtualization),
        (
            l10n.performance_l1_cache(),
            cache(inventory.and_then(|value| value.l1_cache_bytes)),
        ),
        (
            l10n.performance_l2_cache(),
            cache(inventory.and_then(|value| value.l2_cache_bytes)),
        ),
        (
            l10n.performance_l3_cache(),
            cache(inventory.and_then(|value| value.l3_cache_bytes)),
        ),
    ];

    properties(hardware.into_iter().collect(), props.palette)
}

pub(super) fn properties(rows: Vec<(String, String)>, palette: Palette) -> View {
    Grid::new()
        .columns([GridLength::Auto; 2])
        .rows(vec![GridLength::Auto; rows.len()])
        .row_spacing(space::Compact)
        .column_spacing(space::Header)
        .children(
            rows.into_iter()
                .enumerate()
                .flat_map(|(index, (label, value))| {
                    [
                        caption(label)
                            .grid_row(index as i32)
                            .foreground(palette.secondary_text)
                            .into(),
                        caption(value).grid_row(index as i32).grid_column(1).into(),
                    ]
                })
                .collect::<Vec<View>>(),
        )
        .into()
}
