use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::{CoreTemperature, Resource};
use guinea::winui::MarkExt;
use windows_reactor::{Border, Grid, GridLength, StackPanel, TooltipExt, VerticalAlignment, View};

use super::super::{PerformanceMark, page::PerformanceProps};
use crate::format;
use crate::theme::temperature::Temperature;
use crate::theme::{radius, space};
use crate::widgets::text::{body_strong, caption, text};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Columns: usize = 6;
    const NumericColumns: usize = 3;
    const RampSteps: usize = 48;
}

fn core_reading(props: &PerformanceProps<'_>, core: &CoreTemperature) -> View {
    let value = core.celsius.filter(|value| value.is_finite());
    let color = value.and_then(Temperature::color);
    let content: View = if props.show_temperature_values {
        body_strong(value.map_or_else(
            || props.l10n.performance_unavailable(),
            |value| {
                props
                    .l10n
                    .performance_temperature_value(format::temperature(value))
            },
        ))
        .foreground(color.unwrap_or(props.palette.disabled_text))
        .into()
    } else {
        Border::new()
            .height(12.0)
            .corner_radius(radius::Control)
            .background(color.unwrap_or(props.palette.track_idle))
            .into()
    };
    content.tooltip(props.l10n.performance_core_sensor(
        core.device.to_string(),
        props.l10n.performance_core(core.core),
    ))
}

fn scale(props: &PerformanceProps<'_>) -> View {
    let ramp = Grid::new()
        .height(4.0)
        .columns([GridLength::Star(1.0); Layout::RampSteps])
        .children(
            (0..Layout::RampSteps)
                .map(|index| {
                    let value = Temperature::Cool
                        + (Temperature::Hot - Temperature::Cool) * index as f64
                            / (Layout::RampSteps - 1) as f64;
                    Border::new()
                        .grid_column(index as i32)
                        .background(Temperature::color(value).unwrap())
                        .into()
                })
                .collect::<Vec<View>>(),
        )
        .tooltip(props.l10n.performance_temperature_scale());
    if props.show_temperature_values {
        StackPanel::new()
            .spacing(space::Compact)
            .children((
                ramp,
                caption(props.l10n.performance_temperature_range(
                    format::temperature(Temperature::Cool),
                    format::temperature(Temperature::Hot),
                ))
                .foreground(props.palette.secondary_text),
            ))
            .into()
    } else {
        ramp
    }
}

pub(in crate::pages::performance) fn temperatures(props: &PerformanceProps<'_>) -> View {
    let category = match props.selected {
        Resource::Cpu => TemperatureCategory::Cpu,
        Resource::Memory => TemperatureCategory::Memory,
    };
    let mut content = Vec::<View>::new();
    if props.selected == Resource::Cpu {
        if let Some(sample) = &props.state.sample {
            if !sample.cores.is_empty() {
                let columns = if props.show_temperature_values {
                    Layout::NumericColumns
                } else {
                    Layout::Columns
                };
                content.push(scale(props));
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
        if sample.temperatures.status == TemperatureStatus::Available {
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
                                Border::new().grid_column(1).content({
                                    let reading: View = if props.show_temperature_values {
                                        text(props.l10n.performance_temperature_value(
                                            format::temperature(value),
                                        ))
                                        .foreground(Temperature::color(value).unwrap())
                                        .into()
                                    } else {
                                        Border::new()
                                            .width(24.0)
                                            .height(8.0)
                                            .corner_radius(radius::Control)
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .background(Temperature::color(value).unwrap())
                                            .into()
                                    };
                                    reading
                                }),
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
