use guinea::winui::MarkExt;
use guicons::icon;
use windows_reactor::{Border, Callback, Grid, GridLength, HorizontalAlignment, Rectangle, Thickness, VerticalAlignment, View};

use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::button::command_button;

#[derive(Clone, Copy, Debug, PartialEq, Eq, guinea::Mark)]
pub enum ProcessesPanelMark {
    Footer,
    Settings,
    OpenMainWindow,
}

pub fn processes_panel(
    content: View,
    l10n: &L10n,
    palette: Palette,
    open: Option<Callback<()>>,
) -> View {
    let open_window = Border::new()
        .horizontal_alignment(HorizontalAlignment::Right)
        .content(command_button(
            ProcessesPanelMark::OpenMainWindow,
            l10n.processes_panel_open_window(),
            Some(icon!(open_external).size(size::Icon).build_element()),
            open.is_some(),
            move || {
                if let Some(open) = &open {
                    open.call(());
                }
            },
        ));
    Grid::new()
        .rows([GridLength::Star(1.0), GridLength::Auto])
        .children((
            Border::new()
                .content(content),
            Border::new()
                .mark(ProcessesPanelMark::Footer)
                .grid_row(1)
                .height(size::ProcessPanelBar)
                .background(palette.panel_footer_fill)
                .content(
                    Grid::new().children((
                        Border::new()
                            .padding(Thickness::new(
                                space::Card * 2.0,
                                space::Card + space::Hairline,
                                space::Card * 2.0,
                                space::Card,
                            ))
                            .content(open_window),
                        Border::new()
                            .padding(Thickness::new(
                                space::Card * 2.0,
                                space::Card + space::Hairline,
                                space::Card * 2.0,
                                space::Card,
                            ))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .content(command_button(
                                ProcessesPanelMark::Settings,
                                l10n.processes_panel_settings(),
                                Some(icon!(settings_regular).size(size::Icon).build_element()),
                                true,
                                || {},
                            )),
                        Rectangle::new()
                            .height(space::Hairline)
                            .vertical_alignment(VerticalAlignment::Top)
                            .fill(palette.card_stroke),
                    )),
                ),
        ))
        .into()
}
