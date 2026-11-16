use app_contracts::features::services::{ServiceActionKind, ServiceRow, ServicesState};
use guicons::icon;
use windows_reactor::Callback;

use crate::l10n::L10n;
use crate::theme::{Palette, size};
use crate::widgets::popup_menu::{MenuLine, PopupContent, PopupMenu, popup_menu};

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceMenuMark {
    Menu,
    MenuBackdrop,
    MenuStart,
    MenuStop,
    MenuRestart,
    MenuProperties,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceMenuCommand {
    Action(ServiceActionKind),
    Properties,
}

pub fn service_menu(
    (x, y): (f64, f64),
    name: &str,
    state: &ServicesState,
    l10n: &L10n,
    palette: Palette,
    on_command: Callback<ServiceMenuCommand>,
    on_dismiss: Callback<()>,
) -> PopupContent {
    let row = state.rows().iter().find(|row| row.name.as_ref() == name);
    let busy = state
        .operations
        .iter()
        .any(|operation| operation.name.as_ref() == name);
    let start = !busy && row.is_some_and(ServiceRow::can_start);
    let stop = !busy && row.is_some_and(ServiceRow::can_stop);
    let lines = vec![
        MenuLine::entry(
            ServiceMenuMark::MenuStart,
            icon!(
                play,
                color = if start {
                    palette.success
                } else {
                    palette.disabled_text
                }
            )
            .size(size::Icon)
            .build_element(),
            l10n.service_menu_start(),
            ServiceMenuCommand::Action(ServiceActionKind::Start),
        )
        .enabled_if(start),
        MenuLine::entry(
            ServiceMenuMark::MenuStop,
            icon!(
                stop,
                color = if stop {
                    palette.critical
                } else {
                    palette.disabled_text
                }
            )
            .size(size::Icon)
            .build_element(),
            l10n.service_menu_stop(),
            ServiceMenuCommand::Action(ServiceActionKind::Stop),
        )
        .enabled_if(stop),
        MenuLine::entry(
            ServiceMenuMark::MenuRestart,
            icon!(
                service_restart,
                color = if stop {
                    palette.caution
                } else {
                    palette.disabled_text
                }
            )
            .size(size::Icon)
            .build_element(),
            l10n.service_menu_restart(),
            ServiceMenuCommand::Action(ServiceActionKind::Restart),
        )
        .enabled_if(stop),
        MenuLine::Separator,
        MenuLine::entry(
            ServiceMenuMark::MenuProperties,
            icon!(info).size(size::Icon).build_element(),
            l10n.service_menu_properties(),
            ServiceMenuCommand::Properties,
        )
        .enabled_if(row.is_some_and(|row| !row.image_path.trim().is_empty())),
    ];

    popup_menu(PopupMenu {
        x,
        y,
        lines,
        card: ServiceMenuMark::Menu,
        backdrop: ServiceMenuMark::MenuBackdrop,
        palette,
        on_command,
        on_dismiss,
    })
}
