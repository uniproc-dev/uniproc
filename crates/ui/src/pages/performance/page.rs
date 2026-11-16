use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::{PerformanceState, Resource};
use app_contracts::features::settings::{ByteUnits, SidebarChart};
use guicons::icon;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Color, Grid, GridLength, HorizontalAlignment,
    Orientation, ResourceOverrides, ScrollBarVisibility, ScrollViewer, SelectorBar,
    SelectorBarItem, StackPanel, TextTrimming, Thickness, TooltipExt, VerticalAlignment, View,
};

use super::PerformanceMark;
use super::components::{details, statistics, temperatures};
use crate::format;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, size, space};
use crate::widgets::card::card;
use crate::widgets::metric_chart::{MetricChart, Scale, metric_chart, percent_plot};
use crate::widgets::page::{PageMark, page_title};
use crate::widgets::text::{body_medium, caption, title};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 210.0;
    const ResourceHeight: f64 = 64.0;
    const ChartMinHeight: f64 = 180.0;
    const CompactChartMinHeight: f64 = 140.0;
    const ChartMinWidth: f64 = 320.0;
    const InformationMinHeight: f64 = 200.0;
    const TitleGap: f64 = 6.0;
    const GraphLabelGap: f64 = 2.0;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerformanceSection {
    #[default]
    Overview,
    Details,
}

impl PerformanceSection {
    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Overview),
            1 => Some(Self::Details),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum PerformanceMsg {
    SelectResource(Resource),
    SelectSection(PerformanceSection),
    SelectCpuPeriod(Option<app_contracts::features::process_chart::CpuPeriod>),
    FreezeCpuWindow(app_contracts::features::process_chart::CpuPeriod),
    HoverCpuLayer(Option<u64>),
    OpenCpuMenu { id: u64, x: f64, y: f64 },
    CpuMenuCommand(crate::widgets::process_menu::MenuCommand),
    DismissCpuMenu,
    OpenCpuChartMenu { x: f64, y: f64 },
    PositionCpuMenu { x: f64, y: f64 },
    TogglePersistentCpuComposition,
}

pub fn cpu_chart_menu(
    anchor: (f64, f64), persistent: bool, l10n: &L10n, palette: Palette,
    toggle: Callback<()>, dismiss: Callback<()>,
) -> crate::widgets::popup_menu::PopupContent {
    use crate::widgets::popup_menu::{MenuLine, PopupMenu, popup_menu};
    let check: View = if persistent {
        icon!(checkmark).size(size::Icon).build_element()
    } else {
        Border::new().width(size::Icon).height(size::Icon).into()
    };
    popup_menu(PopupMenu {
        x: anchor.0, y: anchor.1,
        lines: vec![MenuLine::entry(PerformanceMark::PersistentComposition, check,
            l10n.performance_cpu_persistent_composition(), ())],
        card: PerformanceMark::ChartMenu, backdrop: PerformanceMark::ChartMenuBackdrop,
        palette, on_command: toggle, on_dismiss: dismiss,
    })
}

pub struct PerformanceProps<'a> {
    pub compact: bool,
    pub state: &'a PerformanceState,
    pub metrics: &'a MetricsState,
    pub selected: Resource,
    pub charts: &'a [Chart; 5],
    pub section: PerformanceSection,
    pub select_section: Callback<PerformanceSection>,
    pub read_section: fn() -> Option<usize>,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub units: ByteUnits,
    pub cadence_ms: u64,
    pub show_temperature_values: bool,
    pub select: Callback<Resource>,
    pub processes: Option<super::ProcessChartView>,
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
    let plot = if let Some(processes) = &props.processes {
        processes.plot.clone()
    } else {
        percent_plot(
            &props.charts[index],
            kind,
            history,
            props.cadence_ms,
            props.palette,
            true,
        )
    };
    let frame = Border::new()
        .corner_radius(radius::Control)
        .border_brush(props.palette.divider_stroke)
        .border_thickness(Thickness::uniform(space::Hairline));
    let gutter = if props.processes.is_some() && !props.compact {
        space::SelectionGutter
    } else {
        0.0
    };
    Grid::new()
        .min_height(if props.compact { Layout::CompactChartMinHeight } else { Layout::ChartMinHeight })
        .min_width(Layout::ChartMinWidth)
        .children((
            frame,
            Border::new()
                .margin(Thickness::new(
                    space::Hairline - gutter,
                    space::Hairline,
                    space::Hairline - gutter,
                    space::Hairline,
                ))
                .content(plot),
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

fn overview(props: &PerformanceProps<'_>) -> View {
    let chart_title = match props.selected {
        Resource::Cpu => props.l10n.performance_cpu_history(),
        Resource::Memory => props.l10n.performance_memory_history(),
    };
    let chart = Grid::new()
        .rows([
            GridLength::Auto,
            GridLength::Star(1.0).min(if props.compact { Layout::CompactChartMinHeight } else { Layout::ChartMinHeight }),
            GridLength::Auto,
        ])
        .row_spacing(Layout::GraphLabelGap)
        .children((
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    caption(chart_title).foreground(props.palette.secondary_text),
                    caption(props.l10n.performance_percent_ceiling())
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
            Border::new()
                .grid_row(1)
                .content(graph(props, props.selected, 2, false)),
            Grid::new()
                .grid_row(2)
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(space::Header)
                        .children(
                            std::iter::once(
                                caption(props.l10n.performance_history_start())
                                    .foreground(props.palette.secondary_text)
                                    .into(),
                            )
                            .chain(
                                props
                                    .processes
                                    .as_ref()
                                    .and_then(|p| p.period_label.clone())
                                    .map(|label| {
                                        caption(label)
                                            .foreground(props.palette.secondary_text)
                                            .into()
                                    }),
                            )
                            .collect::<Vec<View>>(),
                        ),
                    caption(props.l10n.performance_history_end())
                        .grid_column(1)
                        .foreground(props.palette.secondary_text),
                )),
        ));
    let inspection = props.processes.as_ref().and_then(|p| p.information.clone());
    let selected = inspection.is_some();
    let information: View = if let Some(inspection) = inspection {
        inspection
    } else if props.selected == Resource::Cpu {
        Border::new()
            .padding(Thickness::new(0.0, space::Header, 0.0, space::Card))
            .content(statistics(props))
            .into()
    } else {
        StackPanel::new()
            .spacing(space::Section)
            .children((statistics(props), temperatures(props)))
            .into()
    };
    Grid::new()
        .mark(PerformanceMark::OverviewBody)
        .rows([
            GridLength::Star(1.3),
            if props.selected == Resource::Cpu {
                GridLength::Star(1.0).min(if props.compact { 120.0 } else { Layout::InformationMinHeight })
            } else {
                GridLength::Auto
            },
        ])
        .row_spacing(space::Control)
        .children((
            chart,
            Border::new().grid_row(1).content(if selected {
                information
            } else {
                ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(information)
                    .into()
            }),
        ))
        .into()
}

pub fn performance_view(props: PerformanceProps<'_>) -> View {
    if props.compact {
        return Border::new().padding(Thickness::uniform(space::Control))
            .content(overview(&props)).into();
    }
    let mut resources: Vec<View> = [Resource::Cpu, Resource::Memory]
        .into_iter()
        .enumerate()
        .map(|(index, resource)| resource_card(&props, resource, index))
        .collect();
    for heading in [
        props.l10n.performance_disk(),
        props.l10n.performance_network(),
    ] {
        resources.push(
            caption(heading)
                .foreground(props.palette.secondary_text)
                .margin(Thickness::new(
                    space::Header,
                    space::Header,
                    space::Header,
                    0.0,
                ))
                .into(),
        );
    }
    let title = Grid::new()
        .columns([GridLength::Auto, GridLength::Star(1.0)])
        .column_spacing(space::Section)
        .children((
            title(label(&props, props.selected)),
            body_medium(identity(&props))
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .text_trimming(TextTrimming::CharacterEllipsis),
        ));
    let content = match props.section {
        PerformanceSection::Overview => overview(&props),
        PerformanceSection::Details => details(&props),
    };
    let detail = Grid::new()
        .mark(PerformanceMark::Details)
        .margin(Thickness::new(0.0, 0.0, space::Card, 0.0))
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .row_spacing(Layout::TitleGap)
        .children((title, Border::new().grid_row(1).content(content)));
    let read_section = props.read_section;
    let select_section = props.select_section.clone();
    let sections = vec![
        SelectorBarItem::new()
            .mark(PerformanceMark::OverviewTab)
            .text(props.l10n.performance_overview())
            .is_selected(props.section == PerformanceSection::Overview)
            .into(),
        SelectorBarItem::new()
            .mark(PerformanceMark::DetailsTab)
            .text(props.l10n.performance_details())
            .is_selected(props.section == PerformanceSection::Details)
            .into(),
    ];
    let selector = SelectorBar::new()
        .mark(PerformanceMark::Selector)
        .vertical_alignment(VerticalAlignment::Center)
        .items(sections)
        .on_selected_text_changed(move |_: Option<std::rc::Rc<str>>| {
            if let Some(section) = read_section().and_then(PerformanceSection::from_index) {
                select_section.call(section);
            }
        });
    Grid::new()
        .rows([GridLength::Pixel(size::PageHeader), GridLength::Star(1.0)])
        .columns([GridLength::Pixel(Layout::Resources), GridLength::Star(1.0)])
        .row_spacing(space::Control)
        .column_spacing(space::Control)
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
                                .content(
                                    icon!(more_horizontal)
                                        .size(size::CommandIcon)
                                        .build_element(),
                                )
                                .tooltip(props.l10n.performance_more()),
                        )),
                ),
            card()
                .grid_column(1)
                .height(size::PageHeader)
                .padding(Thickness::xy(space::Header, 0.0))
                .content(selector),
            card()
                .grid_row(1)
                .padding(Thickness::uniform(space::Control))
                .content(
                    ScrollViewer::new()
                        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                        .content(
                            StackPanel::new()
                                .spacing(space::Control)
                                .children(resources),
                        ),
                ),
            card().grid_row(1).grid_column(1).content(
                Border::new()
                    .margin(Thickness::new(
                        space::Card,
                        space::Header,
                        space::Compact,
                        space::Header,
                    ))
                    .content(detail),
            ),
        ))
        .into()
}

pub fn compact_context() -> &'static windows_reactor::Context<bool> {
    thread_local! {
        static COMPACT: &'static windows_reactor::Context<bool> =
            Box::leak(Box::new(windows_reactor::Context::new(false)));
    }
    COMPACT.with(|context| *context)
}
