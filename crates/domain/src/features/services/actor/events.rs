use super::*;

#[handler]
fn on_pressed_away(In(this, _, _): In<ServicesActor, PressedAway>) {
    this.selected = None;
    this.push.send(ServicesMsg::SetSelected(None));
}

#[handler]
fn on_windows_report(In(this, msg, _): In<ServicesActor, WindowsReportMessage>) {
    let WindowsReportMessage::Report(report) = msg else {
        return;
    };

    let identity = Arc::downgrade(&report.services);
    if this
        .last_services
        .as_ref()
        .is_some_and(|previous| Weak::ptr_eq(previous, &identity))
    {
        return;
    }
    this.last_services = Some(identity);

    let mut rows: Vec<ServiceRow> = report.services.iter().map(to_row).collect();

    sort_rows(&mut rows, this.sort_column, this.descending);
    this.rows = Rc::from(rows);

    if let Some(selected) = &this.selected
        && !this.rows.iter().any(|r| *r.name == **selected)
    {
        this.selected = None;
        this.push.send(ServicesMsg::SetSelected(None));
    }

    this.publish_rows();
}

#[handler]
fn on_acted(
    In(
        this,
        Acted {
            name,
            action,
            target,
            outcome,
        },
        _,
    ): In<ServicesActor, Acted>,
) {
    this.operations.retain(|op| op.name.as_ref() != name);
    this.publish_operations();

    if outcome == ActionOutcome::Done {
        return;
    }
    tracing::warn!(?action, ?outcome, "the action did not go through");
    this.push.send(ServicesMsg::SetFailure(Some(ActionFailure {
        action,
        target,
        outcome,
    })));
}
