use app_contracts::features::window::{Deactivated, PressedAway};
use guinea::actor::event_bus::EventBus;
use guinea::winui::{Page, PageCx};
use std::rc::Rc;
use windows_reactor::Callback;

pub fn watch<P: Page>(
    cx: &mut PageCx<'_, '_, P>,
    menu: Option<Callback<()>>,
    selection: Option<Callback<()>>,
) {
    let bus = cx.bus();
    cx.use_effect_guard("uniproc::table_events", (), move || {
        subscribe(bus, menu, selection)
    });
}

pub fn subscribe(
    bus: Rc<EventBus>,
    menu: Option<Callback<()>>,
    selection: Option<Callback<()>>,
) -> impl Sized + 'static {
    let inactive = menu.clone();
    let away = bus.subscribe_fn(move |_: PressedAway| {
        if let Some(menu) = &menu {
            menu.call(());
        }

        if let Some(selection) = &selection {
            selection.call(());
        }
    });

    let inactive = bus.subscribe_fn(move |_: Deactivated| {
        if let Some(menu) = &inactive {
            menu.call(());
        }
    });
    (away, inactive)
}
