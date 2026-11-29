use app_contracts::features::window::WindowPresentationState;
use std::sync::Arc;
use ui::l10n::use_tr;
use ui::widgets::retained_view::RetainedView;

use amethystate::ReactiveMap;
use app_contracts::features::processes::{
    DismissFailure, GroupCommand, ParticipantCommand, ParticipantFailure, ParticipantProcesses,
    PinnedProcess, ProcessCategory, ProcessRow, RunParticipantCommand,
};
use domain::features::processes::participant_rows;
use guinea::prelude::Dispatch;
use guinea::winui::{Page, PageCx, page};
use ui::l10n::L10n;
use ui::theme::Palette;
use ui::widgets::popup_menu::PopupContent;
use ui::widgets::process_menu::{MenuCommand, MenuInputs, MenuTarget, OpenMenu, context_menu};
use windows_reactor::{Callback, View};

pub(super) struct ParticipantMenu {
    name: Arc<str>,
    image: Arc<str>,
    pub x: f64,
    pub y: f64,
    pub priority: bool,
}

impl ParticipantMenu {
    pub fn new(name: Arc<str>, image: Arc<str>, x: f64, y: f64) -> Self {
        Self {
            name,
            image,
            x,
            y,
            priority: false,
        }
    }
}

fn members(menu: &ParticipantMenu, state: &ParticipantProcesses) -> Vec<ProcessRow> {
    state.0.as_ref().map_or_else(Vec::new, |report| {
        participant_rows(report, &menu.name, &menu.image)
    })
}

fn image(menu: &ParticipantMenu) -> ProcessRow {
    ProcessRow {
        pid: 0,
        name: menu.name.clone(),
        display_name: menu.name.clone(),
        exe_path: menu.image.clone(),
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

fn pinned(menu: &ParticipantMenu, pins: &ReactiveMap<String, PinnedProcess>) -> bool {
    pins.get(&menu.name.to_string()).is_some()
}

pub(super) fn view(
    menu: &ParticipantMenu,
    state: &ParticipantProcesses,
    pins: &ReactiveMap<String, PinnedProcess>,
    l10n: &L10n,
    palette: Palette,
    on_command: Callback<MenuCommand>,
    on_dismiss: Callback<()>,
) -> PopupContent {
    let members = members(menu, state);
    let target = match members.as_slice() {
        [] => MenuTarget::Absent { image: image(menu) },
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
    menu: &ParticipantMenu,
    command: MenuCommand,
    state: &ParticipantProcesses,
    dispatch: &Dispatch,
    pins: &ReactiveMap<String, PinnedProcess>,
) {
    let command = match command {
        MenuCommand::TogglePin => {
            let name = menu.name.to_string();
            let result = if pinned(menu, pins) {
                pins.remove(&name).map(|_| ())
            } else {
                let row = members(menu, state).into_iter().next().unwrap_or_else(|| image(menu));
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
                tracing::warn!(%error, "could not update the process pin");
            }
            return;
        }
        MenuCommand::EndTask => ParticipantCommand::Group(GroupCommand::End),
        MenuCommand::Group(command) => ParticipantCommand::Group(command),
        MenuCommand::Process(command) => ParticipantCommand::Process(command),
        _ => return,
    };
    dispatch.emit(RunParticipantCommand {
        name: menu.name.clone(),
        image: menu.image.clone(),
        command,
    });
}

#[derive(Default)]
pub(super) struct ParticipantFeedback {
    content: RetainedView,
}

#[page]
impl Page for ParticipantFeedback {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let presented = cx.read::<WindowPresentationState>().0.presented;

        self.content.view(presented, || {
            let (state, dispatch) = cx.read::<ParticipantFailure>();
            let l10n = use_tr(cx);

            ui::widgets::action_failure::action_failure(state.0.as_ref(), &l10n, move || {
                dispatch.emit(DismissFailure)
            })
        })
    }
}

#[cfg(test)]
#[path = "participant_tests.rs"]
mod participant_tests;
