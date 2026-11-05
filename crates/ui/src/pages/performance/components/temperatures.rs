use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::{CoreTemperature, Resource};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, StackPanel, Thickness, TooltipExt,
    VerticalAlignment, View,
};

use super::super::{PerformanceMark, page::PerformanceProps};
use crate::format;
use crate::theme::temperature::Temperature;
use crate::theme::{radius, space};
use crate::widgets::text::{body_strong, caption, text};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const CellHeight: f64 = 28.0;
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
        .foreground(if color.is_some() {
            Temperature::Ink
        } else {
            props.palette.disabled_text
        })
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
    } else {
        Border::new().into()
    };
    Border::new()
        .height(Layout::CellHeight)
        .corner_radius(radius::Control)
        .background(color.unwrap_or(props.palette.track_idle))
        .border_brush(props.palette.divider_stroke)
        .border_thickness(Thickness::uniform(space::Hairline))
        .content(content)
        .tooltip(props.l10n.performance_core_sensor(
            core.device.to_string(),
            props.l10n.performance_core(core.core),
        ))
}

fn core_columns(count: usize) -> usize {
    let side = count.isqrt();
    (side + usize::from(side * side < count)).clamp(1, 8)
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
    let labels = Grid::new().columns([GridLength::Star(1.0); 3]).children(
        [
            Temperature::Cool,
            (Temperature::Cool + Temperature::Hot) / 2.0,
            Temperature::Hot,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            caption(
                props
                    .l10n
                    .performance_temperature_value(format::temperature(value)),
            )
            .grid_column(index as i32)
            .foreground(props.palette.secondary_text)
            .horizontal_alignment(match index {
                0 => HorizontalAlignment::Left,
                1 => HorizontalAlignment::Center,
                _ => HorizontalAlignment::Right,
            })
            .into()
        })
        .collect::<Vec<View>>(),
    );
    StackPanel::new()
        .spacing(space::Compact)
        .children((ramp, labels))
        .into()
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
                let columns = core_columns(sample.cores.len())
                    .min(if props.show_temperature_values { 4 } else { 8 });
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
