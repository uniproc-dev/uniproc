use windows_reactor::{Border, ThemeBrush, Thickness};

use crate::theme::{radius, space};

pub fn card() -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(space::Hairline))
        .corner_radius(radius::Card)
}
