use super::*;

#[handler]
fn sort(In(this, Sort(column), _): In<ProcessesActor, Sort>) {
    if this.sort_column == column {
        this.descending = !this.descending;
    } else {
        this.descending = !column.sorts_ascending_first();
        this.sort_column = column;
    }
    this.push.send(ProcessesMsg::SetSort {
        column: this.sort_column,
        descending: this.descending,
    });
}

#[handler]
fn select(In(this, Select(pid), _): In<ProcessesActor, Select>) {
    this.select_windows(Some(pid));
}

#[handler]
fn select_linux(In(this, SelectLinux(key), _): In<ProcessesActor, SelectLinux>) {
    if this.selected.take().is_some() {
        this.push.send(ProcessesMsg::SetSelected(None));
    }
    this.selected_linux = Some(key);
    this.push
        .send(ProcessesMsg::SetSelectedLinux(this.selected_linux));
}

#[handler]
fn deselect(In(this, _msg, _): In<ProcessesActor, Deselect>) {
    this.clear_selection();
}

#[handler]
fn terminate(In(this, _msg, cx): In<ProcessesActor, Terminate>) {
    let Some(row) = this.selected_row() else {
        return;
    };
    if !row.takes_actions() {
        tracing::debug!(
            pid = row.pid,
            "a kernel process or the monitor itself is not ended"
        );
        return;
    }
    cx.task().spawn(act(
        WindowsAction::Kill { pid: row.pid },
        row.display_name.clone(),
        cx.async_ctx(),
    ));
}

#[handler]
fn run_group_command(
    In(this, RunGroupCommand { pids, command }, cx): In<ProcessesActor, RunGroupCommand>,
) {
    for row in this.rows.iter().filter(|row| pids.contains(&row.pid)) {
        let pid = row.pid;
        if !row.takes_actions() {
            tracing::debug!(
                pid,
                ?command,
                "a kernel process or the monitor itself is left out of its group"
            );
            continue;
        }
        let action = match command {
            GroupCommand::End => WindowsAction::Kill { pid },
            GroupCommand::Suspend => WindowsAction::Suspend { pid },
            GroupCommand::Resume => WindowsAction::Resume { pid },
        };
        cx.task()
            .spawn(act(action, row.display_name.clone(), cx.async_ctx()));
    }
}

#[handler]
fn run_new_task(In(this, _msg, _): In<ProcessesActor, RunNewTask>) {
    (this.shell)(ShellRequest::RunNewTask);
}

#[handler]
fn run_process_command(
    In(this, RunProcessCommand(command), cx): In<ProcessesActor, RunProcessCommand>,
) {
    let Some(row) = this.selected_row() else {
        return;
    };
    let pid = row.pid;
    let action = match command {
        ProcessCommand::Suspend => Some(WindowsAction::Suspend { pid }),
        ProcessCommand::Resume => Some(WindowsAction::Resume { pid }),
        ProcessCommand::Priority(priority) => Some(WindowsAction::SetPriority { pid, priority }),
        ProcessCommand::OpenFileLocation
        | ProcessCommand::Properties
        | ProcessCommand::SearchOnline => None,
    };
    if let Some(action) = action {
        if row.takes_actions() {
            cx.task()
                .spawn(act(action, row.display_name.clone(), cx.async_ctx()));
        } else {
            tracing::debug!(
                pid,
                ?command,
                "a kernel process or the monitor itself is left alone"
            );
        }
        return;
    }
    if let Some(request) = image_request(command, &row.exe_path, &row.name) {
        (this.shell)(request);
    }
}

#[handler]
fn run_image_command(
    In(
        this,
        RunImageCommand {
            command,
            exe_path,
            name,
        },
        _,
    ): In<ProcessesActor, RunImageCommand>,
) {
    let exe_path: Arc<str> = Arc::from(exe_path);
    let name: Arc<str> = Arc::from(name);
    if let Some(request) = image_request(command, &exe_path, &name) {
        (this.shell)(request);
    }
}

#[handler]
fn run_window_command(
    In(this, RunWindowCommand { handle, command }, _): In<ProcessesActor, RunWindowCommand>,
) {
    (this.shell)(ShellRequest::Window { handle, command });
}

#[handler]
fn dismiss_failure(In(this, _msg, _): In<ProcessesActor, DismissFailure>) {
    this.push.send(ProcessesMsg::SetFailure(None));
}

fn image_request(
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
