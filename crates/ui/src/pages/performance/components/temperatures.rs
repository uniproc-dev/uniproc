use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::{CoreTemperature, Resource};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, StackPanel, TooltipExt, VerticalAlignment, View,
};

use super::super::{PerformanceMark, page::PerformanceProps};
use crate::format;
use crate::theme::temperature::Temperature;
use crate::theme::{radius, space};
use crate::widgets::text::{caption, display, text};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const CellHeight: f64 = 64.0;
    const LabelHeight: f64 = 18.0;
}

fn core_reading(props: &PerformanceProps<'_>, core: &CoreTemperature) -> View {
    let value = core.celsius.filter(|value| value.is_finite());
    let level = value.map_or(0.0, |value| {
        ((value - Temperature::Cool) / (Temperature::Hot - Temperature::Cool)).clamp(0.0, 1.0)
    });
    let label = if props.show_temperature_values {
        value.map_or_else(
            || props.l10n.performance_unavailable(),
            |value| {
                props
                    .l10n
                    .performance_temperature_value(format::temperature(value))
            },
        )
    } else {
        core.core.to_string()
    };
    Border::new()
        .height(Layout::CellHeight)
        .corner_radius(radius::Control)
        .background(props.palette.track_idle)
        .content(
            Grid::new()
                .rows([
                    GridLength::Pixel(Layout::LabelHeight),
                    GridLength::Star(1.0),
                ])
                .children((
                    caption(label)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                    Border::new()
                        .grid_row(1)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .height((Layout::CellHeight - Layout::LabelHeight) * level)
                        .background(
                            value
                                .and_then(Temperature::color)
                                .unwrap_or(props.palette.track_idle),
                        ),
                )),
        )
        .tooltip(props.l10n.performance_core_sensor(
            core.device.to_string(),
            props.l10n.performance_core(core.core),
        ))
}

fn core_columns(count: usize) -> usize {
    let side = count.isqrt();
    (side + usize::from(side * side < count)).clamp(1, 8)
}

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
        content.push(
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .column_spacing(space::Control)
                .children((
                    StackPanel::new()
                        .spacing(space::Compact)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            caption(props.l10n.performance_temperature())
                                .foreground(props.palette.secondary_text),
                            display(reading(current)),
                        )),
                    Grid::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .columns([GridLength::Auto, GridLength::Auto])
                        .rows([GridLength::Auto; 2])
                        .row_spacing(space::Compact)
                        .column_spacing(space::Control)
                        .children(
                            summary
                                .into_iter()
                                .enumerate()
                                .flat_map(|(index, (label, value))| {
                                    [
                                        caption(reading(value))
                                            .grid_row(index as i32)
                                            .horizontal_alignment(HorizontalAlignment::Right)
                                            .into(),
                                        caption(label)
                                            .grid_row(index as i32)
                                            .grid_column(1)
                                            .foreground(props.palette.secondary_text)
                                            .into(),
                                    ]
                                })
                                .collect::<Vec<View>>(),
                        ),
                ))
                .into(),
        );
    }

    if props.selected == Resource::Cpu {
        if let Some(sample) = &props.state.sample {
            if !sample.cores.is_empty() {
                let columns = core_columns(sample.cores.len())
                    .min(if props.show_temperature_values { 4 } else { 8 });

                content.push(
                    Grid::new()
                        .mark(PerformanceMark::CoreTemperatures)
                        .columns(vec![GridLength::Star(1.0); columns])
                        .rows(vec![GridLength::Auto; sample.cores.len().div_ceil(columns)])
                        .row_spacing(space::Compact)
                        .column_spacing(space::Compact)
                        .children(
                            sample
                                .cores
                                .iter()
                                .enumerate()
                                .map(|(index, core)| {
                                    Border::new()
                                        .grid_column((index % columns) as i32)
                                        .grid_row((index / columns) as i32)
                                        .content(core_reading(props, core))
                                        .into()
                                })
                                .collect::<Vec<View>>(),
                        )
                        .into(),
                );
            } else {
                content.push(
                    caption(props.l10n.performance_core_temperatures_unavailable())
                        .foreground(props.palette.secondary_text)
                        .into(),
                );
            }
        }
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
