use super::*;

#[handler]
fn rescan(In(this, _, cx): In<SystemActor, Rescan>) {
    let locate = this.deps.locate;
    cx.task()
        .pushing_with(this.push, |missing: Vec<SystemTool>| {
            SystemMsg::Missing(Rc::from(missing))
        })
        .spawn(async move { tools::missing(locate) });
}

#[handler]
fn on_opened(In(this, opened, cx): In<SystemActor, Opened>) {
    let tool = match opened {
        Opened::Launched(tool) => tool,
        Opened::Gone(tool) => {
            tracing::info!(?tool, "system tool is gone, looking again");
            let locate = this.deps.locate;
            cx.task()
                .pushing_with(this.push, |missing: Vec<SystemTool>| {
                    SystemMsg::Missing(Rc::from(missing))
                })
                .spawn(async move { tools::missing(locate) });
            return;
        }
    };

    let uses = this.settings.uses();
    let before = uses.get(tool.id()).unwrap_or_default();
    let now = ToolUse {
        count: before.count.saturating_add(1),
        last_ms: now_ms(),
    };

    if let Err(err) = uses.insert(tool.id().to_string(), &now) {
        tracing::warn!(?err, ?tool, "could not count a use of the tool");
    }

    this.publish_favourites();
}
