use super::*;

#[handler]
fn presented(In(this, Presented(shown), cx): In<WindowPresentationActor, Presented>) {
    if this.presented == shown {
        return;
    }
    this.presented = shown;
    this.push.send(shown);
    cx.publish(WindowPresentationChanged(shown));
}
