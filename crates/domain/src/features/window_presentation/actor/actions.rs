use super::*;

#[handler]
fn set_presented(
    In(this, SetWindowPresented(shown), cx): In<WindowPresentationActor, SetWindowPresented>,
) {
    if this.presented == shown {
        return;
    }
    this.presented = shown;
    this.push.send(shown);
    cx.publish(WindowPresentationChanged(shown));
}
