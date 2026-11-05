use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::Resource;
use windows_reactor::{Border, Grid, GridLength, StackPanel, View};

use super::page::PerformanceProps;
use crate::format;
use crate::theme::{Palette, space};
use crate::widgets::text::{body_large, caption, text};

fn statistic(label: String, value: String, palette: Palette) -> View {
    StackPanel::new()
        .spacing(space::Compact)
        .children((
            caption(label).foreground(palette.secondary_text),
            body_large(value),
        ))
        .into()
}

pub(super) fn statistics(props: &PerformanceProps<'_>) -> View {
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
    let rows = stats.len().div_ceil(3);
    Grid::new()
        .columns([GridLength::Star(1.0); 3])
        .rows(vec![GridLength::Auto; rows])
        .row_spacing(space::Section)
        .column_spacing(space::Card)
        .children(
            stats
                .into_iter()
                .enumerate()
                .map(|(index, (label, value))| {
                    Border::new()
                        .grid_column((index % 3) as i32)
                        .grid_row((index / 3) as i32)
                        .content(statistic(label, value, props.palette))
                        .into()
                })
                .collect::<Vec<View>>(),
        )
        .into()
}

pub(super) fn temperatures(props: &PerformanceProps<'_>) -> View {
    let category = match props.selected {
        Resource::Cpu => TemperatureCategory::Cpu,
        Resource::Memory => TemperatureCategory::Memory,
    };
    let mut sensors = Vec::<View>::new();
    if let Some(sample) = props.state.sample.as_ref() {
        if sample.temperatures.status == TemperatureStatus::Available {
            for device in sample.temperatures.devices.iter().filter(|device| {
                device.category == category && device.status == TemperatureStatus::Available
            }) {
                let values: Vec<View> =
                    device
                        .sensors
                        .iter()
                        .filter_map(|sensor| {
                            let value = sensor.celsius.filter(|value| value.is_finite())?;
                            Some(
                                Grid::new()
                                    .columns([GridLength::Star(1.0), GridLength::Auto])
                                    .children((
                                        caption(sensor.name.to_string())
                                            .foreground(props.palette.secondary_text),
                                        text(props.l10n.performance_temperature_value(
                                            format::temperature(value),
                                        ))
                                        .grid_column(1),
                                    ))
                                    .into(),
                            )
                        })
                        .collect();
                if !values.is_empty() {
                    sensors.push(text(device.name.to_string()).into());
                    sensors.extend(values);
                }
            }
        }
    }
    if sensors.is_empty() {
        sensors.push(
            caption(props.l10n.performance_temperature_unavailable())
                .foreground(props.palette.secondary_text)
                .into(),
        );
    }
    StackPanel::new()
        .spacing(space::Control)
        .children((
            text(props.l10n.performance_temperatures()),
            StackPanel::new().spacing(space::Compact).children(sensors),
        ))
        .into()
}
