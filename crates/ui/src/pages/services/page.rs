use crate::widgets::service_menu::ServiceMenuCommand;
use app_contracts::features::services::FileProperties;
use std::cell::RefCell;
use std::sync::Arc;

use crate::widgets::table::{Look, Reordered, Resized, SortState, table};
use app_contracts::features::services::{
    Command, Deselect, DismissFailure, OpenServices, RunNewTask, Select, ServiceActionKind,
    ServiceColumn, ServiceRow, ServicesState, Sort,
};
use guicons::icon;
use guinea::prelude::{Dispatch, Load};
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Callback, Grid, GridLength, Orientation, PointerEventInfo, StackPanel, View,
};

use super::components::column_layout::{ColumnLayout, ServicesSettingsMaps};
use super::components::columns::{Heading, build_columns};
use super::components::context_menu::context_menu;
use super::marks::ServicesMark;
use crate::l10n::L10n;
use crate::theme::{Palette, radius, size};
use crate::widgets::action_failure::action_failure;
use crate::widgets::button::{command_button, command_divider, icon_button};
use crate::widgets::list_search::{ListSearch, Search, no_matches};
use crate::widgets::page::{loading, page_frame, page_title, status_text};
use crate::widgets::selection::{Pinned, SelectionMark};
use crate::widgets::text::text;

pub enum ServicesMsg {
    Resized(Resized),
    Reordered(Reordered),
    ColumnMenu,
    MenuAnchor { x: f64, y: f64 },
    MenuDismiss,
    RowMenu(Option<String>),
    ToggleColumn(ServiceColumn),
}

#[derive(Default)]
pub struct ServicesPage {
    layout: ColumnLayout,
    menu: Option<Menu>,
    anchor: Option<(f64, f64)>,
    pending_menu: bool,
    kept_place: RefCell<Pinned<ServiceRow, Arc<str>>>,
}

#[derive(Clone)]
enum Menu {
    Columns((f64, f64)),
    Service { anchor: (f64, f64), name: String },
}

fn command(dispatch: &Dispatch, kind: ServiceActionKind) -> impl Fn() + 'static {
    let dispatch = dispatch.clone();
    move || dispatch.emit(Command(kind))
}

fn matches(row: &ServiceRow, search: &Search) -> bool {
    (row.pid != 0 && search.matches_pid(row.pid))
        || [
            row.display_name.as_ref(),
            row.name.as_ref(),
            row.description.as_ref(),
            row.group.as_ref(),
            row.image_path.as_ref(),
        ]
        .into_iter()
        .any(|text| search.matches(text))
}

impl ServicesPage {
    pub fn new(settings: ServicesSettingsMaps) -> Self {
        Self {
            layout: ColumnLayout::new(Some(settings)),
            ..Default::default()
        }
    }

    pub fn update(&mut self, message: ServicesMsg) {
        match message {
            ServicesMsg::Resized(drag) => self.layout.resize(drag),
            ServicesMsg::Reordered(moved) => self.layout.reorder(moved),
            ServicesMsg::ColumnMenu => {
                self.pending_menu = true;
            }
            ServicesMsg::MenuAnchor { x, y } => {
                self.menu = None;

                if self.pending_menu {
                    self.menu = Some(Menu::Columns((x, y)));
                    self.pending_menu = false;
                    self.anchor = None;
                } else {
                    self.anchor = Some((x, y));
                }
            }
            ServicesMsg::MenuDismiss => {
                self.menu = None;
                self.pending_menu = false;
                self.anchor = None;
            }
            ServicesMsg::RowMenu(name) => {
                if let Some(anchor) = self.anchor.take() {
                    self.menu = name.map(|name| Menu::Service { anchor, name });
                }
            }
            ServicesMsg::ToggleColumn(column) => self
                .layout
                .show(column, !self.layout.config(column).visible),
        }
    }

    pub fn view(
        &self,
        state: &ServicesState,
        dispatch: &Dispatch,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<ServicesMsg>,
        open_settings: Callback<()>,
        operations: View,
        list_search: &ListSearch,
    ) -> View {
        let search = Search::new(&list_search.query);
        let shows = |row: &ServiceRow| search.as_ref().is_none_or(|query| matches(row, query));
        let selected = state
            .rows()
            .iter()
            .find(|row| Some(row.name.as_ref()) == state.selected.as_deref() && shows(row));
        let busy = state
            .selected
            .as_ref()
            .is_some_and(|name| state.operations.iter().any(|op| op.name.as_ref() == name));
        let can_start = !busy && selected.is_some_and(ServiceRow::can_start);
        let can_stop = !busy && selected.is_some_and(ServiceRow::can_stop);

        let run = dispatch.clone();
        let open = dispatch.clone();
        let settings = open_settings.clone();

        let commands = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .grid_column(2)
            .children((
                command_button(
                    ServicesMark::RunNewTask,
                    l10n.services_run_new_task(),
                    Some(icon!(new_task).size(size::CommandIcon).build_element()),
                    true,
                    move || run.emit(RunNewTask),
                ),
                command_divider(palette),
                Border::new()
                    .mark(SelectionMark::Keeper)
                    .content(command_button(
                        ServicesMark::Start,
                        l10n.services_start(),
                        Some(
                            icon!(
                                play,
                                color = if can_start {
                                    palette.success
                                } else {
                                    palette.disabled_text
                                }
                            )
                            .size(size::CommandIcon)
                            .build_element(),
                        ),
                        can_start,
                        command(dispatch, ServiceActionKind::Start),
                    )),
                Border::new()
                    .mark(SelectionMark::Keeper)
                    .content(command_button(
                        ServicesMark::Stop,
                        l10n.services_stop(),
                        Some(
                            icon!(
                                stop,
                                color = if can_stop {
                                    palette.critical
                                } else {
                                    palette.disabled_text
                                }
                            )
                            .size(size::CommandIcon)
                            .build_element(),
                        ),
                        can_stop,
                        command(dispatch, ServiceActionKind::Stop),
                    )),
                Border::new()
                    .mark(SelectionMark::Keeper)
                    .content(command_button(
                        ServicesMark::Restart,
                        l10n.services_restart(),
                        Some(
                            icon!(
                                service_restart,
                                color = if can_stop {
                                    palette.caution
                                } else {
                                    palette.disabled_text
                                }
                            )
                            .size(size::CommandIcon)
                            .build_element(),
                        ),
                        can_stop,
                        command(dispatch, ServiceActionKind::Restart),
                    )),
                command_divider(palette),
                command_button(
                    ServicesMark::OpenServices,
                    l10n.services_open_services(),
                    Some(icon!(open_services).size(size::CommandIcon).build_element()),
                    true,
                    move || open.emit(OpenServices),
                ),
                icon_button(
                    ServicesMark::OpenSettings,
                    icon!(more_horizontal)
                        .size(size::CommandIcon)
                        .build_element(),
                    move || settings.call(()),
                ),
            ));

        let header = Grid::new()
            .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
            .children((page_title(l10n.services_title()), commands));

        let body = match &state.rows {
            Load::Ready(rows) => {
                let mut rows = self.kept_place.borrow_mut().place(
                    rows,
                    state.selected.as_deref().map(Arc::from),
                    |row| row.name.clone(),
                );
                if search.is_some() {
                    rows.retain(shows);
                }

                let empty = (search.is_some() && rows.is_empty()).then(|| {
                    no_matches(l10n.services_no_matches(), palette, list_search.field.clone())
                });

                let selected = state
                    .selected
                    .as_deref()
                    .and_then(|name| rows.iter().position(|r| &*r.name == name));
                let names: Vec<Arc<str>> = rows.iter().map(|r| r.name.clone()).collect();
                let select = dispatch.clone();
                let sort = dispatch.clone();
                let resized = forward.clone();
                let reordered = forward.clone();
                let menu = forward.clone();

                let table = table(
                    rows,
                    build_columns(
                        l10n,
                        palette,
                        &self.layout,
                        state.selected.as_deref(),
                        Heading {
                            column: state.sort_column,
                            descending: state.descending,
                            menu: Callback::new(move |()| menu.call(ServicesMsg::ColumnMenu)),
                        },
                    ),
                )
                .empty_view(empty)
                .look(Look::standard(palette))
                .corner_radius(radius::Card)
                .widths(self.layout.widths())
                .order(&self.layout.order())
                .on_reorder(move |moved: Reordered| reordered.call(ServicesMsg::Reordered(moved)))
                .on_resize(move |drag: Resized| {
                    resized.call(ServicesMsg::Resized(drag));
                })
                .sort(
                    SortState {
                        field_id: Some(state.sort_column),
                        descending: state.descending,
                    },
                    move |column: ServiceColumn| sort.emit(Sort(column)),
                )
                .sort_indicator(|_| None)
                .selection(selected, {
                    let forward = forward.clone();
                    let focus = list_search.field.clone();
                    move |at: Option<usize>| {
                        let name = at.and_then(|at| names.get(at));

                        if let Some(name) = name {
                            select.emit(Select(name.to_string()));
                        } else {
                            select.emit(Deselect);

                            if let Some(field) = &focus {
                                let _ = field.request_focus();
                            }
                        }

                        forward.call(ServicesMsg::RowMenu(name.map(|name| name.to_string())));
                    }
                })
                .build();
                let pressed = forward.clone();
                let mut layers: Vec<View> = vec![
                    Border::new()
                        .on_pointer_pressed(Callback::new(move |pointer: PointerEventInfo| {
                            if pointer.is_right_button_pressed {
                                pressed.call(ServicesMsg::MenuAnchor {
                                    x: pointer.x,
                                    y: pointer.y,
                                });
                            } else {
                                pressed.call(ServicesMsg::MenuDismiss);
                            }
                        }))
                        .content(table)
                        .into(),
                ];
                let menu = self.menu.as_ref().map(|menu| {
                    if let Menu::Service { anchor, name } = menu {
                        let action = dispatch.clone();
                        let target = name.clone();
                        let done = forward.clone();
                        let dismiss = forward.clone();
                        return crate::widgets::service_menu::service_menu(
                            *anchor,
                            name,
                            state,
                            l10n,
                            palette,
                            Callback::new(move |command| {
                                match command {
                                    ServiceMenuCommand::Action(kind) => {
                                        action.emit(Select(target.clone()));
                                        action.emit(Command(kind));
                                    }
                                    ServiceMenuCommand::Properties => {
                                        action.emit(FileProperties(target.clone()));
                                    }
                                }

                                done.call(ServicesMsg::MenuDismiss);
                            }),
                            Callback::new(move |()| dismiss.call(ServicesMsg::MenuDismiss)),
                        );
                    }

                    let Menu::Columns(anchor) = menu else {
                        unreachable!()
                    };

                    let selected = forward.clone();
                    let dismiss = forward.clone();

                    context_menu(
                        *anchor,
                        &self.layout,
                        l10n,
                        palette,
                        Callback::new(move |column| {
                            if let Some(column) = column {
                                selected.call(ServicesMsg::ToggleColumn(column));
                            } else {
                                open_settings.call(());
                            }

                            selected.call(ServicesMsg::MenuDismiss);
                        }),
                        Callback::new(move |()| dismiss.call(ServicesMsg::MenuDismiss)),
                    )
                });

                layers.push(crate::widgets::popup_menu::popup_layer(menu));

                Grid::new()
                    .mark(SelectionMark::Keeper)
                    .children(layers)
                    .into()
            }
            Load::Failed(err) => text(l10n.services_failed(err.to_string())).into(),
            _ => loading(),
        };

        let dismiss = dispatch.clone();

        Grid::new()
            .rows([GridLength::Star(1.0), GridLength::Auto])
            .children((
                page_frame(
                    header,
                    body,
                    status_text(l10n.services_status(state.total() as i64), palette),
                    palette,
                ),
                Border::new().grid_row(1).content(operations),
                Border::new().grid_row_span(2).content(action_failure(
                    state.failure.as_ref(),
                    l10n,
                    move || dismiss.emit(DismissFailure),
                )),
            ))
            .into()
    }
}
