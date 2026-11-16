use super::*;

#[handler]
fn handle_refresh(In(this, _, cx): In<WslActor, RefreshDistros>) {
    if this.scanning {
        return;
    }

    this.scanning = true;
    let scan = (this.scan)(Scan::Timeout);
    cx.task().spawn(tasks::scan(scan));
}
