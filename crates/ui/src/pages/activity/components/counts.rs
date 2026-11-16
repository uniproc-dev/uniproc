use guicons::icon;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, Orientation, StackPanel, TooltipExt,
    VerticalAlignment, View,
};

use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::text::caption;

pub fn counts(came: usize, went: usize, l10n: &L10n, palette: Palette) -> View {
    let entry = |icon: View, count: usize, label: String| {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(space::Compact)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                icon,
                caption(l10n.activity_event_count(count as i64)).foreground(palette.secondary_text),
            ))
            .tooltip(label)
    };

    Grid::new()
        .columns([GridLength::Auto; 2])
        .column_spacing(space::Header)
        .horizontal_alignment(HorizontalAlignment::Left)
        .children((
            entry(
                icon!(came).size(size::Icon).build_element(),
                came,
                l10n.activity_came(),
            ),
            Border::new().grid_column(1).content(entry(
                icon!(went).size(size::Icon).build_element(),
                went,
                l10n.activity_went(),
            )),
        ))
        .into()
}
