use super::*;

#[handler]
fn set_presented(
    In(this, SetWindowPresented(shown), _): In<WindowPresentationActor, SetWindowPresented>,
) {
    if this.presented == shown {
        return;
    }

    this.presented = shown;
    this.push.send(shown);
    this.application.update(this.id, shown);
}
