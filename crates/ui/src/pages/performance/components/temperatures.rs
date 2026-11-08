use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::Resource;
use windows_reactor::{Grid, GridLength, StackPanel, TooltipExt, View};

use super::super::page::PerformanceProps;
use crate::format;
use crate::theme::space;
use crate::widgets::text::{caption, display, text};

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
        content.push(
            StackPanel::new()
                .spacing(space::Compact)
                .children((
                    caption(props.l10n.performance_temperature())
                        .foreground(props.palette.secondary_text),
                    display(reading(current)),
                ))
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
