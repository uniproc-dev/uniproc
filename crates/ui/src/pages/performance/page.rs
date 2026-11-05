use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use guicons::icon;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, Grid, GridLength, HorizontalAlignment,
    ResourceOverrides, ScrollBarVisibility, ScrollViewer, StackPanel, TextTrimming, Thickness,
    TooltipExt, VerticalAlignment, View,
};

use super::PerformanceMark;
use super::components::{statistics, temperatures};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, size, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::{MetricChart, Scale, metric_chart, percent_plot};
use crate::widgets::page::{PageMark, page_title};
use crate::widgets::text::{body_medium, caption, subtitle};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 210.0;
    const ResourceHeight: f64 = 64.0;
    const Chart: f64 = 280.0;
}

pub struct PerformanceProps<'a> {
    pub state: &'a PerformanceState,
    pub metrics: &'a MetricsState,
    pub selected: Resource,
    pub charts: &'a [Chart; 3],
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub show_temperature_values: bool,
    pub select: Callback<Resource>,
}

fn label(props: &PerformanceProps<'_>, resource: Resource) -> String {
    match resource {
        Resource::Cpu => props.l10n.performance_cpu(),
        Resource::Memory => props.l10n.performance_memory(),
    }
}

fn graph(props: &PerformanceProps<'_>, resource: Resource, index: usize, mini: bool) -> View {
    let (kind, history) = match resource {
        Resource::Cpu => (SidebarChart::Cpu, &props.metrics.cpu_history),
        Resource::Memory => (SidebarChart::Memory, &props.metrics.memory_history),
    };
    if mini {
        let detail = props
            .state
            .sample
            .as_ref()
            .and_then(|sample| match resource {
                Resource::Cpu => (sample.current_mhz > 0).then(|| {
                    props
                        .l10n
                        .performance_frequency(format::ghz(sample.current_mhz))
                }),
                Resource::Memory => (sample.total_bytes > 0).then(|| {
                    props.l10n.performance_pair(
                        format::bytes(props.units, sample.used_bytes()),
                        format::bytes(props.units, sample.total_bytes),
                    )
                }),
            });
        return metric_chart(MetricChart {
            l10n: props.l10n,
            chart: &props.charts[index],
            kind,
            history,
            scale: Scale::Percent,
            cadence_ms: props.cadence_ms,
            height: Layout::ResourceHeight,
            detail,
            stacked_detail: true,
            temperature: super::components::current_temperature(props, resource).map(|value| {
                props
                    .l10n
                    .performance_temperature_value(format::temperature(value))
            }),
            corner: Some(props.l10n.performance_percent_ceiling()),
            palette: props.palette,
        });
    }
    Border::new()
        .height(Layout::Chart)
        .corner_radius(radius::Control)
        .border_brush(props.palette.divider_stroke)
        .border_thickness(Thickness::uniform(space::Hairline))
        .content(percent_plot(
            &props.charts[index],
            kind,
            history,
            props.cadence_ms,
            props.palette,
            !mini,
        ))
        .into()
}

fn resource_card(props: &PerformanceProps<'_>, resource: Resource, index: usize) -> View {
    let select = props.select.clone();
    let plot = graph(props, resource, index, true);
    let button = Button::new()
        .mark(match resource {
            Resource::Cpu => PerformanceMark::CpuResource,
            Resource::Memory => PerformanceMark::MemoryResource,
        })
        .style(ButtonStyle::Subtle)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .background(Color::argb(0, 0, 0, 0))
        .on_click(move || select.call(resource))
        .content(caption(label(props, resource)).opacity(0.0));
    Border::new()
        .height(Layout::ResourceHeight)
        .corner_radius(radius::Control)
        .content(Grid::new().children((plot, button)))
        .into()
}

fn identity(props: &PerformanceProps<'_>) -> String {
    let Some(sample) = &props.state.sample else {
        return String::new();
    };
    match props.selected {
        Resource::Cpu => sample.cpu_name.as_deref().unwrap_or_default().to_owned(),
        Resource::Memory => {
            if sample.total_bytes > 0 {
                format::bytes(props.units, sample.total_bytes)
            } else {
                String::new()
            }
        }
    }
}

pub fn performance_view(props: PerformanceProps<'_>) -> View {
    let mut resources: Vec<View> = [Resource::Cpu, Resource::Memory]
        .into_iter()
        .enumerate()
        .map(|(index, resource)| resource_card(&props, resource, index))
        .collect();
    for heading in [props.l10n.performance_disk(), props.l10n.performance_network()] {
        resources.push(caption(heading)
            .foreground(props.palette.secondary_text)
            .margin(Thickness::new(space::Header, space::Header, space::Header, 0.0))
            .into());
    }
    let title = Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            subtitle(label(&props, props.selected)),
            body_medium(identity(&props))
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .text_trimming(TextTrimming::CharacterEllipsis),
        ));
    let chart_title = match props.selected {
        Resource::Cpu => props.l10n.performance_cpu_history(),
        Resource::Memory => props.l10n.performance_memory_history(),
    };
    let chart = StackPanel::new().spacing(space::Compact).children((
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto])
            .children((
                caption(chart_title).foreground(props.palette.secondary_text),
                caption(props.l10n.performance_percent_ceiling())
                    .grid_column(1)
                    .foreground(props.palette.secondary_text),
            )),
        graph(&props, props.selected, 2, false),
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto])
            .children((
                caption(props.l10n.performance_history_start())
                    .foreground(props.palette.secondary_text),
                caption(props.l10n.performance_history_end())
                    .grid_column(1)
                    .foreground(props.palette.secondary_text),
            )),
    ));
    let information: View = if props.selected == Resource::Cpu {
        Grid::new()
            .columns([
                GridLength::Star(1.65).min(380.0),
                GridLength::Star(0.85).min(320.0),
            ])
            .column_spacing(space::Card)
            .children((
                Border::new()
                    .padding(Thickness::new(0.0, space::Header, 0.0, space::Card))
                    .content(statistics(&props)),
                Border::new()
                    .grid_column(1)
                    .padding(Thickness::new(0.0, space::Header, 0.0, space::Card))
                    .content(temperatures(&props)),
            ))
            .into()
    } else {
        StackPanel::new()
            .spacing(space::Section)
            .children((statistics(&props), temperatures(&props)))
            .into()
    };
    let detail = StackPanel::new()
        .mark(PerformanceMark::Details)
        .margin(Thickness::new(0.0, 0.0, space::Card, 0.0))
        .spacing(space::Control)
        .children((
            StackPanel::new()
                .spacing(space::Compact)
                .children((title, chart)),
            ScrollViewer::new()
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .content(information),
        ));
    let body = Grid::new()
        .columns([GridLength::Pixel(Layout::Resources), GridLength::Star(1.0)])
        .column_spacing(space::Control)
        .children((
            card().padding(Thickness::uniform(space::Control)).content(
                StackPanel::new()
                    .spacing(space::Control)
                    .children(resources),
            ),
            card().grid_column(1).content(
                ScrollViewer::new()
                    .margin(Thickness::new(
                        space::Card,
                        space::Header,
                        space::Compact,
                        space::Header,
                    ))
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .content(detail),
            ),
        ));
    Grid::new()
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .row_spacing(space::Control)
        .margin(Thickness::new(
            0.0,
            space::Control,
            space::Control,
            space::Control,
        ))
        .children((
            card()
                .mark(PageMark::Header)
                .height(size::PageHeader)
                .padding(Thickness::xy(space::Header, space::Control))
                .content(
                    Grid::new()
                        .columns([GridLength::Star(1.0), GridLength::Auto])
                        .children((
                            page_title(props.l10n.performance_title()),
                            Button::new()
                                .grid_column(1)
                                .style(ButtonStyle::Subtle)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(icon!(more_horizontal).size(size::CommandIcon).build_element())
                                .tooltip(props.l10n.performance_more()),
                        )),
                ),
            body.grid_row(1),
        ))
        .into()
}
