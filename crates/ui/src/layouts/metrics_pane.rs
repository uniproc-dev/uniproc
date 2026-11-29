use std::rc::Rc;

use app_contracts::features::metrics::History;
use app_contracts::machine::MachineSummary;

use app_contracts::features::settings::{SidebarChart, SidebarCharts, Units};
use guicons::icon;
use guinea::prelude::Load;
use guinea::winui::MarkExt;
use guinea_widgets::chart::Chart;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, CheckBox, ColorScheme, Flyout, FlyoutExt, FlyoutPlacement,
    HorizontalAlignment, StackPanel, Thickness, View, keyed,
};

use crate::format::{self, Rate};
use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::metric_chart::{
    MetricChart, Scale, chart_level, metric_chart, metric_mini_bar,
};
use crate::widgets::text::text;
use crate::widgets::{nothing, separator};

struct Pane;

#[expect(non_upper_case_globals)]
impl Pane {
    const MetricHeight: f64 = 48.0;
    const MenuIcon: f64 = 16.0;
}

pub struct SidebarChartsProps<'a> {
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub open: bool,
    pub tiles: Vec<(SidebarChart, View)>,
    pub shown: SidebarCharts,
    pub on_show_chart: Callback<(SidebarChart, bool)>,
}

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarMark {
    Charts,
    ShowCpu,
    ShowMemory,
    ShowDisk,
    ShowNetwork,
    ShowGpu,
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}

impl SidebarMark {
    pub fn tile(chart: SidebarChart) -> Self {
        match chart {
            SidebarChart::Cpu => Self::Cpu,
            SidebarChart::Memory => Self::Memory,
            SidebarChart::Disk => Self::Disk,
            SidebarChart::Network => Self::Network,
            SidebarChart::Gpu => Self::Gpu,
        }
    }

    pub fn show(chart: SidebarChart) -> Self {
        match chart {
            SidebarChart::Cpu => Self::ShowCpu,
            SidebarChart::Memory => Self::ShowMemory,
            SidebarChart::Disk => Self::ShowDisk,
            SidebarChart::Network => Self::ShowNetwork,
            SidebarChart::Gpu => Self::ShowGpu,
        }
    }
}

fn scale(chart: SidebarChart, units: Units) -> Scale {
    match chart {
        SidebarChart::Disk => Scale::Rate(Rate::disk(units)),
        SidebarChart::Network => Scale::Rate(Rate::network(units)),
        SidebarChart::Cpu | SidebarChart::Memory | SidebarChart::Gpu => Scale::Percent,
    }
}

fn detail(chart: SidebarChart, machine: Option<&MachineSummary>, units: Units) -> Option<String> {
    let units = units.bytes;
    let machine = machine?;

    match chart {
        SidebarChart::Memory => Some(format::bytes(units, machine.memory_total_bytes)),
        SidebarChart::Gpu => Some(format::bytes(units, machine.gpu_memory_used_bytes)),
        SidebarChart::Cpu | SidebarChart::Disk | SidebarChart::Network => None,
    }
}

fn corner(l10n: &L10n, chart: SidebarChart, machine: Option<&MachineSummary>) -> Option<String> {
    match chart {
        SidebarChart::Cpu => {
            Some(l10n.metric_chart_cpu_frequency(format::ghz(machine?.cpu_current_mhz)))
        }
        SidebarChart::Memory | SidebarChart::Gpu | SidebarChart::Disk | SidebarChart::Network => {
            None
        }
    }
}

fn chart_toggle_label(l10n: &L10n, chart: SidebarChart) -> String {
    match chart {
        SidebarChart::Cpu => l10n.shell_chart_cpu(),
        SidebarChart::Memory => l10n.shell_chart_memory(),
        SidebarChart::Disk => l10n.shell_chart_disk(),
        SidebarChart::Network => l10n.shell_chart_network(),
        SidebarChart::Gpu => l10n.shell_chart_gpu(),
    }
}

fn charts_menu(props: &SidebarChartsProps<'_>) -> View {
    let toggles: [View; 5] = SidebarChart::ALL.map(|chart| {
        let on_show = props.on_show_chart.clone();

        CheckBox::new()
            .mark(SidebarMark::show(chart))
            .is_checked(props.shown.shows(chart))
            .on_is_checked_changed(move |shown: Option<bool>| {
                on_show.call((chart, shown == Some(true)));
            })
            .content(text(chart_toggle_label(props.l10n, chart)))
            .into()
    });

    Button::new()
        .mark(SidebarMark::Charts)
        .style(ButtonStyle::Subtle)
        .horizontal_alignment(HorizontalAlignment::Right)
        .content(icon!(more_horizontal).size(Pane::MenuIcon).build_element())
        .flyout_with(
            Flyout::rich(StackPanel::new().children(toggles))
                .placement(FlyoutPlacement::TopEdgeAlignedRight),
        )
}

pub struct SidebarTileProps<'a> {
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub scheme: ColorScheme,
    pub open: bool,
    pub kind: SidebarChart,
    pub chart: &'a Rc<Chart>,
    pub history: &'a Load<History>,
    pub machine: Option<&'a MachineSummary>,
    pub units: Units,
    pub cadence_ms: u64,
}

pub fn sidebar_tile(props: SidebarTileProps<'_>) -> View {
    let kind = props.kind;
    let scale = scale(kind, props.units);
    if !props.open {
        let level = chart_level(props.history, scale);
        return metric_mini_bar(props.palette, kind, level, scale.warns());
    }

    let machine = props.machine;
    Border::new()
        .mark(SidebarMark::tile(kind))
        .content(metric_chart(MetricChart {
            l10n: props.l10n,
            chart: props.chart,
            kind,
            history: props.history,
            scale,
            cadence_ms: props.cadence_ms,
            height: if matches!(kind, SidebarChart::Cpu | SidebarChart::Gpu) {
                64.0
            } else {
                Pane::MetricHeight
            },
            detail: detail(kind, machine, props.units),
            temperature: machine
                .and_then(|machine| match kind {
                    SidebarChart::Cpu => machine.cpu_temperature,
                    SidebarChart::Gpu => machine.gpu_temperature,
                    _ => None,
                })
                .map(|value| props.l10n.shell_chart_temperature(format::temperature(value))),
            corner: corner(props.l10n, kind, machine),
            palette: props.palette,
            scheme: props.scheme,
        }))
        .into()
}

pub fn sidebar_charts(props: SidebarChartsProps<'_>) -> View {
    let palette = props.palette;
    let menu = props.open.then(|| charts_menu(&props));
    let tiles = props.tiles.into_iter().map(|(chart, view)| keyed(chart.id(), view));
    if let Some(menu) = menu {
        return Border::new()
            .padding(Thickness::xy(space::Compact, space::Control))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .content(
                StackPanel::new()
                    .spacing(space::Compact)
                    .keyed_children(std::iter::once(keyed("menu", menu)).chain(tiles)),
            )
            .into();
    }

    if tiles.len() == 0 {
        return nothing();
    }

    let column = std::iter::once(keyed("above", separator(palette)))
        .chain(tiles)
        .chain(std::iter::once(keyed("below", separator(palette))));
    Border::new()
        .padding(Thickness::xy(size::NavIcon, space::Control))
        .horizontal_alignment(HorizontalAlignment::Center)
        .content(
            StackPanel::new()
                .spacing(space::Control)
                .keyed_children(column),
        )
        .into()
}
