use std::collections::HashSet;
use std::rc::Rc;

use app_contracts::features::window::WindowPresentationChanged;
use guinea::prelude::*;

#[derive(Clone, Debug)]
pub(super) struct RootPresented {
    pub id: u64,
    pub shown: bool,
}

#[derive(Debug)]
struct ApplicationPresentationActor {
    visible: HashSet<u64>,
    presented: bool,
}

actor! { ApplicationPresentationActor {
    handlers { RootPresented }
    publishes { WindowPresentationChanged }
} }

#[handler]
fn root(
    In(this, RootPresented { id, shown }, cx): In<ApplicationPresentationActor, RootPresented>,
) {
    if shown {
        this.visible.insert(id);
    } else {
        this.visible.remove(&id);
    }

    let presented = !this.visible.is_empty();

    if presented != this.presented {
        this.presented = presented;
        cx.publish(WindowPresentationChanged(presented));
    }
}

#[derive(Clone)]
pub struct ApplicationPresentation(Rc<dyn Fn(u64, bool)>);

impl ApplicationPresentation {
    pub(super) fn update(&self, id: u64, shown: bool) {
        (self.0)(id, shown);
    }
}

plugin! { pub ApplicationPresentationPlugin { provides { ApplicationPresentation } } }

#[builds]
fn application_presentation(
    app: &mut PluginBuilder,
) -> anyhow::Result<ApplicationPresentationPlugin> {
    let actor = app.spawn(ApplicationPresentationActor {
        visible: HashSet::new(),
        presented: true,
    });

    Ok(ApplicationPresentationPlugin(ApplicationPresentation(
        Rc::new(move |id, shown| {
            actor.send(RootPresented { id, shown });
        }),
    )))
}
