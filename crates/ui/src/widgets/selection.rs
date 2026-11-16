#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionMark {
    Keeper,
}

pub fn selection_indicator() -> windows_reactor::Border {
    use windows_reactor::{Border, HorizontalAlignment, ThemeBrush, Thickness, VerticalAlignment};

    Border::new()
        .opacity(1.0)
        .width(3.0)
        .height(16.0)
        .corner_radius(2.0)
        .background(ThemeBrush::Accent)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(5.0, 0.0, 0.0, 0.0))
}

pub fn selection_indicator_for(
    height: f64,
    band: crate::widgets::table_cell::Highlight,
) -> windows_reactor::View {
    use windows_reactor::{
        Border, CornerRadius, HorizontalAlignment, ThemeBrush, Thickness, VerticalAlignment,
    };

    if band.top && band.bottom {
        return selection_indicator().into();
    }

    let reach = (height + 16.0) / 2.0;

    let bar = Border::new()
        .width(3.0)
        .background(ThemeBrush::Accent)
        .horizontal_alignment(HorizontalAlignment::Left)
        .margin(Thickness::new(5.0, 0.0, 0.0, 0.0))
        .corner_radius(CornerRadius::new(
            if band.top {
                2.0
            } else {
                0.0
            },
            if band.top {
                2.0
            } else {
                0.0
            },
            if band.bottom {
                2.0
            } else {
                0.0
            },
            if band.bottom {
                2.0
            } else {
                0.0
            },
        ));

    match (band.top, band.bottom) {
        (true, false) => bar
            .height(reach)
            .vertical_alignment(VerticalAlignment::Bottom),
        (false, true) => bar.height(reach).vertical_alignment(VerticalAlignment::Top),
        _ => bar.vertical_alignment(VerticalAlignment::Stretch),
    }
    .into()
}

pub fn selected_cell(
    content: impl Into<windows_reactor::View>,
    selected: bool,
    mark: impl guinea::Mark,
) -> windows_reactor::View {
    use guinea::winui::MarkExt;
    use windows_reactor::{Grid, keyed};
    let mut layers = vec![keyed("content", content.into())];

    if selected {
        layers.push(keyed("selection", selection_indicator().mark(mark)));
    }

    Grid::new()
        .height(crate::theme::size::ProcessRow)
        .keyed_children(layers)
        .into()
}

pub fn keep_place<T, K: PartialEq>(
    items: &mut Vec<T>,
    key: K,
    holds: impl Fn(&T) -> bool,
    previous: Option<(K, usize)>,
) -> Option<(K, usize)> {
    let current = items.iter().position(holds)?;
    let target = previous
        .filter(|(pinned, _)| *pinned == key)
        .map_or(current, |(_, at)| at.min(items.len() - 1));

    if target != current {
        let item = items.remove(current);
        items.insert(target, item);
    }

    Some((key, target))
}

pub struct Pinned<T, K> {
    place: Option<(K, usize)>,
    held: Option<T>,
}

impl<T, K> Default for Pinned<T, K> {
    fn default() -> Self {
        Self {
            place: None,
            held: None,
        }
    }
}

impl<T: Clone, K: PartialEq + Clone> Pinned<T, K> {
    pub fn place(&mut self, items: &[T], selected: Option<K>, key: impl Fn(&T) -> K) -> Vec<T> {
        let mut placed = items.to_vec();
        let Some(selected) = selected else {
            *self = Self::default();
            return placed;
        };

        if self
            .place
            .as_ref()
            .is_some_and(|(pinned, _)| pinned != &selected)
        {
            *self = Self::default();
        }

        let holds = |item: &T| key(item) == selected;

        if !placed.iter().any(holds)
            && let Some(held) = self.held.clone()
        {
            let at = self
                .place
                .as_ref()
                .map_or(0, |(_, at)| *at)
                .min(placed.len());
            placed.insert(at, held);
        }

        self.place = keep_place(&mut placed, selected.clone(), holds, self.place.take());
        self.held = placed.iter().find(|item| holds(item)).cloned();
        placed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Item = (u32, &'static str);

    fn keys(items: &[Item]) -> Vec<u32> {
        items.iter().map(|item| item.0).collect()
    }

    fn place(pinned: &mut Pinned<Item, u32>, items: &[Item], selected: Option<u32>) -> Vec<u32> {
        keys(&pinned.place(items, selected, |item| item.0))
    }

    #[test]
    fn a_selected_item_keeps_its_place_when_newer_items_come_on_top() {
        let mut pinned = Pinned::default();
        assert_eq!(place(&mut pinned, &[(1, "a"), (2, "b"), (3, "c")], Some(2)), [1, 2, 3]);

        let placed = place(&mut pinned, &[(9, "x"), (8, "y"), (1, "a"), (2, "b"), (3, "c")], Some(2));

        assert_eq!(placed, [9, 2, 8, 1, 3]);
    }

    #[test]
    fn a_selected_item_that_leaves_stays_where_it_was() {
        let mut pinned = Pinned::default();
        place(&mut pinned, &[(1, "a"), (2, "b"), (3, "c")], Some(2));

        assert_eq!(place(&mut pinned, &[(1, "a"), (3, "c")], Some(2)), [1, 2, 3]);
        assert_eq!(place(&mut pinned, &[(1, "a"), (3, "c")], Some(2)), [1, 2, 3]);
    }

    #[test]
    fn selecting_another_item_lets_the_held_one_go() {
        let mut pinned = Pinned::default();
        place(&mut pinned, &[(1, "a"), (2, "b"), (3, "c")], Some(2));
        place(&mut pinned, &[(1, "a"), (3, "c")], Some(2));

        assert_eq!(place(&mut pinned, &[(1, "a"), (3, "c")], Some(3)), [1, 3]);
        assert_eq!(place(&mut pinned, &[(1, "a"), (3, "c")], None), [1, 3]);
    }

    #[test]
    fn a_held_item_shows_as_it_was_last_seen() {
        let mut pinned = Pinned::default();
        place(&mut pinned, &[(1, "a"), (2, "b")], Some(2));
        place(&mut pinned, &[(1, "a"), (2, "b, exited")], Some(2));

        let placed = pinned.place(&[(1, "a")], Some(2), |item| item.0);

        assert_eq!(placed, [(1, "a"), (2, "b, exited")]);
    }
}
