use app_contracts::features::performance::Resource;
use windows_reactor::{Border, FontWeight, Grid, GridLength, StackPanel, TextWrapping, View};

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
