use std::rc::Rc;
use std::time::Duration;

use app_contracts::features::services::ServiceOperation;
use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Grid, GridLength, HorizontalAlignment, KeyedView, ProgressRing, ScrollBarVisibility,
    ScrollViewer, StackPanel, TextTrimming, Thickness, VerticalAlignment, View, keyed,
};

use super::super::marks::ServicesMark;
use crate::theme::space;
use crate::widgets::card::card;
use crate::widgets::selection::SelectionMark;
use crate::widgets::table_cell::service_icon;
use crate::widgets::text::text;

struct Panel;

#[expect(non_upper_case_globals)]
impl Panel {
    const Row: f64 = 44.0;
    const Indicator: f64 = 18.0;
}

#[derive(Clone, PartialEq)]
pub struct OperationsProps {
    pub operations: Rc<[ServiceOperation]>,
}

pub fn operations_height(count: usize) -> f64 {
    if count == 0 {
        0.0
    } else {
        Panel::Row * count.min(3) as f64 + 2.0 * space::Compact + space::Control
    }
}

pub fn operations(props: &OperationsProps, visible: bool, height: f64, active: bool) -> View {
    let rows: Vec<KeyedView> = props
        .operations
        .iter()
        .map(|op| keyed(op.name.to_string(), operation_row(op, active)))
        .collect();

    let content = ScrollViewer::new()
        .mark(ServicesMark::OperationsScroll)
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .vertical_scroll_bar_visibility(if rows.len() > 3 {
            ScrollBarVisibility::Auto
        } else {
            ScrollBarVisibility::Disabled
        })
        .max_height(Panel::Row * 3.0)
        .content(StackPanel::new().keyed_children(rows));

    Border::new()
        .mark(SelectionMark::Keeper)
        .height(height)
        .content(
            card()
                .mark(ServicesMark::Operations)
                .padding(Thickness::xy(space::Header, space::Compact))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::new(0.0, 0.0, space::Control, space::Control))
                .opacity(if visible {
                    1.0
                } else {
                    0.0
                })
                .translation(
                    0.0,
                    if visible {
                        0.0
                    } else {
                        24.0
                    },
                )
                .opacity_transition(Duration::from_millis(180))
                .translation_transition(Duration::from_millis(200))
                .content(content),
        )
        .into()
}

fn operation_row(op: &ServiceOperation, active: bool) -> View {
    let cells: Vec<View> = vec![
        Border::new()
            .vertical_alignment(VerticalAlignment::Center)
            .content(service_icon())
            .into(),
        text(op.display_name.to_string())
            .grid_column(1)
            .margin(Thickness::xy(space::Control, 0.0))
            .text_trimming(TextTrimming::CharacterEllipsis)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
        ProgressRing::new()
            .is_active(active)
            .mark(ServicesMark::OperationIndicator)
            .grid_column(2)
            .vertical_alignment(VerticalAlignment::Center)
            .width(Panel::Indicator)
            .height(Panel::Indicator)
            .is_indeterminate(true)
            .into(),
    ];

    Grid::new()
        .mark(ServicesMark::Operation)
        .height(Panel::Row)
        .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
        .children(cells)
        .into()
}
