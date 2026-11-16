use super::*;

#[handler]
fn open(In(this, OpenTool(tool), cx): In<SystemActor, OpenTool>) {
    let deps = this.deps;
    cx.task().spawn(tasks::open(tool, deps));
}

#[handler]
fn get(In(this, GetTool(tool), _): In<SystemActor, GetTool>) {
    if let Some(page) = tools::download(tool) {
        (this.deps.launch)(page);
    }
}

#[handler]
fn pin(In(this, PinTool(tool, pinned), _): In<SystemActor, PinTool>) {
    let pins = this.settings.pinned();

    if pinned {
        let next = pins
            .entries()
            .map(|(_, order)| order + 1)
            .max()
            .unwrap_or_default();

        if let Err(err) = pins.insert(tool.id().to_string(), &next) {
            tracing::warn!(?err, ?tool, "could not pin the tool");
        }
    } else {
        if let Err(err) = pins.remove(tool.id()) {
            tracing::warn!(?err, ?tool, "could not unpin the tool");
        }
    }

    this.publish_favourites();
}

#[handler]
fn forget(In(this, ForgetTool(tool), _): In<SystemActor, ForgetTool>) {
    if let Err(err) = this.settings.pinned().remove(tool.id()) {
        tracing::warn!(?err, ?tool, "could not unpin the tool");
    }

    if let Err(err) = this.settings.uses().remove(tool.id()) {
        tracing::warn!(?err, ?tool, "could not forget the uses of the tool");
    }

    this.publish_favourites();
}
