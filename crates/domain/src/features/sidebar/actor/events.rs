use super::*;

#[handler]
fn refresh(In(this, _, _): In<SidebarActor, Refresh>) {
    this.publish();
}
