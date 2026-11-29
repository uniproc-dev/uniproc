use std::time::{Duration, Instant};

use guinea::winui::MarkExt;
use windows_reactor::{
    Border, Component, ComponentContext, ComponentTimer, CornerRadius, Grid, HorizontalAlignment,
    ThemeBrush, Thickness, VerticalAlignment, View, ViewContext, keyed,
};

use crate::bindings::UISettings;
use crate::widgets::table_cell::Highlight;

#[derive(guinea::Mark, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionMark {
    Keeper,
}

const INDICATOR_LENGTH: f64 = 16.0;

fn indicator_border() -> Border {
    Border::new()
        .opacity(1.0)
        .width(3.0)
        .corner_radius(2.0)
        .background(ThemeBrush::Accent)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(5.0, 0.0, 0.0, 0.0))
}

#[derive(Clone, PartialEq)]
struct Indicator {
    border: Border,
    length: f64,
}

struct IndicatorMotion {
    started: Option<Instant>,
    progress: f64,
    tick: Option<ComponentTimer>,
}

impl IndicatorMotion {
    const DURATION: Duration = Duration::from_millis(144);
    const FRAME: Duration = Duration::from_millis(16);
}

impl Component for IndicatorMotion {
    type Input = Indicator;
    type Message = ();

    fn create(_: &Indicator, cx: &ComponentContext<Self>) -> Self {
        let animate = UISettings::new()
            .and_then(|settings| settings.AnimationsEnabled())
            .unwrap_or(false);

        Self {
            started: animate.then(Instant::now),
            progress: if animate {
                0.0
            } else {
                1.0
            },
            tick: animate.then(|| cx.set_timeout(Self::FRAME, ())),
        }
    }

    fn update(&mut self, _: (), cx: &ComponentContext<Self>) {
        let Some(started) = self.started else {
            return;
        };

        let elapsed = started.elapsed();
        let fraction = (elapsed.as_secs_f64() / Self::DURATION.as_secs_f64()).min(1.0);
        self.progress = 1.0 - (1.0 - fraction).powi(3);
        self.tick = if elapsed < Self::DURATION {
            Some(cx.set_timeout(Self::FRAME, ()))
        } else {
            self.started = None;
            None
        };
    }

    fn view(&self, input: &Indicator, _: &mut ViewContext<Self>) -> View {
        input
            .border
            .clone()
            .height(input.length * self.progress)
            .into()
    }
}

fn animate_indicator(border: Border, length: f64) -> View {
    View::component::<IndicatorMotion>(Indicator { border, length })
}

pub fn selection_indicator(mark: impl guinea::Mark, margin: Thickness) -> View {
    animate_indicator(
        indicator_border().mark(mark).margin(margin),
        INDICATOR_LENGTH,
    )
}

pub fn selection_indicator_for(height: f64, band: Highlight) -> View {
    if band.top && band.bottom {
        return animate_indicator(indicator_border(), INDICATOR_LENGTH);
    }

    let reach = (height + INDICATOR_LENGTH) / 2.0;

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

    let (length, alignment) = match (band.top, band.bottom) {
        (true, false) => (reach, VerticalAlignment::Bottom),
        (false, true) => (reach, VerticalAlignment::Top),
        _ => (height, VerticalAlignment::Center),
    };
    animate_indicator(bar.vertical_alignment(alignment), length)
}

pub fn selected_cell(content: impl Into<View>, selected: bool, mark: impl guinea::Mark) -> View {
    let mut layers = vec![keyed("content", content.into())];

    if selected {
        layers.push(keyed(
            "selection",
            animate_indicator(indicator_border().mark(mark), INDICATOR_LENGTH),
        ));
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
