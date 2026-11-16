use app_contracts::features::performance::Resource;
use app_contracts::features::settings::SettingsState;
use guinea::Mark;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use guinea_widgets::chart::Chart;
use ui::pages::performance::{
    PerformanceMark, PerformanceMsg, PerformanceProps, PerformanceSection, performance_view,
};
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

pub struct Performance {
    selected: Resource,
    charts: [Chart; 5],
    section: PerformanceSection,
    process_chart: ui::pages::performance::ProcessCpuChart,
    cpu_hover: Option<u64>,
    cpu_menu: Option<super::performance_menu::CpuMenu>,
    cpu_chart_menu: Option<(f64, f64)>,
    pins: amethystate::ReactiveMap<String, app_contracts::features::processes::PinnedProcess>,
}

#[layout]
impl Layout for Performance {
    type Message = PerformanceMsg;

    fn install(
        cx: &Install,
        store: amethystate::Store,
        processes: domain::features::processes::ProcessesDeps,
    ) -> anyhow::Result<Self> {
        cx.install::<domain::features::processes::ProcessesFeature>(
            &domain::features::processes::ProcessesDeps {
                windows: domain::features::processes::windows_scan::AppWindows::default,
                ..processes
            },
        )?;
        Ok(Self {
            selected: Resource::default(),
            charts: Default::default(),
            section: PerformanceSection::default(),
            process_chart: Default::default(),
            cpu_hover: None,
            cpu_menu: None,
            cpu_chart_menu: None,
            pins: super::processes::open_settings(&store)?.pins,
        })
    }

    fn update(&mut self, message: PerformanceMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            PerformanceMsg::SelectResource(resource) => {
                self.selected = resource;
                self.cpu_menu = None;
                self.cpu_chart_menu = None;
            }
            PerformanceMsg::SelectSection(section) => {
                self.section = section;
                self.cpu_menu = None;
                self.cpu_chart_menu = None;
            }
            PerformanceMsg::SelectCpuPeriod(period) => {
                let (state, dispatch) =
                    cx.read::<app_contracts::features::process_chart::ProcessChartState>();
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
                dispatch.emit(app_contracts::features::process_chart::SelectCpuPeriod(
                    period,
                ));
            }
            PerformanceMsg::FreezeCpuWindow(window) => {
                cx.read::<app_contracts::features::process_chart::ProcessChartState>()
                    .1
                    .emit(app_contracts::features::process_chart::FreezeCpuWindow(
                        window,
                    ));
            }
            PerformanceMsg::HoverCpuLayer(id) => self.cpu_hover = id,
            PerformanceMsg::OpenCpuMenu { id, x, y } => {
                self.cpu_chart_menu = None;
                let (state, _) =
                    cx.read::<app_contracts::features::process_chart::ProcessChartState>();
                self.cpu_menu = state.composition.rows.iter().find(|row| row.id == id)
                    .filter(|row| row.id != app_contracts::features::process_chart::CPU_UNATTRIBUTED_LAYER)
                    .cloned().map(|row| super::performance_menu::CpuMenu {
                        row, x, y, priority: false,
                    });
            }
            PerformanceMsg::DismissCpuMenu => {
                self.cpu_menu = None;
                self.cpu_chart_menu = None;
            }
            PerformanceMsg::OpenCpuChartMenu { x, y } => {
                self.cpu_menu = None;
                self.cpu_chart_menu = Some((x, y));
            }
            PerformanceMsg::PositionCpuMenu { x, y } => {
                if let Some(menu) = &mut self.cpu_menu {
                    menu.x = x;
                    menu.y = y;
                }
                if let Some(anchor) = &mut self.cpu_chart_menu {
                    *anchor = (x, y);
                }
            }
            PerformanceMsg::TogglePersistentCpuComposition => {
                let (state, dispatch) = cx.read::<app_contracts::features::process_chart::ProcessChartState>();
                dispatch.emit(app_contracts::features::process_chart::SetPersistentCpuComposition(!state.persistent));
                self.cpu_chart_menu = None;
            }
            PerformanceMsg::CpuMenuCommand(command) => {
                let Some(menu) = &mut self.cpu_menu else { return; };
                if command == ui::widgets::process_menu::MenuCommand::ShowPriority {
                    menu.priority = true;
                    return;
                }
                let (state, dispatch) = cx.read::<app_contracts::features::processes::ProcessesState>();
                super::performance_menu::execute(menu, command, &state, &dispatch, &self.pins);
                self.cpu_menu = None;
            }
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let clear = cx.on(|()| PerformanceMsg::SelectCpuPeriod(None));
        let dismiss = cx.on(|()| PerformanceMsg::DismissCpuMenu);
        let bus = cx.bus();
        let close_menu = dismiss.clone();
        cx.use_effect_guard("uniproc::table_events", (), move || {
            crate::table_events::subscribe(bus, Some(close_menu), Some(clear))
        });
        if !cx
            .read::<app_contracts::features::window::WindowPresentationState>()
            .0
            .presented
        {
            return windows_reactor::Grid::new().into();
        }
        let (metrics, _) = cx.read::<app_contracts::features::metrics::MetricsState>();
        let (settings, _) = cx.read::<SettingsState>();
        let l10n = ui::l10n::use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let compact = cx.use_context(ui::pages::performance::compact_context());
        let processes = if self.selected == Resource::Cpu
            && self.section == PerformanceSection::Overview
        {
            let (state, dispatch) =
                cx.read::<app_contracts::features::process_chart::ProcessChartState>();
            if compact {
                let dispatch = dispatch.clone();
                cx.use_effect("cpu-processes-preview", (), move || {
                    dispatch.emit(app_contracts::features::process_chart::SelectCpuPeriod(None));
                    dispatch.emit(app_contracts::features::process_chart::SetPersistentCpuComposition(true));
                    None
                });
            }
            Some(ui::pages::performance::process_chart(
                ui::pages::performance::ProcessChartProps {
                    selectable: !compact,
                    state: &state,
                    chart: &self.process_chart,
                    l10n: &l10n,
                    palette,
                    period: cx.on(PerformanceMsg::SelectCpuPeriod),
                    freeze: cx.on(PerformanceMsg::FreezeCpuWindow),
                    metrics: &metrics,
                    cadence_ms: settings.update_interval_ms,
                    hovered: self.cpu_hover,
                    hover: cx.on(PerformanceMsg::HoverCpuLayer),
                    context: cx.on(|(id, point): (u64, windows_reactor::PointerEventInfo)| {
                        PerformanceMsg::OpenCpuMenu { id, x: point.x, y: point.y }
                    }),
                    chart_context: cx.on(|point: windows_reactor::PointerEventInfo| {
                        PerformanceMsg::OpenCpuChartMenu { x: point.x, y: point.y }
                    }),
                    presented: windows_reactor::Callback::new(move |visible| {
                        dispatch.emit(app_contracts::features::process_chart::PresentProcessChart(
                            visible,
                        ))
                    }),
                },
            ))
        } else {
            None
        };
        let content = performance_view(PerformanceProps {
            compact,
            state: &metrics.performance,
            metrics: &metrics,
            selected: self.selected,
            charts: &self.charts,
            section: self.section,
            select_section: cx.on(PerformanceMsg::SelectSection),
            read_section: selected_section_index,
            l10n: &l10n,
            palette,
            units: settings.units.bytes,
            cadence_ms: settings.update_interval_ms,
            show_temperature_values: settings.show_temperature_values,
            select: cx.on(PerformanceMsg::SelectResource),
            processes,
        });
        let menu = self.cpu_menu.as_ref().map(|menu| {
            let (state, _) = cx.read::<app_contracts::features::processes::ProcessesState>();
            super::performance_menu::view(
                menu, &state, &self.pins, &l10n, palette,
                cx.on(PerformanceMsg::CpuMenuCommand), dismiss.clone(),
            )
        });
        let menu = menu.or_else(|| self.cpu_chart_menu.map(|anchor| {
            let (state, _) = cx.read::<app_contracts::features::process_chart::ProcessChartState>();
            ui::pages::performance::cpu_chart_menu(anchor, state.persistent, &l10n, palette,
                cx.on(|()| PerformanceMsg::TogglePersistentCpuComposition), dismiss)
        }));
        let feedback: View = cx.mount::<super::performance_menu::CpuFeedback>(&()).into();
        let position = cx.on(|point: windows_reactor::PointerEventInfo| {
            PerformanceMsg::PositionCpuMenu { x: point.x, y: point.y }
        });
        windows_reactor::Border::new()
            .on_pointer_pressed(move |point: windows_reactor::PointerEventInfo| {
                if point.is_right_button_pressed { position.call(point); }
            })
            .content(windows_reactor::Grid::new()
                .children((content, ui::widgets::popup_menu::popup_layer(menu), feedback)))
            .into()
    }
}

fn selected_section_index() -> Option<usize> {
    match crate::window_press::selector_index(PerformanceMark::Selector.name()) {
        Ok(index) => index,
        Err(error) => {
            tracing::warn!(%error, "could not read Performance selector");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use app_contracts::features::agents::{
        AgentConnectionState, TemperatureCategory, TemperatureDevice, TemperatureSample,
        TemperatureSensor, TemperatureStatus, WindowsMachineStats, WindowsProcessorStats,
        WindowsReport, WindowsReportMessage,
    };
    use guinea::app::Harness;
    use guinea::winui::harness::Mounted;
    use ui::pages::performance::PerformanceMark;

    use super::*;

    #[guinea::test(iterations = 4)]
    fn process_chart_selects_a_period_and_releases_demand_when_hidden(h: &mut Harness) {
        use app_contracts::features::agents::WindowsProcessStats;
        use app_contracts::features::process_chart::ProcessChartState;
        use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        let mut sample = report(20.0);
        sample.processes = (1..=500)
            .map(|pid| WindowsProcessStats {
                pid,
                name: format!("fixture-{pid}.exe").into(),
                image_path: format!("C:\\fixtures\\fixture-{pid}.exe").into(),
                cpu_percent: 0.02,
                ..Default::default()
            })
            .collect();
        let next = sample.clone();
        h.publish(WindowsReportMessage::Report(Arc::new(sample)))
            .settle();
        h.advance(std::time::Duration::from_secs(1));
        h.publish(WindowsReportMessage::Report(Arc::new(next)))
            .settle();
        page.settle();
        assert!(page.find(PerformanceMark::ProcessHistory).is_some());
        assert!(page.find(PerformanceMark::ProcessInspection).is_none());
        assert!(says(&page.tree(), "Utilization"));
        assert!(!says(&page.tree(), "Kernel time"));
        assert!(!says(&page.tree(), "CPU sampling"));
        assert!(!says(&page.tree(), "Clear selection"));
        let history = h
            .state::<app_contracts::features::metrics::MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(
            &*h.state::<ProcessChartState>().composition.total[0],
            history.as_slice()
        );
        assert!(h.state::<ProcessChartState>().active);
        assert!(!says(&page.tree(), "fixture-1.exe"));
        h.settled();
        use app_contracts::features::process_chart::CpuPeriod;
        let end = h
            .state::<ProcessChartState>()
            .composition
            .window
            .expect("recorded CPU window")
            .to;
        page.send(PerformanceMsg::SelectCpuPeriod(Some(CpuPeriod {
            from: end - 500,
            to: end,
        })));
        page.settle();
        assert!(page.find(PerformanceMark::ProcessInspection).is_some());
        assert!(!says(&page.tree(), "Utilization"));
        assert!(
            h.state::<ProcessChartState>()
                .composition
                .rows
                .iter()
                .any(|r| &*r.name == "fixture-1.exe")
        );
        assert!(!says(&page.tree(), "Clear selection"));
        let frozen = h.state::<ProcessChartState>().composition.clone();
        h.advance(std::time::Duration::from_secs(1));
        h.publish(WindowsReportMessage::Report(Arc::new(report(70.0))))
            .settle();
        page.settle();
        assert!(Arc::ptr_eq(
            &frozen,
            &h.state::<ProcessChartState>().composition
        ));
        h.publish(app_contracts::features::window::PressedAway)
            .settle();
        h.settled();
        page.settle();
        assert!(h.state::<ProcessChartState>().composition.period.is_none());
        assert!(page.find(PerformanceMark::ProcessInspection).is_none());
        assert!(says(&page.tree(), "Utilization"));
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        page.settle();
        assert!(!h.state::<ProcessChartState>().active);
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        page.settle();
        assert!(h.state::<ProcessChartState>().active);
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Details));
        page.settle();
        assert!(!h.state::<ProcessChartState>().active);
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Overview));
        page.settle();
        assert!(h.state::<ProcessChartState>().active);
        page.click(PerformanceMark::MemoryResource).settle();
        assert!(!h.state::<ProcessChartState>().active);
        assert!(page.find(PerformanceMark::ProcessHistory).is_none());
    }

    fn says(node: &guinea::winui::harness::Node, wanted: &str) -> bool {
        node.text
            .as_deref()
            .is_some_and(|text| text.replace(['\u{2068}', '\u{2069}'], "") == wanted)
            || node.children.iter().any(|child| says(child, wanted))
    }

    #[guinea::test(iterations = 4)]
    fn chart_menu_persists_live_composition_and_pressed_away_only_clears_the_brush(h: &mut Harness) {
        use app_contracts::features::process_chart::{CpuPeriod, ProcessChartState};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&()).unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&()).unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        page.settle();
        h.settled();
        h.publish(WindowsReportMessage::Report(Arc::new(report(20.0)))).settle();
        h.settled();
        h.advance(std::time::Duration::from_secs(1));
        h.publish(WindowsReportMessage::Report(Arc::new(report(40.0)))).settle();
        h.settled();
        page.send(PerformanceMsg::OpenCpuChartMenu { x: 40.0, y: 60.0 });
        page.send(PerformanceMsg::PositionCpuMenu { x: 320.0, y: 180.0 });
        page.settle();
        {
            use guinea::winui::harness::{Node, PropertyId, PropertyValue};
            fn path_to<'a>(node: &'a Node, id: &str, path: &mut Vec<&'a Node>) -> bool {
                path.push(node);
                if node.id.as_deref() == Some(id) || node.children.iter().any(|child| path_to(child, id, path)) {
                    return true;
                }
                path.pop();
                false
            }
            let tree = page.tree();
            let mut path = Vec::new();
            assert!(path_to(&tree, PerformanceMark::ChartMenu.name(), &mut path));
            assert!(path.iter().any(|node| node.id.as_deref() == Some(ui::widgets::selection::SelectionMark::Keeper.name())));
            let placed = path[path.len() - 3];
            let spacer = placed.children[0].at;
            assert_eq!(page.property(spacer, PropertyId::Width), Some(&PropertyValue::F64(320.0)));
            assert_eq!(page.property(spacer, PropertyId::Height), Some(&PropertyValue::F64(180.0)));
        }
        page.click(PerformanceMark::PersistentComposition).settle();
        h.settled();
        page.settle();
        assert!(h.state::<ProcessChartState>().persistent);
        assert!(page.find(PerformanceMark::ProcessInspection).is_some());
        let end = h.state::<ProcessChartState>().composition.window.unwrap().to;
        page.send(PerformanceMsg::SelectCpuPeriod(Some(CpuPeriod { from: end - 500, to: end })));
        page.settle();
        h.publish(app_contracts::features::window::PressedAway).settle();
        h.settled();
        page.settle();
        assert!(h.state::<ProcessChartState>().selected_period.is_none());
        assert!(page.find(PerformanceMark::ProcessInspection).is_some());
        page.send(PerformanceMsg::TogglePersistentCpuComposition);
        page.settle();
        h.settled();
        page.settle();
        assert!(page.find(PerformanceMark::ProcessInspection).is_none());
        assert!(says(&page.tree(), "Utilization"));
    }

    fn report(cpu_percent: f32) -> WindowsReport {
        WindowsReport {
            machine: WindowsMachineStats {
                cpu_percent,
                cpu_name: Some("Fixture processor model".into()),
                cpu_current_mhz: 3200,
                processors: vec![WindowsProcessorStats::default(); 8].into(),
                total_physical_bytes: 8 << 30,
                available_physical_bytes: 3 << 30,
                committed_bytes: 9 << 30,
                commit_limit_bytes: 16 << 30,
                temperatures: TemperatureSample {
                    status: TemperatureStatus::Available,
                    devices: vec![TemperatureDevice {
                        category: TemperatureCategory::Cpu,
                        status: TemperatureStatus::Available,
                        name: "Fixture CPU".into(),
                        sensors: vec![
                            TemperatureSensor {
                                id: "package".into(),
                                name: "Package".into(),
                                celsius: Some(51.5),
                            },
                            TemperatureSensor {
                                id: "core-1".into(),
                                name: "CPU Core #1".into(),
                                celsius: Some(48.0),
                            },
                            TemperatureSensor {
                                id: "core-2".into(),
                                name: "CPU Core #2".into(),
                                celsius: None,
                            },
                        ]
                        .into(),
                        ..Default::default()
                    }]
                    .into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[guinea::test(iterations = 4)]
    fn details_switches_resources_and_clears_unavailable_sensor_values(h: &mut Harness) {
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        h.publish(WindowsReportMessage::Report(Arc::new(report(57.0))))
            .settle();
        page.settle();
        assert!(page.find(PerformanceMark::OverviewBody).is_some());
        assert!(page.find(PerformanceMark::Selector).is_some());
        assert!(crate::test_support::has_kind(&page.tree(), "SelectorBar"));
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Details));
        page.settle();
        assert!(page.find(PerformanceMark::OverviewBody).is_none());
        assert!(page.find(PerformanceMark::DetailBody).is_some());
        assert!(page.find(PerformanceMark::TemperatureChart).is_some());
        assert!(!says(&page.tree(), "CPU Core #1"));
        assert!(says(&page.tree(), "51.5 °C"));
        assert!(page.find(PerformanceMark::PowerChart).is_some());
        assert!(!says(&page.tree(), "Vendor"));
        assert!(says(&page.tree(), "No power readings available"));
        let mut powered = report(57.0);
        powered.machine.cpu_package_power_watts = Some(45.5);
        h.publish(WindowsReportMessage::Report(Arc::new(powered.clone())))
            .settle();
        page.settle();
        assert!(says(&page.tree(), "45.5 W"));
        assert!(!says(&page.tree(), "No power readings available"));
        powered.machine.cpu_package_power_watts = Some(0.0);
        h.publish(WindowsReportMessage::Report(Arc::new(powered)))
            .settle();
        page.settle();
        assert!(says(&page.tree(), "0.0 W"));
        let mut unavailable = report(58.0);
        unavailable.machine.temperatures.status = TemperatureStatus::Unavailable;
        h.publish(WindowsReportMessage::Report(Arc::new(unavailable)))
            .settle();
        page.settle();
        assert!(!says(&page.tree(), "48.0 °C"));
        assert!(!says(&page.tree(), "51.5 °C"));
        assert!(says(&page.tree(), "No temperature readings available"));
        assert!(says(&page.tree(), "No power readings available"));
        assert!(!says(&page.tree(), "45.5 W"));
        page.click(PerformanceMark::MemoryResource).settle();
        assert!(page.find(PerformanceMark::DetailBody).is_some());
        assert!(page.find(PerformanceMark::TemperatureChart).is_none());
        assert!(says(&page.tree(), "In use"));
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Overview));
        page.settle();
        assert!(page.find(PerformanceMark::OverviewBody).is_some());
        assert!(page.find(PerformanceMark::DetailBody).is_none());
        assert!(says(&page.tree(), "In use"));
    }

    #[guinea::test(iterations = 4)]
    fn cpu_inventory_and_system_counts_use_service_values_and_preserve_unavailable_fields(
        h: &mut Harness,
    ) {
        use app_contracts::features::agents::{WindowsCpuInventory, WindowsSystemStats};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        let mut sample = report(47.0);
        sample.machine.cpu_current_mhz = 4010;
        sample.machine.cpu_max_mhz = 4300;
        sample.machine.system_stats = Some(WindowsSystemStats {
            process_count: 359,
            thread_count: 6519,
            handle_count: 162175,
            uptime_ms: (12 * 86400 + 3 * 3600 + 4 * 60 + 5) * 1000,
        });
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            active_package_count: Some(1),
            physical_core_count: Some(6),
            logical_processor_count: Some(12),
            base_mhz: Some(2900),
            l1_cache_bytes: Some(393216),
            l2_cache_bytes: Some(1572864),
            l3_cache_bytes: Some(12582912),
            virtualization_firmware_enabled: Some(true),
            ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone())))
            .settle();
        page.settle();
        for value in [
            "359",
            "6519",
            "162175",
            "12:03:04:05",
            "4.01 GHz",
            "2.90 GHz",
            "1",
            "6",
            "12",
            "Enabled",
        ] {
            assert!(says(&page.tree(), value), "missing {value}");
        }
        assert!(!says(&page.tree(), "4.30 GHz"));
        sample.machine.system_stats = Some(WindowsSystemStats::default());
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            hypervisor_present: Some(true),
            ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone())))
            .settle();
        page.settle();
        assert!(says(&page.tree(), "0"));
        assert!(says(&page.tree(), "0:00:00:00"));
        assert!(says(&page.tree(), "Enabled"));
        assert!(!says(&page.tree(), "Disabled"));
        assert!(!says(&page.tree(), "2.90 GHz"));
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            hypervisor_present: Some(false),
            virtualization_firmware_enabled: Some(false),
            ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone())))
            .settle();
        page.settle();
        assert!(says(&page.tree(), "Disabled"));
        assert!(!says(&page.tree(), "Enabled"));
        sample.machine.system_stats = None;
        sample.machine.cpu_inventory = None;
        h.publish(WindowsReportMessage::Report(Arc::new(sample)))
            .settle();
        page.settle();
        assert!(!says(&page.tree(), "0:00:00:00"));
        assert!(!says(&page.tree(), "Hypervisor present"));
    }

    #[guinea::test(iterations = 4)]
    fn a_hidden_window_keeps_history_without_rendering_and_restores_the_selected_resource(
        h: &mut Harness,
    ) {
        use app_contracts::features::metrics::MetricsState;
        use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
        use guinea::observability::trace::Point;
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        h.publish(WindowsReportMessage::Report(Arc::new(report(25.0))))
            .settle();
        page.settle();
        page.click(PerformanceMark::MemoryResource).settle();
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        page.settle();
        assert!(page.find(PerformanceMark::Details).is_none());
        let update = h.publish(WindowsReportMessage::Report(Arc::new(report(77.0))));
        update.settle();
        page.settle();
        assert_eq!(
            h.state::<MetricsState>()
                .cpu_history
                .ready()
                .unwrap()
                .last()
                .unwrap()
                .1,
            77.0
        );
        assert_eq!(update.chain().points().into_iter().filter(|p| matches!(p, Point::Render { segment, .. } if segment.ends_with("Performance"))).count(), 0);
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        page.settle();
        assert!(page.find_text("In use").is_some());
        page.click(PerformanceMark::CpuResource).settle();
        assert!(page.find_text("77.0%").is_some());
    }

    #[guinea::test(iterations = 4)]
    fn reports_drive_both_resources_and_disconnection_clears_stale_readings(h: &mut Harness) {
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        page.settle();
        assert!(page.find_text("Waiting for the service").is_some());
        h.publish(WindowsReportMessage::Report(Arc::new(report(25.0))))
            .settle();
        page.settle();
        assert!(page.find_text("Utilization").is_some());
        assert!(page.find_text("Fixture processor model").is_some());
        assert!(page.find(PerformanceMark::CoreTemperatures).is_none());
        assert!(!says(&page.tree(), "Core 1"));
        assert!(!says(&page.tree(), "Core 2"));
        assert!(!says(&page.tree(), "t° avg"));
        assert!(!says(&page.tree(), "t° max"));
        assert!(says(&page.tree(), "51.5 °C"));
        assert!(!says(&page.tree(), "30.0 °C"));
        assert!(!says(&page.tree(), "62.5 °C"));
        assert!(!says(&page.tree(), "95.0 °C"));
        h.dispatch::<SettingsState>().emit(
            app_contracts::features::settings::ShowTemperatureValues(true),
        );
        page.settle();
        assert!(!says(&page.tree(), "48.0 °C"));
        assert!(says(&page.tree(), "3.20 GHz"));
        assert!(says(&page.tree(), "51.5 °C"));
        page.click(PerformanceMark::MemoryResource).settle();
        assert!(page.find_text("In use").is_some());
        assert!(page.find(PerformanceMark::CoreTemperatures).is_none());
        assert!(page.find_text("5.0 GB").is_some());
        assert!(says(&page.tree(), "9.0 GB / 16.0 GB"));
        assert!(says(&page.tree(), "51.5 °C"));
        h.publish(WindowsReportMessage::Report(Arc::new(report(35.0))))
            .settle();
        page.settle();
        assert!(page.find_text("In use").is_some());
        assert!(page.find(PerformanceMark::CoreTemperatures).is_none());
        page.click(PerformanceMark::CpuResource).settle();
        assert!(page.find_text("35.0%").is_some());
        h.publish(WindowsReportMessage::Unavailable(
            AgentConnectionState::Disconnected,
        ))
        .settle();
        page.settle();
        assert!(!says(&page.tree(), "3.20 GHz"));
        assert!(!says(&page.tree(), "51.5 °C"));
        h.publish(WindowsReportMessage::Report(Arc::new(report(45.0))))
            .settle();
        page.settle();
        assert!(page.find_text("45.0%").is_some());
    }

    #[guinea::test(iterations = 4, exclusive = "agent")]
    fn shared_history_survives_navigation_and_kept_page_receives_latest_sample(h: &mut Harness) {
        crate::test_agent::reset(true);
        crate::test_agent::serve(report(42.0));
        h.app(|app| {
            crate::app::with_fakes(
                app,
                crate::platform::PlatformDeps {
                    agent_link: crate::test_agent::agent_link(),
                    ..Default::default()
                },
            )
        })
        .unwrap();
        let mut app =
            crate::test_support::mount_application(h, crate::routes::Route::Settings {}).unwrap();
        h.advance(std::time::Duration::from_secs(1));
        app.settle();
        let before = app
            .state::<app_contracts::features::metrics::MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        assert!(!before.is_empty());
        app.navigate(crate::routes::Route::Performance {});
        app.settle();
        assert!(app.is_mounted::<Performance>());
        assert!(app.find_text("42.0%").is_some());
        app.click(PerformanceMark::MemoryResource).settle();
        assert!(app.find_text("In use").is_some());
        app.navigate(crate::routes::Route::Settings {});
        app.settle();
        assert!(!app.is_mounted::<Performance>());
        crate::test_agent::serve(report(66.0));
        h.advance(std::time::Duration::from_secs(1));
        app.settle();
        let hidden = app
            .state::<app_contracts::features::metrics::MetricsState>()
            .cpu_history
            .ready()
            .unwrap()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        assert!(hidden.starts_with(&before));
        assert!(hidden.len() > before.len());
        assert_eq!(hidden.last().unwrap().1, 66.0);
        app.navigate(crate::routes::Route::Performance {});
        app.settle();
        assert!(app.find_text("In use").is_some());
        assert_eq!(
            app.state::<app_contracts::features::metrics::MetricsState>()
                .cpu_history
                .ready()
                .unwrap()
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            hidden
        );
        app.click(PerformanceMark::CpuResource).settle();
        assert!(app.find_text("66.0%").is_some());
    }
}
