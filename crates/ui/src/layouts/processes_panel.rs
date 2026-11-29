use guicons::icon;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, FontIcon, Grid, GridLength, HorizontalAlignment,
    Orientation, Rectangle, ResourceOverrides, StackPanel, Thickness, TooltipExt,
    VerticalAlignment, View,
};

use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::text::text;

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
    settings: Option<Callback<()>>,
    search: Border,
) -> View {
    let open_window = Button::new()
        .grid_column(2)
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Center)
        .height(40.0)
        .resource_overrides(
            ResourceOverrides::new().set("ButtonPadding", Thickness::xy(space::Cell, 6.0)),
        )
        .mark(ProcessesPanelMark::OpenMainWindow)
        .style(ButtonStyle::Subtle)
        .is_enabled(open.is_some())
        .on_click(move || {
            if let Some(open) = &open {
                open.call(());
            }
        })
        .content(
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(space::Control)
                .children((
                    text(l10n.processes_panel_open_window())
                        .vertical_alignment(VerticalAlignment::Center),
                    Border::new()
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(icon!(open_external).size(size::Icon).build_element()),
                )),
        );

    let settings = Button::new()
        .mark(ProcessesPanelMark::Settings)
        .style(ButtonStyle::Subtle)
        .width(40.0)
        .height(40.0)
        .resource_overrides(ResourceOverrides::new().set("ButtonPadding", Thickness::uniform(0.0)))
        .horizontal_content_alignment(HorizontalAlignment::Center)
        .vertical_content_alignment(VerticalAlignment::Center)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .automation_name(l10n.processes_panel_settings())
        .is_enabled(settings.is_some())
        .on_click(move || {
            if let Some(settings) = &settings {
                settings.call(());
            }
        })
        .content(
            FontIcon::new()
                .glyph("\u{e713}")
                .font_size(size::Icon)
                .width(size::Icon)
                .height(size::Icon)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .foreground(palette.primary_text),
        )
        .tooltip(l10n.processes_panel_settings());

    Grid::new()
        .rows([GridLength::Star(1.0), GridLength::Auto])
        .children((
            Border::new().content(content),
            Border::new()
                .mark(ProcessesPanelMark::Footer)
                .grid_row(1)
                .height(size::ProcessPanelBar)
                .background(palette.panel_footer_fill)
                .content(
                    Grid::new().children((
                        Border::new()
                            .padding(Thickness::xy(space::Cell, 0.0))
                            .content(
                                Grid::new()
                                    .columns([
                                        GridLength::Auto,
                                        GridLength::Star(1.0),
                                        GridLength::Auto,
                                    ])
                                    .column_spacing(space::Cell)
                                    .children((settings, search.grid_column(1), open_window)),
                            ),
                        Rectangle::new()
                            .height(space::Hairline)
                            .vertical_alignment(VerticalAlignment::Top)
                            .fill(palette.card_stroke),
                    )),
                ),
        ))
        .into()
}
