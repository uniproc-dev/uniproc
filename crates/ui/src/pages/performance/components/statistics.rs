use app_contracts::features::performance::Resource;
use windows_reactor::{Border, FontWeight, Grid, GridLength, StackPanel, TextWrapping, View};

use super::super::page::PerformanceProps;
use crate::format;
use crate::theme::{Palette, space};
use crate::widgets::text::{caption, subtitle, text};

fn statistic(label: String, value: String, palette: Palette) -> View {
    StackPanel::new()
        .spacing(space::Compact)
        .children((
            caption(label)
                .foreground(palette.secondary_text)
                .text_wrapping(TextWrapping::Wrap),
            subtitle(value).font_weight(FontWeight::NORMAL),
        ))
        .into()
}

pub(in crate::pages::performance) fn statistics(props: &PerformanceProps<'_>) -> View {
    let Some(sample) = props.state.sample.as_ref() else {
        return text(props.l10n.performance_waiting())
            .foreground(props.palette.secondary_text)
            .into();
    };
    let l10n = props.l10n;
    let unavailable = || l10n.performance_unavailable();
    let frequency = |mhz| {
        if mhz == 0 {
            unavailable()
        } else {
            l10n.performance_frequency(format::ghz_precise(mhz))
        }
    };
    let bytes = |value| {
        if sample.total_bytes == 0 {
            unavailable()
        } else {
            format::bytes(props.units, value)
        }
    };
    let percent = |value: f32| {
        if value.is_finite() {
            format::percent(value)
        } else {
            unavailable()
        }
    };
    if props.selected == Resource::Cpu {
        let primary = Grid::new()
            .columns([GridLength::Auto; 3])
            .column_spacing(space::Header)
            .children((
                statistic(
                    l10n.performance_utilization(),
                    percent(sample.cpu_percent),
                    props.palette,
                ),
                Border::new().grid_column(1).content(statistic(
                    l10n.performance_speed(),
                    frequency(sample.current_mhz),
                    props.palette,
                )),
                Border::new().grid_column(2).content(statistic(
                    l10n.performance_temperature(),
                    super::temperatures::current_temperature(props, Resource::Cpu)
                        .map(|value| l10n.performance_temperature_value(format::temperature(value)))
                        .unwrap_or_else(unavailable),
                    props.palette,
                )),
            ));
        let counts = Grid::new()
            .columns([GridLength::Auto; 3])
            .column_spacing(space::Header)
            .children(
                [
                    (
                        l10n.performance_processes(),
                        sample.system_stats.map(|stats| stats.process_count),
                    ),
                    (
                        l10n.performance_threads(),
                        sample.system_stats.map(|stats| stats.thread_count),
                    ),
                    (
                        l10n.performance_handles(),
                        sample.system_stats.map(|stats| stats.handle_count),
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, (label, value))| {
                    Border::new()
                        .grid_column(index as i32)
                        .content(statistic(
                            label,
                            value.map(|n| n.to_string()).unwrap_or_else(unavailable),
                            props.palette,
                        ))
                        .into()
                })
                .collect::<Vec<View>>(),
            );
        let live = StackPanel::new().spacing(space::Header).children((
            primary,
            counts,
            statistic(
                l10n.performance_uptime(),
                sample
                    .system_stats
                    .map(|stats| {
                        let seconds = stats.uptime_ms / 1000;
                        l10n.performance_uptime_value(
                            (seconds / 86400).to_string(),
                            format!("{:02}", seconds / 3600 % 24),
                            format!("{:02}", seconds / 60 % 60),
                            format!("{:02}", seconds % 60),
                        )
                    })
                    .unwrap_or_else(unavailable),
                props.palette,
            ),
        ));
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
                        (sample.logical_processors > 0)
                            .then(|| sample.logical_processors.to_string())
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
        return Grid::new()
            .columns([GridLength::Auto, GridLength::Star(1.0).min(150.0)])
            .column_spacing(space::Card)
            .children((
                live,
                Grid::new()
                    .grid_column(1)
                    .columns([GridLength::Auto; 2])
                    .rows([GridLength::Auto; 8])
                    .row_spacing(space::Compact)
                    .column_spacing(space::Control)
                    .children(
                        hardware
                            .into_iter()
                            .enumerate()
                            .flat_map(|(index, (label, value))| {
                                [
                                    caption(label)
                                        .grid_row(index as i32)
                                        .foreground(props.palette.secondary_text)
                                        .into(),
                                    caption(value).grid_row(index as i32).grid_column(1).into(),
                                ]
                            })
                            .collect::<Vec<View>>(),
                    ),
            ))
            .into();
    }
    let stats = vec![
        (l10n.performance_in_use(), bytes(sample.used_bytes())),
        (l10n.performance_available(), bytes(sample.available_bytes)),
        (l10n.performance_total(), bytes(sample.total_bytes)),
        (
            l10n.performance_committed(),
            if sample.commit_limit_bytes == 0 {
                unavailable()
            } else {
                l10n.performance_pair(
                    format::bytes(props.units, sample.committed_bytes),
                    format::bytes(props.units, sample.commit_limit_bytes),
                )
            },
        ),
    ];
    let columns = 3;
    let rows = stats.len().div_ceil(columns);
    Grid::new()
        .columns(vec![GridLength::Star(1.0); columns])
        .rows(vec![GridLength::Auto; rows])
        .row_spacing(space::Header)
        .column_spacing(space::Section)
        .children(
            stats
                .into_iter()
                .enumerate()
                .map(|(index, (label, value))| {
                    Border::new()
                        .grid_column((index % columns) as i32)
                        .grid_row((index / columns) as i32)
                        .content(statistic(label, value, props.palette))
                        .into()
                })
                .collect::<Vec<View>>(),
        )
        .into()
}
