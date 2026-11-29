use app_contracts::features::performance::Resource;
use windows_reactor::{
    Border, FontWeight, Grid, GridLength, StackPanel, TextWrapping, VerticalAlignment, View,
};

use super::super::resource::ResourceProps;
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

pub(in crate::pages::performance) fn statistics(props: &ResourceProps<'_>) -> View {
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

        let live = StackPanel::new().spacing(space::Control).children((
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
        return Grid::new()
            .columns([GridLength::Auto, GridLength::Star(1.0).min(150.0)])
            .column_spacing(space::Card)
            .children((
                live,
                Border::new()
                    .grid_column(1)
                    .content(super::hardware::hardware(props)),
            ))
            .into();
    }

    let committed = if sample.commit_limit_bytes == 0 {
        unavailable()
    } else {
        l10n.performance_pair(
            format::bytes(props.units, sample.committed_bytes),
            format::bytes(props.units, sample.commit_limit_bytes),
        )
    };

    let details = &sample.memory_details;
    let reading = |value| format::bytes(props.units, value);
    let used = bytes(sample.used_bytes());
    let in_use = match details.compressed_bytes {
        Some(compressed) => (
            l10n.performance_memory_in_use_compressed(),
            l10n.performance_memory_compressed_value(used, reading(compressed)),
        ),
        None => (l10n.performance_in_use(), used),
    };
    let rows = [
        [
            Some(in_use),
            Some((l10n.performance_available(), bytes(sample.available_bytes))),
        ],
        [
            Some((l10n.performance_committed(), committed)),
            details.cached_bytes.map(|v| (l10n.performance_memory_cached(), reading(v))),
        ],
        [
            details.paged_pool_bytes.map(|v| (l10n.performance_memory_paged_pool(), reading(v))),
            details.non_paged_pool_bytes.map(|v| (l10n.performance_memory_non_paged_pool(), reading(v))),
        ],
    ];
    let live = StackPanel::new().spacing(space::Header).children(
        rows.into_iter()
            .filter(|row| row.iter().any(Option::is_some))
            .map(|row| {
                let cells = row.into_iter().enumerate().filter_map(|(index, value)| {
                    value.map(|(label, value)| {
                        Border::new()
                            .grid_column(index as i32)
                            .content(statistic(label, value, props.palette))
                            .into()
                    })
                });

                Grid::new()
                    .columns([GridLength::Auto; 2])
                    .column_spacing(space::Section)
                    .children(cells.collect::<Vec<View>>())
                    .into()
            })
            .collect::<Vec<View>>(),
    );
    let slots = details.slots_used.zip(details.slots_total);
    let hardware: Vec<_> = [
        details.speed_mt_s.map(|v| (
            l10n.performance_memory_speed(),
            l10n.performance_memory_speed_value(v.to_string()),
        )),
        slots.map(|(used, total)| (
            l10n.performance_memory_slots_used(),
            l10n.performance_memory_slots_value(used.to_string(), total.to_string()),
        )),
        details.form_factor.as_ref().map(|value| (
            l10n.performance_memory_form_factor(),
            value.to_string(),
        )),
        details.hardware_reserved_bytes.map(|v| (
            l10n.performance_memory_hardware_reserved(),
            reading(v),
        )),
    ]
    .into_iter()
    .flatten()
    .collect();

    if hardware.is_empty() {
        return live.into();
    }

    Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            live,
            Border::new()
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Top)
                .content(super::hardware::properties(hardware, props.palette)),
        ))
        .into()
}
