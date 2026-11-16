use std::collections::HashSet;
use windows_reactor::InputModifiers;

use super::grouping::Selection;

#[derive(Clone, Default)]
pub struct SelectionSet {
    pub(crate) entries: Vec<(Selection, Vec<u32>)>,
    anchor: Option<Selection>,
    focus: Option<Selection>,
}

impl SelectionSet {
    pub(crate) fn single(key: Selection, pids: Vec<u32>) -> Self {
        Self {
            entries: vec![(key, pids)],
            anchor: Some(key),
            focus: Some(key),
        }
    }

    pub(crate) fn individuals(&self) -> Self {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();

        for (key, pids) in &self.entries {
            if let Selection::Linux(pid) = key {
                if seen.insert(Selection::Linux(*pid)) {
                    entries.push((Selection::Linux(*pid), Vec::new()));
                }
            } else {
                for pid in pids {
                    if seen.insert(Selection::Process(*pid)) {
                        entries.push((Selection::Process(*pid), vec![*pid]));
                    }
                }
            }
        }

        let individual = |key| match key {
            Selection::Group(pid) => Selection::Process(pid),
            key => key,
        };
        Self {
            entries,
            anchor: self.anchor.map(individual),
            focus: self.focus.map(individual),
        }
    }

    pub(crate) fn primary(&self) -> Option<Selection> {
        self.focus
            .filter(|key| self.entries.iter().any(|(entry, _)| entry == key))
            .or_else(|| self.entries.last().map(|(key, _)| *key))
    }

    pub(crate) fn linux_pids(&self) -> Vec<u32> {
        self.entries
            .iter()
            .filter_map(|(key, _)| match key {
                Selection::Linux(pid) => Some(*pid),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn pids(&self) -> Vec<u32> {
        let mut seen = HashSet::new();
        self.entries
            .iter()
            .flat_map(|(_, pids)| pids)
            .copied()
            .filter(|pid| seen.insert(*pid))
            .collect()
    }

    pub(crate) fn pick(
        &self,
        key: Selection,
        order: &[(Selection, Vec<u32>)],
        modifiers: InputModifiers,
        right: bool,
    ) -> Self {
        let Some(clicked) = order.iter().find(|(candidate, _)| *candidate == key) else {
            return self.clone();
        };

        let selected: HashSet<_> = self.pids().into_iter().collect();
        let contains = if matches!(key, Selection::Linux(_)) {
            self.entries.iter().any(|(candidate, _)| *candidate == key)
        } else {
            !clicked.1.is_empty() && clicked.1.iter().all(|pid| selected.contains(pid))
        };

        if right && contains {
            return self.clone();
        }

        let control = modifiers.contains(InputModifiers::CONTROL);

        if modifiers.contains(InputModifiers::SHIFT) {
            if let Some(start) = order
                .iter()
                .position(|(candidate, _)| Some(*candidate) == self.anchor)
            {
                let end = order
                    .iter()
                    .position(|(candidate, _)| *candidate == key)
                    .unwrap();
                let mut next = if control {
                    self.clone()
                } else {
                    Self {
                        entries: Vec::new(),
                        anchor: self.anchor,
                        focus: Some(key),
                    }
                };

                next.focus = Some(key);
                let mut keys: HashSet<_> = next.entries.iter().map(|(key, _)| *key).collect();

                for entry in &order[start.min(end)..=start.max(end)] {
                    if keys.insert(entry.0) {
                        next.entries.push(entry.clone());
                    }
                }

                return next;
            }
        }

        if !control || right {
            return Self::single(key, clicked.1.clone());
        }

        let mut next = self.clone();
        next.anchor = Some(key);
        next.focus = Some(key);

        if contains {
            let removing: HashSet<_> = clicked.1.iter().copied().collect();
            next.entries = next
                .entries
                .into_iter()
                .flat_map(|(candidate, pids)| {
                    if candidate == key {
                        Vec::new()
                    } else if pids.iter().any(|pid| removing.contains(pid)) {
                        pids.into_iter()
                            .filter(|pid| !removing.contains(pid))
                            .map(|pid| (Selection::Process(pid), vec![pid]))
                            .collect()
                    } else {
                        vec![(candidate, pids)]
                    }
                })
                .collect();
        } else {
            next.entries.push(clicked.clone());
        }
        next
    }
}
