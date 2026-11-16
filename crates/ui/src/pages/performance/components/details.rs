use app_contracts::features::metrics::History;
use app_contracts::features::performance::Resource;
use guinea::prelude::Load;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, StackPanel, TextTrimming, Thickness,
    VerticalAlignment, View,
};

use super::super::{PerformanceMark, page::PerformanceProps};
use crate::format;
use crate::theme::{radius, space};
use crate::widgets::metric_chart::scalar_plot;
use crate::widgets::text::caption;

const CHART_HEIGHT: f64 = 220.0;

fn plot(props: &PerformanceProps<'_>, chart: &Chart, history: &Load<History>, power: bool) -> View {
    let (view, ceiling) = scalar_plot(
        chart,
        history,
        props.cadence_ms,
        props.palette,
        if power { 10.0 } else { 130.0 },
    );
    let reading = if power {
        props
            .state
            .sample
            .as_ref()
            .and_then(|sample| sample.cpu_package_power_watts)
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| props.l10n.performance_power_value(format::watts(value)))
    } else {
        super::temperatures::current_temperature(props, Resource::Cpu).map(|value| {
            props
                .l10n
                .performance_temperature_value(format::temperature(value))
        })
    }
    .unwrap_or_else(|| props.l10n.performance_unavailable());
    let (title, limit, unavailable, mark) = if power {
        (
            props.l10n.performance_power(),
            props
                .l10n
                .performance_power_value(format::watts(ceiling as f64)),
            props.l10n.performance_power_unavailable(),
            PerformanceMark::PowerChart,
        )
    } else {
        (
            props.l10n.performance_temperature_history(),
            props
                .l10n
                .performance_temperature_value(format::temperature(ceiling as f64)),
            props.l10n.performance_temperature_unavailable(),
            PerformanceMark::TemperatureChart,
        )
    };
    let content = if history.ready().is_some() {
        view
    } else {
        Grid::new()
            .children((caption(unavailable)
                .foreground(props.palette.secondary_text)
                .vertical_alignment(VerticalAlignment::Center)
                .horizontal_alignment(HorizontalAlignment::Center),))
            .into()
    };
    Grid::new()
        .rows([
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Pixel(CHART_HEIGHT),
            GridLength::Auto,
        ])
        .row_spacing(space::Compact)
        .children((
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .column_spacing(space::Control)
                .children((
                    caption(title)
                        .foreground(props.palette.secondary_text)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                    caption(reading).grid_column(1),
                )),
            caption(limit)
                .grid_row(1)
                .opacity(if history.ready().is_some() { 1.0 } else { 0.0 })
                .foreground(props.palette.secondary_text)
                .horizontal_alignment(HorizontalAlignment::Right),
            Border::new()
                .mark(mark)
                .grid_row(2)
                .min_height(160.0)
                .height(CHART_HEIGHT)
                .min_width(260.0)
                .corner_radius(radius::Control)
                .border_brush(props.palette.divider_stroke)
                .border_thickness(Thickness::uniform(space::Hairline))
                .content(content),
            Grid::new()
                .grid_row(3)
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    caption(props.l10n.performance_history_start())
                        .foreground(props.palette.secondary_text),
                    caption(props.l10n.performance_history_end())
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
        ))
        .into()
}

pub(in crate::pages::performance) fn details(props: &PerformanceProps<'_>) -> View {
    let content: View = if props.selected == Resource::Cpu {
        Grid::new()
            .columns([GridLength::Star(1.0); 2])
            .column_spacing(space::Header)
            .children((
                plot(
                    props,
                    &props.charts[3],
                    &props.metrics.cpu_temperature_history,
                    false,
                ),
                Border::new().grid_column(1).content(plot(
                    props,
                    &props.charts[4],
                    &props.metrics.cpu_power_history,
                    true,
                )),
            ))
            .into()
    } else {
        StackPanel::new()
            .spacing(space::Section)
            .children((
                super::statistics::statistics(props),
                super::temperatures::temperatures(props),
            ))
            .into()
    };
    Border::new()
        .mark(PerformanceMark::DetailBody)
        .vertical_alignment(VerticalAlignment::Top)
        .content(content)
        .into()
}
