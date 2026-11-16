use crate::widgets::table::{ColumnOrder, ColumnWidths, Reordered, Resized};
use amethystate::ReactiveMap;
use app_contracts::features::compact::ProcessTableProfile;
use app_contracts::features::processes::{ColumnConfig, ProcessColumn};
use guinea::Mark;

use super::Step;

struct MinWidth;

#[expect(non_upper_case_globals)]
impl MinWidth {
    const Name: f64 = 140.0;
    const Metric: f64 = 64.0;

    fn of(column: ProcessColumn) -> f64 {
        if column == ProcessColumn::Name {
            Self::Name
        } else {
            Self::Metric
        }
    }
}

pub(crate) struct ColumnState {
    pub(crate) column: ProcessColumn,
    pub(crate) width: f64,
    pub(crate) min_width: f64,
    pub(crate) visible: bool,
}

#[derive(Default)]
pub(crate) struct ColumnLayout {
    profile: ProcessTableProfile,
    configs: Option<ReactiveMap<String, ColumnConfig>>,
    widths: ColumnWidths,
    ranks: Option<ReactiveMap<String, u32>>,
    order: ColumnOrder,
}

fn kept_order(ranks: &ReactiveMap<String, u32>) -> ColumnOrder {
    let mut ranked: Vec<(u32, ProcessColumn)> = ProcessColumn::ALL
        .into_iter()
        .filter_map(|column| ranks.get(column.id()).map(|rank| (rank, column)))
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);

    ColumnOrder::new(
        ranked
            .into_iter()
            .map(|(_, column)| column.name())
            .collect(),
    )
}

impl ColumnLayout {
    pub(crate) fn for_profile(
        configs: Option<ReactiveMap<String, ColumnConfig>>,
        ranks: Option<ReactiveMap<String, u32>>,
        profile: ProcessTableProfile,
    ) -> Self {
        let mut widths = ColumnWidths::default();

        if let Some(configs) = &configs {
            for column in ProcessColumn::ALL {
                if let Some(config) = configs.get(column.id()) {
                    widths.apply(Resized {
                        column: column.name(),
                        width: config.width as f64,
                    });
                }
            }
        }

        let order = ranks.as_ref().map(kept_order).unwrap_or_default();
        Self {
            profile,
            configs,
            widths,
            ranks,
            order,
        }
    }

    pub(crate) fn widths(&self) -> &ColumnWidths {
        &self.widths
    }

    pub(crate) fn order(&self) -> &ColumnOrder {
        &self.order
    }

    pub(crate) fn reorder(&mut self, moved: Reordered) {
        let hidden: Vec<&'static str> = self
            .order
            .names()
            .iter()
            .copied()
            .filter(|name| !moved.order.contains(name))
            .collect();
        self.order.apply(moved);
        let names: Vec<&'static str> = self.order.names().iter().copied().chain(hidden).collect();
        self.order = ColumnOrder::new(names);

        let Some(ranks) = &self.ranks else {
            return;
        };

        for (rank, name) in self.order.names().iter().enumerate() {
            let Some(column) = ProcessColumn::from_mark(name) else {
                continue;
            };

            if let Err(err) = ranks.insert(column.id().to_string(), &(rank as u32)) {
                tracing::warn!(
                    ?err,
                    column = column.id(),
                    "could not keep the column order"
                );
            }
        }
    }

    pub(crate) fn placed(&self) -> Vec<ProcessColumn> {
        let named = self
            .order
            .names()
            .iter()
            .filter_map(|name| ProcessColumn::from_mark(name));
        let mut placed = vec![ProcessColumn::Name];

        for column in named.chain(ProcessColumn::ALL) {
            if !placed.contains(&column) {
                placed.push(column);
            }
        }
        placed
    }

    pub(crate) fn can_shift(&self, column: ProcessColumn, step: Step) -> bool {
        let placed = self.placed();
        placed
            .iter()
            .position(|c| *c == column)
            .is_some_and(|at| Self::target(at, step, placed.len()).is_some())
    }

    fn target(at: usize, step: Step, len: usize) -> Option<usize> {
        let to = match step {
            Step::Up => at.checked_sub(1)?,
            Step::Down => at + 1,
        };
        (at > 0 && to > 0 && to < len).then_some(to)
    }

    pub(crate) fn shift(&mut self, column: ProcessColumn, step: Step) {
        let mut placed = self.placed();
        let Some(at) = placed.iter().position(|c| *c == column) else {
            return;
        };

        let Some(to) = Self::target(at, step, placed.len()) else {
            return;
        };

        placed.swap(at, to);
        self.reorder(Reordered {
            order: placed.iter().map(|column| column.name()).collect(),
        });
    }

    pub(crate) fn is_default(&self) -> bool {
        self.placed() == ProcessColumn::ALL
            && ProcessColumn::ALL
                .into_iter()
                .all(|column| self.visible(column) == self.profile.column_default(column).visible)
    }

    pub(crate) fn reset(&mut self) {
        self.order = ColumnOrder::default();

        if let Some(ranks) = &self.ranks {
            if let Err(err) = ranks.clear() {
                tracing::warn!(?err, "could not forget the column order");
            }
        }

        for column in ProcessColumn::ALL {
            self.show(column, self.profile.column_default(column).visible);
        }
    }

    pub(crate) fn visible(&self, column: ProcessColumn) -> bool {
        self.config(column).visible
    }

    pub(crate) fn show(&mut self, column: ProcessColumn, visible: bool) {
        let config = self.config(column);

        if config.visible != visible {
            self.store(column, ColumnConfig { visible, ..config });
        }
    }

    fn config(&self, column: ProcessColumn) -> ColumnConfig {
        self.configs
            .as_ref()
            .and_then(|configs| configs.get(column.id()))
            .unwrap_or_else(|| self.profile.column_default(column))
    }

    pub(crate) fn toggle(&mut self, column: ProcessColumn) {
        let config = self.config(column);
        self.store(
            column,
            ColumnConfig {
                visible: !config.visible,
                ..config
            },
        );
    }

    fn store(&self, column: ProcessColumn, config: ColumnConfig) {
        let Some(configs) = &self.configs else {
            return;
        };

        let id = column.id();

        if let Err(err) = configs.upsert(id, |_| config) {
            tracing::warn!(?err, column = id, "could not keep the column appearance");
        }
    }

    pub(crate) fn columns(&self) -> Vec<ColumnState> {
        ProcessColumn::ALL
            .into_iter()
            .map(|column| {
                let config = self.config(column);
                ColumnState {
                    column,
                    width: self
                        .widths
                        .get(column.name())
                        .unwrap_or(config.width as f64),
                    min_width: MinWidth::of(column),
                    visible: config.visible,
                }
            })
            .collect()
    }

    pub(crate) fn resize(&mut self, drag: Resized) {
        self.widths.apply(drag);

        let Some(column) = ProcessColumn::from_mark(drag.column) else {
            tracing::warn!(
                column = drag.column,
                "resize of a column this page does not know"
            );

            return;
        };

        let width = drag.width.round().max(0.0) as u64;
        self.store(
            column,
            ColumnConfig {
                width,
                ..self.config(column)
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(columns: &[ProcessColumn]) -> Vec<&'static str> {
        columns.iter().map(|column| column.name()).collect()
    }

    #[test]
    fn a_hidden_column_is_not_dropped_from_the_order_by_a_move_without_it() {
        use ProcessColumn::*;
        let mut layout = ColumnLayout::default();
        layout.reorder(Reordered { order: names(&[Name, Pid, Memory, Cpu]) });
        layout.reorder(Reordered { order: names(&[Name, Cpu, Memory]) });
        assert_eq!(layout.order().names(), names(&[Name, Cpu, Memory, Pid]));
    }
}
