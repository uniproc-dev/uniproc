use super::*;

#[handler]
fn on_events(In(this, batch, cx): In<ActivityActor, WindowsProcessEvents>) {
    this.heard.push(Heard::Events(batch));
    this.stale = true;

    cx.task().spawn_optional(this.work());
}

#[handler]
fn on_report(In(this, msg, cx): In<ActivityActor, WindowsReportMessage>) {
    if let WindowsReportMessage::Report(report) = msg {
        this.heard.push(Heard::Running(report));
    }

    cx.task().spawn_optional(this.work());
}

#[handler]
fn refresh(In(this, _msg, cx): In<ActivityActor, Refresh>) {
    this.publish();

    cx.task().spawn_optional(this.work());
}

#[handler]
fn flush(In(this, _msg, cx): In<ActivityActor, Flush>) {
    if this.stale {
        this.publish();
    }

    cx.task().spawn_optional(this.work());
}

#[handler]
fn on_worked(In(this, Worked { log, view, hovered }, cx): In<ActivityActor, Worked>) {
    this.log = Some(log);

    match view {
        Some((asked, view)) if asked == this.asked => {
            this.push.send(ActivityMsg::View(Arc::new(view)))
        }
        Some(_) if this.presented => this.wanted = true,
        Some(_) => this.stale = true,
        None => {}
    }

    if this.presented {
        if let Some(hovered) = hovered {
            this.push.send(ActivityMsg::Hovered(hovered));
        }
    }

    cx.task().spawn_optional(this.work());
}

#[handler]
fn window_presentation(
    In(this, WindowPresentationChanged(shown), cx): In<ActivityActor, WindowPresentationChanged>,
) {
    if this.presented == shown {
        return;
    }

    this.presented = shown;

    if shown {
        this.reask();
    } else {
        this.asked += 1;
        this.wanted = false;
        this.hovering = None;
        this.stale = true;
    }

    cx.task().spawn_optional(this.work());
}
