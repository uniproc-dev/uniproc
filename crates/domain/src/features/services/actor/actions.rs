use super::*;

#[handler]
fn run_new_task(In(this, _, _): In<ServicesActor, RunNewTask>) {
    (this.shell)(ShellRequest::RunNewTask);
}

#[handler]
fn open_services(In(this, _, _): In<ServicesActor, OpenServices>) {
    (this.launch)(Launch {
        file: "services.msc".into(),
        args: String::new(),
    });
}

#[handler]
fn file_properties(In(this, FileProperties(name), _): In<ServicesActor, FileProperties>) {
    if let Some(row) = this
        .rows
        .iter()
        .find(|row| row.name.as_ref() == name && !row.image_path.trim().is_empty())
    {
        match crate::platform::executable::executable_path(&row.image_path) {
            Ok(path) => (this.shell)(ShellRequest::FileProperties(path.into())),
            Err(err) => tracing::warn!(%name, %err, "could not resolve the service executable"),
        }
    }
}

#[handler]
fn sort(In(this, Sort(column), _): In<ServicesActor, Sort>) {
    if this.sort_column == column {
        this.descending = !this.descending;
    } else {
        this.sort_column = column;
        this.descending = false;
    }

    this.resort();
    this.push.send(ServicesMsg::SetSort {
        column: this.sort_column,
        descending: this.descending,
    });

    this.publish_rows();
}

#[handler]
fn select(In(this, Select(name), _): In<ServicesActor, Select>) {
    this.selected = Some(name.clone());
    this.push.send(ServicesMsg::SetSelected(Some(name)));
}

#[handler]
fn deselect(In(this, _msg, _): In<ServicesActor, Deselect>) {
    this.selected = None;
    this.push.send(ServicesMsg::SetSelected(None));
}

#[handler]
fn command(In(this, Command(kind), cx): In<ServicesActor, Command>) {
    let Some(name) = this.selected.clone() else {
        return;
    };

    if this.operations.iter().any(|op| op.name.as_ref() == name) {
        return;
    }

    let stops = matches!(
        kind,
        ServiceActionKind::Stop | ServiceActionKind::Pause | ServiceActionKind::Restart
    );

    if stops && *name == *SERVICE_NAME {
        return;
    }

    let target = this
        .rows
        .iter()
        .find(|row| *row.name == *name)
        .map_or_else(|| Arc::from(name.as_str()), |row| row.display_name.clone());
    let action = match kind {
        ServiceActionKind::Start => WindowsAction::ServiceStart { name: name.clone() },
        ServiceActionKind::Stop => WindowsAction::ServiceStop { name: name.clone() },
        ServiceActionKind::Pause => WindowsAction::ServicePause { name: name.clone() },
        ServiceActionKind::Resume => WindowsAction::ServiceResume { name: name.clone() },
        ServiceActionKind::Restart => WindowsAction::ServiceRestart { name: name.clone() },
    };

    this.operations.push(ServiceOperation {
        name: name.clone().into(),
        display_name: target.clone(),
    });

    this.publish_operations();
    let remote = cx.async_ctx();
    cx.task().spawn(tasks::act(remote, action, name, target));
}

#[handler]
fn dismiss_failure(In(this, _msg, _): In<ServicesActor, DismissFailure>) {
    this.push.send(ServicesMsg::SetFailure(None));
}
