use std::rc::Rc;

use app_contracts::features::processes::{ProcessRow, WslEnvironment};

use super::grouping::Pins;
use crate::widgets::list_search::Search;

pub(crate) fn matches(row: &ProcessRow, search: &Search) -> bool {
    search.matches_pid(row.pid)
        || [
            row.display_name.as_ref(),
            row.name.as_ref(),
            row.exe_path.as_ref(),
            row.details.command_line.as_ref(),
        ]
        .into_iter()
        .any(|text| search.matches(text))
        || row
            .windows
            .as_deref()
            .into_iter()
            .flatten()
            .any(|window| search.matches(&window.title))
        || row
            .services
            .as_deref()
            .into_iter()
            .flatten()
            .any(|service| search.matches(&service.name) || search.matches(&service.display_name))
}

pub(crate) struct Matches {
    pub(crate) processes: Rc<[ProcessRow]>,
    pub(crate) wsl: Rc<[WslEnvironment]>,
}

impl Matches {
    pub(crate) fn collect(
        search: &Search,
        rows: &[ProcessRow],
        wsl: &[WslEnvironment],
        pins: &mut Pins,
    ) -> Self {
        let processes: Rc<[_]> = rows
            .iter()
            .filter(|row| matches(row, search))
            .cloned()
            .collect();

        pins.retain(|name, pin| {
            processes.iter().any(|row| row.name == *name)
                || (!rows.iter().any(|row| row.name == *name)
                    && [name.as_ref(), &pin.display_name, &pin.exe_path]
                        .into_iter()
                        .any(|text| search.matches(text)))
        });

        let wsl = wsl
            .iter()
            .filter_map(|environment| {
                if search.matches(&environment.name) {
                    return Some(environment.clone());
                }

                let processes: Vec<_> = environment
                    .processes
                    .iter()
                    .filter(|process| {
                        matches(&process.row, search) || search.matches_pid(process.global_pid)
                    })
                    .cloned()
                    .collect();

                (!processes.is_empty()).then(|| WslEnvironment {
                    processes: processes.into(),
                    ..environment.clone()
                })
            })
            .collect();

        Self { processes, wsl }
    }
}
