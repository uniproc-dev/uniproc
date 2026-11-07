use std::ops::Range;
use std::rc::Rc;

use guinea::Mark;
use windows_reactor::{
    Border, Callback, Grid, Thickness, VerticalAlignment, View, VirtualSource, keyed,
};

use super::columns::{ColumnSpec, Laid, Look};

pub(super) fn rows_source<T: 'static, C: Mark>(
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
    laid: Laid,
    selection: Option<(Option<usize>, Callback<Option<usize>>)>,
    spans: Vec<Range<usize>>,
    look: Look,
) -> VirtualSource {
    let count = rows.len();
    let rows = Rc::new(rows);
    let columns = Rc::new(columns);
    let laid = Rc::new(laid);
    let (selected, on_select) = match selection {
        Some((at, callback)) => (at, Some(callback)),
        None => (None, None),
    };
    let painted = if spans.is_empty() {
        selected.map(|at| vec![at..at + 1]).unwrap_or_default()
    } else {
        spans
    };

    VirtualSource::new(
        count as u64,
        count,
        |index| index,
        move |index| match rows.get(index) {
            Some(row) => {
                let cells = row_view(row, &columns, &laid);
                let on_press = on_select.as_ref().map(|on_select| {
                    let on_select = on_select.clone();
                    Callback::new(move |()| on_select.call(Some(index)))
                });
                let selected = painted.iter().find(|run| run.contains(&index)).map(|run| {
                    crate::widgets::table_cell::Highlight {
                        top: index == run.start,
                        bottom: index + 1 == run.end,
                    }
                });
                super::row_surface(cells, look, selected, None, on_press)
            }
            None => Border::new().into(),
        },
    )
}

#[tracing::instrument(skip_all, level = "trace", name = "processes_probe.row_view")]
fn row_view<T, C: Mark>(row: &T, columns: &[ColumnSpec<T, C>], laid: &Laid) -> View {
    let cells = columns.iter().enumerate().map(|(at, column)| {
        let cell = Border::new()
            .automation_id(column.id.name())
            .padding(Thickness::xy(column.inset(), 0.0))
            .grid_column(laid.slots[at] as i32)
            .vertical_alignment(VerticalAlignment::Center)
            .content((column.cell)(row));
        keyed(column.id.name(), cell)
    });

    Grid::new()
        .columns(laid.lengths.clone())
        .min_width(laid.least)
        .keyed_children(cells)
        .into()
}
