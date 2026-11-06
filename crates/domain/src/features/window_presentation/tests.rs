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
