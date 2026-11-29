use std::collections::HashMap;
use std::marker::PhantomData;
use std::rc::Rc;

use windows_reactor::{Component, ComponentContext, Key, View, ViewContext};

use super::columns::CellFn;
use super::rows::{RowLayout, cell_grid_with};

pub struct RowCache<T> {
    keys: Rc<[Key]>,
    rows: HashMap<Key, Rc<T>>,
    revision: u64,
}

impl<T> Default for RowCache<T> {
    fn default() -> Self {
        Self {
            keys: Rc::from([]),
            rows: HashMap::new(),
            revision: 0,
        }
    }
}

pub(super) struct RowViews {
    pub(super) keys: Rc<[Key]>,
    pub(super) revision: u64,
    pub(super) content: Rc<dyn Fn(usize, Rc<RowLayout>) -> View>,
}

impl<T: PartialEq + 'static> RowCache<T> {
    pub(super) fn update(
        &mut self,
        rows: Vec<T>,
        key: impl Fn(&T) -> Key,
        cells: Rc<[CellFn<T>]>,
    ) -> RowViews {
        let mut next = HashMap::with_capacity(rows.len());
        let mut ordered = Vec::with_capacity(rows.len());
        let mut keys = Vec::with_capacity(rows.len());

        for row in rows {
            let key = key(&row);
            let row = match self.rows.get(&key) {
                Some(previous) if **previous == row => previous.clone(),
                _ => Rc::new(row),
            };
            assert!(
                next.insert(key.clone(), row.clone()).is_none(),
                "duplicate table row key: {key:?}"
            );

            keys.push(key);
            ordered.push(row);
        }

        if self.keys.as_ref() != keys {
            self.keys = keys.into();
            self.revision = self
                .revision
                .checked_add(1)
                .expect("table row revision overflow");
        }

        self.rows = next;
        RowViews {
            keys: self.keys.clone(),
            revision: self.revision,
            content: Rc::new(move |index, layout| {
                View::component::<Cells<T>>(CellsInput {
                    row: ordered[index].clone(),
                    cells: cells.clone(),
                    layout,
                })
            }),
        }
    }
}

struct CellsInput<T> {
    row: Rc<T>,
    cells: Rc<[CellFn<T>]>,
    layout: Rc<RowLayout>,
}

impl<T> Clone for CellsInput<T> {
    fn clone(&self) -> Self {
        Self {
            row: self.row.clone(),
            cells: self.cells.clone(),
            layout: self.layout.clone(),
        }
    }
}

impl<T: PartialEq> PartialEq for CellsInput<T> {
    fn eq(&self, other: &Self) -> bool {
        (Rc::ptr_eq(&self.row, &other.row) || self.row == other.row)
            && Rc::ptr_eq(&self.cells, &other.cells)
            && self.layout == other.layout
    }
}

struct Cells<T>(PhantomData<T>);

impl<T: PartialEq + 'static> Component for Cells<T> {
    type Input = CellsInput<T>;
    type Message = ();

    fn create(_: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self(PhantomData)
    }

    fn view(&self, input: &Self::Input, _: &mut ViewContext<Self>) -> View {
        cell_grid_with(&input.layout, |at, id| {
            View::component::<Cell<T>>(CellInput {
                row: input.row.clone(),
                render: input.cells[at].clone(),
                id,
            })
        })
    }
}

struct CellInput<T> {
    row: Rc<T>,
    render: CellFn<T>,
    id: &'static str,
}

impl<T> Clone for CellInput<T> {
    fn clone(&self) -> Self {
        Self {
            row: self.row.clone(),
            render: self.render.clone(),
            id: self.id,
        }
    }
}

impl<T: PartialEq> PartialEq for CellInput<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && Rc::ptr_eq(&self.render, &other.render)
            && (Rc::ptr_eq(&self.row, &other.row) || self.row == other.row)
    }
}

struct Cell<T>(PhantomData<T>);

impl<T: PartialEq + 'static> Component for Cell<T> {
    type Input = CellInput<T>;
    type Message = ();

    fn create(_: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self(PhantomData)
    }

    #[tracing::instrument(skip_all, level = "trace", name = "processes_probe.cell_view", fields(column = input.id))]
    fn view(&self, input: &Self::Input, _: &mut ViewContext<Self>) -> View {
        (input.render)(input.row.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_changes_retain_keys_and_unchanged_rows_but_reorders_and_replacements_change_revision()
    {
        let mut cache = RowCache::default();
        let cells: Rc<[CellFn<(u32, u32)>]> = Rc::from([]);
        let key = |row: &(u32, u32)| row.0.into();
        let first = cache.update(vec![(1, 10), (2, 20)], key, cells.clone());
        let retained = cache.rows[&1u32.into()].clone();
        let changed = cache.rows[&2u32.into()].clone();
        let metrics = cache.update(vec![(1, 10), (2, 30)], key, cells.clone());
        assert_eq!(metrics.revision, first.revision);
        assert!(Rc::ptr_eq(&first.keys, &metrics.keys));
        assert!(Rc::ptr_eq(&retained, &cache.rows[&1u32.into()]));
        assert!(!Rc::ptr_eq(&changed, &cache.rows[&2u32.into()]));
        let reordered = cache.update(vec![(2, 30), (1, 10)], key, cells.clone());
        assert_ne!(reordered.revision, metrics.revision);
        assert_eq!(reordered.keys.as_ref(), &[2u32.into(), 1u32.into()]);
        assert!(Rc::ptr_eq(&retained, &cache.rows[&1u32.into()]));
        let replaced = cache.update(vec![(2, 30), (3, 40)], key, cells.clone());
        assert_ne!(replaced.revision, reordered.revision);
        let empty = cache.update(vec![], key, cells);
        assert!(cache.rows.is_empty());
        assert!(empty.keys.is_empty());
        assert_ne!(empty.revision, replaced.revision);
    }
}
