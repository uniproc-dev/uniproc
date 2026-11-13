use app_contracts::features::performance::Resource;
use app_contracts::features::settings::SettingsState;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use guinea_widgets::chart::Chart;
use ui::pages::performance::{PerformanceProps, PerformanceMsg, PerformanceSection, PerformanceMark, performance_view};
use guinea::Mark;
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

#[derive(Default)]
pub struct Performance {
    selected: Resource,
    charts: [Chart; 5],
    section: PerformanceSection,
    process_chart: ui::pages::performance::ProcessCpuChart,
    show_cpu_consumers: bool,
    cpu_metric: app_contracts::features::process_chart::CpuColorMetric,
}

#[page]
impl Page for Performance {
    type Message = PerformanceMsg;

    fn update(&mut self, message: PerformanceMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            PerformanceMsg::SelectResource(resource) => {
                self.selected = resource;
                if resource != Resource::Cpu && self.section == PerformanceSection::Processes { self.section = PerformanceSection::Overview; }
            }
            PerformanceMsg::SelectSection(section) => self.section = section,
            PerformanceMsg::SelectCpuCells(ids) => { cx.read::<app_contracts::features::process_chart::ProcessChartState>().1.emit(app_contracts::features::process_chart::SelectCpuCells(ids)); }
            PerformanceMsg::SelectCpuPeriod(period) => { cx.read::<app_contracts::features::process_chart::ProcessChartState>().1.emit(app_contracts::features::process_chart::SelectCpuPeriod(period)); }
            PerformanceMsg::SetCpuInterval(ms) => { cx.read::<app_contracts::features::process_chart::ProcessChartState>().1.emit(app_contracts::features::process_chart::SetCpuInterval(ms)); }
            PerformanceMsg::ShowCpuConsumers => self.show_cpu_consumers = !self.show_cpu_consumers,
            PerformanceMsg::SelectCpuMetric(metric) => self.cpu_metric = metric,
        }
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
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
        let processes = if self.selected == Resource::Cpu && self.section == PerformanceSection::Processes {
            let (state, dispatch) = cx.read::<app_contracts::features::process_chart::ProcessChartState>();
            Some(ui::pages::performance::process_chart(ui::pages::performance::ProcessChartProps {
                state: &state,
                chart: &self.process_chart,
                l10n: &l10n,
                palette,
                select: cx.on(PerformanceMsg::SelectCpuCells),
                period: cx.on(PerformanceMsg::SelectCpuPeriod),
                interval: cx.on(PerformanceMsg::SetCpuInterval),
                metric: self.cpu_metric,
                select_metric: cx.on(PerformanceMsg::SelectCpuMetric),
                show_all: self.show_cpu_consumers,
                toggle_all: cx.on(|()| PerformanceMsg::ShowCpuConsumers),
                presented: windows_reactor::Callback::new(move |visible| dispatch.emit(app_contracts::features::process_chart::PresentProcessChart(visible))),
            }))
        } else { None };
        performance_view(PerformanceProps {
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
        })
    }
}

fn selected_section_index() -> Option<usize> {
    match crate::window_press::selector_index(PerformanceMark::Selector.name()) {
        Ok(index) => index,
        Err(error) => { tracing::warn!(%error, "could not read Performance selector"); None }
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
    fn process_chart_has_blank_cells_and_releases_page_demand_on_hide_and_section_change(h: &mut Harness) {
        use app_contracts::features::agents::WindowsProcessStats;
        use app_contracts::features::process_chart::ProcessChartState;
        use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&()).unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&()).unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        let mut sample = report(20.0);
        sample.processes = (1..=500).map(|pid| WindowsProcessStats {
            pid, name: format!("fixture-{pid}.exe").into(), image_path: format!("C:\\fixtures\\fixture-{pid}.exe").into(), cpu_percent: 1.0, ..Default::default()
        }).collect();
        h.publish(WindowsReportMessage::Report(Arc::new(sample))).settle();
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Processes));
        page.settle();
        assert!(page.find(PerformanceMark::ProcessMap).is_some());
        assert!(page.find(PerformanceMark::ProcessMetric).is_some());
        assert!(says(&page.tree(), "Entire recorded lifetime, including idle · 0–20%+"));
        page.send(PerformanceMsg::SelectCpuMetric(app_contracts::features::process_chart::CpuColorMetric::Now));
        page.settle();
        assert!(says(&page.tree(), "CPU now · 0–20%+"));
        page.send(PerformanceMsg::SelectCpuMetric(app_contracts::features::process_chart::CpuColorMetric::P99));
        page.settle();
        assert!(says(&page.tree(), "Entire recorded lifetime, including idle · 0–20%+"));
        assert!(h.state::<ProcessChartState>().active);
        assert_eq!(h.state::<ProcessChartState>().cells.len(), 500);
        assert!(!says(&page.tree(), "fixture-1.exe"));
        page.send(PerformanceMsg::SetCpuInterval(500));
        page.settle();
        assert_eq!(h.state::<ProcessChartState>().interval_ms, 500);
        let id = h.state::<ProcessChartState>().cells[0].as_ref().unwrap().id;
        page.send(PerformanceMsg::SelectCpuCells(vec![id]));
        page.settle();
        assert_eq!(&*h.state::<ProcessChartState>().selected, &[id]);
        assert!(page.find(PerformanceMark::ProcessInspection).is_some(), "active={}, has label={}, consumers={}", h.state::<ProcessChartState>().active, says(&page.tree(), "1 executables selected"), h.state::<ProcessChartState>().inspection.consumers.len());
        h.dispatch::<WindowPresentationState>().emit(SetWindowPresented(false));
        page.settle();
        assert!(!h.state::<ProcessChartState>().active);
        h.dispatch::<WindowPresentationState>().emit(SetWindowPresented(true));
        page.settle();
        assert!(h.state::<ProcessChartState>().active);
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Overview));
        page.settle();
        assert!(!h.state::<ProcessChartState>().active);
        page.send(PerformanceMsg::SelectSection(PerformanceSection::Processes));
        page.settle();
        assert!(h.state::<ProcessChartState>().active);
        page.click(PerformanceMark::MemoryResource).settle();
        assert!(!h.state::<ProcessChartState>().active);
        assert!(page.find(PerformanceMark::ProcessMap).is_none());
    }

    fn says(node: &guinea::winui::harness::Node, wanted: &str) -> bool {
        node.text
            .as_deref()
            .is_some_and(|text| text.replace(['\u{2068}', '\u{2069}'], "") == wanted)
            || node.children.iter().any(|child| says(child, wanted))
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
        h.install::<domain::features::metrics::MetricsFeature>(&()).unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&()).unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        h.publish(WindowsReportMessage::Report(Arc::new(report(57.0)))).settle();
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
        h.publish(WindowsReportMessage::Report(Arc::new(powered.clone()))).settle();
        page.settle();
        assert!(says(&page.tree(), "45.5 W"));
        assert!(!says(&page.tree(), "No power readings available"));
        powered.machine.cpu_package_power_watts = Some(0.0);
        h.publish(WindowsReportMessage::Report(Arc::new(powered))).settle();
        page.settle();
        assert!(says(&page.tree(), "0.0 W"));
        let mut unavailable = report(58.0);
        unavailable.machine.temperatures.status = TemperatureStatus::Unavailable;
        h.publish(WindowsReportMessage::Report(Arc::new(unavailable))).settle();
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
    fn cpu_inventory_and_system_counts_use_service_values_and_preserve_unavailable_fields(h: &mut Harness) {
        use app_contracts::features::agents::{WindowsCpuInventory, WindowsSystemStats};
        crate::test_support::install(h);
        h.install::<domain::features::metrics::MetricsFeature>(&()).unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&()).unwrap();
        let mut page: Mounted<'_, Performance> = Mounted::mount(h.child(), ()).unwrap();
        let mut sample = report(47.0);
        sample.machine.cpu_current_mhz = 4010;
        sample.machine.cpu_max_mhz = 4300;
        sample.machine.system_stats = Some(WindowsSystemStats {
            process_count: 359, thread_count: 6519, handle_count: 162175,
            uptime_ms: (12 * 86400 + 3 * 3600 + 4 * 60 + 5) * 1000,
        });
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            active_package_count: Some(1), physical_core_count: Some(6),
            logical_processor_count: Some(12), base_mhz: Some(2900),
            l1_cache_bytes: Some(393216), l2_cache_bytes: Some(1572864),
            l3_cache_bytes: Some(12582912), virtualization_firmware_enabled: Some(true),
            ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone()))).settle();
        page.settle();
        for value in ["359", "6519", "162175", "12:03:04:05", "4.01 GHz", "2.90 GHz", "1", "6", "12", "Enabled"] {
            assert!(says(&page.tree(), value), "missing {value}");
        }
        assert!(!says(&page.tree(), "4.30 GHz"));
        sample.machine.system_stats = Some(WindowsSystemStats::default());
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            hypervisor_present: Some(true), ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone()))).settle();
        page.settle();
        assert!(says(&page.tree(), "0"));
        assert!(says(&page.tree(), "0:00:00:00"));
        assert!(says(&page.tree(), "Enabled"));
        assert!(!says(&page.tree(), "Disabled"));
        assert!(!says(&page.tree(), "2.90 GHz"));
        sample.machine.cpu_inventory = Some(Arc::new(WindowsCpuInventory {
            hypervisor_present: Some(false), virtualization_firmware_enabled: Some(false),
            ..Default::default()
        }));
        h.publish(WindowsReportMessage::Report(Arc::new(sample.clone()))).settle();
        page.settle();
        assert!(says(&page.tree(), "Disabled"));
        assert!(!says(&page.tree(), "Enabled"));
        sample.machine.system_stats = None;
        sample.machine.cpu_inventory = None;
        h.publish(WindowsReportMessage::Report(Arc::new(sample))).settle();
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
