use app_contracts::features::agents::{TemperatureCategory, TemperatureStatus};
use app_contracts::features::performance::{CoreTemperature, Resource};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Color, Grid, GridLength, StackPanel, TextWrapping, Thickness, TooltipExt, View,
};

use super::super::{PerformanceMark, page::PerformanceProps};
use crate::format;
use crate::theme::{Palette, radius, space};
use crate::widgets::text::{body_strong, caption, text};

struct Heat;

#[expect(non_upper_case_globals)]
impl Heat {
    const Warning: f64 = 80.0;
    const Critical: f64 = 95.0;
    const Cool: f64 = 30.0;
    const Columns: usize = 3;
}

fn heat(value: Option<f64>, palette: Palette) -> (Color, Color) {
    let Some(value) = value.filter(|value| value.is_finite()) else {
        return (palette.card_fill, palette.disabled_text);
    };
    let tint = if value >= Heat::Critical {
        palette.critical
    } else if value >= Heat::Warning {
        palette.caution
    } else {
        palette.share_apps
    };
    let intensity = ((value - Heat::Cool) / (Heat::Critical - Heat::Cool)).clamp(0.0, 1.0);
    let fill = Color {
        a: ((0.05 + intensity * 0.22) * 255.0) as u8,
        ..tint
    };
    (
        fill,
        if value >= Heat::Warning {
            tint
        } else {
            palette.primary_text
        },
    )
}

fn core_tile(props: &PerformanceProps<'_>, core: &CoreTemperature) -> View {
    let value = core.celsius.filter(|value| value.is_finite());
    let (fill, foreground) = heat(value, props.palette);
    let reading = value.map_or_else(
        || props.l10n.performance_unavailable(),
        |value| {
            props
                .l10n
                .performance_temperature_value(format::temperature(value))
        },
    );
    Border::new()
        .min_width(64.0)
        .padding(Thickness::uniform(space::Control))
        .background(fill)
        .corner_radius(radius::Control)
        .border_brush(props.palette.divider_stroke)
        .border_thickness(Thickness::uniform(space::Hairline))
        .content(
            StackPanel::new().spacing(space::Compact).children((
                caption(props.l10n.performance_core(core.core))
                    .foreground(props.palette.secondary_text),
                body_strong(reading).foreground(foreground),
            )),
        )
        .tooltip(core.device.to_string())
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
                content.push(
                    Grid::new()
                        .mark(PerformanceMark::CoreTemperatures)
                        .columns([GridLength::Star(1.0); Heat::Columns])
                        .rows(vec![
                            GridLength::Auto;
                            sample.cores.len().div_ceil(Heat::Columns)
                        ])
                        .row_spacing(space::Compact)
                        .column_spacing(space::Compact)
                        .children(
                            sample
                                .cores
                                .iter()
                                .enumerate()
                                .map(|(index, core)| {
                                    Border::new()
                                        .grid_column((index % Heat::Columns) as i32)
                                        .grid_row((index / Heat::Columns) as i32)
                                        .content(core_tile(props, core))
                                        .into()
                                })
                                .collect::<Vec<View>>(),
                        )
                        .into(),
                );
                content.push(
                    caption(
                        props
                            .l10n
                            .performance_heat_thresholds(Heat::Warning, Heat::Critical),
                    )
                    .foreground(props.palette.secondary_text)
                    .text_wrapping(TextWrapping::Wrap)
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
                                .grid_column(1),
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows_reactor::ColorScheme;

    #[test]
    fn heat_distinguishes_missing_readings_from_zero_and_crosses_both_thresholds() {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let palette = Palette::of(scheme);
            assert_eq!(heat(None, palette).1, palette.disabled_text);
            assert_eq!(heat(Some(0.0), palette).1, palette.primary_text);
            assert_eq!(heat(Some(79.9), palette).1, palette.primary_text);
            assert_eq!(heat(Some(80.0), palette).1, palette.caution);
            assert_eq!(heat(Some(95.0), palette).1, palette.critical);
            assert_eq!(heat(Some(f64::NAN), palette), heat(None, palette));
            assert!(heat(Some(60.0), palette).0.a < heat(Some(79.0), palette).0.a);
        }
    }
}
