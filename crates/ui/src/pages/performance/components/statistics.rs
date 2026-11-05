use app_contracts::features::performance::Resource;
use windows_reactor::{Border, Grid, GridLength, StackPanel, TextWrapping, View};

use super::super::page::PerformanceProps;
use crate::format;
use crate::theme::{Palette, space};
use crate::widgets::text::{body_large, caption, text};

fn statistic(label: String, value: String, palette: Palette) -> View {
    StackPanel::new()
        .spacing(space::Compact)
        .children((
            caption(label)
                .foreground(palette.secondary_text)
                .text_wrapping(TextWrapping::Wrap),
            body_large(value),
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
            l10n.performance_frequency(format::ghz(mhz))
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
    let stats = match props.selected {
        Resource::Cpu => vec![
            (l10n.performance_utilization(), percent(sample.cpu_percent)),
            (l10n.performance_speed(), frequency(sample.current_mhz)),
            (
                l10n.performance_logical_processors(),
                if sample.logical_processors == 0 {
                    unavailable()
                } else {
                    sample.logical_processors.to_string()
                },
            ),
            (l10n.performance_user(), percent(sample.user_percent)),
            (l10n.performance_kernel(), percent(sample.kernel_percent)),
            (l10n.performance_max_speed(), frequency(sample.max_mhz)),
        ],
        Resource::Memory => vec![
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
        ],
    };
    let columns = if props.selected == Resource::Cpu {
        2
    } else {
        3
    };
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
