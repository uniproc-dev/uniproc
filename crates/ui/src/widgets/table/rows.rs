use crate::widgets::table_cell::Highlight;
use std::ops::Range;
use std::rc::Rc;

use guinea::Mark;
use windows_reactor::{
    Border, Callback, Color, Grid, PointerEventInfo, Thickness, VerticalAlignment, View,
    VirtualSource, keyed,
};

use super::columns::{CellFn, ColumnSpec, Laid, Look};
use super::memo::RowViews;

#[derive(Clone, PartialEq)]
pub(super) struct RowLayout {
    columns: Vec<(&'static str, f64)>,
    laid: Laid,
}

pub(super) fn rows_source<T: 'static, C: Mark>(
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
    laid: Laid,
    selection: Option<(Option<usize>, Callback<Option<usize>>)>,
    spans: Vec<Range<usize>>,
    look: Look,
    on_hover: Option<Callback<Option<usize>>>,
    on_context: Option<Callback<(usize, PointerEventInfo)>>,
    memoized: Option<RowViews>,
) -> VirtualSource {
    let count = memoized.as_ref().map_or(rows.len(), |rows| rows.keys.len());
    let rows = Rc::new(rows);
    let layout = Rc::new(RowLayout {
        columns: columns
            .iter()
            .map(|column| (column.id.name(), column.inset()))
            .collect(),
        laid,
    });

    let cells: Rc<[CellFn<T>]> = columns.into_iter().map(|column| column.cell).collect();
    let (selected, on_select) = match selection {
        Some((at, callback)) => (at, Some(callback)),
        None => (None, None),
    };

    let painted = if spans.is_empty() {
        selected.map(|at| vec![at..at + 1]).unwrap_or_default()
    } else {
        spans
    };

    let revision = memoized.as_ref().map_or(count as u64, |rows| rows.revision);
    let keys = memoized.as_ref().map(|rows| rows.keys.clone());

    VirtualSource::new(
        revision,
        count,
        move |index| {
            keys.as_ref()
                .map_or_else(|| index.into(), |keys| keys[index].clone())
        },
        move |index| {
            let cells = match &memoized {
                Some(rows) => (rows.content)(index, layout.clone()),
                None => match rows.get(index) {
                    Some(row) => cell_grid(row, &cells, &layout),
                    None => return Border::new().into(),
                },
            };

            let on_press = on_select.as_ref().map(|on_select| {
                let on_select = on_select.clone();

                Callback::new(move |()| on_select.call(Some(index)))
            });

            let selected = painted
                .iter()
                .find(|run| run.contains(&index))
                .map(|run| Highlight {
                    top: index == run.start,
                    bottom: index + 1 == run.end,
                });

            let row = super::row_surface(cells, look, selected, None, on_press);

            if on_hover.is_some() || on_context.is_some() {
                let mut wrapped = Border::new().background(Color::transparent()).content(row);

                if let Some(on_hover) = &on_hover {
                    let enter = on_hover.clone();
                    let leave = on_hover.clone();
                    wrapped = wrapped
                        .on_pointer_entered(move |_: PointerEventInfo| enter.call(Some(index)))
                        .on_pointer_exited(move |_: PointerEventInfo| leave.call(None));
                }

                if let Some(on_context) = &on_context {
                    let on_context = on_context.clone();
                    wrapped = wrapped.on_pointer_pressed(move |event: PointerEventInfo| {
                        if event.is_right_button_pressed {
                            on_context.call((index, event));
                        }
                    });
                }

                wrapped.into()
            } else {
                row
            }
        },
    )
}

#[tracing::instrument(skip_all, level = "trace", name = "processes_probe.row_view")]
pub(super) fn cell_grid<T>(row: &T, cells: &[CellFn<T>], layout: &RowLayout) -> View {
    let cells = cells.iter().enumerate().map(|(at, render)| {
        let (id, inset) = layout.columns[at];

        let cell = Border::new()
            .automation_id(id)
            .padding(Thickness::xy(inset, 0.0))
            .grid_column(layout.laid.slots[at] as i32)
            .vertical_alignment(VerticalAlignment::Center)
            .content(render(row));

        keyed(id, cell)
    });

    Grid::new()
        .columns(layout.laid.lengths.clone())
        .min_width(layout.laid.least)
        .keyed_children(cells)
        .into()
}
