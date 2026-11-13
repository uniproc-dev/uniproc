use std::sync::Arc;

use amethystate::ReactiveMap;
use app_contracts::features::agents::AgentConnectionState;
use app_contracts::features::process_chart::CpuParticipant;
use app_contracts::features::processes::{
    DismissFailure, GroupCommand, PinnedProcess, ProcessCategory, ProcessRow, ProcessesState,
    RunGroupCommand, RunImageCommand, RunProcessesCommand,
};
use guinea::prelude::Dispatch;
use guinea::winui::{Page, PageCx, page};
use ui::l10n::L10n;
use ui::theme::Palette;
use ui::widgets::popup_menu::PopupContent;
use ui::widgets::process_menu::{MenuCommand, MenuInputs, MenuTarget, OpenMenu, context_menu};
use windows_reactor::{Callback, View};

pub(super) struct CpuMenu {
    pub row: CpuParticipant,
    pub x: f64,
    pub y: f64,
    pub priority: bool,
}

fn members(menu: &CpuMenu, state: &ProcessesState) -> Vec<ProcessRow> {
    if state.agent_state != AgentConnectionState::Connected {
        return Vec::new();
    }
    state
        .rows()
        .iter()
        .filter(|row| {
            if menu.row.image.is_empty() {
                row.exe_path.is_empty() && row.name.eq_ignore_ascii_case(&menu.row.name)
            } else {
                row.exe_path.eq_ignore_ascii_case(&menu.row.image)
            }
        })
        .cloned()
        .collect()
}

fn image(row: &CpuParticipant) -> ProcessRow {
    ProcessRow {
        pid: 0,
        name: row.name.clone(),
        display_name: row.name.clone(),
        exe_path: row.image.clone(),
        package_full_name: Arc::from(""),
        cpu_percent: 0.0,
        memory_bytes: 0,
        disk_bytes: 0,
        net_bytes: 0,
        gpu_percent: 0.0,
        gpu_memory_bytes: 0,
        owner: None,
        owner_pid: None,
        category: ProcessCategory::BackgroundThirdParty,
        services: None,
        windows: None,
        details: Arc::default(),
        is_monitor: false,
    }
}

fn pinned(menu: &CpuMenu, pins: &ReactiveMap<String, PinnedProcess>) -> bool {
    pins.get(&menu.row.name.to_string()).is_some()
}

pub(super) fn view(
    menu: &CpuMenu,
    state: &ProcessesState,
    pins: &ReactiveMap<String, PinnedProcess>,
    l10n: &L10n,
    palette: Palette,
    on_command: Callback<MenuCommand>,
    on_dismiss: Callback<()>,
) -> PopupContent {
    let members = members(menu, state);
    let target = match members.as_slice() {
        [] => MenuTarget::Absent {
            image: image(&menu.row),
        },
        [row] => MenuTarget::Process(row.clone()),
        [leader, ..] => MenuTarget::Group {
            leader: leader.clone(),
        },
    };
    context_menu(
        &OpenMenu {
            x: menu.x,
            y: menu.y,
            target,
            priority: menu.priority,
        },
        MenuInputs {
            services: &Default::default(),
            l10n,
            palette,
            pinned: pinned(menu, pins),
            members: &members,
            columns: Vec::new(),
            on_command,
            on_dismiss,
        },
    )
}

pub(super) fn execute(
    menu: &CpuMenu,
    command: MenuCommand,
    state: &ProcessesState,
    dispatch: &Dispatch,
    pins: &ReactiveMap<String, PinnedProcess>,
) {
    let members = members(menu, state);
    let pids = members.iter().map(|row| row.pid).collect();
    match command {
        MenuCommand::TogglePin => {
            let name = menu.row.name.to_string();
            let result = if pinned(menu, pins) {
                pins.remove(&name).map(|_| ())
            } else {
                let row = members.first().cloned().unwrap_or_else(|| image(&menu.row));
                pins.insert(
                    name,
                    &PinnedProcess {
                        exe_path: row.exe_path.to_string(),
                        package_full_name: row.package_full_name.to_string(),
                        display_name: row.display_name.to_string(),
                    },
                )
            };
            if let Err(error) = result {
                tracing::warn!(%error, "could not update the CPU process pin");
            }
        }
        MenuCommand::EndTask => dispatch.emit(RunGroupCommand {
            pids,
            command: GroupCommand::End,
        }),
        MenuCommand::Group(command) => dispatch.emit(RunGroupCommand { pids, command }),
        MenuCommand::Process(command) if !members.is_empty() => {
            dispatch.emit(RunProcessesCommand { pids, command })
        }
        MenuCommand::Process(command) => dispatch.emit(RunImageCommand {
            command,
            exe_path: menu.row.image.to_string(),
            name: menu.row.name.to_string(),
        }),
        _ => {}
    }
}

#[derive(Default)]
pub(super) struct CpuFeedback;

#[page]
impl Page for CpuFeedback {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        if !cx
            .read::<app_contracts::features::window::WindowPresentationState>()
            .0
            .presented
        {
            return windows_reactor::Grid::new().into();
        }
        let (state, dispatch) = cx.read::<ProcessesState>();
        let l10n = ui::l10n::use_tr(cx);
        ui::widgets::action_failure::action_failure(state.failure.as_ref(), &l10n, move || {
            dispatch.emit(DismissFailure)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::agents::{
        ActionOutcome, WindowsAction, WindowsActionRequest, WindowsMachineStats,
        WindowsProcessStats, WindowsProcessorStats, WindowsReport, WindowsReportMessage,
    };
    use app_contracts::features::process_chart::{CpuPeriod, ProcessChartState};
    use domain::platform::shell::ShellRequest;
    use guinea::app::Harness;
    use guinea::winui::harness::Mounted;
    use guinea_plugin_store::StoreAccess;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;
    use ui::pages::performance::PerformanceMsg;
    use ui::pages::processes::ProcessesMark;

    thread_local! { static SHELL: RefCell<Vec<ShellRequest>> = const { RefCell::new(Vec::new()) }; }

    fn shell(request: ShellRequest) {
        SHELL.with_borrow_mut(|calls| calls.push(request));
    }

    fn report() -> WindowsReport {
        WindowsReport {
            machine: WindowsMachineStats {
                cpu_percent: 30.0,
                processors: vec![WindowsProcessorStats::default(); 4].into(),
                ..Default::default()
            },
            processes: [
                (10, "C:\\fixture\\worker.exe", false),
                (11, "c:\\FIXTURE\\WORKER.EXE", false),
                (12, "C:\\other\\worker.exe", false),
                (13, "C:\\fixture\\worker.exe", true),
            ]
            .into_iter()
            .map(|(pid, path, kernel)| WindowsProcessStats {
                pid,
                name: "worker.exe".into(),
                image_path: path.into(),
                cpu_percent: 5.0,
                is_kernel_process: kernel,
                ..Default::default()
            })
            .collect(),
            ..Default::default()
        }
    }

    fn inspector(
        h: &mut Harness,
    ) -> (
        Mounted<'_, super::super::performance::Performance>,
        u64,
        amethystate::Store,
        &Harness,
    ) {
        SHELL.with_borrow_mut(Vec::clear);
        let store = crate::test_support::install_with(
            h,
            crate::platform::PlatformDeps {
                processes: domain::features::processes::ProcessesDeps {
                    windows: domain::features::processes::windows_scan::AppWindows::default,
                    shell,
                },
                ..Default::default()
            },
        );
        let h = &*h;
        h.install::<domain::features::metrics::MetricsFeature>(&())
            .unwrap();
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, super::super::performance::Performance> =
            Mounted::mount(h.child(), ()).unwrap();
        page.settle();
        h.settled();
        h.publish(WindowsReportMessage::Report(Arc::new(report())))
            .settle();
        page.settle();
        h.settled();
        h.advance(Duration::from_secs(1));
        h.publish(WindowsReportMessage::Report(Arc::new(report())))
            .settle();
        h.settled();
        page.settle();
        let end = h
            .state::<ProcessChartState>()
            .composition
            .window
            .unwrap()
            .to;
        page.send(PerformanceMsg::SelectCpuPeriod(Some(CpuPeriod {
            from: end - 500,
            to: end,
        })));
        h.settled();
        page.settle();
        let id = h
            .state::<ProcessChartState>()
            .composition
            .rows
            .iter()
            .find(|row| row.image.eq_ignore_ascii_case("C:\\fixture\\worker.exe"))
            .unwrap()
            .id;
        (page, id, store, h)
    }

    fn open(page: &mut Mounted<'_, super::super::performance::Performance>, id: u64) {
        page.send(PerformanceMsg::OpenCpuMenu {
            id,
            x: 40.0,
            y: 60.0,
        });
        page.settle();
    }

    #[guinea::test(iterations = 4)]
    fn cpu_menu_reuses_group_actions_and_limits_them_to_current_matching_executables(
        h: &mut Harness,
    ) {
        let (mut page, id, _, h) = inspector(h);
        let asked = Rc::new(RefCell::new(Vec::new()));
        let calls = asked.clone();
        let _service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
            calls.borrow_mut().push(action);
            ActionOutcome::Done
        });
        open(&mut page, id);
        assert!(page.find(ProcessesMark::Menu).is_some());
        assert!(page.find(ProcessesMark::MenuProperties).is_some());
        page.click(ProcessesMark::MenuSuspendGroup).settle();
        page.settle();
        let mut suspended: Vec<_> = asked
            .borrow()
            .iter()
            .map(|action| match action {
                WindowsAction::Suspend { pid } => *pid,
                other => panic!("{other:?}"),
            })
            .collect();
        suspended.sort_unstable();
        assert_eq!(suspended, [10, 11]);
        asked.borrow_mut().clear();
        open(&mut page, id);
        page.click(ProcessesMark::MenuPriority).settle();
        page.settle();
        page.click(ProcessesMark::MenuPriorityHigh).settle();
        page.settle();
        assert_eq!(asked.borrow().len(), 2);
        assert!(asked.borrow().iter().all(|action| matches!(
            action,
            WindowsAction::SetPriority {
                pid: 10 | 11,
                priority: app_contracts::features::agents::ProcessPriority::High
            }
        )));
    }

    #[guinea::test(iterations = 4)]
    fn exited_executable_keeps_file_actions_and_shared_pins_without_targeting_reused_pids(
        h: &mut Harness,
    ) {
        let (mut page, id, store, h) = inspector(h);
        let mut exited = report();
        exited.processes.retain(|row| row.pid == 12);
        exited.processes.push(WindowsProcessStats {
            pid: 10,
            name: "unrelated.exe".into(),
            image_path: "C:\\unrelated.exe".into(),
            ..Default::default()
        });
        h.publish(WindowsReportMessage::Report(Arc::new(exited)))
            .settle();
        page.settle();
        open(&mut page, id);
        assert!(page.find(ProcessesMark::MenuEndGroup).is_none());
        assert!(page.find(ProcessesMark::MenuSuspendGroup).is_none());
        page.click(ProcessesMark::MenuProperties).settle();
        page.settle();
        SHELL.with_borrow(|calls| assert!(matches!(calls.as_slice(),
            [ShellRequest::FileProperties(path)] if path.eq_ignore_ascii_case("C:\\fixture\\worker.exe"))));
        open(&mut page, id);
        page.click(ProcessesMark::MenuPin).settle();
        page.settle();
        let settings = store
            .try_settings::<domain::features::processes::settings::ProcessesSettings>()
            .unwrap();
        assert!(
            settings
                .grouping()
                .pins()
                .get(&"worker.exe".to_string())
                .is_some()
        );
        open(&mut page, id);
        assert!(page.find(ProcessesMark::MenuUnpin).is_some());
        page.click(ProcessesMark::MenuUnpin).settle();
        page.settle();
        assert!(
            settings
                .grouping()
                .pins()
                .get(&"worker.exe".to_string())
                .is_none()
        );
        open(&mut page, id);
        h.publish(app_contracts::features::window::Deactivated)
            .settle();
        page.settle();
        assert!(
            page.find(ui::widgets::popup_menu::PopupMark::Closing)
                .is_some()
        );
        assert!(h.state::<ProcessChartState>().composition.period.is_some());
    }

    #[guinea::test(iterations = 4)]
    fn a_single_process_uses_the_process_menu_and_failed_actions_keep_the_range(h: &mut Harness) {
        use guinea::winui::harness::{PropertyId, PropertyValue};
        let (mut page, id, _, h) = inspector(h);
        let mut single = report();
        single.processes.retain(|row| row.pid == 10);
        h.publish(WindowsReportMessage::Report(Arc::new(single)))
            .settle();
        h.settled();
        page.settle();
        let asked = Rc::new(RefCell::new(Vec::new()));
        let calls = asked.clone();
        let _service = h.bus().answer_fn(move |WindowsActionRequest(action)| {
            calls.borrow_mut().push(action);
            ActionOutcome::Denied
        });
        open(&mut page, id);
        assert!(page.find(ProcessesMark::MenuEndTask).is_some());
        assert!(page.find(ProcessesMark::MenuEndGroup).is_none());
        page.click(ProcessesMark::MenuEndTask).settle();
        h.settled();
        page.settle();
        assert_eq!(*asked.borrow(), [WindowsAction::Kill { pid: 10 }]);
        let tip = page
            .find(ui::widgets::action_failure::ActionFailureMark::Tip)
            .unwrap();
        assert_eq!(
            page.property(tip, PropertyId::IsOpen),
            Some(&PropertyValue::Bool(true))
        );
        assert!(h.state::<ProcessChartState>().composition.period.is_some());
    }
}
