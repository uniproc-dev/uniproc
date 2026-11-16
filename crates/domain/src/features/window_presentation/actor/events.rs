use super::*;

#[handler]
fn presented(In(this, Presented(shown), _): In<WindowPresentationActor, Presented>) {
    tracing::debug!(root = this.id, shown, "window presentation changed");

    if this.presented == shown {
        return;
    }

    this.presented = shown;
    this.push.send(shown);
    this.application.update(this.id, shown);
}

#[handler]
fn registered(In(this, _, _): In<WindowPresentationActor, Registered>) {
    this.application.update(this.id, this.presented);
}
