use std::rc::Rc;

use app_contracts::features::services::ServiceOperation;
use guicons::icon;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Callback, Grid, GridLength, HorizontalAlignment, KeyedView, ProgressRing,
    ScrollBarVisibility, ScrollViewer, StackPanel, TextTrimming, Thickness, TooltipExt, VerticalAlignment, View,
    keyed,
};

use super::super::marks::ServicesMark;
use crate::theme::{Palette, size, space};
use crate::widgets::card::card;
use crate::widgets::button::icon_button;
use crate::widgets::selection::SelectionMark;
use crate::widgets::text::text;
use crate::widgets::table_cell::service_icon;

struct Panel;

#[expect(non_upper_case_globals)]
impl Panel {
    const Row: f64 = 44.0;
    const Indicator: f64 = 18.0;
}

#[derive(Clone, PartialEq)]
pub struct OperationsProps {
    pub operations: Rc<[ServiceOperation]>,
    pub palette: Palette,
    pub collapse: String,
    pub expand: String,
}

pub fn operations(
    props: &OperationsProps,
    visible: bool,
    collapsed: bool,
    toggle: Callback<()>,
) -> View {
    let arrow = if collapsed {
        icon!(chevron_up_regular)
    } else {
        icon!(chevron_down_regular)
    };
    let toggle = icon_button(
        ServicesMark::OperationsToggle,
        arrow.size(size::Icon).build_element(),
        move || toggle.call(()),
    )
    .tooltip(if collapsed {
        &props.expand
    } else {
        &props.collapse
    });
    let single = props.operations.len() == 1 && !collapsed;
    let mut content: Vec<View> = if single {
        vec![operation_row(&props.operations[0], Some(toggle))]
    } else {
        vec![Border::new()
            .horizontal_alignment(HorizontalAlignment::Right)
            .content(toggle)
            .into()]
    };
    if !collapsed && !single {
        let rows: Vec<KeyedView> = props.operations.iter().map(|op| {
            keyed(op.name.to_string(), operation_row(op, None))
        }).collect();
        content.push(
            ScrollViewer::new()
                .mark(ServicesMark::OperationsScroll)
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .vertical_scroll_bar_visibility(if rows.len() > 3 {
                    ScrollBarVisibility::Auto
                } else {
                    ScrollBarVisibility::Disabled
                })
                .max_height(Panel::Row * 3.0)
                .content(StackPanel::new().keyed_children(rows))
                .into(),
        );
    }
    Border::new()
        .mark(SelectionMark::Keeper)
        .content(
            card()
                .mark(ServicesMark::Operations)
                .padding(Thickness::xy(space::Header, space::Compact))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::new(0.0, 0.0, space::Control, space::Control))
                .opacity(if visible { 1.0 } else { 0.0 })
                .translation(0.0, if visible { 0.0 } else { 24.0 })
                .opacity_transition(std::time::Duration::from_millis(180))
                .translation_transition(std::time::Duration::from_millis(200))
                .content(StackPanel::new().children(content)),
        )
        .into()
}

fn operation_row(op: &ServiceOperation, toggle: Option<View>) -> View {
    let mut cells: Vec<View> = vec![
        Border::new()
            .vertical_alignment(VerticalAlignment::Center)
            .content(service_icon()).into(),
        text(op.display_name.to_string())
            .grid_column(1)
            .margin(Thickness::xy(space::Control, 0.0))
            .text_trimming(TextTrimming::CharacterEllipsis)
            .vertical_alignment(VerticalAlignment::Center).into(),
        ProgressRing::new()
            .mark(ServicesMark::OperationIndicator)
            .grid_column(2)
            .vertical_alignment(VerticalAlignment::Center)
            .width(Panel::Indicator)
            .height(Panel::Indicator)
            .is_indeterminate(true).into(),
    ];
    if let Some(toggle) = toggle {
        cells.push(Border::new().grid_column(3)
            .margin(Thickness::new(space::Control, 0.0, 0.0, 0.0))
            .vertical_alignment(VerticalAlignment::Center)
            .content(toggle).into());
    }
    Grid::new()
        .mark(ServicesMark::Operation)
        .height(Panel::Row)
        .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto, GridLength::Auto])
        .children(cells).into()
}
