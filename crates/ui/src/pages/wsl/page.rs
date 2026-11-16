use std::cell::RefCell;

use crate::widgets::selection::{Pinned, SelectionMark};
use crate::widgets::table::{ColumnWidths, Look, Resized, table};
use app_contracts::features::settings::ByteUnits;
use app_contracts::features::wsl::{DistroRow, WslState};
use guinea::prelude::Load;
use guinea::winui::MarkExt;
use windows_reactor::{Border, Callback, View};

use super::components::columns::build_columns;
use crate::l10n::L10n;
use crate::theme::Palette;
use crate::widgets::page::{loading, page_frame, page_title, status_text};
use crate::widgets::text::text;

pub enum WslMsg {
    Resized(Resized),
    Select(Option<String>),
}

#[derive(Default)]
pub struct WslPage {
    widths: ColumnWidths,
    selected: Option<String>,
    pinned: RefCell<Pinned<DistroRow, String>>,
}

impl WslPage {
    pub fn update(&mut self, message: WslMsg) {
        match message {
            WslMsg::Resized(drag) => self.widths.apply(drag),
            WslMsg::Select(selected) => self.selected = selected,
        }
    }

    pub fn view(
        &self,
        state: &WslState,
        l10n: &L10n,
        palette: Palette,
        forward: Callback<WslMsg>,
        units: ByteUnits,
    ) -> View {
        let body = match &state.distros {
            Load::Ready(rows) => {
                let rows = self
                    .pinned
                    .borrow_mut()
                    .place(rows, self.selected.clone(), |row| row.name.clone());
                let selected = rows
                    .iter()
                    .position(|row| self.selected.as_deref() == Some(row.name.as_str()));
                let names: Vec<_> = rows.iter().map(|row| row.name.clone()).collect();
                let select = forward.clone();

                Border::new()
                    .mark(SelectionMark::Keeper)
                    .content(
                        table(
                            rows,
                            build_columns(l10n, palette, units, self.selected.as_deref()),
                        )
                        .look(Look::standard(palette))
                        .widths(&self.widths)
                        .selection(selected, move |at: Option<usize>| {
                            select.call(WslMsg::Select(at.and_then(|at| names.get(at).cloned())))
                        })
                        .on_resize(move |drag: Resized| forward.call(WslMsg::Resized(drag)))
                        .build(),
                    )
                    .into()
            }
            Load::Failed(err) => text(l10n.wsl_failed(err.to_string())).into(),
            _ => loading(),
        };

        page_frame(
            page_title(l10n.wsl_title()),
            body,
            status_text(
                l10n.wsl_status(state.total() as i64, state.running() as i64),
                palette,
            ),
            palette,
        )
    }
}
