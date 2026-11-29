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

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: Selection = Selection::Process(10);
    const CHROME: Selection = Selection::Group(21);
    const CMD: Selection = Selection::Process(40);
    const IDLE: Selection = Selection::Process(50);

    fn windows_order() -> Vec<(Selection, Vec<u32>)> {
        vec![
            (NOTE, vec![10]),
            (CHROME, vec![21, 22, 23]),
            (CMD, vec![40]),
            (IDLE, vec![50]),
        ]
    }

    #[test]
    fn ctrl_toggles_and_right_click_preserves_only_an_existing_selection() {
        let order = windows_order();
        let initial = SelectionSet::single(NOTE, vec![10]);
        let both = initial.pick(CHROME, &order, InputModifiers::CONTROL, false);
        assert_eq!(both.pids(), [10, 21, 22, 23]);

        let both = both.pick(NOTE, &order, InputModifiers::default(), true);
        assert_eq!(both.pids(), [10, 21, 22, 23]);
        assert_eq!(
            both.pick(IDLE, &order, InputModifiers::default(), true)
                .pids(),
            [50]
        );

        let chrome = both.pick(NOTE, &order, InputModifiers::CONTROL, false);
        assert_eq!(chrome.pids(), [21, 22, 23]);
        assert!(
            chrome
                .pick(CHROME, &order, InputModifiers::CONTROL, false)
                .pids()
                .is_empty()
        );
    }

    #[test]
    fn shift_uses_visible_order_and_ctrl_shift_preserves_an_existing_target() {
        let order = windows_order();
        let initial = SelectionSet::single(NOTE, vec![10]);
        let through_cmd = initial.pick(CMD, &order, InputModifiers::SHIFT, false);
        assert_eq!(through_cmd.pids(), [10, 21, 22, 23, 40]);
        assert_eq!(
            through_cmd
                .pick(CHROME, &order, InputModifiers::SHIFT, false)
                .pids(),
            [10, 21, 22, 23]
        );

        let separate =
            SelectionSet::single(CMD, vec![40]).pick(NOTE, &order, InputModifiers::CONTROL, false);
        let mut modifiers = InputModifiers::CONTROL;
        modifiers |= InputModifiers::SHIFT;
        let added = separate.pick(
            CHROME,
            &order,
            modifiers,
            false,
        );
        let mut pids = added.pids();
        pids.sort_unstable();
        assert_eq!(pids, [10, 21, 22, 23, 40]);
        assert_eq!(
            added
                .pick(CMD, &order, InputModifiers::default(), false)
                .pids(),
            [40]
        );
    }

    #[test]
    fn ctrl_removing_a_member_replaces_the_group_with_the_remaining_individuals() {
        let mut order = windows_order();
        let member = Selection::Process(21);
        order.insert(2, (member, vec![21]));
        let chrome = SelectionSet::single(CHROME, vec![21, 22, 23]);
        let remaining = chrome.pick(member, &order, InputModifiers::CONTROL, false);
        assert_eq!(
            remaining.entries,
            [
                (Selection::Process(22), vec![22]),
                (Selection::Process(23), vec![23])
            ]
        );
    }

    #[test]
    fn range_selection_and_ctrl_toggling_keep_linux_and_windows_with_the_same_pid_distinct() {
        let init = Selection::Linux(10);
        let bash = Selection::Linux(90);
        let order = [
            (NOTE, vec![10]),
            (bash, vec![]),
            (Selection::Linux(95), vec![]),
            (init, vec![]),
        ];
        let linux =
            SelectionSet::single(init, vec![]).pick(bash, &order, InputModifiers::SHIFT, false);
        assert_eq!(linux.linux_pids(), [90, 95, 10]);
        assert!(linux.pids().is_empty());

        let both = linux.pick(NOTE, &order, InputModifiers::CONTROL, false);
        assert_eq!(both.pids(), [10]);
        assert_eq!(both.linux_pids(), [90, 95, 10]);
        let remaining = both.pick(init, &order, InputModifiers::CONTROL, false);
        assert_eq!(remaining.pids(), [10]);
        assert_eq!(remaining.linux_pids(), [90, 95]);
    }
}
