use std::rc::Rc;

use super::participant_menu::{self, ParticipantFeedback, ParticipantMenu};
use super::section::section_context;
use crate::pages::processes::open_settings;
use crate::table_events;
use amethystate::ReactiveMap;
use amethystate::Store;
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::process_chart::{self, ProcessChartState};
use app_contracts::features::processes::{ParticipantFailure, ParticipantProcesses, PinnedProcess};
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{
    CpuContent, CpuMsg, PerformanceSection, ProcessChartProps, ProcessCpuChart, ResourceProps,
    cpu_chart_menu, cpu_overview, cpu_view, process_chart,
};
use ui::theme::{Palette, scheme_context};
use ui::widgets::popup_menu::popup_layer;
use ui::widgets::process_menu::MenuCommand;
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Border, Callback, Grid, PointerEventInfo, View};

pub(crate) struct Cpu {
    charts: [Rc<Chart>; 2],
    overview: Rc<Chart>,
    show_kernel: bool,
    content: RetainedView,
    process_chart: ProcessCpuChart,
    cpu_hover: Option<u64>,
    other_expanded: bool,
    cpu_menu: Option<ParticipantMenu>,
    cpu_chart_menu: Option<(f64, f64)>,
    pins: ReactiveMap<String, PinnedProcess>,
}

#[layout]
impl Layout for Cpu {
    type Message = CpuMsg;

    fn install(_cx: &Install, store: Store) -> anyhow::Result<Self> {
        Ok(Self {
            charts: Default::default(),
            overview: Rc::default(),
            show_kernel: false,
            content: RetainedView::default(),
            process_chart: Default::default(),
            cpu_hover: None,
            other_expanded: false,
            cpu_menu: None,
            cpu_chart_menu: None,
            pins: open_settings(&store)?.pins,
        })
    }

    fn update(&mut self, message: CpuMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            CpuMsg::HoverCpuLayer(id) => self.cpu_hover = id,
            CpuMsg::ToggleOtherProcesses => self.other_expanded = !self.other_expanded,
            CpuMsg::OpenCpuMenu { id, x, y } => {
                self.cpu_chart_menu = None;
                let (state, _) = cx.read::<ProcessChartState>();
                self.cpu_menu = state
                    .composition
                    .rows
                    .iter()
                    .find(|row| row.id == id)
                    .filter(|row| row.id < process_chart::CPU_OTHER_LAYER)
                    .map(|row| ParticipantMenu::new(row.name.clone(), row.image.clone(), x, y));
            }
            CpuMsg::DismissCpuMenu => {
                self.cpu_menu = None;
                self.cpu_chart_menu = None;
            }
            CpuMsg::OpenCpuChartMenu { x, y } => {
                self.cpu_menu = None;
                self.cpu_chart_menu = Some((x, y));
            }
            CpuMsg::PositionCpuMenu { x, y } => {
                if let Some(menu) = &mut self.cpu_menu {
                    menu.x = x;
                    menu.y = y;
                }

                if let Some(anchor) = &mut self.cpu_chart_menu {
                    *anchor = (x, y);
                }
            }
            CpuMsg::ToggleKernelTimes => {
                self.show_kernel = !self.show_kernel;
                self.cpu_chart_menu = None;
            }
            CpuMsg::CpuMenuCommand(command) => {
                let Some(menu) = &mut self.cpu_menu else {
                    return;
                };

                if command == MenuCommand::ShowPriority {
                    menu.priority = true;
                    return;
                }

                let (state, _) = cx.read::<ParticipantProcesses>();
                let (_, dispatch) = cx.read::<ParticipantFailure>();

                participant_menu::execute(menu, command, &state, &dispatch, &self.pins);
                self.cpu_menu = None;
            }
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let dismiss = cx.on(|()| CpuMsg::DismissCpuMenu);
        let bus = cx.bus();
        let close_menu = dismiss.clone();
        cx.use_effect_guard("uniproc::cpu::table_events", (), move || {
            table_events::subscribe(bus, Some(close_menu), None)
        });

        let section = cx.use_context(section_context());
        let close_menu = dismiss.clone();
        let clear_hover = cx.on(|()| CpuMsg::HoverCpuLayer(None));
        cx.use_effect("uniproc::cpu::section", section, move || {
            close_menu.call(());
            clear_hover.call(());
            None
        });

        let presented = cx.read::<WindowPresentationState>().0.presented;
        self.overview
            .set_active(presented && section == PerformanceSection::Overview);
        self.process_chart
            .set_active(presented && section == PerformanceSection::Processes);
        for chart in &self.charts {
            chart.set_active(presented && section == PerformanceSection::Details);
        }

        self.content.view(presented, || {
            let (metrics, _) = cx.read::<MetricsState>();
            let (settings, _) = cx.read::<SettingsState>();
            let l10n = use_tr(cx);
            let scheme = cx.use_context(scheme_context());
            let palette = Palette::of(scheme);
            let props = ResourceProps {
                state: &metrics.performance,
                metrics: &metrics,
                selected: Resource::Cpu,
                l10n: &l10n,
                scheme,
                palette,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                show_temperature_values: settings.show_temperature_values,
            };

            let content = match section {
                PerformanceSection::Overview => CpuContent::Overview(cpu_overview(
                    &props,
                    &self.overview,
                    self.show_kernel,
                    cx.on(|point: PointerEventInfo| CpuMsg::OpenCpuChartMenu {
                        x: point.x,
                        y: point.y,
                    }),
                )),
                PerformanceSection::Processes => {
                    let (state, dispatch) = cx.read::<ProcessChartState>();

                    CpuContent::Overview(process_chart(ProcessChartProps {
                        state: &state,
                        chart: &self.process_chart,
                        l10n: &l10n,
                        palette,
                        cadence_ms: settings.update_interval_ms,
                        hovered: self.cpu_hover,
                        hover: cx.on(CpuMsg::HoverCpuLayer),
                        other_expanded: self.other_expanded,
                        toggle_other: cx.on(|()| CpuMsg::ToggleOtherProcesses),
                        context: cx.on(|(id, point): (u64, PointerEventInfo)| {
                            CpuMsg::OpenCpuMenu {
                                id,
                                x: point.x,
                                y: point.y,
                            }
                        }),
                        presented: Callback::new(move |visible| {
                            dispatch.emit(process_chart::PresentProcessChart(visible))
                        }),
                    }))
                }
                PerformanceSection::Details => CpuContent::Details,
            };

            let content = cpu_view(&props, content, &self.charts);

            let menu = self.cpu_menu.as_ref().map(|menu| {
                let (state, _) = cx.read::<ParticipantProcesses>();

                participant_menu::view(
                    menu,
                    &state,
                    &self.pins,
                    &l10n,
                    palette,
                    cx.on(CpuMsg::CpuMenuCommand),
                    dismiss.clone(),
                )
            });

            let menu = menu.or_else(|| {
                self.cpu_chart_menu.map(|anchor| {
                    cpu_chart_menu(
                        anchor,
                        self.show_kernel,
                        &l10n,
                        palette,
                        cx.on(|()| CpuMsg::ToggleKernelTimes),
                        dismiss,
                    )
                })
            });

            let position = cx.on(|point: PointerEventInfo| CpuMsg::PositionCpuMenu {
                x: point.x,
                y: point.y,
            });
            let mut layers = vec![content, popup_layer(menu)];
            if section == PerformanceSection::Processes {
                layers.push(cx.mount::<ParticipantFeedback>(&()).into());
            }

            Border::new()
                .on_pointer_pressed(move |point: PointerEventInfo| {
                    if point.is_right_button_pressed {
                        position.call(point);
                    }
                })
                .content(Grid::new().children(layers))
                .into()
        })
    }
}
