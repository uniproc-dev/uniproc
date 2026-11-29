use std::collections::BTreeMap;
use std::rc::Rc;

use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::performance::disk::{DiskDevice, DiskMiniHistory};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, ColorScheme, Expander, FontWeight, Grid, GridLength,
    HorizontalAlignment, ResourceOverrides, StackPanel, TextTrimming, Thickness, VerticalAlignment,
    View,
};

use super::PerformanceMark;
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::{
    ChartMetric, MiniPlotFill, mini_percent_plot, percent_plot, plot_surface,
};
use crate::widgets::selection::{SelectionMark, selection_indicator};
use crate::widgets::text::{body, body_medium, body_strong, caption};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const PlotHeight: f64 = 36.0;
}

pub struct ResourceListProps<'a> {
    pub metrics: &'a MetricsState,
    pub disk_cards: View,
    pub charts: &'a [Rc<Chart>; 2],
    pub cpu_previews: &'a [Rc<Chart>],
    pub selected: Resource,
    pub l10n: &'a L10n,
    pub scheme: ColorScheme,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub select: Callback<Resource>,
}

fn detail(props: &ResourceListProps<'_>, resource: Resource) -> Option<String> {
    let sample = props.metrics.performance.sample.as_ref()?;
    let l10n = props.l10n;
    let temperature = sample
        .temperature(resource)
        .map(|value| l10n.performance_temperature_value(format::temperature(value)));

    let (first, second) = match resource {
        Resource::Cpu => (
            temperature,
            (sample.current_mhz > 0)
                .then(|| l10n.performance_frequency(format::ghz(sample.current_mhz))),
        ),
        Resource::Memory => (
            (sample.total_bytes > 0).then(|| {
                l10n.performance_pair(
                    format::bytes(props.units, sample.used_bytes()),
                    format::bytes(props.units, sample.total_bytes),
                )
            }),
            temperature,
        ),
        Resource::Disk(_) => return None,
    };

    match (first, second) {
        (Some(first), Some(second)) => Some(l10n.performance_resource_readings(first, second)),
        (first, second) => first.or(second),
    }
}

fn resource_row(
    props: &ResourceListProps<'_>,
    resource: Resource,
    chart: &Rc<Chart>,
    detail: &str,
    preview_fill: Option<MiniPlotFill>,
) -> View {
    let l10n = props.l10n;
    let palette = props.palette;
    let (label, kind, history, mark) = match resource {
        Resource::Cpu => (
            l10n.performance_cpu(),
            SidebarChart::Cpu,
            &props.metrics.cpu_history,
            PerformanceMark::CpuResource,
        ),
        Resource::Memory => (
            l10n.performance_memory(),
            SidebarChart::Memory,
            &props.metrics.memory_history,
            PerformanceMark::MemoryResource,
        ),
        Resource::Disk(_) => unreachable!("disk cards use their own readings"),
    };

    let utilization = history
        .ready()
        .and_then(|history| history.last())
        .map_or_else(
            || l10n.performance_unavailable(),
            |(_, value)| format::percent(value),
        );
    let header = Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .column_spacing(space::Control)
        .children((
            body_strong(label.clone())
                .foreground(palette.primary_text)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .vertical_alignment(VerticalAlignment::Center),
            body_medium(utilization)
                .font_weight(FontWeight::SEMI_BOLD)
                .grid_column(1)
                .foreground(palette.primary_text)
                .vertical_alignment(VerticalAlignment::Center),
        ));
    let readout = StackPanel::new().children((
        header,
        caption(detail)
            .foreground(palette.secondary_text)
            .text_trimming(TextTrimming::CharacterEllipsis),
    ));

    let fill = preview_fill.or_else(|| {
        (resource == Resource::Cpu && !props.cpu_previews.is_empty())
            .then_some(MiniPlotFill::Diagonal)
    });
    let plot = match fill {
        Some(fill) => plot_surface(
            chart,
            mini_percent_plot(chart, history, props.cadence_ms, props.scheme, fill),
            None,
        ),
        None => plot_surface(
            chart,
            percent_plot(chart, kind, history, props.cadence_ms, palette),
            Some(ChartMetric::Usage(kind).gradient(props.scheme)),
        ),
    };

    let select = props.select.clone();
    let selected = preview_fill.is_none() && props.selected == resource;
    let mut layers: Vec<View> = vec![readout.into()];
    if selected {
        layers.push(
            Border::new()
                .grid_row_span(2)
                .content(selection_indicator(
                    PerformanceMark::ResourceSelection,
                    Thickness::new(-12.0, 0.0, 0.0, 0.0),
                ))
                .into(),
        );
    }

    let button = Button::new()
        .automation_name(label)
        .style(ButtonStyle::Subtle)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .on_click(move || select.call(resource))
        .content(
            Grid::new()
                .rows([GridLength::Auto, GridLength::Pixel(Layout::PlotHeight)])
                .children(layers),
        );
    let button = if preview_fill.is_some() {
        button
    } else {
        button.mark(mark)
    };

    let highlight = Border::new().corner_radius(radius::Card).background(Color {
        a: if selected {
            palette.row_selected.a / 2
        } else {
            0
        },
        ..palette.row_selected
    });

    card()
        .content(
            Grid::new().children((
                highlight,
                Border::new()
                    .height(Layout::PlotHeight)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .content(plot),
                button,
            )),
        )
        .into()
}

pub fn resources_view(props: ResourceListProps<'_>) -> View {
    let cpu_detail = detail(&props, Resource::Cpu).unwrap_or_default();
    let memory_detail = detail(&props, Resource::Memory).unwrap_or_default();

    let mut resources = vec![resource_row(
        &props,
        Resource::Cpu,
        &props.charts[0],
        &cpu_detail,
        None,
    )];
    resources.extend(
        props
            .cpu_previews
            .iter()
            .zip([MiniPlotFill::Vertical, MiniPlotFill::Solid])
            .map(|(chart, fill)| {
                resource_row(&props, Resource::Cpu, chart, &cpu_detail, Some(fill))
            }),
    );
    resources.push(resource_row(
        &props,
        Resource::Memory,
        &props.charts[1],
        &memory_detail,
        None,
    ));

    resources.push(props.disk_cards);

    StackPanel::new()
        .spacing(space::Compact)
        .children(resources)
        .into()
}

pub fn disk_category(l10n: &L10n, expanded: bool, on_expanded: Callback<bool>, cards: View) -> View {
    let title = l10n.performance_disks();
    let expander = Expander::new()
        .mark(PerformanceMark::DiskCategory)
        .automation_name(&title)
        .min_width(0.0)
        .min_height(32.0)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .resource_overrides(
            ResourceOverrides::new()
                .set("ExpanderHeaderBackground", Color::transparent())
                .set("ExpanderContentBackground", Color::transparent()),
        )
        .is_expanded(expanded)
        .on_is_expanded_changed(on_expanded)
        .header(body(title).margin(Thickness::new(space::Compact, 0.0, 0.0, 0.0)))
        .content(cards);
    Border::new()
        .mark(SelectionMark::Keeper)
        .content(expander)
        .into()
}

pub struct DiskListProps<'a> {
    pub disks: &'a [DiskDevice],
    pub histories: &'a [DiskMiniHistory],
    pub charts: &'a BTreeMap<u32, Rc<Chart>>,
    pub selected: Resource,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub select: Callback<Resource>,
}

pub fn disk_resources_view(props: DiskListProps<'_>) -> View {
    let first = props.disks.first().map(|disk| disk.number);
    let cards: Vec<_> = if props.disks.is_empty() {
        vec![disk_row(&props, None, None)]
    } else {
        props
            .disks
            .iter()
            .map(|disk| disk_row(&props, Some(disk), first))
            .collect()
    };
    StackPanel::new()
        .spacing(space::Compact)
        .children(cards)
        .into()
}

fn disk_row(props: &DiskListProps<'_>, disk: Option<&DiskDevice>, first: Option<u32>) -> View {
    let label = super::disk::disk_label(props.l10n, disk);
    let number = disk.map(|disk| disk.number);
    let selected = match props.selected {
        Resource::Disk(requested) => requested.or(first) == number,
        _ => false,
    };
    let select = props.select.clone();
    let detail = disk
        .map(|disk| disk.name.as_ref())
        .filter(|name| !name.is_empty());
    let history =
        number.and_then(|number| props.histories.iter().find(|item| item.device == number));
    let rate = history
        .and_then(|item| item.buckets.last().copied().flatten())
        .map_or_else(
            || props.l10n.performance_unavailable(),
            |bytes| format::bytes_per_second(props.units, bytes.combined()),
        );
    let header = Grid::new()
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .column_spacing(space::Control)
        .children((
            body_strong(&label)
                .foreground(props.palette.primary_text)
                .text_trimming(TextTrimming::CharacterEllipsis),
            body_medium(rate)
                .grid_column(1)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(props.palette.primary_text),
        ));
    let mut content: Vec<View> = vec![
        StackPanel::new()
            .children((
                header,
                caption(detail.unwrap_or_default())
                    .foreground(props.palette.secondary_text)
                    .text_trimming(TextTrimming::CharacterEllipsis),
            ))
            .into(),
    ];
    if selected {
        content.push(
            Border::new()
                .grid_row_span(2)
                .content(selection_indicator(
                    PerformanceMark::ResourceSelection,
                    Thickness::new(-12.0, 0.0, 0.0, 0.0),
                ))
                .into(),
        );
    }
    let chart = number.and_then(|number| props.charts.get(&number));
    let mut rows = vec![GridLength::Auto];
    if chart.is_some() {
        rows.push(GridLength::Pixel(Layout::PlotHeight));
    }
    let button = Button::new()
        .mark(PerformanceMark::DiskResource)
        .automation_name(label)
        .style(ButtonStyle::Subtle)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .content(Grid::new().rows(rows).children(content))
        .on_click(move || select.call(Resource::Disk(number)));
    let mut layers = Vec::<View>::new();
    if selected {
        layers.push(
            Border::new()
                .corner_radius(radius::Card)
                .background(Color {
                    a: props.palette.row_selected.a / 2,
                    ..props.palette.row_selected
                })
                .into(),
        );
    }
    if let Some(chart) = chart {
        layers.push(
            Border::new()
                .height(Layout::PlotHeight)
                .vertical_alignment(VerticalAlignment::Bottom)
                .content(super::disk::mini_plot(
                    chart,
                    history,
                    props.palette,
                    props.cadence_ms,
                ))
                .into(),
        );
    }
    layers.push(button.into());
    card().content(Grid::new().children(layers)).into()
}
