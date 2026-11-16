use super::{WindowPresentationFeature, WindowPresentationSource};
use app_contracts::features::window::{
    SetWindowPresented, WindowPresentationChanged, WindowPresentationState,
};
use guinea::app::Harness;
use std::{cell::RefCell, rc::Rc};

#[guinea::test(iterations = 4)]
fn presentation_changes_are_published_once_and_manual_sources_need_no_native_window(
    h: &mut Harness,
) {
    h.app(|app| app.plugin::<super::ApplicationPresentationPlugin>(())).unwrap();
    h.install::<WindowPresentationFeature>(&WindowPresentationSource::Manual)
        .unwrap();
    assert!(h.state::<WindowPresentationState>().presented);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let _subscription = h
        .bus()
        .subscribe_fn(move |WindowPresentationChanged(value)| events.borrow_mut().push(value));
    for value in [false, false, true, true] {
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(value));
        h.settled();
        assert_eq!(h.state::<WindowPresentationState>().presented, value);
    }
    assert_eq!(&*seen.borrow(), &[false, true]);
}

#[guinea::test(iterations = 4)]
fn only_hiding_the_last_presented_root_pauses_the_application(h: &mut Harness) {
    let super::ApplicationPresentationPlugin(application) = h.app(|app| {
        app.plugin::<super::ApplicationPresentationPlugin>(())
    }).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let _subscription = h.bus().subscribe_fn(move |WindowPresentationChanged(value)| {
        events.borrow_mut().push(value);
    });
    application.update(1, true);
    application.update(2, true);
    application.update(1, false);
    h.settled();
    assert!(seen.borrow().is_empty());
    application.update(2, false);
    h.settled();
    assert_eq!(&*seen.borrow(), &[false]);
    application.update(1, true);
    application.update(2, false);
    h.settled();
    assert_eq!(&*seen.borrow(), &[false, true]);
}
