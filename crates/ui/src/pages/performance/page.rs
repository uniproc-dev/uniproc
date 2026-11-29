use app_contracts::features::performance::Resource;
use guicons::icon;
use guinea::winui::MarkExt;
use std::rc::Rc;
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Grid, GridLength, HorizontalAlignment,
    ScrollBarVisibility, ScrollViewer, SelectorBar, SelectorBarItem, Thickness, TooltipExt,
    VerticalAlignment, View,
};

use super::PerformanceMark;
use crate::l10n::L10n;
use crate::theme::{size, space};
use crate::widgets::page::{PageMark, page_title};

struct Layout;

#[expect(non_upper_case_globals)]
impl Layout {
    const Resources: f64 = 202.0;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerformanceSection {
    #[default]
    Overview,
    Details,
    Processes,
}

impl PerformanceSection {
    pub fn from_index(index: usize, resource: Resource) -> Option<Self> {
        Self::tabs(resource).get(index).copied()
    }

    fn tabs(resource: Resource) -> &'static [Self] {
        match resource {
            Resource::Cpu => &[Self::Overview, Self::Processes, Self::Details],
            Resource::Memory | Resource::Disk(_) => &[Self::Overview, Self::Processes],
        }
    }
}

#[derive(Clone, Debug)]
pub enum PerformanceMsg {
    SelectResource(Resource),
    SelectSection(PerformanceSection),
}
pub struct PerformanceProps<'a> {
    pub resource: Resource,
    pub section: PerformanceSection,
    pub select_section: Callback<PerformanceSection>,
    pub read_section: Rc<dyn Fn() -> Option<usize>>,
    pub l10n: &'a L10n,
    pub resources: View,
    pub body: View,
}
pub fn performance_view(props: PerformanceProps<'_>) -> View {
    let read_section = props.read_section;
    let select_section = props.select_section.clone();
    let resource = props.resource;
    let sections = PerformanceSection::tabs(resource)
        .iter()
        .map(|&section| {
            let (mark, label) = match section {
                PerformanceSection::Overview => (
                    PerformanceMark::OverviewTab,
                    props.l10n.performance_overview(),
                ),
                PerformanceSection::Processes => (
                    PerformanceMark::ProcessesTab,
                    props.l10n.performance_processes(),
                ),
                PerformanceSection::Details => (
                    PerformanceMark::DetailsTab,
                    props.l10n.performance_details(),
                ),
            };

            SelectorBarItem::new()
                .mark(mark)
                .text(label)
                .is_selected(props.section == section)
                .into()
        })
        .collect::<Vec<View>>();

    let selector = SelectorBar::new()
        .mark(PerformanceMark::Selector)
        .grid_column(1)
        .grid_column_span(2)
        .margin(Thickness::xy(space::Compact, 0.0))
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .items(sections)
        .on_selected_text_changed(move |_: Option<Rc<str>>| {
            if let Some(section) =
                read_section().and_then(|index| PerformanceSection::from_index(index, resource))
            {
                select_section.call(section);
            }
        });

    Grid::new()
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .columns([
            GridLength::Pixel(Layout::Resources),
            GridLength::Pixel(space::Cell),
            GridLength::Star(1.0),
        ])
        .row_spacing(space::Compact)
        .margin(Thickness::new(
            0.0,
            space::Compact,
            space::Control,
            space::Control,
        ))
        .children((
            Border::new().mark(PageMark::Header).content(
                Grid::new()
                    .columns([GridLength::Star(1.0), GridLength::Auto])
                    .children((
                        Border::new()
                            .margin(Thickness::xy(space::Compact, 0.0))
                            .content(page_title(props.l10n.performance_title())),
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
            selector,
            ScrollViewer::new()
                .grid_row(1)
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(props.resources),
            Border::new().grid_row(1).grid_column(2).content(props.body),
        ))
        .into()
}
