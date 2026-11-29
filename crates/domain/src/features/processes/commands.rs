use std::sync::Arc;

use app_contracts::features::agents::WindowsAction;
use app_contracts::features::processes::{GroupCommand, ProcessCommand};

use crate::platform::shell::ShellRequest;

pub(super) fn group_action(command: GroupCommand, pid: u32) -> WindowsAction {
    match command {
        GroupCommand::End => WindowsAction::Kill { pid },
        GroupCommand::Suspend => WindowsAction::Suspend { pid },
        GroupCommand::Resume => WindowsAction::Resume { pid },
    }
}

pub(super) fn process_action(command: ProcessCommand, pid: u32) -> Option<WindowsAction> {
    match command {
        ProcessCommand::Suspend => Some(WindowsAction::Suspend { pid }),
        ProcessCommand::Resume => Some(WindowsAction::Resume { pid }),
        ProcessCommand::Priority(priority) => Some(WindowsAction::SetPriority { pid, priority }),
        _ => None,
    }
}

pub(super) fn image_request(
    command: ProcessCommand,
    exe_path: &Arc<str>,
    name: &Arc<str>,
) -> Option<ShellRequest> {
    match command {
        ProcessCommand::OpenFileLocation if !exe_path.is_empty() => {
            Some(ShellRequest::RevealFile(exe_path.clone()))
        }
        ProcessCommand::Properties if !exe_path.is_empty() => {
            Some(ShellRequest::FileProperties(exe_path.clone()))
        }
        ProcessCommand::SearchOnline => Some(ShellRequest::SearchOnline(name.clone())),
        _ => None,
    }
}
