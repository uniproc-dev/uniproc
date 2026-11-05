use app_contracts::features::agents::TemperatureCategory;
use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, Grid, GridLength, HorizontalAlignment,
    ResourceOverrides, ScrollBarVisibility, ScrollViewer, StackPanel, TextTrimming, Thickness,
    VerticalAlignment, View,
};

use super::PerformanceMark;
use super::components::{statistics, temperatures};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, space};
use crate::widgets::metric_chart::percent_plot;
use crate::widgets::page::{page_frame, page_title, status_text};
use crate::widgets::text::{caption, subtitle, text};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 220.0;
    const MiniWidth: f64 = 64.0;
    const MiniHeight: f64 = 40.0;
    const ResourceHeight: f64 = 64.0;
    const Chart: f64 = 280.0;
}

pub struct PerformanceProps<'a> {
    pub state: &'a PerformanceState,
    pub selected: Resource,
    pub charts: &'a [Chart; 3],
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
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
        Resource::Cpu => (SidebarChart::Cpu, &props.state.cpu),
        Resource::Memory => (SidebarChart::Memory, &props.state.memory),
    };
    Border::new()
        .height(if mini {
            Layout::MiniHeight
        } else {
            Layout::Chart
        })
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

fn reading(props: &PerformanceProps<'_>, resource: Resource) -> String {
    let Some(sample) = &props.state.sample else {
        return props.l10n.performance_unavailable();
    };
    match resource {
        Resource::Cpu if sample.cpu_percent.is_finite() => {
            let percent = format::percent(sample.cpu_percent);
            if sample.current_mhz > 0 {
                props.l10n.performance_cpu_reading(
                    percent,
                    props
                        .l10n
                        .performance_frequency(format::ghz(sample.current_mhz)),
                )
            } else {
                percent
            }
        }
        Resource::Memory => sample.memory_percent().map_or_else(
            || props.l10n.performance_unavailable(),
            |percent| {
                props.l10n.performance_memory_reading(
                    format::bytes(props.units, sample.used_bytes()),
                    format::bytes(props.units, sample.total_bytes),
                    format::percent(percent),
                )
            },
        ),
        _ => props.l10n.performance_unavailable(),
    }
}

fn resource_card(props: &PerformanceProps<'_>, resource: Resource, index: usize) -> View {
    let select = props.select.clone();
    let plot = Border::new()
        .width(Layout::MiniWidth)
        .height(Layout::MiniHeight)
        .margin(Thickness::new(space::Control, 0.0, 0.0, 0.0))
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .content(graph(props, resource, index, true));
    let words = StackPanel::new()
        .grid_column(1)
        .spacing(space::Compact)
        .vertical_alignment(VerticalAlignment::Center)
        .children((
            text(label(props, resource)),
            caption(reading(props, resource)).foreground(props.palette.secondary_text),
        ));
    let button = Button::new()
        .mark(match resource {
            Resource::Cpu => PerformanceMark::Cpu,
            Resource::Memory => PerformanceMark::Memory,
        })
        .style(ButtonStyle::Subtle)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .background(Color::argb(0, 0, 0, 0))
        .on_click(move || select.call(resource))
        .content(
            Grid::new()
                .columns([
                    GridLength::Pixel(Layout::MiniWidth + space::Card),
                    GridLength::Star(1.0),
                ])
                .children((words,)),
        );
    Border::new()
        .height(Layout::ResourceHeight)
        .background(if resource == props.selected {
            props.palette.row_selected
        } else {
            Color::argb(0, 0, 0, 0)
        })
        .content(Grid::new().children((plot, button)))
        .into()
}

fn identity(props: &PerformanceProps<'_>) -> String {
    let Some(sample) = &props.state.sample else {
        return String::new();
    };
    match props.selected {
        Resource::Cpu => sample
            .temperatures
            .devices
            .iter()
            .find(|device| device.category == TemperatureCategory::Cpu && !device.name.is_empty())
            .map_or_else(String::new, |device| device.name.to_string()),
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
    let resources: Vec<View> = [Resource::Cpu, Resource::Memory]
        .into_iter()
        .enumerate()
        .map(|(index, resource)| resource_card(&props, resource, index))
        .collect();
    let title = Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            subtitle(label(&props, props.selected)),
            text(identity(&props))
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
    ));
    let detail = StackPanel::new()
        .mark(PerformanceMark::Details)
        .spacing(space::Section)
        .children((title, chart, statistics(&props), temperatures(&props)));
    let body = Grid::new()
        .columns([GridLength::Pixel(Layout::Resources), GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .margin(Thickness::uniform(space::Control))
        .children((
            StackPanel::new()
                .spacing(space::Compact)
                .children(resources),
            ScrollViewer::new()
                .grid_column(1)
                .margin(Thickness::uniform(space::Control))
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(detail),
        ));
    let status = if props.state.connected {
        props.l10n.performance_live()
    } else {
        props.l10n.performance_waiting()
    };
    page_frame(
        page_title(props.l10n.performance_title()),
        body,
        status_text(status, props.palette),
        props.palette,
    )
}
