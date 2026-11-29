use std::rc::Rc;

use app_contracts::features::performance::OTHER_PROCESSES_LAYER;
use guicons::icon;
use guinea::{Mark, winui::MarkExt};
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Grid, GridLength, HorizontalAlignment, PointerEventInfo,
    ResourceOverrides, TextTrimming, Thickness, VerticalAlignment, View,
};

use crate::theme::{Palette, space};
use crate::widgets::table::{ColumnSpec, Look, table};
use crate::widgets::text::body_strong;

#[derive(Clone)]
pub struct ParticipantInteraction {
    pub hovered: Option<u64>,
    pub hover: Callback<Option<u64>>,
    pub context: Callback<(u64, PointerEventInfo)>,
}

pub(super) fn other_processes_button(
    label: String,
    expanded: bool,
    toggle: Callback<()>,
    mark: impl Mark,
) -> View {
    let chevron = if expanded {
        icon!(chevron_down_regular).size(10.0).build_element()
    } else {
        icon!(chevron_right_regular).size(10.0).build_element()
    };
    Button::new()
        .mark(mark)
        .style(ButtonStyle::Subtle)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .resource_overrides(
            ResourceOverrides::new().set("ButtonPadding", Thickness::xy(space::Compact, 0.0)),
        )
        .automation_name(label.clone())
        .content(
            Grid::new()
                .columns([GridLength::Auto, GridLength::Star(1.0)])
                .column_spacing(space::Control)
                .children((
                    Border::new()
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(chevron),
                    body_strong(label)
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                )),
        )
        .on_click(move || toggle.call(()))
        .into()
}

pub(super) fn participant_table<T: 'static, C: Mark + Clone + PartialEq>(
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
    palette: Palette,
    interaction: ParticipantInteraction,
    identity: impl Fn(&T) -> (u64, u64),
) -> View {
    let targets: Rc<[(u64, u64)]> = rows.iter().map(identity).collect();
    let highlighted = targets
        .iter()
        .enumerate()
        .filter(|(_, (_, layer))| interaction.hovered == Some(*layer))
        .map(|(index, _)| index..index + 1)
        .collect();
    let hover_targets = targets.clone();

    table(rows, columns)
        .look(Look {
            selected: palette.row_hovered,
            ..Look::standard(palette)
        })
        .selected_spans(highlighted)
        .on_hover(move |index: Option<usize>| {
            interaction
                .hover
                .call(index.and_then(|index| hover_targets.get(index).map(|entry| entry.1)));
        })
        .on_context(move |(index, event): (usize, PointerEventInfo)| {
            if let Some(&(id, _)) = targets
                .get(index)
                .filter(|&&(id, _)| id < OTHER_PROCESSES_LAYER)
            {
                interaction.context.call((id, event));
            }
        })
        .build()
}
