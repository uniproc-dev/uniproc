use guinea::winui::MarkExt;
use guicons::icon;
use windows_reactor::{Border, Button, ButtonStyle, Callback, Grid, GridLength, HorizontalAlignment, Rectangle, ResourceOverrides, Thickness, TooltipExt, VerticalAlignment, View};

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
                        Button::new()
                            .mark(ProcessesPanelMark::Settings)
                            .style(ButtonStyle::Subtle)
                            .width(40.0)
                            .height(40.0)
                            .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(space::Control)))
                            .margin(Thickness::xy(space::Cell, 0.0))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .vertical_alignment(VerticalAlignment::Center)
                            .automation_name(l10n.processes_panel_settings())
                            .on_click(|| {})
                            .content(icon!(settings_regular).size(24.0).build_element())
                            .tooltip(l10n.processes_panel_settings()),
                        Rectangle::new()
                            .height(space::Hairline)
                            .vertical_alignment(VerticalAlignment::Top)
                            .fill(palette.card_stroke),
                    )),
                ),
        ))
        .into()
}
