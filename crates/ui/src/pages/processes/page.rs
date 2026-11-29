use crate::widgets::service_menu::ServiceMenuCommand;
use crate::widgets::table::RowCache;
use crate::widgets::table_cell::Highlight;
use context::IconCache;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use windows_reactor::Color;
use windows_reactor::Context;

use crate::widgets::table::{Look, Reordered, Resized, SortState, table};
use amethystate::{Field, ReactiveMap};
use app_contracts::features::agents::AgentConnectionState;
use app_contracts::features::compact::ProcessTableProfile;
use app_contracts::features::processes::{
    ColumnConfig, Deselect, GroupCommand, PinnedProcess, ProcessCategory, ProcessColumn,
    ProcessRow, ProcessView, ProcessesState, RunGroupCommand, RunImageCommand, RunNewTask,
    RunProcessCommand, RunProcessesCommand, RunWindowCommand, SelectMany, Sort, StatusIcons,
    Terminate,
};
use app_contracts::features::services::{self, ServicesState};
use app_contracts::features::settings::Units;
use guicons::icon;
use guinea::prelude::{Dispatch, Load};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Callback, Grid, GridLength, Orientation, PointerEventInfo, StackPanel, Thickness,
    VerticalAlignment, View,
};

use super::components::column_layout::ColumnLayout;
use super::components::columns::{CellsCache, ColumnInputs, NameCellActions, build_columns};
use super::components::grouping::{
    Child, DisplayRow, Grouping, GroupsCache, Held, Order, Pins, SectionId, SectionOrder,
    Selection, ViewState, WslRow, ancestor_pids, environment_key, flatten_for_mode,
    group_member_ids, group_members, highlight, highlight_many, keep_group_place, keep_many_places,
    keep_member_place, resolve_selections,
};
use super::components::overlay::disconnected_overlay;
use super::components::search;
use super::components::section_drag::{self, Grab, Placement, SectionGesture};
use super::components::selection::SelectionSet;
use super::components::status::{StatusCounts, status_bar};
use super::marks::ProcessesMark;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, size, space};
use crate::widgets::button::{command_button, command_divider, icon_button};
use crate::widgets::card::card;
use crate::widgets::list_search::{ListSearch, Search, SearchField, no_matches};
use crate::widgets::page::{PageMark, loading};
use crate::widgets::process_menu::{MenuCommand, MenuInputs, MenuTarget, OpenMenu, context_menu};
use crate::widgets::selection::SelectionMark;
use crate::widgets::text::{page_heading, text};

#[cfg(test)]
#[path = "interaction_tests.rs"]
mod interaction_tests;

#[derive(Clone)]
pub struct ProcessesSettingsMaps {
    pub profile: ProcessTableProfile,
    pub columns: ReactiveMap<String, ColumnConfig>,
    pub column_order: ReactiveMap<String, u32>,
    pub collapsed_sections: ReactiveMap<String, bool>,
    pub group_by_type: Field<bool>,
    pub view_mode: Field<ProcessView>,
    pub memory_as_percent: Field<bool>,
    pub status_icons: Field<StatusIcons>,
    pub pins: ReactiveMap<String, PinnedProcess>,
    pub section_order: ReactiveMap<String, u32>,
}

#[derive(Clone)]
pub enum ProcessesMsg {
    ReloadSettings,
    Resized(Resized),
    Reordered(Reordered),
    ToggleGroup(String),
    ToggleProcess(u32),
    ToggleSection(SectionId),
    Section(SectionGesture),
    TogglePin(Arc<str>, PinnedProcess),
    SelectGroup(Option<u32>),
    Selection(SelectionSet),
    ClearSelection,
    Pointer(PointerEventInfo),
    Pins(Vec<(Arc<str>, PinnedProcess)>, bool),
    MenuAnchor { x: f64, y: f64 },
    MenuFor(Option<MenuTarget>),
    MenuPriority,
    MenuDismiss,
    ColumnMenu,
    ToggleColumn(ProcessColumn),
}

enum Press {
    Toggle(SectionId),
    Expand(String),
    Select(Selection),
    Nothing,
}

impl Press {
    fn of(d: &DisplayRow) -> Self {
        match (&d.section, &d.wsl) {
            (Some(section), _) => Self::Toggle(section.id),
            (None, Some(WslRow::Environment { pid_ns, .. })) => {
                Self::Expand(environment_key(*pid_ns))
            }
            (None, Some(WslRow::Process { global_pid })) => {
                Self::Select(Selection::Linux(*global_pid))
            }
            (None, None) if d.absent => Self::Nothing,
            (None, None) if d.has_children && !d.tree && d.depth == 1 => {
                Self::Select(Selection::Group(d.row.pid))
            }
            (None, None) => Self::Select(Selection::Process(d.row.pid)),
        }
    }
}

fn menu_target(d: &DisplayRow) -> Option<MenuTarget> {
    if d.section.is_some() || d.wsl.is_some() {
        return None;
    }

    if d.absent {
        return Some(MenuTarget::Absent {
            image: d.row.clone(),
        });
    }

    match &d.child {
        Some(Child::Window(window)) => Some(MenuTarget::Window {
            window: window.clone(),
        }),
        Some(Child::Service(service)) => Some(MenuTarget::Service {
            name: service.name.clone(),
        }),
        Some(Child::Console) | None if d.has_children && !d.tree => Some(MenuTarget::Group {
            leader: d.row.clone(),
        }),
        Some(Child::Console) | None => Some(MenuTarget::Process(d.row.clone())),
    }
}

fn end_task_control(
    l10n: &L10n,
    tree: Option<&[u32]>,
    multiple: bool,
    live_row_can_end: bool,
) -> (String, bool) {
    match tree {
        Some(pids) if multiple => (l10n.processes_end_selected_tasks(), !pids.is_empty()),
        Some(pids) => (l10n.processes_end_tree_tasks(), !pids.is_empty()),
        None => (l10n.processes_end_task(), live_row_can_end),
    }
}

fn selected_spans(rows: &[DisplayRow]) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut at = 0;

    while at < rows.len() {
        if rows[at].highlight.is_none() {
            at += 1;
            continue;
        }

        let start = at;

        while at < rows.len() && rows[at].highlight.is_some() {
            at += 1;
        }

        spans.push(start..at);
    }
    spans
}

pub struct ProcessesPage {
    expanded_groups: HashSet<String>,
    expanded_processes: HashSet<u32>,
    collapsed_sections: Option<ReactiveMap<String, bool>>,
    pins: Option<ReactiveMap<String, PinnedProcess>>,
    memory_as_percent: bool,
    status_icons: StatusIcons,
    by_type: bool,
    mode: ProcessView,
    layout: ColumnLayout,
    groups: RefCell<GroupsCache>,
    row_cache: RefCell<RowCache<DisplayRow>>,
    cells_cache: RefCell<CellsCache>,
    kept_place: Cell<Option<(u32, usize)>>,
    kept_member: Cell<Option<(u32, usize)>>,
    selected_group: Option<u32>,
    selection: SelectionSet,
    pointer: Rc<Cell<PointerEventInfo>>,
    places: RefCell<HashMap<u32, (usize, usize)>>,
    held_many: RefCell<HashMap<Selection, Held>>,
    selected_rows: RefCell<Vec<ProcessRow>>,
    selected_group_size: Cell<Option<usize>>,
    selected_multiple: Cell<bool>,
    selected_count: Cell<usize>,
    held: RefCell<Held>,
    icons: Rc<IconCache>,
    menu_anchor: Option<(f64, f64)>,
    pending_menu: Option<MenuTarget>,
    menu: Option<OpenMenu>,
    section_order: SectionOrder,
    section_ranks: Option<ReactiveMap<String, u32>>,
    grab: Option<Grab>,
    placement: Cell<Option<Placement>>,
    dropped: Option<SectionId>,
}

impl Default for ProcessesPage {
    fn default() -> Self {
        Self::new(None)
    }
}

fn enabled_keys(map: Option<&ReactiveMap<String, bool>>) -> Vec<String> {
    map.map(|map| {
        map.entries()
            .filter(|(_, on)| *on)
            .map(|(key, _)| key)
            .collect()
    })
    .unwrap_or_default()
}

fn toggle_key(map: Option<&ReactiveMap<String, bool>>, key: String) {
    let Some(map) = map else {
        return;
    };

    if map.get(&key).unwrap_or(false) {
        if let Err(err) = map.remove(&key) {
            tracing::warn!(?err, %key, "could not open the section again");
        }
    } else {
        if let Err(err) = map.insert(key.clone(), &true) {
            tracing::warn!(?err, %key, "could not keep the section collapsed");
        }
    }
}

fn toggle_pin(map: Option<&ReactiveMap<String, PinnedProcess>>, name: String, pin: PinnedProcess) {
    let Some(map) = map else {
        return;
    };

    if map.get(&name).is_some() {
        if let Err(err) = map.remove(&name) {
            tracing::warn!(?err, %name, "could not unpin the process");
        }
    } else {
        if let Err(err) = map.insert(name.clone(), &pin) {
            tracing::warn!(?err, %name, "could not pin the process");
        }
    }
}

impl ProcessesPage {
    pub fn reload_settings(&mut self, settings: ProcessesSettingsMaps) {
        self.layout = ColumnLayout::for_profile(
            Some(settings.columns),
            Some(settings.column_order),
            settings.profile,
        );
        self.memory_as_percent = settings.memory_as_percent.get();
        self.status_icons = settings.status_icons.get();
        self.section_order = SectionOrder::kept(Some(&settings.section_order));

        let mode = settings.view_mode.get();
        if self.mode != mode {
            self.change_view_mode(mode);
        }

        let by_type = settings.group_by_type.get();
        if self.by_type != by_type {
            self.by_type = by_type;
            self.reveal_selection();
        }
    }

    fn change_view_mode(&mut self, mode: ProcessView) {
        self.mode = mode;
        self.menu = None;
        self.selected_group = None;
        self.selection = self.selection.individuals();

        if mode == ProcessView::Tree {
            self.expanded_processes
                .extend(self.groups.borrow().ancestors(&self.selection.pids()));
        } else if mode == ProcessView::Apps {
            self.expanded_groups.extend(
                self.selected_rows
                    .borrow()
                    .iter()
                    .map(|row| row.name.to_string()),
            );
        }

        *self.held.borrow_mut() = Held::default();
        self.kept_place.set(None);
        self.kept_member.set(None);
        self.places.borrow_mut().clear();
        self.held_many.borrow_mut().clear();
    }

    pub fn needs_services(&self) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|menu| matches!(menu.target, MenuTarget::Service { .. }))
    }

    pub fn new(settings: Option<ProcessesSettingsMaps>) -> Self {
        let profile = settings
            .as_ref()
            .map_or(ProcessTableProfile::Full, |maps| maps.profile);
        let mode = settings.as_ref().map_or(ProcessView::Apps, |maps| maps.view_mode.get());
        let by_type = settings.as_ref().is_none_or(|maps| maps.group_by_type.get());
        let memory_as_percent = settings
            .as_ref()
            .is_some_and(|maps| maps.memory_as_percent.get());
        let status_icons = settings.as_ref().map_or_else(StatusIcons::default, |maps| {
            maps.status_icons.get()
        });
        let (columns, column_order, collapsed_sections, pins, section_ranks) =
            match settings {
                Some(maps) => (
                    Some(maps.columns),
                    Some(maps.column_order),
                    Some(maps.collapsed_sections),
                    Some(maps.pins),
                    Some(maps.section_order),
                ),
                None => (None, None, None, None, None),
            };

        let section_order = SectionOrder::kept(section_ranks.as_ref());

        Self {
            expanded_groups: HashSet::new(),
            expanded_processes: HashSet::new(),
            collapsed_sections,
            pins,
            memory_as_percent,
            status_icons,
            by_type,
            mode,
            layout: ColumnLayout::for_profile(columns, column_order, profile),
            groups: RefCell::new(GroupsCache::empty()),
            row_cache: RefCell::default(),
            cells_cache: RefCell::default(),
            kept_place: Cell::new(None),
            kept_member: Cell::new(None),
            selected_group: None,
            selection: SelectionSet::default(),
            pointer: Rc::new(Cell::new(PointerEventInfo::default())),
            places: RefCell::new(HashMap::new()),
            held_many: RefCell::new(HashMap::new()),
            selected_rows: RefCell::new(Vec::new()),
            selected_group_size: Cell::new(None),
            selected_multiple: Cell::new(false),
            selected_count: Cell::new(0),
            held: RefCell::new(Held::default()),
            icons: Rc::new(IconCache::new()),
            menu_anchor: None,
            pending_menu: None,
            menu: None,
            section_order,
            section_ranks,
            grab: None,
            placement: Cell::new(None),
            dropped: None,
        }
    }

    fn section_gesture(&mut self, gesture: SectionGesture) {
        match gesture {
            SectionGesture::Grab {
                section,
                at,
                offset,
            } => {
                self.dropped = None;
                self.grab = Some(Grab::new(section, at, offset));
            }
            SectionGesture::Move { at } => {
                if let Some(grab) = &mut self.grab {
                    grab.follow(at);
                }
            }
            SectionGesture::Release => {
                let Some(grab) = self.grab.take() else {
                    return;
                };

                if !grab.moved() {
                    return;
                }

                self.dropped = Some(grab.section);

                if let Some(placement) = self.placement.take() {
                    self.move_section(grab.section, placement);
                }
            }
            SectionGesture::Lost => {
                if let Some(grab) = &mut self.grab {
                    grab.let_go();
                }
            }
        }
    }

    fn move_section(&mut self, section: SectionId, placement: Placement) {
        self.section_order = self.section_order.moved(section, placement.before);

        if let Some(ranks) = &self.section_ranks {
            self.section_order.store(ranks);
        }
    }

    fn reveal_selection(&mut self) {
        if self.mode == ProcessView::Tree {
            self.expanded_processes
                .extend(self.groups.borrow().ancestors(&self.selection.pids()));
        }
    }

    pub fn update(&mut self, message: ProcessesMsg) {
        match message {
            ProcessesMsg::ReloadSettings => {}
            ProcessesMsg::Resized(drag) => self.layout.resize(drag),
            ProcessesMsg::Reordered(moved) => self.layout.reorder(moved),
            ProcessesMsg::ToggleGroup(name) => {
                if !self.expanded_groups.remove(&name) {
                    self.expanded_groups.insert(name);
                }
            }
            ProcessesMsg::ToggleProcess(pid) => {
                if !self.expanded_processes.remove(&pid) {
                    self.expanded_processes.insert(pid);
                }
            }
            ProcessesMsg::ToggleSection(section) => {
                let dropped = self.dropped.take() == Some(section);

                if self.menu_anchor.take().is_none() && !dropped {
                    toggle_key(self.collapsed_sections.as_ref(), section.id().to_string())
                }
            }
            ProcessesMsg::Section(gesture) => self.section_gesture(gesture),
            ProcessesMsg::TogglePin(name, pin) => {
                toggle_pin(self.pins.as_ref(), name.to_string(), pin);
                self.reveal_selection();
            }
            ProcessesMsg::Selection(selection) => self.selection = selection,
            ProcessesMsg::Pointer(pointer) => {
                self.pointer.set(pointer);
                self.update(if pointer.is_right_button_pressed {
                    ProcessesMsg::MenuAnchor {
                        x: pointer.x,
                        y: pointer.y,
                    }
                } else {
                    ProcessesMsg::MenuDismiss
                });
            }
            ProcessesMsg::ClearSelection => {
                self.selection = SelectionSet::default();
                self.selected_group = None;
            }
            ProcessesMsg::Pins(pins, enabled) => {
                if let Some(map) = &self.pins {
                    for (name, pin) in pins {
                        let result = if enabled {
                            map.insert(name.to_string(), &pin)
                        } else {
                            map.remove(&name.to_string()).map(|_| ())
                        };

                        if let Err(err) = result {
                            tracing::warn!(?err, %name, "could not update the process pin");
                        }
                    }
                }

                self.reveal_selection();
            }
            ProcessesMsg::SelectGroup(pid) => self.selected_group = pid,
            ProcessesMsg::MenuAnchor { x, y } => {
                self.menu_anchor = Some((x, y));
                self.menu = self
                    .pending_menu
                    .take()
                    .map(|target| OpenMenu::at(x, y, target));
            }
            ProcessesMsg::MenuFor(target) => {
                if let Some((x, y)) = self.menu_anchor.take() {
                    self.menu = target.map(|target| OpenMenu::at(x, y, target));
                }
            }
            ProcessesMsg::MenuPriority => {
                if let Some(menu) = &mut self.menu {
                    menu.priority = true;
                }
            }
            ProcessesMsg::MenuDismiss => {
                self.menu_anchor = None;
                self.pending_menu = None;
                self.menu = None;
            }
            ProcessesMsg::ColumnMenu => self.pending_menu = Some(MenuTarget::Columns),
            ProcessesMsg::ToggleColumn(column) => self.layout.toggle(column),
        }
    }

    #[tracing::instrument(skip_all, level = "trace", name = "processes_probe.view")]
    pub fn view(
        &self,
        state: &ProcessesState,
        dispatch: &Dispatch,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<ProcessesMsg>,
        open_settings: Callback<()>,
        units: Units,
        services: &ServicesState,
        service_dispatch: &Dispatch,
        content_only: bool,
        list_search: &ListSearch,
    ) -> View {
        self.selected_group_size.set(None);
        self.selected_multiple.set(false);
        let search = Search::new(&list_search.query);
        let body = match &state.rows {
            Load::Ready(rows) => self.table(
                state,
                rows,
                dispatch,
                l10n,
                palette,
                forward.clone(),
                open_settings.clone(),
                units,
                services,
                service_dispatch,
                content_only,
                search.as_ref(),
                list_search.field.as_ref(),
            ),
            Load::Failed(err) => text(l10n.processes_failed(err.to_string())).into(),
            _ => loading(),
        };

        let body: View = if matches!(state.agent_state, AgentConnectionState::Connected) {
            body
        } else {
            Grid::new()
                .rows([GridLength::Star(1.0)])
                .children((body, disconnected_overlay(l10n, palette, state.agent_state)))
                .into()
        };

        if content_only {
            return body;
        }

        let live = state.selected.and_then(|pid| {
            state.rows().iter().find(|row| {
                row.pid == pid && search.as_ref().is_none_or(|query| search::matches(row, query))
            })
        });
        let selected_label = if self.selected_multiple.get() {
            l10n.processes_selected_many(self.selected_count.get() as i64)
        } else {
            match (live, self.selected_group_size.get()) {
                (Some(row), Some(count)) => {
                    l10n.processes_selected_group(row.name.to_string(), count as i64)
                }
                (Some(row), None) => l10n.processes_selected(row.name.to_string(), row.pid as i64),
                (None, _) => state
                    .selected
                    .and_then(|pid| {
                        self.held.borrow().row(pid).map(|r| {
                            l10n.processes_selected_exited(r.name.to_string(), r.pid as i64)
                        })
                    })
                    .or_else(|| {
                        let (environment, linux) = state.linux_process(state.selected_linux?)?;
                        let environment = if environment.name.is_empty() {
                            l10n.processes_wsl_namespace(environment.pid_ns.to_string())
                        } else {
                            environment.name.to_string()
                        };

                        Some(l10n.processes_selected_linux(
                            linux.row.name.to_string(),
                            linux.row.pid as i64,
                            environment,
                        ))
                    })
                    .unwrap_or_default(),
            }
        };

        let tree: Option<Vec<u32>> = if self.selected_multiple.get() {
            Some(
                self.selected_rows
                    .borrow()
                    .iter()
                    .filter(|row| {
                        row.takes_actions() && state.rows().iter().any(|live| live.pid == row.pid)
                    })
                    .map(|row| row.pid)
                    .collect(),
            )
        } else {
            self.selected_group_size.get().map(|_| {
                self.held
                    .borrow()
                    .rows()
                    .iter()
                    .filter(|row| {
                        row.takes_actions() && state.rows().iter().any(|live| live.pid == row.pid)
                    })
                    .map(|row| row.pid)
                    .collect()
            })
        };

        let (end_label, end_enabled) = end_task_control(
            l10n,
            tree.as_deref(),
            self.selected_multiple.get(),
            live.is_some_and(ProcessRow::takes_actions),
        );

        let terminate = dispatch.clone();
        let end = move || match &tree {
            Some(pids) => terminate.emit(RunGroupCommand {
                pids: pids.clone(),
                command: GroupCommand::End,
            }),
            None => terminate.emit(Terminate),
        };

        let run_new_task = dispatch.clone();
        let header = Grid::new()
            .columns([
                GridLength::Auto,
                GridLength::Star(1.0),
                GridLength::Auto,
                GridLength::Auto,
                GridLength::Auto,
                GridLength::Auto,
            ])
            .children((
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(space::Header)
                    .grid_column(0)
                    .children((
                        page_heading(l10n.processes_title())
                            .vertical_alignment(VerticalAlignment::Center),
                        text(selected_label)
                            .foreground(palette.secondary_text)
                            .vertical_alignment(VerticalAlignment::Center),
                    )),
                Border::new().grid_column(2).content(command_button(
                    ProcessesMark::RunNewTask,
                    l10n.processes_run_new_task(),
                    Some(icon!(new_task).size(size::CommandIcon).build_element()),
                    true,
                    move || run_new_task.emit(RunNewTask),
                )),
                command_divider(palette).grid_column(3),
                Border::new()
                    .mark(SelectionMark::Keeper)
                    .grid_column(4)
                    .content(command_button(
                        ProcessesMark::EndTask,
                        end_label,
                        Some(icon!(prohibited).size(size::CommandIcon).build_element()),
                        end_enabled,
                        end,
                    )),
                Border::new().grid_column(5).content(icon_button(
                    ProcessesMark::OpenSettings,
                    icon!(more_horizontal)
                        .size(size::CommandIcon)
                        .build_element(),
                    move || {
                        open_settings.call(());
                    },
                )),
            ));

        Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
            .row_spacing(space::Compact)
            .margin(Thickness::new(
                0.0,
                space::Compact,
                space::Control,
                space::Control,
            ))
            .children((
                Border::new().mark(PageMark::Header).content(header),
                Border::new().grid_row(1).content(body),
                card()
                    .mark(PageMark::Status)
                    .grid_row(2)
                    .padding(Thickness::xy(space::Header, space::Compact))
                    .content(Self::status(state, l10n, palette)),
            ))
            .into()
    }

    fn status(state: &ProcessesState, l10n: &L10n, palette: Palette) -> View {
        let of = |wanted: &[ProcessCategory]| {
            state
                .rows()
                .iter()
                .filter(|row| wanted.contains(&row.category))
                .count()
        };

        let counts = StatusCounts {
            apps: of(&[ProcessCategory::App]),
            background: of(&[
                ProcessCategory::BackgroundThirdParty,
                ProcessCategory::BackgroundMicrosoft,
            ]),
            services: of(&[ProcessCategory::WindowsService]),
            kernel: of(&[ProcessCategory::WindowsKernel]),
            linux: state
                .wsl
                .iter()
                .map(|environment| environment.processes.len())
                .sum(),
        };

        status_bar(&counts, l10n, palette)
    }

    #[tracing::instrument(skip_all, level = "trace", name = "processes_probe.table")]
    fn table(
        &self,
        state: &ProcessesState,
        rows: &Rc<[ProcessRow]>,
        dispatch: &Dispatch,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<ProcessesMsg>,
        open_settings: Callback<()>,
        units: Units,
        services: &ServicesState,
        service_dispatch: &Dispatch,
        content_only: bool,
        search: Option<&Search>,
        search_field: Option<&SearchField>,
    ) -> View {
        let collapsed_sections: HashSet<SectionId> = enabled_keys(self.collapsed_sections.as_ref())
            .iter()
            .filter_map(|id| SectionId::from_id(id))
            .collect();
        let mut pins: Pins = self
            .pins
            .as_ref()
            .map(|map| {
                map.entries()
                    .map(|(name, pin)| (Arc::from(name), pin))
                    .collect()
            })
            .unwrap_or_default();

        let matches = search
            .map(|query| search::Matches::collect(query, rows, &state.wsl, &mut pins));
        let (visible_processes, visible_wsl) = matches.as_ref().map_or(
            (rows, &state.wsl),
            |matches| (&matches.processes, &matches.wsl),
        );

        let order = Order {
            column: state.sort_column,
            descending: state.descending,
        };

        let selection = state
            .selected
            .map(|pid| {
                if self.selected_group == Some(pid) {
                    Selection::Group(pid)
                } else {
                    Selection::Process(pid)
                }
            })
            .or(state.selected_linux.map(Selection::Linux));
        let active = if (state.selected.is_some() || state.selected_linux.is_some())
            && self.selection.pids() == state.selected_pids
            && self.selection.linux_pids() == state.selected_linux_pids
        {
            self.selection.clone()
        } else {
            selection
                .map(|key| SelectionSet::single(key, state.selected_pids.clone()))
                .unwrap_or_default()
        };

        let keys: HashSet<_> = active.entries.iter().map(|(key, _)| *key).collect();
        let mut exited_rows = self.held.borrow().exited(selection, rows);
        let mut seen: HashSet<_> = exited_rows.iter().map(|row| row.pid).collect();

        for (key, held) in self
            .held_many
            .borrow()
            .iter()
            .filter(|(key, _)| keys.contains(key))
        {
            exited_rows.extend(
                held.exited(Some(*key), rows)
                    .into_iter()
                    .filter(|row| seen.insert(row.pid)),
            );
        }

        if !exited_rows.is_empty() {
            let selected_pids: HashSet<_> = state.selected_pids.iter().copied().collect();
            exited_rows.retain(|row| selected_pids.contains(&row.pid));
        }
        if let Some(search) = search {
            exited_rows.retain(|row| search::matches(row, search));
        }

        let kept = self.held.borrow().section(selection);
        let exited: HashSet<u32> = exited_rows.iter().map(|row| row.pid).collect();
        let (display_rows, members, choices, active) = {
            let mut groups = self.groups.borrow_mut();
            let sections = groups.get_mode(
                visible_processes,
                &exited_rows,
                Grouping {
                    selected: state.selected,
                    kept,
                    order: &order,
                    by_type: self.by_type,
                    pins: &pins,
                    wsl: visible_wsl,
                    section_order: &self.section_order,
                },
                self.mode,
            );

            if self.mode == ProcessView::Tree || active.entries.len() > 1 {
                let mut stationary = active.pids();

                if self.mode == ProcessView::Tree {
                    stationary.extend(ancestor_pids(rows, &stationary));
                }

                keep_many_places(sections, &stationary, &mut self.places.borrow_mut());
            } else {
                self.places.borrow_mut().clear();
            }

            if self.mode != ProcessView::Tree && active.entries.len() <= 1 {
                self.kept_place.set(keep_group_place(
                    sections,
                    state.selected,
                    self.kept_place.get(),
                ));
            }

            if self.mode != ProcessView::Tree && active.entries.len() <= 1 {
                self.kept_member.set(keep_member_place(
                    sections,
                    state
                        .selected
                        .filter(|pid| self.selected_group != Some(*pid)),
                    self.kept_member.get(),
                ));
            }

            self.held.borrow_mut().hold(sections, selection);
            let mut display_rows = flatten_for_mode(
                sections,
                &ViewState {
                    groups: &self.expanded_groups,
                    processes: &self.expanded_processes,
                    collapsed_sections: &collapsed_sections,
                    exited: &exited,
                },
                self.mode,
            );

            let mut active = active;
            let mut held_many = self.held_many.borrow_mut();
            held_many.retain(|key, _| keys.contains(key));
            let mut resolved = resolve_selections(sections, &keys);
            let mut selected = Vec::new();
            let mut seen = HashSet::new();

            for (key, pids) in &mut active.entries {
                let (section, members) = resolved
                    .remove(key)
                    .map(|(section, rows)| (Some(section), rows))
                    .unwrap_or_default();
                *pids = members.iter().map(|row| row.pid).collect();
                selected.extend(members.iter().filter(|row| seen.insert(row.pid)).cloned());
                held_many
                    .entry(*key)
                    .or_default()
                    .hold_rows(*key, section, members);
            }

            if keys.len() == 1 {
                highlight(&mut display_rows, keys.iter().next().copied());
            } else {
                highlight_many(&mut display_rows, &keys);
            }

            self.selected_multiple.set(active.entries.len() > 1);
            self.selected_count
                .set(selected.len() + active.linux_pids().len());
            *self.selected_rows.borrow_mut() = selected;
            let spans = selected_spans(&display_rows);

            for span in spans {
                let end = span.end;

                for at in span.clone() {
                    display_rows[at].highlight = Some(Highlight {
                        top: at == span.start,
                        bottom: at + 1 == end,
                    });
                }
            }

            let group_ids = group_member_ids(sections);
            let choices = display_rows
                .iter()
                .filter_map(|row| match Press::of(row) {
                    Press::Select(key) => Some((
                        key,
                        match key {
                            Selection::Process(pid) => vec![pid],
                            Selection::Group(pid) => group_ids
                                .get(&pid)
                                .map(|pids| pids.to_vec())
                                .unwrap_or_else(|| vec![pid]),
                            Selection::Linux(_) => Vec::new(),
                        },
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let placement = self
                .grab
                .and_then(|grab| section_drag::placement(&display_rows, &grab));
            self.placement.set(placement);

            if let Some(grab) = &self.grab {
                section_drag::mark(&mut display_rows, grab, placement);
            }

            let members = match self.menu.as_ref().map(|menu| &menu.target) {
                Some(MenuTarget::Many) => self.selected_rows.borrow().clone(),
                Some(MenuTarget::Group { leader }) => group_members(sections, leader.pid),
                _ => Vec::new(),
            };
            (display_rows, members, choices, active)
        };

        if let Some(Selection::Group(pid)) = selection {
            self.selected_group_size.set(
                display_rows
                    .iter()
                    .find(|d| d.has_children && d.section.is_none() && d.row.pid == pid)
                    .map(|d| d.group_size),
            );
        }

        let toggle_forward = forward.clone();
        let process_forward = forward.clone();
        let gesture_forward = forward.clone();

        let actions = NameCellActions {
            icons: self.icons.clone(),
            status_icons: self.status_icons,
            toggle_group: Callback::new(move |name: String| {
                toggle_forward.call(ProcessesMsg::ToggleGroup(name));
            }),
            toggle_process: Callback::new(move |pid: u32| {
                process_forward.call(ProcessesMsg::ToggleProcess(pid));
            }),
            section_gesture: Callback::new(move |gesture: SectionGesture| {
                gesture_forward.call(ProcessesMsg::Section(gesture));
            }),
        };

        let spans = selected_spans(&display_rows);
        let presses: Vec<Press> = display_rows.iter().map(Press::of).collect();
        let targets: Vec<Option<MenuTarget>> = display_rows.iter().map(menu_target).collect();
        let select = dispatch.clone();
        let press_forward = forward.clone();
        let pointer = self.pointer.clone();
        let right_menu = self.menu_anchor.is_some();
        let focus = search_field.cloned();
        let on_press = Callback::new(move |at: Option<usize>| {
            if at.is_none() {
                press_forward.call(ProcessesMsg::ClearSelection);
                press_forward.call(ProcessesMsg::SelectGroup(None));
                select.emit(Deselect);

                if let Some(field) = &focus {
                    let _ = field.request_focus();
                }
            }

            let mut many = false;

            match at.and_then(|at| presses.get(at)) {
                Some(Press::Toggle(category)) => {
                    press_forward.call(ProcessesMsg::ToggleSection(*category));
                }
                Some(Press::Expand(key)) => {
                    press_forward.call(ProcessesMsg::ToggleGroup(key.clone()));
                }
                Some(Press::Select(selection)) => {
                    let event = pointer.take();
                    let next = active.pick(
                        *selection,
                        &choices,
                        event.modifiers,
                        event.is_right_button_pressed || right_menu,
                    );

                    let primary = next.primary().and_then(|key| match key {
                        Selection::Group(pid) | Selection::Process(pid) => Some(pid),
                        Selection::Linux(_) => None,
                    });

                    let group = match next.primary() {
                        Some(Selection::Group(pid)) => Some(pid),
                        _ => None,
                    };
                    many = next.entries.len() > 1;
                    press_forward.call(ProcessesMsg::SelectGroup(group));
                    let primary_linux = match next.primary() {
                        Some(Selection::Linux(pid)) => Some(pid),
                        _ => None,
                    };

                    select.emit(SelectMany {
                        pids: next.pids(),
                        primary,
                        linux_pids: next.linux_pids(),
                        primary_linux,
                    });

                    press_forward.call(ProcessesMsg::Selection(next));
                }
                Some(Press::Nothing) | None => {}
            }

            let target = at
                .and_then(|at| targets.get(at))
                .cloned()
                .flatten()
                .map(|target| {
                    if many {
                        MenuTarget::Many
                    } else {
                        target
                    }
                });

            press_forward.call(ProcessesMsg::MenuFor(target));
        });

        let pointer_forward = forward.clone();
        let on_pointer_pressed = Callback::new(move |pointer: PointerEventInfo| {
            pointer_forward.call(ProcessesMsg::Pointer(pointer));
        });

        let menu = self.menu.as_ref().map(|menu| {
            let service_dispatch = service_dispatch.clone();
            let service_name = match &menu.target {
                MenuTarget::Service { name } => Some(name.clone()),
                _ => None,
            };

            let command_dispatch = dispatch.clone();
            let command_forward = forward.clone();
            let dismiss_forward = forward.clone();
            let pin = menu.target.pin();
            let batch = matches!(menu.target, MenuTarget::Many | MenuTarget::Group { .. });
            let mut batch_pins = Vec::new();
            let mut names = HashSet::new();

            for row in &members {
                if names.insert(row.name.clone()) {
                    if let Some(pin) = MenuTarget::Process(row.clone()).pin() {
                        batch_pins.push(pin);
                    }
                }
            }

            let pinned = if batch {
                !batch_pins.is_empty() && batch_pins.iter().all(|(name, _)| pins.contains_key(name))
            } else {
                pin.as_ref()
                    .is_some_and(|(name, _)| pins.contains_key(name))
            };

            let image = menu
                .target
                .image()
                .map(|image| (image.exe_path.to_string(), image.name.to_string()));
            let group: Vec<u32> = members.iter().map(|row| row.pid).collect();

            context_menu(
                menu,
                MenuInputs {
                    services,
                    l10n,
                    palette,
                    pinned,
                    members: &members,
                    columns: self
                        .layout
                        .columns()
                        .iter()
                        .map(|c| (c.column, c.visible))
                        .collect(),
                    on_command: Callback::new(move |command: MenuCommand| {
                        match command {
                            MenuCommand::TogglePin => {
                                if batch {
                                    command_forward
                                        .call(ProcessesMsg::Pins(batch_pins.clone(), !pinned));
                                } else if let Some((name, pin)) = pin.clone() {
                                    command_forward.call(ProcessesMsg::TogglePin(name, pin));
                                }
                            }
                            MenuCommand::EndTask => command_dispatch.emit(Terminate),
                            MenuCommand::Group(command) => command_dispatch.emit(RunGroupCommand {
                                pids: group.clone(),
                                command,
                            }),
                            MenuCommand::ShowPriority => {
                                command_forward.call(ProcessesMsg::MenuPriority);
                                return;
                            }
                            MenuCommand::Process(command) if batch => {
                                command_dispatch.emit(RunProcessesCommand {
                                    pids: group.clone(),
                                    command,
                                })
                            }
                            MenuCommand::Process(command) => match image.clone() {
                                Some((exe_path, name)) => command_dispatch.emit(RunImageCommand {
                                    command,
                                    exe_path,
                                    name,
                                }),
                                None => command_dispatch.emit(RunProcessCommand(command)),
                            },
                            MenuCommand::Window { handle, command } => {
                                command_dispatch.emit(RunWindowCommand { handle, command })
                            }
                            MenuCommand::Service(command) => {
                                if let Some(name) = &service_name {
                                    match command {
                                        ServiceMenuCommand::Action(kind) => {
                                            service_dispatch
                                                .emit(services::Select(name.to_string()));
                                            service_dispatch.emit(services::Command(kind));
                                        }
                                        ServiceMenuCommand::Properties => {
                                            service_dispatch
                                                .emit(services::FileProperties(name.to_string()));
                                        }
                                    }
                                }
                            }
                            MenuCommand::ToggleColumn(column) => {
                                command_forward.call(ProcessesMsg::ToggleColumn(column));
                            }
                            MenuCommand::OpenSettings => {
                                open_settings.call(());
                            }
                        }

                        command_forward.call(ProcessesMsg::MenuDismiss);
                    }),
                    on_dismiss: Callback::new(move |()| {
                        dismiss_forward.call(ProcessesMsg::MenuDismiss);
                    }),
                },
            )
        });

        let header_forward = forward.clone();
        let (columns, cells) = build_columns(
            ColumnInputs {
                panel: content_only,
                layout: &self.layout,
                machine: state.machine_summary().cloned(),
                rows,
                memory_as_percent: self.memory_as_percent,
                units,
                actions,
                sort_column: state.sort_column,
                descending: state.descending,
                palette,
                l10n,
                header_menu: Callback::new(move |()| {
                    header_forward.call(ProcessesMsg::ColumnMenu);
                }),
                target: forward.clone(),
            },
            &mut self.cells_cache.borrow_mut(),
        );

        let sort = dispatch.clone();
        let reorder_forward = forward.clone();
        let resize_forward = forward;

        let mut look = Look::standard(palette);
        look.separator = Color::transparent();

        if content_only {
            look.header_fill = palette.panel_footer_fill;
            look.header_height = Some(size::ProcessPanelBar - space::Hairline);
            look.rule = palette.card_stroke;
        }

        let empty = (search.is_some() && display_rows.is_empty())
            .then(|| no_matches(l10n.processes_no_matches(), palette, search_field.cloned()));
        let table = table(display_rows, columns)
            .empty_view(empty)
            .memoized(&self.row_cache, DisplayRow::key, cells)
            .look(look)
            .separate_header(!content_only)
            .corner_radius(radius::Card)
            .selection(spans.first().map(|span| span.start), on_press)
            .selected_spans(spans);

        let table = table
            .widths(self.layout.widths())
            .on_resize(move |drag: Resized| {
                resize_forward.call(ProcessesMsg::Resized(drag));
            })
            .order(self.layout.order())
            .on_reorder(move |moved: Reordered| {
                reorder_forward.call(ProcessesMsg::Reordered(moved));
            })
            .sort(
                SortState {
                    field_id: Some(state.sort_column),
                    descending: state.descending,
                },
                move |column: ProcessColumn| sort.emit(Sort(column)),
            )
            .sort_indicator(|_| None)
            .build();

        let mut layers: Vec<View> = vec![
            Border::new()
                .on_pointer_pressed(on_pointer_pressed)
                .content(table)
                .into(),
        ];
        layers.push(crate::widgets::popup_menu::popup_layer(menu));

        Grid::new()
            .mark(SelectionMark::Keeper)
            .children(layers)
            .into()
    }
}

pub fn content_only_context() -> &'static Context<bool> {
    thread_local! {
        static CONTENT_ONLY: &'static Context<bool> =
            Box::leak(Box::new(Context::new(false)));
    }

    CONTENT_ONLY.with(|context| *context)
}
