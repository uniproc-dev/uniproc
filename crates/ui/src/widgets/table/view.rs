use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use windows_reactor::Key;

use guinea::Mark;
use guinea::winui::MarkExt;
use guinea_widgets::resize::RESIZE_HANDLE_WIDTH;
use windows_reactor::{
    Border, Callback, Color, Grid, GridLength, HorizontalAlignment, IntoPayloadCallback,
    ItemsRepeater, PointerEventInfo, Rectangle, ScrollBarVisibility, ScrollViewer, Thickness,
    VerticalAlignment, View, keyed,
};

use super::columns::CellFn;
use super::columns::{
    ColumnOrder, ColumnSpec, ColumnWidths, Laid, Look, Reordered, Resized, placed, width_of,
};
use super::header::{HeaderCell, Moving, handle, header_cell};
use super::memo::{RowCache, RowViews};
use super::rows::rows_source;
use super::sort::SortState;
use crate::theme::space;
use crate::widgets::card::card;

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableMark {
    ColumnsHeader,
    EmptyArea,
    Scroll,
}

pub struct Table<T, C> {
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
    widths: ColumnWidths,
    on_resize: Option<Callback<Resized>>,
    order: ColumnOrder,
    on_reorder: Option<Callback<Reordered>>,
    sort: Option<(SortState<C>, Callback<C>)>,
    selection: Option<(Option<usize>, Callback<Option<usize>>)>,
    on_empty_press: Option<Callback<()>>,
    row_indicators: bool,
    spans: Vec<Range<usize>>,
    on_hover: Option<Callback<Option<usize>>>,
    on_row_press: Option<Callback<(usize, PointerEventInfo)>>,
    on_context: Option<Callback<(usize, PointerEventInfo)>>,
    sort_indicator: Option<Rc<dyn Fn(bool) -> Option<View>>>,
    look: Look,
    separate_header: bool,
    corner_radius: f64,
    memoized: Option<RowViews>,
    empty: Option<View>,
}

pub fn table<T: 'static, C: Mark + Clone + PartialEq>(
    rows: Vec<T>,
    columns: Vec<ColumnSpec<T, C>>,
) -> Table<T, C> {
    Table {
        widths: ColumnWidths::default(),
        rows,
        columns,
        on_resize: None,
        order: ColumnOrder::default(),
        on_reorder: None,
        sort: None,
        selection: None,
        on_empty_press: None,
        row_indicators: false,
        spans: Vec::new(),
        on_hover: None,
        on_row_press: None,
        on_context: None,
        sort_indicator: None,
        look: Look::default(),
        separate_header: false,
        corner_radius: 0.0,
        memoized: None,
        empty: None,
    }
}

impl<T: 'static, C: Mark + Clone + PartialEq + 'static> Table<T, C> {
    pub fn empty_view(mut self, view: Option<View>) -> Self {
        self.empty = view;
        self
    }

    pub fn memoized(
        mut self,
        cache: &RefCell<RowCache<T>>,
        key: impl Fn(&T) -> Key,
        cells: Rc<[CellFn<T>]>,
    ) -> Self
    where
        T: PartialEq,
    {
        assert_eq!(cells.len(), self.columns.len());
        self.memoized = Some(
            cache
                .borrow_mut()
                .update(std::mem::take(&mut self.rows), key, cells),
        );
        self
    }

    pub fn widths(mut self, widths: &ColumnWidths) -> Self {
        self.widths = widths.clone();
        self
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    pub fn separate_header(mut self, separate: bool) -> Self {
        self.separate_header = separate;
        self
    }

    pub fn corner_radius(mut self, radius: f64) -> Self {
        self.corner_radius = radius;
        self
    }

    pub fn on_resize(mut self, on_resize: impl IntoPayloadCallback<Resized>) -> Self {
        self.on_resize = Some(on_resize.into_payload_callback());
        self
    }

    pub fn order(mut self, order: &ColumnOrder) -> Self {
        self.order = order.clone();
        self
    }

    pub fn on_reorder(mut self, on_reorder: impl IntoPayloadCallback<Reordered>) -> Self {
        self.on_reorder = Some(on_reorder.into_payload_callback());
        self
    }

    pub fn sort(mut self, state: SortState<C>, on_sort: impl IntoPayloadCallback<C>) -> Self {
        self.sort = Some((state, on_sort.into_payload_callback()));
        self
    }

    pub fn selection(
        mut self,
        at: Option<usize>,
        on_select: impl IntoPayloadCallback<Option<usize>>,
    ) -> Self {
        self.selection = Some((at, on_select.into_payload_callback()));
        self
    }

    pub fn selected_span(mut self, rows: Range<usize>) -> Self {
        self.spans = vec![rows];
        self
    }

    pub fn on_empty_press(mut self, callback: Callback<()>) -> Self {
        self.on_empty_press = Some(callback);
        self
    }

    pub fn selected_spans(mut self, rows: Vec<Range<usize>>) -> Self {
        self.spans = rows;
        self
    }

    pub fn row_indicators(mut self) -> Self {
        self.row_indicators = true;
        self
    }

    pub fn on_hover(mut self, on_hover: impl IntoPayloadCallback<Option<usize>>) -> Self {
        self.on_hover = Some(on_hover.into_payload_callback());
        self
    }

    pub fn on_row_press(
        mut self,
        callback: impl IntoPayloadCallback<(usize, PointerEventInfo)>,
    ) -> Self {
        self.on_row_press = Some(callback.into_payload_callback());
        self
    }

    pub fn on_context(
        mut self,
        on_context: impl IntoPayloadCallback<(usize, PointerEventInfo)>,
    ) -> Self {
        self.on_context = Some(on_context.into_payload_callback());
        self
    }

    pub fn sort_indicator(mut self, render: impl Fn(bool) -> Option<View> + 'static) -> Self {
        self.sort_indicator = Some(Rc::new(render));
        self
    }

    #[tracing::instrument(skip_all, level = "trace", name = "processes_probe.table_view")]
    pub fn build(self) -> View {
        let Self {
            rows,
            columns,
            widths,
            on_resize,
            order,
            on_reorder,
            sort,
            selection,
            on_empty_press,
            row_indicators,
            spans,
            on_hover,
            on_row_press,
            on_context,
            sort_indicator,
            look,
            separate_header,
            corner_radius,
            memoized,
            empty,
        } = self;

        let (sort_state, on_sort) = match sort {
            Some((state, callback)) => (Some(state), Some(callback)),
            None => (None, None),
        };

        let placed = placed(&columns, &order);
        let laid = Laid::new(&columns, &placed, &widths);

        let last = columns.len().saturating_sub(1);
        let reaches_right = columns.iter().any(|column| column.fill);
        let mut header_cells: Vec<(String, View)> = Vec::with_capacity(columns.len() * 2);
        let mut handles: Vec<(String, View)> = Vec::with_capacity(columns.len());

        for (at, column) in columns.iter().enumerate() {
            let slot = laid.slots[at];
            let rounded = (
                if slot == 0 {
                    corner_radius
                } else {
                    0.0
                },
                if slot == last && reaches_right {
                    corner_radius
                } else {
                    0.0
                },
            );

            let railed = on_resize.is_some() && !column.fill && !column.auto;

            let moving = on_reorder
                .as_ref()
                .filter(|_| slot != 0 && !column.fill && !column.auto)
                .map(|on_reorder| {
                    let beside = |slot: usize| {
                        let neighbour = &columns[placed[slot]];
                        (slot != 0 && !neighbour.fill).then(|| width_of(&widths, neighbour))
                    };
                    Moving {
                        order: placed.iter().map(|&at| columns[at].id.name()).collect(),
                        at: slot,
                        left: beside(slot - 1),
                        right: (slot < last).then(|| beside(slot + 1)).flatten(),
                        on_reorder: on_reorder.clone(),
                    }
                });

            let cell = header_cell(HeaderCell {
                column,
                sort_state: sort_state.as_ref(),
                on_sort: on_sort.as_ref(),
                sort_indicator: sort_indicator.as_ref(),
                moving,
                hovered: look.hovered,
                rounded,
                railed,
            });

            header_cells.push((
                column.id.name().to_string(),
                Border::new().grid_column(slot as i32).content(cell).into(),
            ));

            if let Some(on_resize) = &on_resize
                && railed
            {
                let key = format!("{}/resize", column.id.name());
                handles.push((
                    key.clone(),
                    Border::new()
                        .automation_id(key)
                        .grid_column(slot as i32)
                        .width(RESIZE_HANDLE_WIDTH)
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .margin(Thickness::new(
                            0.0,
                            0.0,
                            0.5 - RESIZE_HANDLE_WIDTH / 2.0,
                            0.0,
                        ))
                        .content(handle(
                            column,
                            width_of(&widths, column),
                            look.separator,
                            on_resize.clone(),
                        ))
                        .into(),
                ));
            }
        }

        header_cells.extend(handles);

        let header = Grid::new()
            .mark(TableMark::ColumnsHeader)
            .background(look.header_fill)
            .columns(laid.lengths.clone())
            .min_width(laid.least)
            .grid_row(0)
            .keyed_children(header_cells.into_iter().map(|(key, cell)| keyed(key, cell)));

        let header = match look.header_height {
            Some(height) => header.height(height),
            None => header,
        };

        let on_deselect = on_empty_press.or_else(|| {
            selection.as_ref().map(|(_, on_select)| {
                let select = on_select.clone();
                Callback::new(move |()| select.call(None))
            })
        });

        let lines = ItemsRepeater::new()
            .margin(look.rows_margin())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .virtual_source(rows_source(
                rows,
                columns,
                laid,
                selection,
                spans,
                row_indicators,
                look,
                on_hover,
                on_row_press,
                on_context,
                memoized,
            ));

        let content: View = match on_deselect {
            Some(on_deselect) => Grid::new()
                .children((
                    Border::new()
                        .mark(TableMark::EmptyArea)
                        .background(Color::transparent())
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .on_pointer_released(Callback::new(move |_: PointerEventInfo| {
                            on_deselect.call(());
                        })),
                    lines,
                ))
                .into(),
            None => lines.into(),
        };

        let body = ScrollViewer::new()
            .mark(TableMark::Scroll)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(content);

        if separate_header {
            let body: View = match empty {
                Some(empty) => Grid::new().children((body, empty)).into(),
                None => body.into(),
            };

            return Grid::new()
                .rows([GridLength::Auto, GridLength::Star(1.0)])
                .row_spacing(space::Compact)
                .children((card().content(header), card().grid_row(1).content(body)))
                .into();
        }

        let separator = Border::new()
            .background(look.header_fill)
            .grid_row(1)
            .content(Rectangle::new().fill(look.rule).height(1.0));

        let body: View = match empty {
            Some(empty) => Grid::new().grid_row(2).children((body, empty)).into(),
            None => body.grid_row(2).into(),
        };

        Grid::new()
            .rows([GridLength::Auto, GridLength::Auto, GridLength::Star(1.0)])
            .children((header, separator, body))
            .into()
    }
}
