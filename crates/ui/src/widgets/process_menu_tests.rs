use super::*;
use app_contracts::features::processes::{ProcessCategory, ProcessDetails};

fn row(pid: u32, status: ProcessStatus) -> ProcessRow {
    ProcessRow {
        pid,
        name: "chrome.exe".into(),
        display_name: "chrome.exe".into(),
        cpu_percent: 0.0,
        memory_bytes: 0,
        disk_bytes: 0,
        net_bytes: 0,
        gpu_percent: 0.0,
        gpu_memory_bytes: 0,
        exe_path: r"C:\Fixtures\chrome.exe".into(),
        package_full_name: Arc::from(""),
        owner: None,
        owner_pid: None,
        category: ProcessCategory::App,
        services: None,
        windows: None,
        details: Arc::new(ProcessDetails {
            status,
            ..Default::default()
        }),
        is_monitor: false,
    }
}

fn commands(lines: &[Line]) -> Vec<(ProcessesMark, MenuCommand, bool)> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Entry(entry) => Some((entry.mark, entry.command, entry.enabled)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_group_exposes_group_commands_and_ends_all_members() {
    use ProcessesMark::*;
    let l10n = L10n::default();
    let rows = [
        row(1, ProcessStatus::Running),
        row(2, ProcessStatus::Running),
        row(3, ProcessStatus::Running),
    ];
    let lines = group_lines(&rows[0], &rows, false, &l10n);
    let entries = commands(&lines);
    assert!(entries.contains(&(MenuEndGroup, MenuCommand::Group(GroupCommand::End), true)));
    assert!(entries.contains(&(
        MenuSuspendGroup,
        MenuCommand::Group(GroupCommand::Suspend),
        true
    )));
    assert!(entries.contains(&(
        MenuSearchOnline,
        MenuCommand::Process(ProcessCommand::SearchOnline),
        true
    )));
    for mark in [MenuEndTask, MenuSuspend, MenuResume, MenuResumeGroup] {
        assert!(!entries.iter().any(|(entry, _, _)| *entry == mark));
    }
    let label = lines.iter().find_map(|line| match line {
        Line::Entry(entry) if entry.mark == MenuEndGroup => {
            Some(entry.label.replace(['\u{2068}', '\u{2069}'], ""))
        }
        _ => None,
    });
    assert_eq!(label.as_deref(), Some("End all 3"));
}

#[test]
fn only_suspended_processes_offer_resume() {
    use ProcessesMark::*;
    let l10n = L10n::default();
    let checks = [
        (
            ProcessStatus::Running,
            MenuSuspend,
            ProcessCommand::Suspend,
            MenuResume,
        ),
        (
            ProcessStatus::Suspended,
            MenuResume,
            ProcessCommand::Resume,
            MenuSuspend,
        ),
    ];
    for (status, expected, command, absent) in checks {
        let entries = commands(&process_lines(&row(1, status), false, &l10n));
        assert!(entries.contains(&(expected, MenuCommand::Process(command), true)));
        assert!(!entries.iter().any(|(mark, _, _)| *mark == absent));
    }
}

#[test]
fn priority_entries_have_one_enabled_command_for_each_level() {
    use ProcessPriority::*;
    use ProcessesMark::*;
    let entries = commands(&priority_lines(Some(Normal), &L10n::default()));
    assert_eq!(
        entries,
        [
            (MenuPriorityRealtime, Realtime),
            (MenuPriorityHigh, High),
            (MenuPriorityAboveNormal, AboveNormal),
            (MenuPriorityNormal, Normal),
            (MenuPriorityBelowNormal, BelowNormal),
            (MenuPriorityLow, Idle),
        ]
        .map(|(mark, priority)| (
            mark,
            MenuCommand::Process(ProcessCommand::Priority(priority)),
            true
        ))
    );
}
