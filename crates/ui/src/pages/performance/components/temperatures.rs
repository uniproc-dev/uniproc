use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::Resource;
use windows_reactor::{Grid, GridLength, StackPanel, TooltipExt, VerticalAlignment, View};

use super::super::page::PerformanceProps;
use crate::format;
use crate::theme::space;
use crate::widgets::text::{body_large, caption, display, text};

pub(in crate::pages::performance) fn current_temperature(
    props: &PerformanceProps<'_>,
    resource: Resource,
) -> Option<f64> {
    let sample = props.state.sample.as_ref()?;
    if sample.temperatures.status != TemperatureStatus::Available {
        return None;
    }
    let category = match resource {
        Resource::Cpu => TemperatureCategory::Cpu,
        Resource::Memory => TemperatureCategory::Memory,
    };
    sample
        .temperatures
        .devices
        .iter()
        .filter(|device| {
            device.category == category && device.status == TemperatureStatus::Available
        })
        .flat_map(|device| device.sensors.iter())
        .filter(|sensor| {
            resource != Resource::Cpu || matches!(sensor.name.as_ref(), "CPU Package" | "Package")
        })
        .filter_map(|sensor| sensor.celsius.filter(|value| value.is_finite()))
        .max_by(f64::total_cmp)
}

pub(in crate::pages::performance) fn temperatures(props: &PerformanceProps<'_>) -> View {
    let category = match props.selected {
        Resource::Cpu => TemperatureCategory::Cpu,
        Resource::Memory => TemperatureCategory::Memory,
    };
    let mut content = Vec::<View>::new();
    if props.selected == Resource::Cpu {
        let current = current_temperature(props, Resource::Cpu);
        let readings = props
            .state
            .sample
            .as_ref()
            .into_iter()
            .filter(|sample| sample.temperatures.status == TemperatureStatus::Available)
            .flat_map(|sample| sample.cores.iter())
            .filter_map(|core| core.celsius.filter(|value| value.is_finite()));
        let (sum, count, maximum) = readings.fold(
            (0.0, 0usize, None::<f64>),
            |(sum, count, maximum), value| {
                (
                    sum + value,
                    count + 1,
                    Some(maximum.map_or(value, |maximum| maximum.max(value))),
                )
            },
        );
        let average = (count > 0).then(|| sum / count as f64);
        let reading = |value: Option<f64>| {
            value.map_or_else(
                || props.l10n.performance_unavailable(),
                |value| {
                    props
                        .l10n
                        .performance_temperature_value(format::temperature(value))
                },
            )
        };
        let summary = [
            (props.l10n.performance_temperature_average(), average),
            (props.l10n.performance_temperature_maximum(), maximum),
        ];
        let mut blocks: Vec<View> = vec![
            caption(props.l10n.performance_temperature())
                .foreground(props.palette.secondary_text)
                .into(),
            display(reading(current))
                .grid_row(1)
                .vertical_alignment(VerticalAlignment::Bottom)
                .into(),
        ];
        for (index, (label, value)) in summary.into_iter().enumerate() {
            let column = index as i32 + 1;
            blocks.push(
                caption(label)
                    .grid_column(column)
                    .foreground(props.palette.secondary_text)
                    .into(),
            );
            blocks.push(
                body_large(reading(value))
                    .grid_column(column)
                    .grid_row(1)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .into(),
            );
        }
        content.push(
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto, GridLength::Auto])
                .rows([GridLength::Auto; 2])
                .column_spacing(space::Header)
                .row_spacing(space::Compact)
                .children(blocks)
                .into(),
        );
    }

    if let Some(sample) = props.state.sample.as_ref() {
        if props.selected != Resource::Cpu
            && sample.temperatures.status == TemperatureStatus::Available
        {
            for device in sample.temperatures.devices.iter().filter(|device| {
                device.category == category && device.status == TemperatureStatus::Available
            }) {
                for sensor in device
                    .sensors
                    .iter()
                    .filter(|sensor| !sample.cores.iter().any(|core| core.id == sensor.id))
                {
                    let Some(value) = sensor.celsius.filter(|value| value.is_finite()) else {
                        continue;
                    };
                    content.push(
                        Grid::new()
                            .columns([GridLength::Star(1.0), GridLength::Auto])
                            .children((
                                caption(sensor.name.to_string())
                                    .foreground(props.palette.secondary_text)
                                    .tooltip(device.name.to_string()),
                                text(
                                    props
                                        .l10n
                                        .performance_temperature_value(format::temperature(value)),
                                )
                                .grid_column(1)
                                .foreground(props.palette.primary_text),
                            ))
                            .into(),
                    );
                }
            }
        }
    }
    if content.is_empty() {
        content.push(
            caption(props.l10n.performance_temperature_unavailable())
                .foreground(props.palette.secondary_text)
                .into(),
        );
    }
    StackPanel::new()
        .spacing(space::Control)
        .children(content)
        .into()
}
