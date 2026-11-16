use app_contracts::features::performance::Resource;
use guicons::icon;
use guinea::winui::MarkExt;
use std::rc::Rc;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Grid, GridLength, ScrollBarVisibility, ScrollViewer,
    SelectorBar, SelectorBarItem, Thickness, TooltipExt, VerticalAlignment, View,
};

use super::PerformanceMark;
use crate::l10n::L10n;
use crate::theme::{Palette, size, space};
use crate::widgets::card::card;
use crate::widgets::page::{PageMark, page_title};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 210.0;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerformanceSection {
    #[default]
    Overview,
    Details,
}

impl PerformanceSection {
    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Overview),
            1 => Some(Self::Details),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum PerformanceMsg {
    SelectResource(Resource),
    SelectSection(PerformanceSection),
}
pub struct PerformanceProps<'a> {
    pub section: PerformanceSection,
    pub select_section: Callback<PerformanceSection>,
    pub read_section: fn() -> Option<usize>,
    pub l10n: &'a L10n,
    pub palette: Palette,
    pub resources: View,
    pub body: View,
}
pub fn performance_view(props: PerformanceProps<'_>) -> View {
    let read_section = props.read_section;
    let select_section = props.select_section.clone();
    let sections = vec![
        SelectorBarItem::new()
            .mark(PerformanceMark::OverviewTab)
            .text(props.l10n.performance_overview())
            .is_selected(props.section == PerformanceSection::Overview)
            .into(),
        SelectorBarItem::new()
            .mark(PerformanceMark::DetailsTab)
            .text(props.l10n.performance_details())
            .is_selected(props.section == PerformanceSection::Details)
            .into(),
    ];
    let selector = SelectorBar::new()
        .mark(PerformanceMark::Selector)
        .vertical_alignment(VerticalAlignment::Center)
        .items(sections)
        .on_selected_text_changed(move |_: Option<Rc<str>>| {
            if let Some(section) = read_section().and_then(PerformanceSection::from_index) {
                select_section.call(section);
            }
        });

    Grid::new()
        .rows([GridLength::Pixel(size::PageHeader), GridLength::Star(1.0)])
        .columns([GridLength::Pixel(Layout::Resources), GridLength::Star(1.0)])
        .row_spacing(space::Control)
        .column_spacing(space::Control)
        .margin(Thickness::new(
            0.0,
            space::Control,
            space::Control,
            space::Control,
        ))
        .children((
            card()
                .mark(PageMark::Header)
                .height(size::PageHeader)
                .padding(Thickness::xy(space::Header, space::Control))
                .content(
                    Grid::new()
                        .columns([GridLength::Star(1.0), GridLength::Auto])
                        .children((
                            page_title(props.l10n.performance_title()),
                            Button::new()
                                .grid_column(1)
                                .style(ButtonStyle::Subtle)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(
                                    icon!(more_horizontal)
                                        .size(size::CommandIcon)
                                        .build_element(),
                                )
                                .tooltip(props.l10n.performance_more()),
                        )),
                ),
            card()
                .grid_column(1)
                .height(size::PageHeader)
                .padding(Thickness::xy(space::Header, 0.0))
                .content(selector),
            card()
                .grid_row(1)
                .padding(Thickness::uniform(space::Control))
                .content(
                    ScrollViewer::new()
                        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                        .content(props.resources),
                ),
            card().grid_row(1).grid_column(1).content(
                Border::new()
                    .margin(Thickness::new(
                        space::Card,
                        space::Header,
                        space::Compact,
                        space::Header,
                    ))
                    .content(props.body),
            ),
        ))
        .into()
}
