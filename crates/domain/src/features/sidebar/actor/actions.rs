use super::*;

#[handler]
fn toggle(In(this, _, _): In<SidebarActor, Toggle>) {
    let open = !this.settings.open().get();
    this.settings.open().set(open);
    this.publish();
}

#[handler]
fn set_open(In(this, SetOpen(open), _): In<SidebarActor, SetOpen>) {
    this.settings.open().set(open);
    this.publish();
}

#[handler]
fn set_width(In(this, SetWidth(width), _): In<SidebarActor, SetWidth>) {
    this.settings.width().set(width);
    this.publish();
}
