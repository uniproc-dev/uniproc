use std::rc::Rc;

use amethystate::{ReactiveMap, Store};
use app_contracts::features::metrics::{MemoryProcessesState, MetricsState, PresentMemoryProcesses};
use app_contracts::features::performance::Resource;
use app_contracts::features::processes::{ParticipantFailure, ParticipantProcesses, PinnedProcess};
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use guinea::feature::Install;
use guinea::prelude::Dispatch;
use guinea::winui::{Layout, LayoutCx, UpdateCx, layout};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{
    MemoryParticipants, ParticipantInteraction, PerformanceSection, ResourceProps, memory_view,
};
use ui::theme::{Palette, scheme_context};
use ui::widgets::popup_menu::popup_layer;
use ui::widgets::process_menu::MenuCommand;
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Border, Grid, PointerEventInfo, View};

use super::participant_menu::{self, ParticipantFeedback, ParticipantMenu};
use super::section::section_context;
use crate::pages::processes::open_settings;
use crate::table_events;

pub(super) struct Memory {
    overview: Rc<Chart>,
    processes: Rc<Chart>,
    content: RetainedView,
    hovered: Option<u64>,
    other_expanded: bool,
    menu: Option<ParticipantMenu>,
    pins: ReactiveMap<String, PinnedProcess>,
}

pub(super) enum MemoryMsg {
    Hover(Option<u64>),
    ToggleOther,
    OpenMenu(u64, PointerEventInfo),
    PositionMenu(PointerEventInfo),
    DismissMenu,
    RunCommand(MenuCommand),
    LeaveProcesses,
}

#[layout]
impl Layout for Memory {
    type Message = MemoryMsg;

    fn install(_cx: &Install, store: Store) -> anyhow::Result<Self> {
        Ok(Self {
            overview: Rc::default(),
            processes: Rc::default(),
            content: RetainedView::default(),
            hovered: None,
            other_expanded: false,
            menu: None,
            pins: open_settings(&store)?.pins,
        })
    }

    fn update(&mut self, message: MemoryMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            MemoryMsg::Hover(id) => self.hovered = id,
            MemoryMsg::ToggleOther => self.other_expanded = !self.other_expanded,
            MemoryMsg::OpenMenu(id, point) => {
                let (state, _) = cx.read::<MemoryProcessesState>();
                self.menu = state
                    .sample
                    .as_ref()
                    .and_then(|sample| sample.rows.iter().find(|row| row.id == id))
                    .map(|row| {
                        ParticipantMenu::new(row.name.clone(), row.image.clone(), point.x, point.y)
                    });
            }
            MemoryMsg::PositionMenu(point) => {
                if let Some(menu) = &mut self.menu {
                    menu.x = point.x;
                    menu.y = point.y;
                }
            }
            MemoryMsg::DismissMenu => self.menu = None,
            MemoryMsg::LeaveProcesses => {
                self.hovered = None;
                self.menu = None;
            }
            MemoryMsg::RunCommand(command) => {
                let Some(menu) = self.menu.as_mut() else {
                    return;
                };

                if command == MenuCommand::ShowPriority {
                    menu.priority = true;
                    return;
                }

                let (state, _) = cx.read::<ParticipantProcesses>();
                let (_, dispatch) = cx.read::<ParticipantFailure>();
                participant_menu::execute(menu, command, &state, &dispatch, &self.pins);
                self.menu = None;
            }
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let dismiss = cx.on(|()| MemoryMsg::DismissMenu);
        let bus = cx.bus();
        let close_menu = dismiss.clone();
        cx.use_effect_guard("uniproc::memory::table_events", (), move || {
            table_events::subscribe(bus, Some(close_menu), None)
        });

        let section = cx.use_context(section_context());
        let inspecting = section == PerformanceSection::Processes;
        let leave_processes = cx.on(|()| MemoryMsg::LeaveProcesses);
        cx.use_effect("uniproc::memory::section", inspecting, move || {
            if !inspecting {
                leave_processes.call(());
            }
            None
        });

        let presented = cx.read::<WindowPresentationState>().0.presented;
        self.overview.set_active(presented && !inspecting);
        self.processes.set_active(presented && inspecting);

        self.content.view(presented, || {
            let (metrics, _) = cx.read::<MetricsState>();
            let (settings, _) = cx.read::<SettingsState>();
            let memory = inspecting.then(|| {
                let (state, dispatch) = cx.read::<MemoryProcessesState>();
                cx.use_effect_guard("uniproc::memory::demand", (), move || {
                    dispatch.emit(PresentMemoryProcesses(true));
                    MemoryDemand(dispatch)
                });
                state
            });
            let l10n = use_tr(cx);
            let scheme = cx.use_context(scheme_context());
            let palette = Palette::of(scheme);

            let content = memory_view(
                &ResourceProps {
                    state: &metrics.performance,
                    metrics: &metrics,
                    selected: Resource::Memory,
                    l10n: &l10n,
                    scheme,
                    palette,
                    units: settings.units.bytes,
                    cadence_ms: settings.update_interval_ms,
                    show_temperature_values: settings.show_temperature_values,
                },
                memory.as_deref().map(|state| MemoryParticipants {
                    state,
                    interaction: ParticipantInteraction {
                        hovered: self.hovered,
                        hover: cx.on(MemoryMsg::Hover),
                        context: cx.on(|(id, point)| MemoryMsg::OpenMenu(id, point)),
                    },
                    other_expanded: self.other_expanded,
                    toggle_other: cx.on(|()| MemoryMsg::ToggleOther),
                }),
                if inspecting {
                    &self.processes
                } else {
                    &self.overview
                },
            );

            if !inspecting {
                return content;
            }

            let menu = self.menu.as_ref().map(|menu| {
                let (state, _) = cx.read::<ParticipantProcesses>();
                participant_menu::view(
                    menu,
                    &state,
                    &self.pins,
                    &l10n,
                    palette,
                    cx.on(MemoryMsg::RunCommand),
                    dismiss,
                )
            });
            let position = cx.on(MemoryMsg::PositionMenu);

            Border::new()
                .on_pointer_pressed(move |point: PointerEventInfo| {
                    if point.is_right_button_pressed {
                        position.call(point);
                    }
                })
                .content(Grid::new().children((
                    content,
                    popup_layer(menu),
                    cx.mount::<ParticipantFeedback>(&()),
                )))
                .into()
        })
    }
}

struct MemoryDemand(Dispatch);

impl Drop for MemoryDemand {
    fn drop(&mut self) {
        self.0.emit(PresentMemoryProcesses(false));
    }
}
