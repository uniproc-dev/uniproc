use guinea::winui::MarkExt;
use windows_reactor::{Border, Callback, Grid, GridLength, HorizontalAlignment, Thickness, View};

use crate::l10n::L10n;
use crate::theme::{Palette, space};
use crate::widgets::button::command_button;

#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum ProcessesPanelMark {
    Footer,
    OpenMainWindow,
}

pub fn processes_panel(
    content: View,
    l10n: &L10n,
    palette: Palette,
    open: Option<Callback<()>>,
) -> View {
    Grid::new()
        .rows([GridLength::Star(1.0), GridLength::Auto])
        .children((
            Border::new()
                .padding(Thickness::new(
                    space::Card * 2.0,
                    space::Section,
                    space::Card * 2.0,
                    space::Card,
                ))
                .content(content),
            Border::new()
                .mark(ProcessesPanelMark::Footer)
                .grid_row(1)
                .background(palette.panel_footer_fill)
                .padding(Thickness::xy(space::Card * 2.0, space::Card))
                .content(
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .content(command_button(
                            ProcessesPanelMark::OpenMainWindow,
                            l10n.processes_panel_open_window(),
                            None,
                            open.is_some(),
                            move || {
                                if let Some(open) = &open {
                                    open.call(());
                                }
                            },
                        )),
                ),
        ))
        .into()
}
