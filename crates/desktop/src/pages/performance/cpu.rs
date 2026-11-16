mod menu;

use super::section::section_context;
use crate::pages::processes::open_settings;
use crate::table_events;
use amethystate::ReactiveMap;
use amethystate::Store;
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::process_chart::{self, ProcessChartState};
use app_contracts::features::processes::{PinnedProcess, ProcessesState};
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use domain::features::processes::{ProcessesDeps, ProcessesFeature, windows_scan::AppWindows};
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use guinea_widgets::chart::Chart;
use menu::{CpuFeedback, CpuMenu};
use ui::l10n::use_tr;
use ui::pages::performance::{
    CpuContent, CpuMsg, PerformanceSection, ProcessChartProps, ProcessCpuChart, ResourceProps,
    cpu_chart_menu, cpu_view, process_chart,
};
use ui::theme::{Palette, scheme_context};
use ui::widgets::popup_menu::popup_layer;
use ui::widgets::process_menu::MenuCommand;
use windows_reactor::{Border, Callback, Grid, PointerEventInfo, View};

pub(crate) struct Cpu {
    charts: [Chart; 2],
    process_chart: ProcessCpuChart,
    cpu_hover: Option<u64>,
    cpu_menu: Option<CpuMenu>,
    cpu_chart_menu: Option<(f64, f64)>,
    pins: ReactiveMap<String, PinnedProcess>,
}

#[layout]
impl Layout for Cpu {
    type Message = CpuMsg;

    fn install(cx: &Install, store: Store, processes: ProcessesDeps) -> anyhow::Result<Self> {
        cx.install::<ProcessesFeature>(&ProcessesDeps {
            windows: AppWindows::default,
            ..processes
        })?;

        Ok(Self {
            charts: Default::default(),
            process_chart: Default::default(),
            cpu_hover: None,
            cpu_menu: None,
            cpu_chart_menu: None,
            pins: open_settings(&store)?.pins,
        })
    }

    fn update(&mut self, message: CpuMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            CpuMsg::SelectCpuPeriod(period) => {
                let (state, dispatch) = cx.read::<ProcessChartState>();

                if period.is_none()
                    && state.selected_period.is_none()
                    && !self.process_chart.is_frozen()
                {
                    return;
                }

                if period.is_none() {
                    self.cpu_menu = None;
                    self.process_chart.clear();
                    self.cpu_hover = None;
                }

                dispatch.emit(process_chart::SelectCpuPeriod(period));
            }
            CpuMsg::FreezeCpuWindow(window) => {
                cx.read::<ProcessChartState>()
                    .1
                    .emit(process_chart::FreezeCpuWindow(window));
            }
            CpuMsg::HoverCpuLayer(id) => self.cpu_hover = id,
            CpuMsg::OpenCpuMenu { id, x, y } => {
                self.cpu_chart_menu = None;
                let (state, _) = cx.read::<ProcessChartState>();
                self.cpu_menu = state
                    .composition
                    .rows
                    .iter()
                    .find(|row| row.id == id)
                    .filter(|row| row.id != process_chart::CPU_UNATTRIBUTED_LAYER)
                    .cloned()
                    .map(|row| CpuMenu {
                        row,
                        x,
                        y,
                        priority: false,
                    });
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
            CpuMsg::TogglePersistentCpuComposition => {
                let (state, dispatch) = cx.read::<ProcessChartState>();
                dispatch.emit(process_chart::SetPersistentCpuComposition(
                    !state.persistent,
                ));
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

                let (state, dispatch) = cx.read::<ProcessesState>();

                menu::execute(menu, command, &state, &dispatch, &self.pins);
                self.cpu_menu = None;
            }
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let clear = cx.on(|()| CpuMsg::SelectCpuPeriod(None));
        let dismiss = cx.on(|()| CpuMsg::DismissCpuMenu);
        let bus = cx.bus();
        let close_menu = dismiss.clone();
        cx.use_effect_guard("uniproc::cpu::table_events", (), move || {
            table_events::subscribe(bus, Some(close_menu), Some(clear))
        });

        let section = cx.use_context(section_context());
        let close_menu = dismiss.clone();
        cx.use_effect("uniproc::cpu::section", section, move || {
            close_menu.call(());
            None
        });

        let feedback: View = cx.mount::<CpuFeedback>(&()).into();

        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        let (metrics, _) = cx.read::<MetricsState>();
        let (settings, _) = cx.read::<SettingsState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        let content = match section {
            PerformanceSection::Overview => {
                let (state, dispatch) = cx.read::<ProcessChartState>();

                CpuContent::Overview(process_chart(ProcessChartProps {
                    state: &state,
                    chart: &self.process_chart,
                    l10n: &l10n,
                    palette,
                    period: cx.on(CpuMsg::SelectCpuPeriod),
                    freeze: cx.on(CpuMsg::FreezeCpuWindow),
                    metrics: &metrics,
                    cadence_ms: settings.update_interval_ms,
                    hovered: self.cpu_hover,
                    hover: cx.on(CpuMsg::HoverCpuLayer),
                    context: cx.on(|(id, point): (u64, PointerEventInfo)| CpuMsg::OpenCpuMenu {
                        id,
                        x: point.x,
                        y: point.y,
                    }),
                    chart_context: cx.on(|point: PointerEventInfo| CpuMsg::OpenCpuChartMenu {
                        x: point.x,
                        y: point.y,
                    }),
                    presented: Callback::new(move |visible| {
                        dispatch.emit(process_chart::PresentProcessChart(visible))
                    }),
                }))
            }
            PerformanceSection::Details => CpuContent::Details,
        };

        let content = cpu_view(
            &ResourceProps {
                state: &metrics.performance,
                metrics: &metrics,
                selected: Resource::Cpu,
                l10n: &l10n,
                palette,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                show_temperature_values: settings.show_temperature_values,
            },
            content,
            &self.charts,
        );

        let menu = self.cpu_menu.as_ref().map(|menu| {
            let (state, _) = cx.read::<ProcessesState>();

            menu::view(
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
                let (state, _) = cx.read::<ProcessChartState>();

                cpu_chart_menu(
                    anchor,
                    state.persistent,
                    &l10n,
                    palette,
                    cx.on(|()| CpuMsg::TogglePersistentCpuComposition),
                    dismiss,
                )
            })
        });

        let position = cx.on(|point: PointerEventInfo| CpuMsg::PositionCpuMenu {
            x: point.x,
            y: point.y,
        });

        Border::new()
            .on_pointer_pressed(move |point: PointerEventInfo| {
                if point.is_right_button_pressed {
                    position.call(point);
                }
            })
            .content(Grid::new().children((content, popup_layer(menu), feedback)))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::agents::{
        WindowsMachineStats, WindowsReport, WindowsReportMessage,
    };
    use guinea::Mark;
    use guinea::app::Harness;
    use guinea::winui::harness::Mounted;
    use std::sync::Arc;
    use ui::pages::performance::PerformanceMark;

    fn report(cpu_percent: f32) -> WindowsReport {
        WindowsReport {
            machine: WindowsMachineStats {
                cpu_percent,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn says(node: &guinea::winui::harness::Node, wanted: &str) -> bool {
        node.text
            .as_deref()
            .is_some_and(|text| text.replace(['\u{2068}', '\u{2069}'], "") == wanted)
            || node.children.iter().any(|child| says(child, wanted))
    }
    #[guinea::test(iterations = 4)]
    fn chart_menu_persists_live_composition_and_pressed_away_only_clears_the_brush(
        h: &mut Harness,
    ) {
        use app_contracts::features::process_chart::{CpuPeriod, ProcessChartState};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Cpu> = Mounted::mount(h.child(), ()).unwrap();
        page.settle();
        h.settled();
        h.publish(WindowsReportMessage::Report(Arc::new(report(20.0))))
            .settle();
        h.settled();
        h.advance(std::time::Duration::from_secs(1));
        h.publish(WindowsReportMessage::Report(Arc::new(report(40.0))))
            .settle();
        h.settled();
        page.send(CpuMsg::OpenCpuChartMenu { x: 40.0, y: 60.0 });
        page.send(CpuMsg::PositionCpuMenu { x: 320.0, y: 180.0 });
        page.settle();
        {
            use guinea::winui::harness::{Node, PropertyId, PropertyValue};
            fn path_to<'a>(node: &'a Node, id: &str, path: &mut Vec<&'a Node>) -> bool {
                path.push(node);
                if node.id.as_deref() == Some(id)
                    || node.children.iter().any(|child| path_to(child, id, path))
                {
                    return true;
                }
                path.pop();
                false
            }
            let tree = page.tree();
            let mut path = Vec::new();
            assert!(path_to(&tree, PerformanceMark::ChartMenu.name(), &mut path));
            assert!(path.iter().any(|node| node.id.as_deref()
                == Some(ui::widgets::selection::SelectionMark::Keeper.name())));
            let placed = path[path.len() - 3];
            let spacer = placed.children[0].at;
            assert_eq!(
                page.property(spacer, PropertyId::Width),
                Some(&PropertyValue::F64(320.0))
            );
            assert_eq!(
                page.property(spacer, PropertyId::Height),
                Some(&PropertyValue::F64(180.0))
            );
        }
        page.click(PerformanceMark::PersistentComposition).settle();
        h.settled();
        page.settle();
        assert!(h.state::<ProcessChartState>().persistent);
        assert!(page.find(PerformanceMark::ProcessInspection).is_some());
        let end = h
            .state::<ProcessChartState>()
            .composition
            .window
            .unwrap()
            .to;
        page.send(CpuMsg::SelectCpuPeriod(Some(CpuPeriod {
            from: end - 500,
            to: end,
        })));
        page.settle();
        h.publish(app_contracts::features::window::PressedAway)
            .settle();
        h.settled();
        page.settle();
        assert!(h.state::<ProcessChartState>().selected_period.is_none());
        assert!(page.find(PerformanceMark::ProcessInspection).is_some());
        page.send(CpuMsg::TogglePersistentCpuComposition);
        page.settle();
        h.settled();
        page.settle();
        assert!(page.find(PerformanceMark::ProcessInspection).is_none());
        assert!(says(&page.tree(), "Utilization"));
    }
}
