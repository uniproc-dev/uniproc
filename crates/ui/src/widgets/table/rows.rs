use std::ops::Range;
use std::rc::Rc;

use guinea::Mark;
use windows_reactor::{
    Border, Callback, Color, Grid, PointerEventInfo, Thickness, VerticalAlignment, View, VirtualSource, keyed,
};

use super::columns::{ColumnSpec, Laid, Look};

pub(super) fn rows_source<T: 'static, C: Mark>(
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
    laid: Laid,
    selection: Option<(Option<usize>, Callback<Option<usize>>)>,
    spans: Vec<Range<usize>>,
    look: Look,
    on_hover: Option<Callback<Option<usize>>>,
    on_context: Option<Callback<(usize, PointerEventInfo)>>,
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
