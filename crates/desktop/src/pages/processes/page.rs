use super::feedback::ProcessesFeedback;
use amethystate::Store;
use app_contracts::features::compact::{CompactState, ProcessTableProfile};
use app_contracts::features::processes::ProcessesState;
use app_contracts::features::services::ServicesState;
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use domain::features::compact::settings::CompactSettings;
use domain::features::processes::settings::ProcessesGroupingSettings;
use domain::features::processes::settings::ProcessesSettings;
use domain::features::services::ServicesDeps;
use domain::features::services::ServicesFeature;
use guinea::feature::Install;
use guinea::prelude::Dispatch;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use guinea_plugin_store::StoreAccess;
use ui::l10n::use_tr;
use ui::pages::processes::content_only_context;
use ui::pages::processes::{ProcessesMsg, ProcessesPage, ProcessesSettingsMaps};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, Grid, View};

use crate::routes::ProcessesRoute;
use crate::table_events;

pub struct Processes(ProcessesPage, ProcessesSettingsMaps, ProcessTableProfile);

pub(in crate::pages) fn open_settings(store: &Store) -> anyhow::Result<ProcessesSettingsMaps> {
    open_profile_settings(store, ProcessTableProfile::Full)
}

pub(crate) fn open_profile_settings(
    store: &Store,
    profile: ProcessTableProfile,
) -> anyhow::Result<ProcessesSettingsMaps> {
    let maps = |columns, column_order, memory_as_percent, grouping: &ProcessesGroupingSettings| {
        ProcessesSettingsMaps {
            profile,
            columns,
            column_order,
            memory_as_percent,
            collapsed_sections: grouping.collapsed_sections().clone(),
            pins: grouping.pins().clone(),
            group_by_type: grouping.by_type().clone(),
            view_mode: grouping.view_mode().clone(),
            section_order: grouping.section_order().clone(),
        }
    };

    Ok(match profile {
        ProcessTableProfile::Full => {
            let settings = store.try_settings::<ProcessesSettings>()?;

            maps(
                settings.columns().configs().clone(),
                settings.columns().order().clone(),
                settings.columns().memory_as_percent().clone(),
                &settings.grouping(),
            )
        }
        ProcessTableProfile::Compact => {
            let settings = store.try_settings::<CompactSettings>()?;

            maps(
                settings.columns().configs().clone(),
                settings.columns().order().clone(),
                settings.columns().memory_as_percent().clone(),
                &settings.grouping(),
            )
        }
    })
}

#[layout]
impl Layout for Processes {
    type Message = ProcessesMsg;
    type Params = ProcessTableProfile;

    fn install(
        _ctx: &Install<ProcessTableProfile>,
        store: Store,
        services: ServicesDeps,
    ) -> anyhow::Result<Self> {
        _ctx.install::<ServicesFeature>(&services)?;
        let profile = *_ctx.params();
        let maps = open_profile_settings(&store, profile)?;

        Ok(Self(ProcessesPage::new(Some(maps.clone())), maps, profile))
    }

    fn update(&mut self, message: ProcessesMsg, _cx: &mut UpdateCx<'_, Self>) {
        match message {
            ProcessesMsg::ReloadSettings => self.0.reload_settings(self.1.clone()),
            message => self.0.update(message),
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let forward = cx.on(|message: ProcessesMsg| message);
        let menu = forward.clone();
        let bus = cx.bus();
        let dismiss_menu = Callback::new(move |()| menu.call(ProcessesMsg::MenuDismiss));
        cx.use_effect_guard("uniproc::table_events", (), move || {
            table_events::subscribe(bus, Some(dismiss_menu), None)
        });

        let feedback: View = cx.mount::<ProcessesFeedback>(&()).into();

        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        if self.2 == ProcessTableProfile::Compact {
            let revision = cx.read::<CompactState>().0.table_revision;
            let reload = forward.clone();
            cx.use_effect("uniproc::compact::table_settings", revision, move || {
                reload.call(ProcessesMsg::ReloadSettings);
                None
            });
        }

        let (state, dispatch) = cx.read::<ProcessesState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        let dismiss = forward.clone();
        let selected = (state.selected, state.selected_linux);
        cx.use_effect(
            "uniproc::processes::menu_needs_a_selection",
            selected,
            move || {
                if selected.0.is_none() {
                    dismiss.call(ProcessesMsg::MenuDismiss);
                }

                if selected == (None, None) {
                    dismiss.call(ProcessesMsg::ClearSelection);
                }

                None
            },
        );

        let nav = cx.navigate::<ProcessesRoute>();
        let open_settings = Callback::new(move |()| {
            let _ = nav.to(ProcessesRoute::Settings);
        });

        let (settings, _) = cx.read::<SettingsState>();
        let units = settings.units;
        let content_only = cx.use_context(content_only_context());

        let draw = |services: &ServicesState, service_dispatch: &Dispatch| {
            self.0.view(
                &state,
                &dispatch,
                &l10n,
                palette,
                forward.clone(),
                open_settings.clone(),
                units,
                services,
                service_dispatch,
                content_only,
            )
        };

        let table = if self.0.needs_services() {
            let (services, service_dispatch) = cx.read::<ServicesState>();

            draw(&services, &service_dispatch)
        } else {
            draw(&Default::default(), &Dispatch::nowhere())
        };

        Grid::new().children((table, feedback)).into()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use app_contracts::features::agents::{
        ActionOutcome, AgentConnectionState, EnvironmentKind, LinuxEnvironmentInfo, LinuxProcessStats, ProcessPriority, RemoteScan,
        RemoteScanResult, SignatureStatus, WindowsAction, WindowsActionRequest, WindowsMachineStats, WindowsProcessStats, WindowsReport,
        WindowsReportMessage, WindowsServiceState, WindowsServiceStats,
    };
    use std::time::Duration;

    use app_contracts::features::agent_link::AgentLinkState;
    use std::rc::Rc;

    use app_contracts::features::processes::ProcessCategory;
    use app_contracts::features::processes::{
        ColumnConfig, Deselect, DismissFailure, PinnedProcess, ProcessColumn, ProcessCommand, ProcessesState, RunProcessCommand,
        Sort, Terminate, WindowCommand,
    };
    use app_contracts::features::settings::{
        ByteUnits, NetworkUnits, SetByteUnits, SetNetworkUnits,
    };
    use app_contracts::features::window::PressedAway;
    use domain::features::agent_link::AgentLinkFeature;
    use domain::features::agents::providers::windows::{SERVICE_DISPLAY_NAME, SERVICE_NAME};
    use domain::features::processes::windows_scan::AppWindows;
    use domain::features::processes::{ProcessesDeps, ProcessesFeature};
    use domain::features::settings::SettingsFeature;
    use domain::platform::shell::ShellRequest;
    use guinea::actor::event_bus::RpcRequest;
    use guinea::app::Harness;
    use guinea::winui::harness::Drag;
    use guinea::winui::harness::{Mounted, Node, PropertyId, PropertyValue};
    use ui::pages::processes::ProcessesMark;
    use ui::widgets::action_failure::ActionFailureMark;
    use ui::widgets::page::PageMark;
    use ui::widgets::selection::SelectionMark;
    use ui::widgets::table::TableMark;

    use super::*;
    use crate::routes::Route;

    const NOTEPAD: u32 = 10;
    const NOTEPAD_PATH: &str = r"C:\Windows\notepad.exe";
    const CHROME: [u32; 3] = [21, 22, 23];
    const SVCHOST: u32 = 30;
    const CMD: u32 = 40;
    const CONHOST: u32 = 41;
    const IDLE: u32 = 50;
    const BROKER: u32 = 60;

    thread_local! {
        static NOTEPAD_WINDOW: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        static SHELL: std::cell::RefCell<Vec<ShellRequest>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn fake_shell(request: ShellRequest) {
        SHELL.with_borrow_mut(|requests| requests.push(request));
    }

    fn shell_requests() -> Vec<ShellRequest> {
        SHELL.with_borrow(Clone::clone)
    }

    fn fake_service(h: &Harness) -> (impl Sized, Rc<std::cell::RefCell<Vec<WindowsAction>>>) {
        let asked = Rc::new(std::cell::RefCell::new(Vec::new()));
        let heard = asked.clone();
        let service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
            heard.borrow_mut().push(action);
            ActionOutcome::Done
        });
        (service, asked)
    }

    fn desktop_windows() -> AppWindows {
        let mut windows = AppWindows::default();
        if NOTEPAD_WINDOW.get() {
            windows.add(NOTEPAD, 0, "Untitled - Notepad".to_string());
        }
        windows
    }

    fn process(pid: u32, name: &str, cpu: f32) -> WindowsProcessStats {
        WindowsProcessStats {
            pid,
            name: name.into(),
            cpu_percent: cpu,
            private_working_set_bytes: 1_024_000 * u64::from(pid),
            signature: SignatureStatus::ThirdParty,
            ..Default::default()
        }
    }

    fn machine() -> Vec<WindowsProcessStats> {
        let mut svchost = process(SVCHOST, "svchost.exe", 0.5);
        svchost.is_service = true;
        svchost.signature = SignatureStatus::Microsoft;
        let mut cmd = process(CMD, "cmd.exe", 0.2);
        cmd.console_host_pid = CONHOST;
        let mut conhost = process(CONHOST, "conhost.exe", 0.1);
        conhost.parent_pid = CMD;
        let mut broker = process(BROKER, "RuntimeBroker.exe", 0.3);
        broker.signature = SignatureStatus::Microsoft;

        let mut notepad = process(NOTEPAD, "notepad.exe", 5.0);
        notepad.image_path = NOTEPAD_PATH.into();

        vec![
            broker,
            notepad,
            process(CHROME[0], "chrome.exe", 3.0),
            process(CHROME[1], "chrome.exe", 2.0),
            process(CHROME[2], "chrome.exe", 1.0),
            svchost,
            cmd,
            conhost,
            process(IDLE, "idle.exe", 0.0),
        ]
    }

    fn without(gone: &[u32]) -> Vec<WindowsProcessStats> {
        machine()
            .into_iter()
            .filter(|p| !gone.contains(&p.pid))
            .collect()
    }

    fn service(name: &str, display_name: &str) -> WindowsServiceStats {
        WindowsServiceStats {
            name: name.into(),
            display_name: display_name.into(),
            pid: SVCHOST,
            state: WindowsServiceState::Running,
            ..Default::default()
        }
    }

    fn report(h: &Harness, processes: Vec<WindowsProcessStats>) {
        let report = WindowsReport {
            processes,
            services: vec![
                service("Audiosrv", "Windows Audio"),
                service("Dhcp", "DHCP Client"),
            ],
            ..Default::default()
        };
        h.publish(WindowsReportMessage::Report(Arc::new(report)))
            .settle();
    }

    fn stored(store: &amethystate::Store) -> ProcessesSettings {
        store.try_settings::<ProcessesSettings>().expect("open test settings")
    }

    #[guinea::test(iterations = 4)]
    fn hidden_processes_keep_receiving_rows_without_rendering_and_restore_selection(
        h: &mut Harness,
    ) {
        use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
        use guinea::observability::trace::Point;
        start(h);
        let mut page = mount(h);
        h.dispatch::<ProcessesState>()
            .emit(app_contracts::features::processes::Select(NOTEPAD));
        page.settle();
        let before = page.items().len();
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        page.settle();
        assert!(!crate::test_support::has_kind(&page.tree(), "ItemsRepeater"));
        let mut changed = machine();
        changed.push(process(999, "hidden-update.exe", 0.0));
        let update = h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
            processes: changed,
            ..Default::default()
        })));
        update.settle();
        page.settle();
        assert!(
            h.state::<ProcessesState>()
                .rows()
                .iter()
                .any(|row| row.pid == 999)
        );
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        assert_eq!(
            update
                .chain()
                .points()
                .into_iter()
                .filter(
                    |p| matches!(p, Point::Render { segment, .. } if segment.ends_with("Processes"))
                )
                .count(),
            0
        );
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        page.settle();
        assert_eq!(page.items().len(), before + 1);
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
    }

    #[guinea::test(iterations = 1)]
    #[ignore = "manual Processes render-count diagnostic"]
    fn processes_render_count_probe(h: &mut Harness) {
        use guinea::observability::trace::Point;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        println!("PROCESSES_RENDERS case,visit,renders,harness_ms");
        for visit in 0..10 {
            let rows = (0..400).map(|index| {
                    process(1000 + index, &format!("Fixture {index:05}"),
                ((index * 7 + visit) % 100) as f32 / 10.0,
                    )
                }).collect();
            let started = std::time::Instant::now();
            let report = h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
                processes: rows,
                services: vec![service("sample", "Fixture service")],
                ..Default::default()
            })));
            report.settle();
            page.settle();
            let renders = report.chain().points().into_iter().filter(|point| {
                    matches!(point,
                Point::Render { segment, .. } if segment.ends_with("Processes"))
                }).count();
            println!("PROCESSES_RENDERS report,{visit},{renders},{:.6}", started.elapsed().as_secs_f64()*1000.0);
            if visit == 0 { println!("PROCESSES_CHAIN {:#?}", report.chain()); }
        }
    }

    #[guinea::test(iterations = 4)]
    fn service_menu_updates_without_duplicate_closed_table_renders(h: &mut Harness) {
        use guinea::observability::trace::Point;
        use ui::widgets::service_menu::ServiceMenuMark;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        open(&mut page, "DHCP Client +1 — svchost.exe");
        for menu_open in [false, true, false] {
            if menu_open { right_click(&mut page, "Windows Audio"); }
            else { page.send(ProcessesMsg::MenuDismiss); page.settle(); }
            let mut audio = service("Audiosrv", "Windows Audio");
            if menu_open { audio.state = WindowsServiceState::Stopped; }
            let report = h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
                processes: machine(), services: vec![audio, service("Dhcp", "DHCP Client")],
                ..Default::default()
            })));
            report.settle(); page.settle();
            let renders = report.chain().points().into_iter().filter(|point| {
                    matches!(point,
                Point::Render { segment, .. } if segment.ends_with("Processes"))
                }).count();
            if !menu_open { assert!(renders <= 1, "closed menu caused {renders} table renders"); }
            if menu_open {
                let start = page.find(ServiceMenuMark::MenuStart).unwrap();
                assert_eq!(page.property(start, PropertyId::IsEnabled), Some(&PropertyValue::Bool(true)));
                let stop = page.find(ServiceMenuMark::MenuStop).unwrap();
                assert_eq!(page.property(stop, PropertyId::IsEnabled), Some(&PropertyValue::Bool(false)));
            }
        }
    }

    #[guinea::test(iterations = 1)]
    fn unreadable_settings_return_an_error(h: &mut Harness) {
        let store = crate::test_support::install(h);
        store.set(["processes", "scan_interval_ms"], &"often").unwrap();

        assert!(open_settings(&store).is_err());
    }

    #[test]
    #[ignore = "isolated row-construction diagnostic; tracing callsite counters are shared with parallel tests"]
    fn repeated_reports_and_resorting_skip_unchanged_process_cells() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tracing_subscriber::prelude::*;

        struct Builds(Arc<AtomicUsize>);
        impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Builds {
            fn on_new_span(
                &self,
                span: &tracing::span::Attributes<'_>,
                _: &tracing::Id,
                _: tracing_subscriber::layer::Context<'_, S>,
            ) {
                if span.metadata().name() == "processes_probe.row_view" {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        let builds = Arc::new(AtomicUsize::new(0));
        let subscriber = tracing_subscriber::registry().with(Builds(builds.clone()));
        tracing::subscriber::with_default(subscriber, || {
            guinea::app::check(1, |h| {
                builds.store(0, Ordering::Relaxed);
                start(h);
                h.install::<SettingsFeature>(&()).unwrap();
                h.install::<ProcessesFeature>(&ProcessesDeps {
                    windows: || Default::default(),
                    shell: fake_shell,
                })
                .unwrap();
                let mut page: Mounted<'_, Processes> =
                    Mounted::mount_at(h.child(), ProcessTableProfile::Full, Route::Processes(ProcessesRoute::Overview))
                        .unwrap();
                let fixture = || {
                    machine()
                        .into_iter()
                        .map(|mut row| {
                            row.image_path = "".into();
                            row
                        })
                        .collect()
                };
                report(h, fixture());
                page.settle();
                page.items();
                let initial = builds.swap(0, Ordering::Relaxed);
                assert!(initial > 0, "the counter observes actual cell construction");

                report(h, fixture());
                page.settle();
                page.items();
                assert_eq!(
                    builds.swap(0, Ordering::Relaxed),
                    0,
                    "unchanged report rebuilt cells"
                );

                h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
                    processes: fixture(),
                    services: vec![
                        service("Audiosrv", "Windows Audio"),
                        service("Dhcp", "DHCP Client"),
                    ],
                    machine: WindowsMachineStats {
                        cpu_percent: 31.5,
                        ..Default::default()
                    },
                    ..Default::default()
                })))
                .settle();
                page.settle();
                page.items();
                assert_eq!(
                    builds.swap(0, Ordering::Relaxed),
                    0,
                    "header totals rebuilt cells"
                );
                assert!(
                    page.within(ui::widgets::table::TableMark::ColumnsHeader)
                        .tree()
                        .find_text("31.5%")
                        .is_some()
                );

                page.within(ui::widgets::table::TableMark::ColumnsHeader)
                    .click(ProcessColumn::Cpu)
                    .settle();
                page.items();
                assert_eq!(
                    builds.swap(0, Ordering::Relaxed),
                    0,
                    "sorting rebuilt unchanged cells"
                );
                select(&mut page, "notepad.exe");
                assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));

                let mut changed: Vec<_> = fixture();
                changed
                    .iter_mut()
                    .find(|row| row.pid == NOTEPAD)
                    .unwrap()
                    .cpu_percent = 35.0;
                builds.store(0, Ordering::Relaxed);
                report(h, changed);
                page.settle();
                page.items();
                let rebuilt = builds.load(Ordering::Relaxed);
                assert!(
                    rebuilt > 0 && rebuilt < initial,
                    "changed report rebuilt {rebuilt} of {initial} initial cells"
                );
                println!(
                    "ROW_BUILDS initial={initial} repeated=0 header_only=0 reordered=0 changed={rebuilt}"
                );
                let row = page.item_where(|item| label(item) == "notepad.exe").tree();
                assert!(cell(&row, ProcessColumn::Cpu).contains("35.0"));
            });
        });
    }

    fn start(h: &mut Harness) -> amethystate::Store {
        NOTEPAD_WINDOW.set(true);
        SHELL.with_borrow_mut(Vec::clear);
        crate::test_support::install_with(h, crate::platform::PlatformDeps {
            processes: ProcessesDeps {
                windows: desktop_windows,
                shell: fake_shell,
            },
            services: domain::features::services::ServicesDeps {
                shell: fake_shell,
                launch: |_| {},
            },
            ..Default::default()
        },
        )
    }

    fn mount(h: &Harness) -> Mounted<'_, Processes> {
        h.install::<SettingsFeature>(&()).unwrap();
        h.install::<ProcessesFeature>(&ProcessesDeps {
            windows: desktop_windows,
            shell: fake_shell,
        })
        .unwrap();
        remount(h)
    }

    fn remount(h: &Harness) -> Mounted<'_, Processes> {
        let params = ProcessTableProfile::Full;
        let mut page = Mounted::mount_at(h.child(), params, Route::Processes(ProcessesRoute::Overview),
        ).unwrap();
        report(h, machine());
        page.settle();
        page
    }

    fn texts(node: &Node, out: &mut Vec<String>) {
        if let Some(text) = &node.text {
            out.push(text.replace(['\u{2068}', '\u{2069}'], ""));
        }
        for child in &node.children {
            texts(child, out);
        }
    }

    fn cell(item: &Node, column: ProcessColumn) -> String {
        let mut out = Vec::new();
        if let Some(cell) = item.find(column) {
            texts(cell, &mut out);
        }
        out.join(" ")
    }

    fn label(item: &Node) -> String {
        cell(item, ProcessColumn::Name)
    }

    fn labels(page: &mut Mounted<'_, Processes>) -> Vec<String> {
        page.items()
            .iter()
            .map(label)
            .filter(|label| !label.is_empty())
            .collect()
    }

    fn position(page: &mut Mounted<'_, Processes>, wanted: &str) -> Option<usize> {
        labels(page).iter().position(|label| label == wanted)
    }

    fn select(page: &mut Mounted<'_, Processes>, wanted: &str) {
        page.item_where(|item| label(item) == wanted).click_here();
        page.settle();
    }

    fn open(page: &mut Mounted<'_, Processes>, wanted: &str) {
        page.item_where(|item| label(item) == wanted)
            .click(ProcessesMark::Chevron);
        page.settle();
    }

    fn end_task_enabled(page: &Mounted<'_, Processes>) -> bool {
        let button = page.find(ProcessesMark::EndTask).expect("End task is on the page");
        page.property(button, PropertyId::IsEnabled) != Some(&PropertyValue::Bool(false))
    }

    fn is_marked_selected(item: &Node) -> bool {
        item.find(ProcessColumn::Name)
            .and_then(|cell| cell.children.first())
            .is_some_and(|grid| grid.children.len() == 2)
    }

    fn plate(page: &mut Mounted<'_, Processes>, index: usize) -> Option<PropertyValue> {
        let row = page.item(index).tree();
        let plate = row.children.first()?.children.first()?.at;
        page.at(plate).property(PropertyId::Background).cloned()
    }

    fn painted(page: &mut Mounted<'_, Processes>) -> Vec<String> {
        let items = page.items();
        let heading = items
            .iter()
            .position(|item| label(item).starts_with("Background processes"))
            .unwrap();
        let unpainted = plate(page, heading);
        (0..items.len())
            .filter(|at| !label(&items[*at]).is_empty())
            .filter(|at| plate(page, *at) != unpainted)
            .map(|at| label(&items[at]))
            .collect()
    }

    fn chevron_takes_the_whole_slot(page: &mut Mounted<'_, Processes>, wanted: &str) -> bool {
        let chevron = page
            .item_where(|item| label(item) == wanted)
            .find(ProcessesMark::Chevron)
            .expect("the row has a chevron");
        page.property(chevron, PropertyId::Background).is_some()
    }

    fn marked_selected(page: &mut Mounted<'_, Processes>) -> Vec<String> {
        page.items()
            .iter()
            .filter(|item| is_marked_selected(item))
            .map(label)
            .collect()
    }

    fn headings(page: &mut Mounted<'_, Processes>) -> Vec<String> {
        labels(page)
            .into_iter()
            .filter(|label| label.starts_with("Apps") || label.starts_with("Background processes"))
            .collect()
    }

    fn toggle_group_by_type(page: &mut Mounted<'_, Processes>) {
        page.click(ProcessesMark::GroupByType).settle();
        page.settle();
    }

    #[guinea::test(iterations = 8)]
    fn the_group_by_type_toggle_drops_the_sections_and_brings_them_back(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        assert!(!headings(&mut page).is_empty(), "{:?}", labels(&mut page));

        toggle_group_by_type(&mut page);
        assert_eq!(headings(&mut page), Vec::<String>::new(), "{:?}", labels(&mut page));
        let flat = labels(&mut page);
        assert_eq!(
            flat[..2],
            ["chrome.exe (3)".to_string(), "notepad.exe".to_string()],
            "one CPU order across types, same-name groups kept: {flat:?}"
        );
        assert!(flat.contains(&"RuntimeBroker.exe".to_string()), "{flat:?}");
        assert_ne!(h.state::<ProcessesState>().sort_column, ProcessColumn::Name, "the toggle does not sort");

        let kept = || stored(&store).grouping().by_type().get();
        assert!(!kept(), "the choice is kept in the settings");

        toggle_group_by_type(&mut page);
        assert!(!headings(&mut page).is_empty(), "{:?}", labels(&mut page));
        assert!(kept());
    }

    #[guinea::test(iterations = 8)]
    fn a_selected_process_that_exits_stays_until_something_else_is_selected(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        select(&mut page, "notepad.exe");
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        assert!(end_task_enabled(&page));
        let alive = page.item_where(|item| label(item) == "notepad.exe").tree();
        assert_ne!(cell(&alive, ProcessColumn::Memory), "");

        report(h, without(&[NOTEPAD]));
        page.settle();

        let ghost = page
            .item_where(|item| label(item).starts_with("notepad.exe"))
            .tree();
        assert!(ghost.find(ProcessesMark::Exited).is_some(), "{ghost:#?}");
        assert_eq!(label(&ghost), "notepad.exe Exited");
        assert!(is_marked_selected(&ghost), "the exited process is still selected");
        assert_eq!(marked_selected(&mut page), ["notepad.exe Exited"]);
        let idle = page.item_where(|item| label(item) == "idle.exe").tree();
        assert_eq!(cell(&ghost, ProcessColumn::Cpu), cell(&idle, ProcessColumn::Cpu));
        assert_ne!(
            cell(&ghost, ProcessColumn::Memory),
            cell(&alive, ProcessColumn::Memory),
            "an exited process shows no memory"
        );
        assert!(!end_task_enabled(&page));
        assert!(
            page.find_text(&format!(
                "Selected: \u{2068}notepad.exe\u{2069} | PID \u{2068}{NOTEPAD}\u{2069} | Exited"
            ))
            .is_some(),
            "{:#?}",
            page.tree()
        );

        report(h, without(&[NOTEPAD]));
        page.settle();
        assert!(labels(&mut page).contains(&"notepad.exe Exited".to_string()));

        h.advance(Duration::from_secs(2));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));

        select(&mut page, "idle.exe");
        assert_eq!(h.state::<ProcessesState>().selected, Some(IDLE));
        assert!(
            !labels(&mut page).iter().any(|label| label.starts_with("notepad.exe")),
            "{:?}",
            labels(&mut page)
        );
    }

    #[guinea::test(iterations = 32)]
    fn of_two_reports_built_at_once_the_newer_one_stays(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let message = |processes| {
            WindowsReportMessage::Report(Arc::new(WindowsReport {
                processes,
                ..Default::default()
            }))
        };
        h.publish(message(without(&[IDLE])));
        h.publish(message(without(&[IDLE, NOTEPAD]))).settle();
        page.settle();

        let after = labels(&mut page);
        assert!(!after.iter().any(|l| l.starts_with("notepad.exe")), "{after:?}");
    }

    #[guinea::test(iterations = 8)]
    fn a_process_that_exits_unselected_drops_out_at_once(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        report(h, without(&[NOTEPAD]));
        page.settle();
        let after = labels(&mut page);
        assert!(!after.iter().any(|l| l.starts_with("notepad.exe")), "{after:?}");
        assert!(page.find(ProcessesMark::Exited).is_none(), "{after:?}");

        select(&mut page, "idle.exe");
        open(&mut page, "chrome.exe (3)");
        select(&mut page, "idle.exe");
        report(h, without(&[NOTEPAD, CHROME[1]]));
        page.settle();
        let after = labels(&mut page);
        assert!(after.contains(&"chrome.exe (2)".to_string()), "{after:?}");
        assert_eq!(
            after.iter().filter(|l| l.as_str() == "chrome.exe").count(),
            2,
            "{after:?}"
        );
        assert!(!after.iter().any(|l| l.contains("Exited")), "{after:?}");

        report(h, without(&[NOTEPAD, CHROME[1], IDLE]));
        page.settle();
        assert_eq!(marked_selected(&mut page), ["idle.exe Exited"]);
        assert_eq!(
            labels(&mut page).iter().filter(|l| l.contains("Exited")).count(),
            1,
            "only the selected one is held"
        );
    }

    #[guinea::test(iterations = 8)]
    fn a_selected_group_keeps_members_that_exit(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "chrome.exe (3)");
        assert!(h.state::<ProcessesState>().selected.is_some_and(|pid| CHROME.contains(&pid)));
        let members = |page: &mut Mounted<'_, Processes>| {
            labels(page)
                .into_iter()
                .filter(|label| label.starts_with("chrome.exe") && !label.contains('('))
                .collect::<Vec<_>>()
        };
        assert_eq!(members(&mut page).len(), 3, "{:?}", labels(&mut page));

        report(h, without(&[CHROME[1]]));
        page.settle();
        let mut after = members(&mut page);
        after.sort();
        assert_eq!(
            after,
            ["chrome.exe", "chrome.exe", "chrome.exe Exited"],
            "{:?}",
            labels(&mut page)
        );
        assert!(labels(&mut page).contains(&"chrome.exe (3)".to_string()));
        let mut block = marked_selected(&mut page);
        block.sort();
        assert_eq!(
            block,
            ["chrome.exe", "chrome.exe", "chrome.exe (3)", "chrome.exe Exited"],
            "the whole group, the exited member with it, is still selected"
        );

        report(h, without(&CHROME));
        page.settle();
        let all = labels(&mut page);
        assert!(all.contains(&"chrome.exe Exited".to_string()), "{all:?}");
        assert_eq!(members(&mut page).len(), 4, "{all:?}");
        assert_eq!(
            marked_selected(&mut page),
            ["chrome.exe Exited"; 4],
            "an exited group is still selected as one block"
        );
        assert!(!end_task_enabled(&page));
    }

    #[guinea::test(iterations = 8)]
    fn a_selected_group_holds_its_place_when_the_rest_resorts(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let before = position(&mut page, "chrome.exe (3)").unwrap();
        select(&mut page, "chrome.exe (3)");

        let mut calmer = machine();
        for p in calmer.iter_mut() {
            p.cpu_percent = match p.pid {
                pid if CHROME.contains(&pid) => 0.0,
                IDLE => 9.0,
                CMD => 8.0,
                _ => p.cpu_percent,
            };
        }
        report(h, calmer.clone());
        page.settle();
        assert_eq!(position(&mut page, "chrome.exe (3)"), Some(before), "{:?}", labels(&mut page));

        select(&mut page, "idle.exe");
        report(h, calmer);
        page.settle();
        assert_ne!(position(&mut page, "chrome.exe (3)"), Some(before), "{:?}", labels(&mut page));
    }

    #[guinea::test(iterations = 8)]
    fn a_selected_member_holds_its_place_when_siblings_resort(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        open(&mut page, "chrome.exe (3)");
        let first = position(&mut page, "chrome.exe").unwrap();
        page.item(first + 1).click_here();
        page.settle();
        let selected = h.state::<ProcessesState>().selected.unwrap();
        let before = page.items().iter().position(is_marked_selected).unwrap();
        let mut changed = machine();
        for row in &mut changed {
            if CHROME.contains(&row.pid) { row.cpu_percent = if row.pid == selected { 20.0 } else { 0.0 }; }
        }
        report(h, changed);
        page.settle();
        assert_eq!(page.items().iter().position(is_marked_selected), Some(before));
        assert_eq!(h.state::<ProcessesState>().selected, Some(selected));
    }

    #[guinea::test(iterations = 8)]
    fn a_group_is_selected_as_one_block_and_a_member_alone(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "chrome.exe (3)");
        assert_eq!(
            marked_selected(&mut page),
            ["chrome.exe (3)", "chrome.exe", "chrome.exe", "chrome.exe"]
        );
        assert_eq!(
            painted(&mut page),
            ["chrome.exe (3)", "chrome.exe", "chrome.exe", "chrome.exe"],
            "the plate runs under the whole group"
        );

        let member = page
            .items()
            .iter()
            .position(|item| label(item) == "chrome.exe")
            .unwrap();
        page.item(member + 1).click_here();
        page.settle();
        assert_eq!(marked_selected(&mut page), ["chrome.exe"]);
        assert_eq!(painted(&mut page), ["chrome.exe"]);
        assert!(h.state::<ProcessesState>().selected.is_some_and(|pid| CHROME.contains(&pid)));
    }

    #[guinea::test(iterations = 8)]
    fn a_chevron_opens_windows_services_and_consoles(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let before = labels(&mut page);
        assert!(!before.iter().any(|l| l == "Untitled - Notepad"), "{before:?}");
        assert!(!before.iter().any(|l| l == "conhost.exe"), "{before:?}");
        assert!(!before.iter().any(|l| l == "Windows Audio"), "{before:?}");

        for row in ["chrome.exe (3)", "notepad.exe", "DHCP Client +1 — svchost.exe", "cmd.exe",
        ] {
            assert!(
                chevron_takes_the_whole_slot(&mut page, row),
                "{row}: a chevron with no background takes the pointer only on its glyph"
            );
        }

        open(&mut page, "notepad.exe");
        open(&mut page, "DHCP Client +1 — svchost.exe");
        open(&mut page, "cmd.exe");

        let after = labels(&mut page);
        let under = |parent: &str, child: &str| {
            let at = after.iter().position(|l| l == parent).unwrap();
            after[at + 1..].iter().take(2).any(|l| l == child)
        };
        assert!(under("notepad.exe", "Untitled - Notepad"), "{after:?}");
        assert!(under("DHCP Client +1 — svchost.exe", "DHCP Client"), "{after:?}");
        assert!(under("DHCP Client +1 — svchost.exe", "Windows Audio"), "{after:?}");
        assert!(under("cmd.exe", "conhost.exe"), "{after:?}");
    }

    #[guinea::test(iterations = 8)]
    fn a_header_sorts_and_a_heading_folds_its_section(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let by_cpu = labels(&mut page);
        page.within(ui::widgets::table::TableMark::ColumnsHeader).click(ProcessColumn::Memory);
        page.settle();
        let state = h.state::<ProcessesState>();
        assert_eq!((state.sort_column, state.descending), (ProcessColumn::Memory, true));
        let by_memory = labels(&mut page);
        assert_ne!(by_cpu, by_memory);
        let idle = by_memory.iter().position(|l| l == "idle.exe").unwrap();
        let cmd = by_memory.iter().position(|l| l == "cmd.exe").unwrap();
        assert!(idle < cmd, "{by_memory:?}");

        page.within(ui::widgets::table::TableMark::ColumnsHeader).click(ProcessColumn::Memory);
        page.settle();
        let state = h.state::<ProcessesState>();
        assert_eq!((state.sort_column, state.descending), (ProcessColumn::Memory, false));
        let ascending = labels(&mut page);
        let idle = ascending.iter().position(|l| l == "idle.exe").unwrap();
        let cmd = ascending.iter().position(|l| l == "cmd.exe").unwrap();
        assert!(cmd < idle, "{ascending:?}");

        let heading = by_memory
            .iter()
            .find(|l| l.starts_with("Background processes (Microsoft)"))
            .unwrap()
            .clone();
        select(&mut page, &heading);
        let folded = labels(&mut page);
        select(&mut page, &heading);
        let unfolded = labels(&mut page);
        assert!(folded.contains(&heading), "{folded:?}");
        assert!(!folded.iter().any(|l| l == "RuntimeBroker.exe"), "{folded:?}");
        assert!(unfolded.iter().any(|l| l == "RuntimeBroker.exe"), "{unfolded:?}");
        assert_eq!(h.state::<ProcessesState>().selected, None, "a heading is not selectable");
    }

    #[guinea::test(iterations = 4)]
    fn run_new_task_opens_the_run_dialog_without_a_selection(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        page.click(ProcessesMark::RunNewTask).settle();
        page.settle();

        assert_eq!(shell_requests(), [ShellRequest::RunNewTask]);
    }

    #[guinea::test(iterations = 4)]
    fn the_settings_button_opens_the_processes_settings(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        page.click(ProcessesMark::OpenSettings).settle();
        page.settle();

        assert_eq!(page.navigator::<Route>().current(), Some(Route::Processes(ProcessesRoute::Settings)));
    }

    #[guinea::test(iterations = 8)]
    fn end_task_keeps_the_selection_for_one_second(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);

        select(&mut page, "notepad.exe");
        let end_task = page.click(ProcessesMark::EndTask);
        page.settle();
        assert!(end_task.chain().published::<RpcRequest<WindowsActionRequest>>(), "{:#?}", end_task.chain());
        page.settle();
        assert_eq!(*asked.borrow(), [WindowsAction::Kill { pid: NOTEPAD }]);
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        assert!(end_task_enabled(&page));

        report(h, without(&[NOTEPAD]));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        assert_eq!(marked_selected(&mut page), ["notepad.exe Exited"]);
        assert!(!end_task_enabled(&page));

        h.advance(Duration::from_millis(999));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        h.advance(Duration::from_millis(1));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, None);
        assert!(marked_selected(&mut page).is_empty());
        assert!(!labels(&mut page).iter().any(|label| label.starts_with("notepad.exe")));
    }

    #[guinea::test(iterations = 4)]
    fn end_task_does_not_clear_a_later_selection_even_of_the_same_process(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, _) = fake_service(h);

        select(&mut page, "notepad.exe");
        page.click(ProcessesMark::EndTask);
        page.settle();
        h.advance(Duration::from_millis(500));
        select(&mut page, "idle.exe");
        select(&mut page, "notepad.exe");
        h.advance(Duration::from_secs(2));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
        assert_eq!(marked_selected(&mut page), ["notepad.exe"]);
    }

    #[guinea::test(iterations = 4)]
    fn end_task_releases_only_successfully_terminated_members(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let _service = h.bus().answer_fn(|WindowsActionRequest(action)| match action {
            WindowsAction::Kill { pid } if pid == CHROME[0] => ActionOutcome::Denied,
            _ => ActionOutcome::Done,
        });

        select(&mut page, "chrome.exe (3)");
        page.click(ProcessesMark::EndTask);
        page.settle();
        report(h, without(&CHROME[1..]));
        page.settle();
        h.advance(Duration::from_millis(999));
        page.settle();
        assert_eq!(selected_pids(h), CHROME);
        h.advance(Duration::from_millis(1));
        page.settle();
        assert_eq!(selected_pids(h), [CHROME[0]]);
        assert_eq!(h.state::<ProcessesState>().selected, Some(CHROME[0]));
        assert!(labels(&mut page).contains(&"chrome.exe".to_string()));
        assert!(!labels(&mut page).iter().any(|label| label.contains("Exited")));
    }

    fn tip(page: &Mounted<'_, Processes>, property: PropertyId) -> Option<PropertyValue> {
        let tip = page.find(ActionFailureMark::Tip).expect("the failure tip is on the page");
        page.property(tip, property).cloned()
    }

    #[guinea::test(iterations = 8)]
    fn a_refused_end_task_says_why_until_dismissed(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let _service = h.bus().answer_fn(|_: WindowsActionRequest| ActionOutcome::Denied);
        assert_eq!(tip(&page, PropertyId::IsOpen), Some(PropertyValue::Bool(false)));

        select(&mut page, "notepad.exe");
        page.click(ProcessesMark::EndTask).settle();
        page.settle();
        assert_eq!(tip(&page, PropertyId::IsOpen), Some(PropertyValue::Bool(true)));
        let Some(PropertyValue::String(title)) = tip(&page, PropertyId::Title) else {
            panic!("the tip has a title");
        };
        assert_eq!(title.replace(['\u{2068}', '\u{2069}'], ""), "Couldn’t end notepad.exe");
        assert_eq!(
            tip(&page, PropertyId::Subtitle),
            Some(PropertyValue::String("Access is denied.".into()))
        );

        h.advance(Duration::from_secs(2));
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));

        h.dispatch::<ProcessesState>().emit(DismissFailure);
        page.settle();
        assert_eq!(tip(&page, PropertyId::IsOpen), Some(PropertyValue::Bool(false)));
        assert_eq!(h.state::<ProcessesState>().failure, None);
    }

    #[guinea::test(iterations = 8)]
    fn an_app_whose_window_closes_before_it_exits(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let section_of = |labels: &[String], wanted: &str| {
            let at = labels.iter().position(|l| l == wanted).unwrap();
            labels[..at]
                .iter()
                .rev()
                .find(|l| {
                    l.starts_with("Apps") || l.starts_with("Background") || l.starts_with("Services")
                })
                .cloned()
                .unwrap()
        };

        select(&mut page, "notepad.exe");
        NOTEPAD_WINDOW.set(false);
        report(h, machine());
        page.settle();
        let windowless = labels(&mut page);
        assert!(section_of(&windowless, "notepad.exe").starts_with("Apps"), "{windowless:?}");

        report(h, without(&[NOTEPAD]));
        page.settle();
        let ghost = labels(&mut page);
        assert!(section_of(&ghost, "notepad.exe Exited").starts_with("Apps"), "{ghost:?}");
        assert_eq!(marked_selected(&mut page), ["notepad.exe Exited"]);

        report(h, machine());
        page.settle();
        select(&mut page, "idle.exe");
        let released = labels(&mut page);
        assert!(
            section_of(&released, "notepad.exe").starts_with("Background processes ("),
            "{released:?}"
        );
    }

    fn overlay(page: &Mounted<'_, Processes>) -> Option<&'static str> {
        ["Connecting…", "Can’t reach the service. Still trying."]
            .into_iter()
            .find(|text| page.find_text(text).is_some())
    }

    #[guinea::test(iterations = 16, exclusive = "agent")]
    fn a_lost_agent_is_retried_behind_an_overlay_not_the_splash(h: &mut Harness) {
        start(h);
        crate::test_agent::reset(true);
        crate::test_agent::serve(WindowsReport {
            processes: machine(),
            ..Default::default()
        });
        h.app(|app| app.install::<crate::test_agent::FakeAgentFeature>()).unwrap();
        let h = &*h;
        h.install::<AgentLinkFeature>(&crate::test_agent::agent_link()).unwrap();
        h.install::<SettingsFeature>(&()).unwrap();
        h.install::<ProcessesFeature>(&ProcessesDeps {
            windows: desktop_windows,
            shell: fake_shell,
        })
        .unwrap();
        let params = ProcessTableProfile::Full;
        let mut page = Mounted::mount_at(h.child(), params, Route::Processes(ProcessesRoute::Overview),
        ).unwrap();
        let after =|seconds: u64, page: &mut Mounted<'_, Processes>| {
            h.advance(Duration::from_secs(seconds));
            page.settle();
        };

        after(1, &mut page);
        assert_eq!(overlay(&page), None, "{:#?}", page.tree());
        assert!(labels(&mut page).contains(&"notepad.exe".to_string()));

        crate::test_agent::set_up(false);
        after(2, &mut page);
        assert_eq!(overlay(&page), Some("Connecting…"), "{:#?}", page.tree());
        assert!(labels(&mut page).contains(&"notepad.exe".to_string()), "the last rows stay");

        after(25, &mut page);
        assert_eq!(
            overlay(&page),
            Some("Can’t reach the service. Still trying."),
            "connects: {}",
            crate::test_agent::connects()
        );
        assert!(!h.state::<AgentLinkState>().awaiting_first_connection(), "no splash again");

        crate::test_agent::set_up(true);
        after(6, &mut page);
        assert_eq!(overlay(&page), None, "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn a_chevron_click_also_selects_its_row(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "notepad.exe");
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
    }

    #[guinea::test(iterations = 4)]
    fn a_click_below_the_rows_drops_the_selection(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        select(&mut page, "chrome.exe (3)");
        assert_eq!(h.state::<ProcessesState>().selected, Some(CHROME[0]));

        page.click(TableMark::EmptyArea).settle();
        page.settle();

        assert_eq!(h.state::<ProcessesState>().selected, None);
        assert!(marked_selected(&mut page).is_empty());
        assert!(!end_task_enabled(&page));
    }

    #[guinea::test(iterations = 4)]
    fn a_press_away_from_the_table_drops_the_selection(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        select(&mut page, "notepad.exe");
        assert!(!marked_selected(&mut page).is_empty());

        h.publish(PressedAway).settle();
        page.settle();

        assert_eq!(h.state::<ProcessesState>().selected, None);
        assert_eq!(marked_selected(&mut page), Vec::<String>::new());
    }

    fn keepers<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
        if node.id.as_deref() == Some(guinea::Mark::name(&SelectionMark::Keeper)) {
            out.push(node);
        }
        for child in &node.children {
            keepers(child, out);
        }
    }

    #[guinea::test(iterations = 4)]
    fn the_table_its_menu_and_end_task_keep_the_selection(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        right_click(&mut page, "notepad.exe");
        assert!(menu_open(&page), "{:#?}", page.tree());

        let tree = page.tree();
        let mut found = Vec::new();
        keepers(&tree, &mut found);
        let is_end_task =
            |node: &Node| node.id.as_deref() == Some(guinea::Mark::name(&ProcessesMark::EndTask));

        assert!(found.iter().any(|keeper| contains(keeper, &is_list)), "{tree:#?}");
        assert!(found.iter().any(|keeper| contains(keeper, &is_backdrop)), "{tree:#?}");
        assert!(found.iter().any(|keeper| contains(keeper, &is_end_task)), "{tree:#?}");
        assert!(!found.iter().any(|keeper| contains(keeper, &|node: &Node| {
            node.id.as_deref() == Some(guinea::Mark::name(&PageMark::Status))
        })), "{tree:#?}");
    }

    #[guinea::test(iterations = 4)]
    fn the_selection_bar_runs_through_the_window_rows_of_its_block(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "notepad.exe");

        assert_eq!(marked_selected(&mut page), ["notepad.exe", "Untitled - Notepad"]);
    }

    fn right_click(page: &mut Mounted<'_, Processes>, wanted: &str) {
        page.send(ProcessesMsg::MenuAnchor { x: 40.0, y: 60.0 });
        select(page, wanted);
    }

    fn menu_open(page: &Mounted<'_, Processes>) -> bool {
        page.find(ProcessesMark::Menu).is_some() && page.find(ui::widgets::popup_menu::PopupMark::Closing).is_none()
    }

    #[guinea::test(iterations = 4)]
    fn a_right_click_opens_the_menu_of_that_process_and_suspend_goes_to_the_agent(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);

        right_click(&mut page, "notepad.exe");
        assert!(menu_open(&page), "{:#?}", page.tree());
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));

        let suspend = page.click(ProcessesMark::MenuSuspend);
        suspend.settle();
        assert!(suspend.chain().published::<RpcRequest<WindowsActionRequest>>(), "{:#?}", suspend.chain());
        page.settle();
        assert_eq!(*asked.borrow(), [WindowsAction::Suspend { pid: NOTEPAD }]);
        assert!(!menu_open(&page), "a command closes the menu");
    }

    #[guinea::test(iterations = 4)]
    fn a_left_click_opens_no_menu(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        select(&mut page, "notepad.exe");
        assert!(!menu_open(&page));

        right_click(&mut page, "notepad.exe");
        page.send(ProcessesMsg::MenuDismiss);
        page.settle();
        assert!(!menu_open(&page));
    }

    fn contains(node: &Node, test: &dyn Fn(&Node) -> bool) -> bool {
        test(node) || node.children.iter().any(|child| contains(child, test))
    }

    fn is_list(node: &Node) -> bool {
        node.kind == "ScrollViewer"
    }

    fn is_backdrop(node: &Node) -> bool {
        node.id.as_deref() == Some(guinea::Mark::name(&ProcessesMark::MenuBackdrop))
    }

    fn layer_over_list(node: &Node) -> Option<&Node> {
        let list = node.children.iter().position(|child| contains(child, &is_list));
        let layer = node.children.iter().position(|child| contains(child, &is_backdrop));
        match (list, layer) {
            (Some(list), Some(layer)) if list != layer => {
                (layer > list).then(|| &node.children[layer])
            }
            _ => node.children.iter().find_map(layer_over_list),
        }
    }

    fn path_to<'a>(node: &'a Node, test: &dyn Fn(&Node) -> bool, out: &mut Vec<&'a Node>) -> bool {
        out.push(node);
        if test(node) || node.children.iter().any(|child| path_to(child, test, out)) {
            return true;
        }
        out.pop();
        false
    }

    #[guinea::test(iterations = 4)]
    fn an_open_menu_lies_over_the_whole_list_so_the_wheel_cannot_reach_it(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        right_click(&mut page, "notepad.exe");
        let tree = page.tree();
        let layer = layer_over_list(&tree).expect("the menu's layer comes after the list, over it");

        let mut path = Vec::new();
        assert!(path_to(layer, &is_backdrop, &mut path));
        for node in &path {
            for sized in [
                PropertyId::Width,
                PropertyId::Height,
                PropertyId::HorizontalAlignment,
                PropertyId::VerticalAlignment,
            ] {
                assert_eq!(page.property(node.at, sized), None, "{} {sized:?}", node.kind);
            }
        }
        let backdrop = path.last().unwrap();
        assert!(
            page.property(backdrop.at, PropertyId::Background).is_some(),
            "a layer without a background lets the pointer and the wheel through"
        );
    }

    #[guinea::test(iterations = 4)]
    fn an_open_menu_covers_the_table_and_a_click_on_it_only_closes_the_menu(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        right_click(&mut page, "notepad.exe");
        assert!(page.find(ProcessesMark::MenuBackdrop).is_some());

        page.click(ProcessesMark::MenuBackdrop).settle();
        page.settle();

        assert!(!menu_open(&page));
        assert!(page.find(ProcessesMark::MenuBackdrop).is_none());
        assert_eq!(h.state::<ProcessesState>().selected, Some(NOTEPAD));
    }

    #[guinea::test(iterations = 4)]
    fn menu_commands_run_on_the_process_the_menu_was_opened_for(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuSearchOnline).settle();
        right_click(&mut page, "chrome.exe (3)");
        page.click(ProcessesMark::MenuSearchOnline).settle();

        assert_eq!(
            shell_requests(),
            [
                ShellRequest::SearchOnline("notepad.exe".into()),
                ShellRequest::SearchOnline("chrome.exe".into()),
                ShellRequest::SearchOnline("chrome.exe".into()),
                ShellRequest::SearchOnline("chrome.exe".into()),
            ]
        );
    }

    #[guinea::test(iterations = 4)]
    fn a_group_menu_offers_nothing_that_would_hit_only_one_member(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        right_click(&mut page, "chrome.exe (3)");
        assert!(menu_open(&page), "{:#?}", page.tree());
        for per_process in [
            ProcessesMark::MenuEndTask,
            ProcessesMark::MenuSuspend,
            ProcessesMark::MenuResume,
        ] {
            assert!(page.find(per_process).is_none(), "{per_process:?}");
        }
        assert!(page.find(ProcessesMark::MenuSearchOnline).is_some());
    }

    #[guinea::test(iterations = 4)]
    fn a_group_menu_ends_every_member(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);

        right_click(&mut page, "chrome.exe (3)");
        let end = page.find(ProcessesMark::MenuEndGroup).expect("the group menu ends the group");
        let mut label = Vec::new();
        texts(&page.at(end).tree(), &mut label);
        assert_eq!(label, ["End all 3"]);
        page.click(ProcessesMark::MenuEndGroup).settle();
        page.settle();

        let mut killed: Vec<u32> = asked
            .borrow()
            .iter()
            .map(|action| match action {
                WindowsAction::Kill { pid } => *pid,
                other => panic!("{other:?}"),
            })
            .collect();
        killed.sort_unstable();
        assert_eq!(killed, CHROME);
        assert!(!menu_open(&page));
    }

    #[guinea::test(iterations = 4)]
    fn a_selected_group_ends_as_a_tree_from_the_header(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);
        let end_label = |page: &mut Mounted<'_, Processes>| {
            let button = page.find(ProcessesMark::EndTask).expect("End task is on the page");
            let mut label = Vec::new();
            texts(&page.at(button).tree(), &mut label);
            label.join(" ")
        };

        select(&mut page, "chrome.exe (3)");
        assert_eq!(end_label(&mut page), "End tree tasks");
        assert!(end_task_enabled(&page));
        page.click(ProcessesMark::EndTask).settle();
        page.settle();
        let mut killed: Vec<u32> = asked
            .borrow()
            .iter()
            .map(|action| match action {
                WindowsAction::Kill { pid } => *pid,
                other => panic!("{other:?}"),
            })
            .collect();
        killed.sort_unstable();
        assert_eq!(killed, CHROME);

        select(&mut page, "notepad.exe");
        assert_eq!(end_label(&mut page), "End task");
        assert!(end_task_enabled(&page));
    }

    fn with_notepad(change: impl Fn(&mut WindowsProcessStats)) -> Vec<WindowsProcessStats> {
        machine()
            .into_iter()
            .map(|mut p| {
                if p.pid == NOTEPAD {
                    change(&mut p);
                }
                p
            })
            .collect()
    }

    #[guinea::test(iterations = 4)]
    fn the_menu_offers_resume_to_a_suspended_process_and_suspend_to_a_running_one(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        report(h, with_notepad(|p| p.state.suspended = Some(true)));
        page.settle();

        right_click(&mut page, "notepad.exe");
        assert!(page.find(ProcessesMark::MenuResume).is_some(), "{:#?}", page.tree());
        assert!(page.find(ProcessesMark::MenuSuspend).is_none());
        page.send(ProcessesMsg::MenuDismiss);

        right_click(&mut page, "cmd.exe");
        assert!(page.find(ProcessesMark::MenuSuspend).is_some(), "{:#?}", page.tree());
        assert!(page.find(ProcessesMark::MenuResume).is_none());
    }

    #[guinea::test(iterations = 4)]
    fn set_priority_opens_the_levels_and_a_level_goes_to_the_service(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        report(h, with_notepad(|p| p.state.base_priority = Some(ProcessPriority::Normal)),
        );
        page.settle();
        let (_service, asked) = fake_service(h);

        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuPriority).settle();
        page.settle();
        assert!(menu_open(&page), "choosing to set the priority keeps the menu open");
        assert!(page.find(ProcessesMark::MenuEndTask).is_none(), "{:#?}", page.tree());
        for level in [
            ProcessesMark::MenuPriorityRealtime,
            ProcessesMark::MenuPriorityHigh,
            ProcessesMark::MenuPriorityAboveNormal,
            ProcessesMark::MenuPriorityNormal,
            ProcessesMark::MenuPriorityBelowNormal,
            ProcessesMark::MenuPriorityLow,
        ] {
            assert!(page.find(level).is_some(), "{level:?}");
        }

        page.click(ProcessesMark::MenuPriorityHigh).settle();
        page.settle();
        assert_eq!(
            *asked.borrow(),
            [WindowsAction::SetPriority {
                pid: NOTEPAD,
                priority: ProcessPriority::High
            }]
        );
        assert!(!menu_open(&page));
    }

    #[guinea::test(iterations = 4)]
    fn a_group_menu_suspends_every_member(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);

        right_click(&mut page, "chrome.exe (3)");
        assert!(page.find(ProcessesMark::MenuResumeGroup).is_none(), "nothing in the group is suspended");
        page.click(ProcessesMark::MenuSuspendGroup).settle();
        page.settle();

        let mut suspended: Vec<u32> = asked
            .borrow()
            .iter()
            .map(|action| match action {
                WindowsAction::Suspend { pid } => *pid,
                other => panic!("{other:?}"),
            })
            .collect();
        suspended.sort_unstable();
        assert_eq!(suspended, CHROME);
    }

    #[guinea::test(iterations = 4)]
    fn a_service_row_menu_acts_on_the_service_instead_of_its_host(h: &mut Harness) {
        use ui::widgets::service_menu::ServiceMenuMark;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);
        open(&mut page, "DHCP Client +1 — svchost.exe");
        right_click(&mut page, "Windows Audio");
        assert!(page.find(ProcessesMark::MenuEndTask).is_none());
        assert!(page.find(ProcessesMark::MenuPin).is_none());
        page.click(ServiceMenuMark::MenuStop).settle();
        page.settle();
        assert_eq!(*asked.borrow(), [WindowsAction::ServiceStop { name: "Audiosrv".into() }]);
    }

    #[guinea::test(iterations = 4)]
    fn service_properties_open_the_services_executable_instead_of_the_host_process(h: &mut Harness,
    ) {
        use ui::widgets::service_menu::ServiceMenuMark;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let path = r#""C:\Service Fixtures\host.exe" --service audio"#;
        let mut audio = service("Audiosrv", "Windows Audio");
        audio.image_path = path.into();
        h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
            processes: machine(), services: vec![audio, service("Dhcp", "DHCP Client")], ..Default::default()
        }))).settle();
        page.settle();
        open(&mut page, "DHCP Client +1 — svchost.exe");
        right_click(&mut page, "Windows Audio");
        page.click(ServiceMenuMark::MenuProperties).settle();
        page.settle();
        assert_eq!(shell_requests(), [ShellRequest::FileProperties(r"C:\Service Fixtures\host.exe".into())]);
    }

    #[guinea::test(iterations = 4)]
    fn a_service_action_failure_is_shown_on_the_processes_page(h: &mut Harness) {
        use ui::widgets::service_menu::ServiceMenuMark;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let _service = h.bus().answer_fn(|_: WindowsActionRequest| ActionOutcome::Busy);
        open(&mut page, "DHCP Client +1 — svchost.exe");
        right_click(&mut page, "Windows Audio");
        page.click(ServiceMenuMark::MenuStop).settle();
        page.settle();
        let tip = page.find(ActionFailureMark::Tip).unwrap();
        assert_eq!(page.property(tip, PropertyId::IsOpen), Some(&PropertyValue::Bool(true)));
    }

    #[guinea::test(iterations = 4)]
    fn a_window_row_menu_acts_on_the_window(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "notepad.exe");
        let window = page.item_where(|item| label(item) == "Untitled - Notepad").tree();
        assert!(window.find(ProcessesMark::WindowKind).is_some());
        assert!(window.find(ProcessesMark::Chevron).is_none());
        right_click(&mut page, "Untitled - Notepad");
        assert!(page.find(ProcessesMark::MenuEndTask).is_none());
        page.click(ProcessesMark::MenuSwitchTo).settle();

        assert_eq!(
            shell_requests(),
            [ShellRequest::Window {
                handle: 0,
                command: WindowCommand::SwitchTo,
            }]
        );
    }

    #[guinea::test(iterations = 4)]
    fn dropping_the_selection_closes_the_menu(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        right_click(&mut page, "notepad.exe");
        assert!(menu_open(&page), "{:#?}", page.tree());
        let selected = h.state::<ProcessesState>().selected;
        h.publish(app_contracts::features::window::Deactivated).settle();
        page.settle();
        assert!(!menu_open(&page), "window deactivation closes the menu");
        assert_eq!(h.state::<ProcessesState>().selected, selected);
        right_click(&mut page, "notepad.exe");
        h.publish(PressedAway).settle();
        page.settle();
        assert!(!menu_open(&page), "{:#?}", page.tree());

        right_click(&mut page, "notepad.exe");
        assert!(menu_open(&page), "{:#?}", page.tree());
        h.dispatch::<ProcessesState>().emit(Deselect);
        page.settle();
        assert!(!menu_open(&page), "{:#?}", page.tree());

        select(&mut page, "notepad.exe");
        assert!(!menu_open(&page), "a later selection does not bring the old menu back");
    }

    const KERNEL: u32 = 4;

    fn with_kernel() -> Vec<WindowsProcessStats> {
        let mut system = process(KERNEL, "System", 0.4);
        system.is_kernel_process = true;
        system.signature = SignatureStatus::Microsoft;
        let mut rows = machine();
        rows.push(system);
        rows
    }

    fn disabled(page: &Mounted<'_, Processes>, mark: ProcessesMark) -> bool {
        let node = page.find(mark).unwrap_or_else(|| panic!("{mark:?} is on the page"));
        page.property(node, PropertyId::IsEnabled) == Some(&PropertyValue::Bool(false))
    }

    #[guinea::test(iterations = 4)]
    fn a_kernel_process_offers_nothing_to_do_to_it(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        report(h, with_kernel());
        page.settle();
        let (_service, asked) = fake_service(h);

        right_click(&mut page, "System");
        assert_eq!(h.state::<ProcessesState>().selected, Some(KERNEL));
        assert!(!end_task_enabled(&page));
        for mark in [ProcessesMark::MenuEndTask, ProcessesMark::MenuSuspend, ProcessesMark::MenuPriority,
        ] {
            assert!(disabled(&page, mark), "{mark:?}");
        }
        assert!(!disabled(&page, ProcessesMark::MenuPin));

        let dispatch = h.dispatch::<ProcessesState>();
        dispatch.emit(Terminate);
        dispatch.emit(RunProcessCommand(ProcessCommand::Suspend));
        page.settle();
        assert!(asked.borrow().is_empty(), "the actor refuses what the buttons do not offer");

        select(&mut page, "notepad.exe");
        assert!(end_task_enabled(&page));
    }

    #[guinea::test(iterations = 4)]
    fn uniproc_and_its_service_cannot_be_ended_or_suspended_from_uniproc(h: &mut Harness) {
        const SERVICE: u32 = 70;
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let mut processes = machine();
        processes.push(process(std::process::id(), "uniproc.exe", 0.1));
        processes.push(process(SERVICE, "uniproc-windows-agent.exe", 0.1));
        h.publish(WindowsReportMessage::Report(Arc::new(WindowsReport {
            processes,
            services: vec![WindowsServiceStats {
                pid: SERVICE,
                ..service(SERVICE_NAME, SERVICE_DISPLAY_NAME)
            }],
            ..Default::default()
        })))
        .settle();
        page.settle();
        let (_service, asked) = fake_service(h);

        for name in ["uniproc.exe", "uniproc-windows-agent.exe"] {
            right_click(&mut page, name);
            assert!(!end_task_enabled(&page), "{name}");
            for mark in [ProcessesMark::MenuEndTask, ProcessesMark::MenuSuspend, ProcessesMark::MenuPriority,
            ] {
                assert!(disabled(&page, mark), "{name}: {mark:?}");
            }
            let dispatch = h.dispatch::<ProcessesState>();
            dispatch.emit(Terminate);
            dispatch.emit(RunProcessCommand(ProcessCommand::Suspend));
            page.settle();
        }
        assert!(asked.borrow().is_empty(), "the actor refuses what the buttons do not offer");

        select(&mut page, "notepad.exe");
        assert!(end_task_enabled(&page));
    }

    #[guinea::test(iterations = 4)]
    fn a_pin_that_is_not_running_stays_until_unpinned(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        pin_from_menu(&mut page, "notepad.exe", ProcessesMark::MenuPin);
        select(&mut page, "chrome.exe (3)");

        report(h, without(&[NOTEPAD]));
        page.settle();

        let all = labels(&mut page);
        assert_eq!(all[..2], ["Pinned (1)".to_string(), "notepad.exe Not running".to_string()], "{all:?}");
        let selected = h.state::<ProcessesState>().selected;
        page.item_where(|item| label(item) == "notepad.exe Not running").click_here();
        page.settle();
        assert_eq!(h.state::<ProcessesState>().selected, selected, "a placeholder is not selected");

        right_click(&mut page, "notepad.exe Not running");
        assert!(menu_open(&page), "{:#?}", page.tree());
        assert!(page.find(ProcessesMark::MenuEndTask).is_none());
        for mark in [ProcessesMark::MenuOpenFileLocation, ProcessesMark::MenuProperties, ProcessesMark::MenuSearchOnline,
        ] {
            assert!(!disabled(&page, mark), "{mark:?}: the image is still on disk");
        }
        page.click(ProcessesMark::MenuOpenFileLocation).settle();
        page.settle();
        right_click(&mut page, "notepad.exe Not running");
        page.click(ProcessesMark::MenuProperties).settle();
        page.settle();
        assert_eq!(
            shell_requests(),
            [
                ShellRequest::RevealFile(NOTEPAD_PATH.into()),
                ShellRequest::FileProperties(NOTEPAD_PATH.into()),
            ],
            "a pin that is not running is still an image with a path"
        );

        right_click(&mut page, "notepad.exe Not running");
        page.click(ProcessesMark::MenuUnpin).settle();
        page.settle();

        let all = labels(&mut page);
        assert!(!all.iter().any(|label| label.starts_with("Pinned") || label.starts_with("notepad")), "{all:?}");
    }

    fn column_menu(page: &mut Mounted<'_, Processes>) {
        page.send(ProcessesMsg::ColumnMenu);
        page.send(ProcessesMsg::MenuAnchor { x: 40.0, y: 10.0 });
        page.settle();
    }

    fn gpu_shown(store: &amethystate::Store) -> Option<bool> {
        stored(store).columns().configs().get("gpu").map(|config| config.visible)
    }

    fn show_in_settings(store: &amethystate::Store, column: ProcessColumn) {
        let config = ColumnConfig { visible: true, ..column.default_config() };
        stored(store).columns().configs().insert(column.id().to_string(), &config).unwrap();
    }

    struct NameHandle;

    impl guinea::Mark for NameHandle {
        fn name(&self) -> &'static str {
            static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            NAME.get_or_init(|| format!("{}/resize", guinea::Mark::name(&ProcessColumn::Name)))
        }
    }

    #[guinea::test(iterations = 4)]
    fn name_alone_in_the_table_keeps_its_resize_handle(h: &mut Harness) {
        let store = start(h);
        let columns = stored(&store).columns().configs();
        for column in ProcessColumn::ALL.into_iter().filter(|column| *column != ProcessColumn::Name) {
            let hidden = ColumnConfig { visible: false, ..column.default_config() };
            columns.insert(column.id().to_string(), &hidden).unwrap();
        }
        let h = &*h;
        let mut page = mount(h);

        assert_eq!(shown_columns(&mut page), [ProcessColumn::Name]);
        assert!(page.find(NameHandle).is_some(), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn the_header_menu_holds_the_metrics_and_leads_to_the_rest(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        column_menu(&mut page);
        assert!(menu_open(&page), "{:#?}", page.tree());
        assert!(page.find(ProcessesMark::MenuPin).is_none(), "the header menu is not a process menu");
        for mark in [
            ProcessesMark::MenuColumnCpu,
            ProcessesMark::MenuColumnMemory,
            ProcessesMark::MenuColumnDisk,
            ProcessesMark::MenuColumnNet,
            ProcessesMark::MenuColumnGpu,
            ProcessesMark::MenuColumnGpuMemory,
        ] {
            assert!(page.find(mark).is_some(), "{mark:?}");
        }
        assert!(page.find_text("PID").is_none(), "PID is chosen on the settings page");

        page.click(ProcessesMark::MenuColumnGpu).settle();
        page.settle();
        assert_eq!(gpu_shown(&store), Some(false), "the choice is kept in the settings");

        column_menu(&mut page);
        page.click(ProcessesMark::MenuMoreColumns).settle();
        page.settle();
        assert!(!menu_open(&page));
        assert_eq!(page.navigator::<Route>().current(), Some(Route::Processes(ProcessesRoute::Settings)));
    }

    #[guinea::test(iterations = 4)]
    fn pid_and_process_name_chosen_in_the_settings_show_in_the_table(h: &mut Harness) {
        let store = start(h);
        show_in_settings(&store, ProcessColumn::Pid);
        show_in_settings(&store, ProcessColumn::ProcessName);
        let h = &*h;
        let mut page = mount(h);

        let row = page.item_where(|item| label(item) == "notepad.exe").tree();
        assert_eq!(cell(&row, ProcessColumn::Pid), NOTEPAD.to_string());
        assert_eq!(cell(&row, ProcessColumn::ProcessName), "notepad.exe");
        let group = page.item_where(|item| label(item) == "chrome.exe (3)").tree();
        assert_eq!(cell(&group, ProcessColumn::Pid), "", "a group of three has no single PID");
        assert_eq!(cell(&group, ProcessColumn::ProcessName), "chrome.exe");
    }

    #[guinea::test(iterations = 4)]
    fn details_columns_show_the_process_and_what_a_group_shares(h: &mut Harness) {
        let store = start(h);
        for column in [
            ProcessColumn::Status,
            ProcessColumn::Publisher,
            ProcessColumn::CommandLine,
            ProcessColumn::Elevated,
        ] {
            show_in_settings(&store, column);
        }
        let h = &*h;
        let mut page = mount(h);

        let mut processes = machine();
        for p in &mut processes {
            if p.pid == NOTEPAD {
                p.publisher = "Microsoft Windows".into();
                p.command_line = r#""C:\Windows\notepad.exe" notes.txt"#.into();
                p.elevated = Some(false);
                p.state.suspended = Some(true);
            }
            if CHROME.contains(&p.pid) {
                p.publisher = "Google LLC".into();
                p.command_line = "chrome.exe --type=renderer".into();
            }
        }
        report(h, processes);
        page.settle();

        let row = page.item_where(|item| label(item) == "notepad.exe").tree();
        assert_eq!(cell(&row, ProcessColumn::Status), "Suspended");
        assert_eq!(cell(&row, ProcessColumn::Publisher), "Microsoft Windows");
        assert_eq!(cell(&row, ProcessColumn::CommandLine), r#""C:\Windows\notepad.exe" notes.txt"#);
        assert_eq!(cell(&row, ProcessColumn::Elevated), "No");
        let group = page.item_where(|item| label(item) == "chrome.exe (3)").tree();
        assert_eq!(cell(&group, ProcessColumn::Publisher), "Google LLC", "one publisher for the whole group");
        assert_eq!(cell(&group, ProcessColumn::CommandLine), "", "a group has no single command line");
    }

    #[guinea::test(iterations = 4)]
    fn a_press_away_closes_the_header_menu(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(h.state::<ProcessesState>().selected, None);

        column_menu(&mut page);
        assert!(menu_open(&page), "{:#?}", page.tree());
        h.publish(PressedAway).settle();
        page.settle();
        assert!(!menu_open(&page), "{:#?}", page.tree());

        select(&mut page, "notepad.exe");
        column_menu(&mut page);
        assert!(menu_open(&page), "{:#?}", page.tree());
        h.publish(PressedAway).settle();
        page.settle();
        assert!(!menu_open(&page), "with a selection too");
    }

    #[guinea::test(iterations = 4)]
    fn sorting_by_pid_starts_with_the_lowest(h: &mut Harness) {
        let store = start(h);
        show_in_settings(&store, ProcessColumn::Pid);
        let h = &*h;
        let mut page = mount(h);
        toggle_group_by_type(&mut page);

        h.dispatch::<ProcessesState>().emit(Sort(ProcessColumn::Pid));
        page.settle();
        assert!(!h.state::<ProcessesState>().descending);

        let pids: Vec<u32> = page
            .items()
            .iter()
            .filter_map(|item| cell(item, ProcessColumn::Pid).parse().ok())
            .collect();
        assert!(pids.len() > 2, "{pids:?}");
        assert!(pids.is_sorted(), "{pids:?}");
    }

    fn pin_from_menu(page: &mut Mounted<'_, Processes>, wanted: &str, mark: ProcessesMark) {
        right_click(page, wanted);
        page.click(mark).settle();
        page.settle();
    }

    fn pin_kept(store: &amethystate::Store, name: &str) -> Option<PinnedProcess> {
        stored(store).grouping().pins().get(&name.to_string())
    }

    #[guinea::test(iterations = 4)]
    fn pinning_from_the_menu_moves_the_process_into_a_pinned_section_on_top(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);

        pin_from_menu(&mut page, "notepad.exe", ProcessesMark::MenuPin);
        let all = labels(&mut page);
        assert_eq!(all[..2], ["Pinned (1)".to_string(), "notepad.exe".to_string()], "{all:?}");
        assert_eq!(all.iter().filter(|label| *label == "notepad.exe").count(), 1, "{all:?}");
        assert_eq!(
            pin_kept(&store, "notepad.exe").map(|pin| pin.exe_path),
            Some(NOTEPAD_PATH.to_string()),
            "the pin is kept in the settings with the path its icon comes from"
        );

        right_click(&mut page, "notepad.exe");
        assert!(page.find(ProcessesMark::MenuPin).is_none(), "a pinned process offers Unpin");
        page.click(ProcessesMark::MenuUnpin).settle();
        page.settle();

        let all = labels(&mut page);
        assert!(!all.iter().any(|label| label.starts_with("Pinned")), "{all:?}");
        assert_eq!(pin_kept(&store, "notepad.exe"), None);
    }

    #[guinea::test(iterations = 4)]
    fn pinning_a_group_pins_every_member(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        pin_from_menu(&mut page, "chrome.exe (3)", ProcessesMark::MenuPin);

        let all = labels(&mut page);
        assert_eq!(all[..2], ["Pinned (1)".to_string(), "chrome.exe (3)".to_string()], "{all:?}");
    }

    #[guinea::test(iterations = 4)]
    fn without_grouping_by_type_pinned_processes_sit_on_top_above_a_rule(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        toggle_group_by_type(&mut page);

        pin_from_menu(&mut page, "RuntimeBroker.exe", ProcessesMark::MenuPin);

        let all = labels(&mut page);
        assert_eq!(all[0], "RuntimeBroker.exe", "{all:?}");
        assert_eq!(headings(&mut page), Vec::<String>::new());
        let ruled: Vec<String> = page
            .items()
            .iter()
            .filter(|item| item.find(ProcessColumn::Name).is_some_and(|cell| cell.find(ProcessesMark::PinnedRule).is_some()))
            .map(label)
            .collect();
        assert_eq!(ruled, ["RuntimeBroker.exe"]);
    }

    #[guinea::test(iterations = 4)]
    fn a_window_row_cannot_be_pinned(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        open(&mut page, "notepad.exe");
        right_click(&mut page, "Untitled - Notepad");

        assert!(page.find(ProcessesMark::MenuPin).is_none());
        assert!(page.find(ProcessesMark::MenuUnpin).is_none());
    }

    #[guinea::test(iterations = 4)]
    fn a_single_window_marks_only_a_process_inside_a_group(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let process = page.item_where(|item| label(item) == "notepad.exe").tree();
        assert!(process.find(ProcessesMark::WindowKind).is_none());
        assert!(process.find(ProcessesMark::Chevron).is_some());
        let mut rows = machine();
        rows.push(WindowsProcessStats { pid: NOTEPAD + 1, name: "notepad.exe".into(), ..Default::default() });
        report(h, rows);
        page.settle();
        open(&mut page, "notepad.exe (2)");
        let process = page.item_where(|item| item.find(ProcessesMark::WindowKind).is_some()).tree();
        assert!(process.find(ProcessesMark::WindowKind).is_some());
        assert!(process.find(ProcessesMark::Chevron).is_some());
        assert!(!labels(&mut page).contains(&"Untitled - Notepad".to_string()));
        page.item_where(|item| item.find(ProcessesMark::WindowKind).is_some()).click(ProcessesMark::Chevron);
        page.settle();
        assert!(labels(&mut page).contains(&"Untitled - Notepad".to_string()));
    }

    #[guinea::test(iterations = 4)]
    fn a_window_marker_does_not_replace_a_group_members_expander(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let mut rows = machine();
        for row in &mut rows {
            if row.pid == CMD { row.console_host_pid = 0; }
            if row.pid == NOTEPAD { row.console_host_pid = CONHOST; }
            if row.pid == CONHOST { row.parent_pid = NOTEPAD; }
        }
        rows.push(process(NOTEPAD + 1, "notepad.exe", 0.0));
        report(h, rows);
        page.settle();
        open(&mut page, "notepad.exe (2)");
        let member = page.item_where(|item| item.find(ProcessesMark::WindowKind).is_some()).tree();
        assert!(member.find(ProcessesMark::Chevron).is_some());
        page.item_where(|item| item.find(ProcessesMark::WindowKind).is_some()).click(ProcessesMark::Chevron);
        page.settle();
        assert!(labels(&mut page).contains(&"conhost.exe".to_string()));
        assert!(labels(&mut page).contains(&"Untitled - Notepad".to_string()));
    }

    #[guinea::test(iterations = 4)]
    fn a_window_keeps_its_child_indent(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        open(&mut page, "notepad.exe");
        h.publish(PressedAway).settle();
        page.settle();
        assert_ne!(name_inset(&mut page, "notepad.exe"), name_inset(&mut page, "Untitled - Notepad"));
    }

    #[guinea::test(iterations = 4)]
    fn a_right_click_on_a_section_heading_does_not_collapse_it(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);

        let heading = labels(&mut page)
            .into_iter()
            .find(|label| label.starts_with("Apps"))
            .unwrap();
        right_click(&mut page, &heading);

        assert!(!menu_open(&page));
        assert!(labels(&mut page).contains(&"notepad.exe".to_string()));
    }

    const VM: u32 = 70;

    fn with_vm() -> Vec<WindowsProcessStats> {
        let mut rows = machine();
        rows.push(process(VM, "vmmemWSL", 1.5));
        rows
    }

    fn linux(global_pid: u32, local_pid: u32, mnt_ns: u64, name: &str) -> LinuxProcessStats {
        LinuxProcessStats {
            global_pid,
            local_pid,
            mnt_ns,
            pid_ns: 1,
            name: name.into(),
            ..Default::default()
        }
    }

    fn mounts(mnt_ns: u64, kind: EnvironmentKind, name: &str) -> LinuxEnvironmentInfo {
        LinuxEnvironmentInfo {
            mnt_ns,
            pid_ns: 1,
            kind,
            name: name.into(),
        }
    }

    fn linux_report(h: &Harness) {
        h.publish(RemoteScanResult::Scan(RemoteScan {
            schema_id: "wsl",
            processes: vec![linux(NOTEPAD, 1, 1, "init"), linux(90, 2, 1, "bash"), linux(95, 3, 2, "cupsd"),
            ],
            machine: Default::default(),
            environments: vec![
                mounts(2, EnvironmentKind::Unknown, ""),
                mounts(1, EnvironmentKind::CurrentDistro, "Ubuntu"),
            ],
            docker_containers: Vec::new(),
        }))
        .settle();
    }

    fn wsl_page(h: &Harness) -> Mounted<'_, Processes> {
        let mut page = mount(h);
        report(h, with_vm());
        linux_report(h);
        page.settle();
        page
    }

    #[guinea::test(iterations = 4)]
    fn wsl_is_a_section_headed_by_the_vm_whose_distributions_open_to_their_processes(h: &mut Harness,
    ) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);

        let all = labels(&mut page);
        let at = all.iter().position(|label| label == "WSL (1)").unwrap_or_else(|| panic!("{all:?}"));
        assert_eq!(all[at + 1], "Ubuntu (3)", "a service with private mounts is Ubuntu's: {all:?}");
        assert!(all[at + 2].starts_with("Background processes (Microsoft)"), "nothing else in the section: {all:?}");
        assert!(!all.iter().any(|label| label.starts_with("vmmemWSL")), "the VM is the heading: {all:?}");

        select(&mut page, "Ubuntu (3)");
        let all = labels(&mut page);
        let at = position(&mut page, "Ubuntu (3)").unwrap();
        assert_eq!(
            all[at + 1..at + 4],
            ["bash".to_string(), "cupsd".to_string(), "init".to_string()],
            "{all:?}"
        );
        assert_eq!(h.state::<ProcessesState>().selected, None, "a distribution opens, it is not selected");
        assert_eq!(h.state::<ProcessesState>().selected_linux, None);

        select(&mut page, "Ubuntu (3)");
        assert!(!labels(&mut page).contains(&"init".to_string()));
    }

    #[guinea::test(iterations = 4)]
    fn without_grouping_by_type_the_vm_opens_to_its_distributions(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);
        toggle_group_by_type(&mut page);

        let closed = labels(&mut page);
        assert!(closed.contains(&"vmmemWSL".to_string()), "{closed:?}");
        assert!(!closed.contains(&"Ubuntu (3)".to_string()), "{closed:?}");

        open(&mut page, "vmmemWSL");
        let all = labels(&mut page);
        let at = position(&mut page, "vmmemWSL").unwrap();
        assert_eq!(all[at + 1], "Ubuntu (3)", "{all:?}");
        assert_eq!(
            name_inset(&mut page, "Ubuntu (3)"),
            name_inset(&mut page, "notepad.exe"),
            "a distribution sits level with the VM and every other process"
        );
        assert_eq!(marked_selected(&mut page), ["vmmemWSL"], "the VM is selected alone");

        select(&mut page, "Ubuntu (3)");
        let all = labels(&mut page);
        assert_eq!(all[at + 2..at + 5], ["bash".to_string(), "cupsd".to_string(), "init".to_string()], "{all:?}");
        assert_eq!(
            name_inset(&mut page, "init"),
            name_inset(&mut page, "Ubuntu (3)"),
            "Linux processes stay flush with their distribution"
        );

        open(&mut page, "vmmemWSL");
        assert!(!labels(&mut page).contains(&"Ubuntu (3)".to_string()));
    }

    fn is_reserve(node: &Node) -> bool {
        node.id.as_deref() == Some(guinea::Mark::name(&ProcessesMark::StatusReserve))
    }

    fn shown_texts(node: &Node, out: &mut Vec<String>) {
        if is_reserve(node) {
            return;
        }
        if let Some(text) = &node.text {
            out.push(text.replace(['\u{2068}', '\u{2069}'], ""));
        }
        for child in &node.children {
            shown_texts(child, out);
        }
    }

    fn status(page: &Mounted<'_, Processes>) -> String {
        let tree = page.tree();
        let bar = tree.find(PageMark::Status).expect("the page has a status bar");
        let mut said = Vec::new();
        shown_texts(bar, &mut said);
        said.join(" ").replace(['\u{2068}', '\u{2069}'], "")
    }

    #[guinea::test(iterations = 4)]
    fn the_status_bar_counts_what_the_table_holds(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(status(&page), "1 app 7 background 1 service 0 kernel 9 processes");
        assert_eq!(shares(&page), 3, "no segment for an empty part");

        report(h, with_vm());
        linux_report(h);
        page.settle();

        assert_eq!(status(&page), "1 app 8 background 1 service 0 kernel 3 WSL 13 processes");
        assert_eq!(shares(&page), 4);
    }

    fn shares(page: &Mounted<'_, Processes>) -> usize {
        let tree = page.tree();
        let mut found = Vec::new();
        marked(tree.find(PageMark::Status).expect("a status bar"), ProcessesMark::StatusShare, &mut found,
        );
        found.len()
    }

    fn marked<'a>(node: &'a Node, mark: ProcessesMark, out: &mut Vec<&'a Node>) {
        if node.id.as_deref() == Some(guinea::Mark::name(&mark)) {
            out.push(node);
        }
        for child in &node.children {
            marked(child, mark, out);
        }
    }

    #[guinea::test(iterations = 4)]
    fn every_status_part_reserves_room_for_its_widest_count(h: &mut Harness) {
        start(h);
        let h = &*h;
        let page = mount(h);
        let tree = page.tree();
        let bar = tree.find(PageMark::Status).expect("the page has a status bar");
        let mut reserves = Vec::new();
        marked(bar, ProcessesMark::StatusReserve, &mut reserves);

        let widest: Vec<String> = reserves
            .iter()
            .map(|reserve| {
                reserve.text.clone().unwrap_or_default().replace(['\u{2068}', '\u{2069}'], "")
            })
            .collect();

        assert_eq!(
            widest,
            ["888 apps", "888 background", "888 services", "888 kernel", "8888 processes"],
            "a count that grows must not push its neighbours"
        );
    }

    #[guinea::test(iterations = 4)]
    fn the_wsl_heading_carries_the_notes_on_how_it_is_shown(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);

        let items = page.items();
        let with_notes: Vec<String> = items
            .iter()
            .filter(|item| item.find(ProcessesMark::WslNotes).is_some())
            .map(label)
            .collect();
        assert_eq!(with_notes, ["WSL (1)"]);
    }

    #[guinea::test(iterations = 4)]
    fn an_environment_chevron_leaves_the_press_to_its_row_so_it_toggles_once(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);
        let ubuntu = page.item_where(|item| label(item) == "Ubuntu (3)").tree();
        assert!(
            ubuntu.find(ProcessesMark::Chevron).is_none(),
            "a chevron of its own would toggle on top of the row press and undo it"
        );

        select(&mut page, "Ubuntu (3)");
        assert!(labels(&mut page).contains(&"init".to_string()), "{:?}", labels(&mut page));

        select(&mut page, "Ubuntu (3)");
        assert!(!labels(&mut page).contains(&"init".to_string()), "{:?}", labels(&mut page));
    }

    fn first_margin(page: &mut Mounted<'_, Processes>, node: &Node) -> Option<PropertyValue> {
        if let Some(margin) = page.at(node.at).property(PropertyId::Margin) {
            return Some(margin.clone());
        }
        node.children.iter().find_map(|child| first_margin(page, child))
    }

    fn name_inset(page: &mut Mounted<'_, Processes>, wanted: &str) -> PropertyValue {
        let item = page.item_where(|item| label(item) == wanted).tree();
        let cell = item.find(ProcessColumn::Name).expect("a name cell");
        first_margin(page, cell).unwrap_or_else(|| panic!("{cell:#?}"))
    }

    #[guinea::test(iterations = 4)]
    fn linux_processes_sit_flush_with_their_environment(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);
        select(&mut page, "Ubuntu (3)");
        open(&mut page, "chrome.exe (3)");
        select(&mut page, "idle.exe");

        let environment = name_inset(&mut page, "Ubuntu (3)");
        assert_eq!(name_inset(&mut page, "bash"), environment);
        assert_eq!(name_inset(&mut page, "notepad.exe"), environment);
        assert_ne!(
            name_inset(&mut page, "chrome.exe"),
            environment,
            "a member of a Windows group is still set in"
        );
    }

    #[guinea::test(iterations = 4)]
    fn a_linux_process_is_selected_apart_from_the_windows_process_with_its_pid(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);
        select(&mut page, "Ubuntu (3)");

        right_click(&mut page, "init");
        let state = h.state::<ProcessesState>();
        assert_eq!((state.selected, state.selected_linux), (None, Some(NOTEPAD)));
        assert_eq!(marked_selected(&mut page), ["init"]);
        assert!(!menu_open(&page), "nothing to do to a Linux process yet");
        assert!(!end_task_enabled(&page));
        assert!(
            page.find_text("Selected: \u{2068}init\u{2069} | PID \u{2068}1\u{2069} | \u{2068}Ubuntu\u{2069}").is_some(),
            "{:#?}",
            page.tree()
        );

        select(&mut page, "notepad.exe");
        let state = h.state::<ProcessesState>();
        assert_eq!((state.selected, state.selected_linux), (Some(NOTEPAD), None));
        assert_eq!(marked_selected(&mut page), ["notepad.exe"]);

        select(&mut page, "bash");
        h.publish(PressedAway).settle();
        page.settle();
        let state = h.state::<ProcessesState>();
        assert_eq!((state.selected, state.selected_linux), (None, None));
        assert_eq!(marked_selected(&mut page), Vec::<String>::new());
    }

    #[guinea::test(iterations = 4)]
    fn a_lost_linux_agent_leaves_the_vm_heading_alone(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);

        h.publish(RemoteScanResult::Unavailable(AgentConnectionState::Disconnected,
        )).settle();
        page.settle();

        let all = labels(&mut page);
        assert!(all.contains(&"WSL (0)".to_string()), "{all:?}");
        assert!(!all.iter().any(|label| label.starts_with("Ubuntu")), "{all:?}");
    }

    fn shown_columns(page: &mut Mounted<'_, Processes>) -> Vec<ProcessColumn> {
        let row = page.item_where(|item| label(item) == "notepad.exe").tree();
        let mut slots: Vec<(i32, ProcessColumn)> = ProcessColumn::ALL
            .into_iter()
            .filter_map(|column| {
                let cell = row.find(column)?;
                match page.property(cell.at, PropertyId::GridColumn) {
                    Some(PropertyValue::I32(slot)) => Some((*slot, column)),
                    _ => None,
                }
            })
            .collect();
        slots.sort_by_key(|(slot, _)| *slot);
        slots.into_iter().map(|(_, column)| column).collect()
    }

    #[guinea::test(iterations = 4)]
    fn a_column_dragged_along_the_header_moves_and_stays_there(h: &mut Harness) {
        use ProcessColumn::*;
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        assert_eq!(shown_columns(&mut page), [Name, Cpu, Memory, Net, Disk, Gpu]);

        let sorted_by = h.state::<ProcessesState>().sort_column;
        page.within(ui::widgets::table::TableMark::ColumnsHeader).drag(Cpu, Drag::by(100.0, 0.0)).settle();
        page.settle();

        assert_eq!(shown_columns(&mut page), [Name, Memory, Cpu, Net, Disk, Gpu]);
        assert_eq!(h.state::<ProcessesState>().sort_column, sorted_by, "a drag is not a click on the header");
        let ranks = stored(&store).columns().order();
        assert_eq!(ranks.get("memory"), Some(1));
        assert_eq!(ranks.get("cpu"), Some(2));
    }

    fn sections(page: &mut Mounted<'_, Processes>) -> Vec<String> {
        page.items()
            .iter()
            .filter(|item| item.find(ProcessesMark::SectionGrip).is_some())
            .map(label)
            .collect()
    }

    fn drag_heading(page: &mut Mounted<'_, Processes>, heading: &str, drag: Drag) {
        page.item_where(|item| label(item) == heading)
            .drag(ProcessesMark::SectionGrip, drag)
            .settle();
        page.settle();
    }

    fn apps_open(page: &mut Mounted<'_, Processes>) -> bool {
        labels(page).contains(&"notepad.exe".to_string())
    }

    fn kept_rank(store: &amethystate::Store, section: ProcessCategory) -> Option<u32> {
        stored(store).grouping().section_order().get(&section.id().to_string())
    }

    #[guinea::test(iterations = 4)]
    fn a_section_dragged_below_the_rest_goes_last_and_stays_there(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        let before = sections(&mut page);
        assert!(before[0].starts_with("Apps"), "{before:?}");

        let apps = before[0].clone();
        drag_heading(&mut page, &apps, Drag::by(0.0, 10_000.0));
        let after = sections(&mut page);
        assert_eq!(after.last(), Some(&apps), "{after:?}");
        assert_eq!(after[..after.len() - 1], before[1..], "{after:?}");
        assert!(page.find(ProcessesMark::DropLine).is_none());
        assert!(apps_open(&mut page), "letting go does not fold the section");
        assert_eq!(kept_rank(&store, ProcessCategory::App), Some(6), "the order is kept in the settings");

        select(&mut page, &apps);
        assert!(!apps_open(&mut page), "a plain click still folds it");
    }

    #[guinea::test(iterations = 4)]
    fn a_nudge_or_a_lost_pointer_moves_nothing(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        let before = sections(&mut page);
        let apps = before[0].clone();

        drag_heading(&mut page, &apps, Drag::by(0.0, 2.0));
        assert_eq!(sections(&mut page), before);
        assert!(!apps_open(&mut page), "a nudge is a click: it folds");
        select(&mut page, &apps);
        assert!(apps_open(&mut page));

        drag_heading(&mut page, &apps, Drag::by(0.0, 10_000.0).lost());
        assert!(page.find(ProcessesMark::DropLine).is_none(), "a lost pointer shows no gap");
        assert_eq!(sections(&mut page), before);
        assert_eq!(kept_rank(&store, ProcessCategory::App), None);

        select(&mut page, &apps);
        assert!(!apps_open(&mut page), "the next click is a click");
    }

    #[guinea::test(iterations = 4)]
    fn a_kept_order_is_there_from_the_start(h: &mut Harness) {
        let store = start(h);
        stored(&store)
            .grouping()
            .section_order()
            .insert(ProcessCategory::WindowsKernel.id().to_string(), &0)
            .unwrap();
        let h = &*h;
        let mut page = mount(h);
        report(h, with_kernel());
        page.settle();

        let order = sections(&mut page);
        assert!(order[0].starts_with("Windows kernel"), "{order:?}");
        assert!(order[1].starts_with("Apps"), "{order:?}");
    }

    const GIB: u64 = 1 << 30;

    fn memory_report(h: &Harness) {
        let report = WindowsReport {
            machine: WindowsMachineStats {
                total_physical_bytes: 16 * GIB,
                available_physical_bytes: 12 * GIB,
                ..Default::default()
            },
            processes: machine(),
            ..Default::default()
        };
        h.publish(WindowsReportMessage::Report(Arc::new(report))).settle();
    }

    #[guinea::test(iterations = 4)]
    fn the_memory_header_shows_how_much_is_used(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        memory_report(h);
        page.settle();

        assert!(page.find_text("4.0 GB").is_some(), "{:#?}", page.tree());
        assert!(page.find_text("25.0%").is_none());

        h.dispatch::<SettingsState>().emit(SetByteUnits(ByteUnits::Iec));
        page.settle();
        assert!(page.find_text("4.0 GiB").is_some(), "{:#?}", page.tree());
    }

    #[guinea::test(iterations = 4)]
    fn network_speed_is_in_bits_unless_bytes_are_chosen(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        report(
            h,
            machine()
                .into_iter()
                .map(|mut p| {
                    if p.pid == NOTEPAD {
                        p.net_rx_bytes = 1_250_000;
                        p.disk_read_bytes = 1_250_000;
                    }
                    p
                })
                .collect(),
        );
        page.settle();
        let notepad = |page: &mut Mounted<'_, Processes>, column| {
            let item = page.item_where(|item| label(item) == "notepad.exe").tree();
            cell(&item, column)
        };

        let net = notepad(&mut page, ProcessColumn::Net);
        assert!(net.ends_with("bps"), "{net}");
        let disk = notepad(&mut page, ProcessColumn::Disk);
        assert!(disk.ends_with("B/s"), "{disk}");

        h.dispatch::<SettingsState>().emit(SetNetworkUnits(NetworkUnits::Bytes));
        page.settle();
        let net = notepad(&mut page, ProcessColumn::Net);
        assert!(net.ends_with("B/s"), "{net}");
    }

    #[guinea::test(iterations = 4)]
    fn memory_kept_as_percents_shows_a_share_in_the_header(h: &mut Harness) {
        let store = start(h);
        stored(&store).columns().memory_as_percent().set(true);
        let h = &*h;
        let mut page = mount(h);
        memory_report(h);
        page.settle();

        assert!(page.find_text("25.0%").is_some(), "{:#?}", page.tree());
        assert!(page.find_text("4.0 GB").is_none());
    }
    fn modified_select(
        page: &mut Mounted<'_, Processes>,
        wanted: &str,
        modifiers: windows_reactor::InputModifiers,
    ) {
        page.send(ProcessesMsg::Pointer(windows_reactor::PointerEventInfo {
            modifiers,
            is_left_button_pressed: true,
            ..Default::default()
        }));
        select(page, wanted);
    }

    fn selected_pids(h: &Harness) -> Vec<u32> {
        let mut pids = h.state::<ProcessesState>().selected_pids.clone();
        pids.sort_unstable();
        pids
    }

    #[guinea::test(iterations = 4)]
    fn ctrl_selects_and_removes_processes_and_right_click_keeps_the_set(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        select(&mut page, "notepad.exe");
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        assert_eq!(selected_pids(h), [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        assert_eq!(
            marked_selected(&mut page),
            ["notepad.exe", "chrome.exe (3)"]
        );
        right_click(&mut page, "notepad.exe");
        assert_eq!(selected_pids(h), [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        assert!(page.find(ProcessesMark::MenuEndGroup).is_some());
        page.send(ProcessesMsg::MenuDismiss);
        modified_select(
            &mut page,
            "notepad.exe",
            windows_reactor::InputModifiers::CONTROL,
        );
        assert_eq!(selected_pids(h), CHROME);
        assert_eq!(marked_selected(&mut page), ["chrome.exe (3)"]);
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        assert!(selected_pids(h).is_empty());
        assert!(marked_selected(&mut page).is_empty());
    }

    #[guinea::test(iterations = 4)]
    fn shift_uses_visible_order_and_ctrl_shift_adds_a_range(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        select(&mut page, "notepad.exe");
        modified_select(&mut page, "cmd.exe", windows_reactor::InputModifiers::SHIFT);
        let pids = selected_pids(h);
        assert!(pids.contains(&NOTEPAD) && pids.contains(&CMD));
        assert!(CHROME.iter().all(|pid| pids.contains(pid)));
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::SHIFT,
        );
        assert_eq!(selected_pids(h), [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        select(&mut page, "cmd.exe");
        modified_select(&mut page, "notepad.exe", windows_reactor::InputModifiers::CONTROL);
        assert_eq!(selected_pids(h), [NOTEPAD, CMD]);
        let mut modifiers = windows_reactor::InputModifiers::CONTROL;
        modifiers |= windows_reactor::InputModifiers::SHIFT;
        modified_select(&mut page, "chrome.exe (3)", modifiers);
        assert_eq!(selected_pids(h), [NOTEPAD, CHROME[0], CHROME[1], CHROME[2], CMD]);
        page.send(ProcessesMsg::Pointer(Default::default()));
        select(&mut page, "cmd.exe");
        assert_eq!(selected_pids(h), [CMD]);
    }

    #[guinea::test(iterations = 4)]
    fn ctrl_removes_a_member_from_a_selected_group_without_losing_the_others(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        open(&mut page, "chrome.exe (3)");
        select(&mut page, "chrome.exe (3)");
        modified_select(
            &mut page,
            "chrome.exe",
            windows_reactor::InputModifiers::CONTROL,
        );
        assert_eq!(selected_pids(h), [CHROME[1], CHROME[2]]);
        assert_eq!(marked_selected(&mut page), ["chrome.exe", "chrome.exe"]);
    }

    #[guinea::test(iterations = 4)]
    fn selected_processes_run_every_menu_action_and_skip_protected_targets(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        let (_service, asked) = fake_service(h);
        select(&mut page, "notepad.exe");
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuSuspendGroup).settle();
        page.settle();
        let mut pids = asked
            .borrow()
            .iter()
            .map(|action| match action {
                WindowsAction::Suspend { pid } => *pid,
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>();
        pids.sort_unstable();
        assert_eq!(pids, [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        asked.borrow_mut().clear();
        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuPriority).settle();
        page.settle();
        page.click(ProcessesMark::MenuPriorityHigh).settle();
        page.settle();
        let mut pids = asked.borrow().iter().map(|action| match action {
            WindowsAction::SetPriority { pid, priority: ProcessPriority::High } => *pid,
            other => panic!("{other:?}"),
        }).collect::<Vec<_>>();
        pids.sort_unstable();
        assert_eq!(pids, [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        asked.borrow_mut().clear();
        page.click(ProcessesMark::EndTask).settle();
        page.settle();
        let mut pids = asked.borrow().iter().map(|action| match action {
            WindowsAction::Kill { pid } => *pid,
            other => panic!("{other:?}"),
        }).collect::<Vec<_>>();
        pids.sort_unstable();
        assert_eq!(pids, [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        let mut protected = with_kernel();
        protected.push(process(std::process::id(), "uniproc.exe", 0.1));
        report(h, protected);
        page.settle();
        h.dispatch::<ProcessesState>()
            .emit(app_contracts::features::processes::SelectMany {
                pids: vec![NOTEPAD, NOTEPAD, KERNEL, std::process::id()],
                primary: Some(NOTEPAD),
                linux_pids: Vec::new(),
                primary_linux: None,
            });
        page.settle();
        asked.borrow_mut().clear();
        h.dispatch::<ProcessesState>().emit(Terminate);
        page.settle();
        assert_eq!(*asked.borrow(), [WindowsAction::Kill { pid: NOTEPAD }]);
    }

    #[guinea::test(iterations = 4)]
    fn bulk_file_actions_open_each_process_and_bulk_pins_have_one_direction(h: &mut Harness) {
        let store = start(h);
        let h = &*h;
        let mut page = mount(h);
        let mut processes = machine();
        for process in &mut processes {
            if CHROME.contains(&process.pid) {
                process.image_path = r"C:\Apps\chrome.exe".into();
            }
        }
        report(h, processes);
        page.settle();
        select(&mut page, "notepad.exe");
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        for mark in [
            ProcessesMark::MenuOpenFileLocation,
            ProcessesMark::MenuSearchOnline,
            ProcessesMark::MenuProperties,
        ] {
            right_click(&mut page, "notepad.exe");
            page.click(mark).settle();
            page.settle();
        }
        let mut remaining = shell_requests();
        for (path, name) in [(NOTEPAD_PATH, "notepad.exe"), (r"C:\Apps\chrome.exe", "chrome.exe"),
            (r"C:\Apps\chrome.exe", "chrome.exe"), (r"C:\Apps\chrome.exe", "chrome.exe")] {
            for expected in [ShellRequest::RevealFile(path.into()), ShellRequest::SearchOnline(name.into()),
                ShellRequest::FileProperties(path.into())] {
                let index = remaining.iter().position(|request| *request == expected)
                    .unwrap_or_else(|| panic!("missing {expected:?}; remaining {remaining:?}"));
                remaining.remove(index);
            }
        }
        assert!(remaining.is_empty(), "unexpected requests: {remaining:?}");
        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuPin).settle();
        page.settle();
        let settings = store.try_settings::<ProcessesSettings>().unwrap();
        assert!(
            settings
                .grouping()
                .pins()
                .get(&"notepad.exe".to_string())
                .is_some()
        );
        assert!(
            settings
                .grouping()
                .pins()
                .get(&"chrome.exe".to_string())
                .is_some()
        );
        right_click(&mut page, "notepad.exe");
        page.click(ProcessesMark::MenuUnpin).settle();
        page.settle();
        assert_eq!(settings.grouping().pins().entries().count(), 0);
    }

    #[guinea::test(iterations = 4)]
    fn selected_rows_keep_their_places_after_a_tick_and_pressed_away_clears_everything(
        h: &mut Harness,
    ) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        select(&mut page, "notepad.exe");
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        let notepad = position(&mut page, "notepad.exe");
        let chrome = position(&mut page, "chrome.exe (3)");
        let mut processes = machine();
        for process in &mut processes {
            if process.pid == NOTEPAD || CHROME.contains(&process.pid) {
                process.cpu_percent = 0.0;
            } else {
                process.cpu_percent = 90.0;
            }
        }
        report(h, processes);
        page.settle();
        assert_eq!(position(&mut page, "notepad.exe"), notepad);
        assert_eq!(position(&mut page, "chrome.exe (3)"), chrome);
        h.bus().publish(PressedAway);
        page.settle();
        assert!(selected_pids(h).is_empty());
        assert!(marked_selected(&mut page).is_empty());
        select(&mut page, "notepad.exe");
        assert_eq!(selected_pids(h), [NOTEPAD]);
    }

    #[guinea::test(iterations = 4)]
    fn ctrl_and_shift_select_linux_rows_without_confusing_their_pids_with_windows(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = wsl_page(h);
        select(&mut page, "Ubuntu (3)");
        select(&mut page, "init");
        modified_select(&mut page, "bash", windows_reactor::InputModifiers::SHIFT);
        assert_eq!(marked_selected(&mut page), ["bash", "cupsd", "init"]);
        assert_eq!(h.state::<ProcessesState>().selected_linux_pids.len(), 3);
        assert!(selected_pids(h).is_empty());
        modified_select(
            &mut page,
            "notepad.exe",
            windows_reactor::InputModifiers::CONTROL,
        );
        assert_eq!(selected_pids(h), [NOTEPAD]);
        assert_eq!(h.state::<ProcessesState>().selected_linux_pids.len(), 3);
        assert_eq!(marked_selected(&mut page).len(), 4);
        modified_select(&mut page, "init", windows_reactor::InputModifiers::CONTROL);
        assert_eq!(h.state::<ProcessesState>().selected_linux_pids.len(), 2);
        assert_eq!(selected_pids(h), [NOTEPAD]);
    }

    #[guinea::test(iterations = 4)]
    fn multiple_selected_members_keep_their_positions_when_siblings_resort(h: &mut Harness) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        open(&mut page, "chrome.exe (3)");
        let first = position(&mut page, "chrome.exe").unwrap();
        page.item(first).click_here();
        page.settle();
        page.send(ProcessesMsg::Pointer(windows_reactor::PointerEventInfo {
            modifiers: windows_reactor::InputModifiers::CONTROL,
            ..Default::default()
        }));
        page.item(first + 2).click_here();
        page.settle();
        let before = page
            .items()
            .iter()
            .enumerate()
            .filter(|(_, item)| is_marked_selected(item))
            .map(|(at, item)| (at, cell(item, ProcessColumn::Memory)))
            .collect::<Vec<_>>();
        let selected = selected_pids(h);
        let mut changed = machine();
        for row in &mut changed {
            row.cpu_percent = if selected.contains(&row.pid) {
                0.0
            } else {
                20.0
            };
        }
        report(h, changed);
        page.settle();
        let after = page
            .items()
            .iter()
            .enumerate()
            .filter(|(_, item)| is_marked_selected(item))
            .map(|(at, item)| (at, cell(item, ProcessColumn::Memory)))
            .collect::<Vec<_>>();
        assert_eq!(after, before);
    }

    #[guinea::test(iterations = 4)]
    fn exited_members_stay_selected_and_a_right_click_outside_replaces_the_selection(
        h: &mut Harness,
    ) {
        start(h);
        let h = &*h;
        let mut page = mount(h);
        select(&mut page, "notepad.exe");
        modified_select(
            &mut page,
            "chrome.exe (3)",
            windows_reactor::InputModifiers::CONTROL,
        );
        report(h, without(&[NOTEPAD, CHROME[1]]));
        page.settle();
        assert_eq!(
            marked_selected(&mut page),
            ["notepad.exe Exited", "chrome.exe (3)"]
        );
        assert_eq!(selected_pids(h), [NOTEPAD, CHROME[0], CHROME[1], CHROME[2]]);
        right_click(&mut page, "idle.exe");
        assert_eq!(selected_pids(h), [IDLE]);
        assert_eq!(marked_selected(&mut page), ["idle.exe"]);
        assert!(page.find(ProcessesMark::MenuEndTask).is_some());
    }

    #[guinea::test(iterations = 4)]
    fn process_views_are_persisted_and_the_category_modifier_applies_to_every_mode(h: &mut Harness) {
        use app_contracts::features::processes::ProcessView;
        let store = start(h); let h = &*h; let mut page = mount(h);
        page.click(ProcessesMark::FlatView).settle(); page.settle();
        assert_eq!(stored(&store).grouping().view_mode().get(),ProcessView::List);
        assert_eq!(labels(&mut page).iter().filter(|label| label.as_str() == "chrome.exe").count(),3);
        drop(page);
        let mut page = remount(h);
        assert_eq!(labels(&mut page).iter().filter(|label| label.as_str() == "chrome.exe").count(),3);
        assert!(!headings(&mut page).is_empty());
        toggle_group_by_type(&mut page); assert!(headings(&mut page).is_empty());
        page.click(ProcessesMark::TreeView).settle(); page.settle();
        assert_eq!(stored(&store).grouping().view_mode().get(),ProcessView::Tree);
        assert!(headings(&mut page).is_empty());
        toggle_group_by_type(&mut page); assert!(!headings(&mut page).is_empty());
        page.click(ProcessesMark::AppsView).settle(); page.settle();
        assert!(labels(&mut page).contains(&"chrome.exe (3)".to_string()));
        assert_eq!(stored(&store).grouping().view_mode().get(),ProcessView::Apps);
    }

    #[guinea::test(iterations = 4)]
    fn tree_expansion_follows_parent_pid_instead_of_executable_name(h: &mut Harness) {
        start(h); let h = &*h; let mut page = mount(h);
        let mut child = process(1001,"worker.exe",20.0); child.parent_pid=1000; child.start_time=2;
        let mut parent = process(1000,"launcher.exe",1.0); parent.start_time=1;
        report(h,vec![parent.clone(),child.clone()]); page.settle();
        page.click(ProcessesMark::TreeView).settle(); page.settle();
        assert!(labels(&mut page).contains(&"launcher.exe".to_string()));
        assert!(!labels(&mut page).contains(&"worker.exe".to_string()));
        page.item_where(|item| label(item) == "launcher.exe").click(ProcessesMark::Chevron).settle();
        page.settle();
        assert!(labels(&mut page).contains(&"worker.exe".to_string()));
        drop(page);
        let mut page = remount(h);
        report(h,vec![parent,child]); page.settle();
        assert!(!labels(&mut page).contains(&"worker.exe".to_string()));
        page.click(ProcessesMark::FlatView).settle(); page.settle();
        assert!(labels(&mut page).contains(&"worker.exe".to_string()));
    }

    #[guinea::test(iterations = 4)]
    fn changing_tree_sections_keeps_the_selected_child_visible(h: &mut Harness) {
        start(h); let h = &*h; let mut page = mount(h);
        let mut child = process(1001,"worker.exe",20.0); child.parent_pid=NOTEPAD; child.start_time=2;
        let mut parent = process(NOTEPAD,"launcher.exe",1.0); parent.start_time=1;
        report(h,vec![parent,child]); page.settle();
        page.click(ProcessesMark::TreeView).settle(); page.settle();
        select(&mut page,"worker.exe");
        toggle_group_by_type(&mut page);
        assert!(labels(&mut page).contains(&"worker.exe".to_string()));
        assert_eq!(selected_pids(h),[1001]);
    }

}
