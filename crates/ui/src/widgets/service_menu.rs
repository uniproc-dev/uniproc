use app_contracts::features::services::{ServiceActionKind, ServiceRow, ServicesState};
use guicons::icon;
use windows_reactor::Callback;

use crate::l10n::L10n;
use crate::theme::{size, Palette};
use crate::widgets::popup_menu::{popup_menu, MenuLine, PopupContent, PopupMenu};

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceMenuMark {
    Menu,
    MenuBackdrop,
    MenuStart,
    MenuStop,
    MenuRestart,
}

pub fn service_menu(
    (x, y): (f64, f64), name: &str, state: &ServicesState, l10n: &L10n, palette: Palette,
    on_command: Callback<ServiceActionKind>, on_dismiss: Callback<()>,
) -> PopupContent {
    let row = state.rows().iter().find(|row| row.name.as_ref() == name);
    let busy = state.operations.iter().any(|operation| operation.name.as_ref() == name);
    let start = !busy && row.is_some_and(ServiceRow::can_start);
    let stop = !busy && row.is_some_and(ServiceRow::can_stop);
    let lines = vec![
        MenuLine::entry(ServiceMenuMark::MenuStart,
            icon!(play, color = if start { palette.success } else { palette.disabled_text }).size(size::Icon).build_element(),
            l10n.service_menu_start(), ServiceActionKind::Start).enabled_if(start),
        MenuLine::entry(ServiceMenuMark::MenuStop,
            icon!(stop, color = if stop { palette.critical } else { palette.disabled_text }).size(size::Icon).build_element(),
            l10n.service_menu_stop(), ServiceActionKind::Stop).enabled_if(stop),
        MenuLine::entry(ServiceMenuMark::MenuRestart,
            icon!(service_restart, color = if stop { palette.caution } else { palette.disabled_text }).size(size::Icon).build_element(),
            l10n.service_menu_restart(), ServiceActionKind::Restart).enabled_if(stop),
    ];
    popup_menu(PopupMenu { x, y, lines, card: ServiceMenuMark::Menu, backdrop: ServiceMenuMark::MenuBackdrop,
        palette, on_command, on_dismiss })
}
