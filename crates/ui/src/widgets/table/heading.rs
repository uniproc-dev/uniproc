use guicons::icon;
use windows_reactor::{
    Border, Callback, Color, Grid, HorizontalAlignment, PointerEventInfo, TextBlock, Thickness,
    VerticalAlignment, View,
};

use crate::theme::{Palette, size, space};
use crate::widgets::table_cell::cell_text;

pub fn heading_frame() -> Grid {
    Grid::new().height(size::TableHeader)
}

pub fn heading_label(label: impl Into<String>, palette: Palette) -> TextBlock {
    cell_text(label).foreground(palette.tertiary_text)
}

pub fn column_heading(label: impl Into<String>, palette: Palette, inset: f64) -> View {
    heading_frame()
        .children((heading_label(label, palette)
            .margin(Thickness::new(inset, 0.0, 0.0, 0.0))
            .vertical_alignment(VerticalAlignment::Bottom),))
        .into()
}

pub fn heading_sort(descending: bool) -> Border {
    let icon = if descending {
        icon!(chevron_down_regular)
    } else {
        icon!(chevron_up_regular)
    };

    Border::new()
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Top)
        .margin(Thickness::new(0.0, -space::Control, 0.0, 0.0))
        .content(icon.size(10.0).build_element())
}

pub fn heading_menu(menu: &Callback<()>, header: impl Into<View>) -> View {
    let menu = menu.clone();

    Border::new()
        .background(Color::transparent())
        .on_pointer_pressed(Callback::new(move |pointer: PointerEventInfo| {
            if pointer.is_right_button_pressed {
                menu.call(());
            }
        }))
        .content(header.into())
        .into()
}
