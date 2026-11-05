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

pub(in crate::pages::performance) fn temperatures(props: &PerformanceProps<'_>) -> View {
    let category = match props.selected {
        Resource::Cpu => TemperatureCategory::Cpu,
        Resource::Memory => TemperatureCategory::Memory,
    };
    let mut content = Vec::<View>::new();
    if props.selected == Resource::Cpu {
        let current = props.state.sample.as_ref().and_then(|sample| {
            sample
                .temperatures
                .devices
                .iter()
                .filter(|device| {
                    device.category == TemperatureCategory::Cpu
                        && device.status == TemperatureStatus::Available
                        && sample.temperatures.status == TemperatureStatus::Available
                })
                .flat_map(|device| device.sensors.iter())
                .find(|sensor| matches!(sensor.name.as_ref(), "CPU Package" | "Package"))
                .and_then(|sensor| sensor.celsius)
                .filter(|value| value.is_finite())
        });
        content.push(
            display(current.map_or_else(
                || props.l10n.performance_unavailable(),
                |value| {
                    props
                        .l10n
                        .performance_temperature_value(format::temperature(value))
                },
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
        .children((
            text(props.l10n.performance_temperatures()),
            StackPanel::new().spacing(space::Compact).children(content),
        ))
        .into()
}
