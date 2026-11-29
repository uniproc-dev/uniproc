use std::cell::RefCell;
use windows_reactor::{Grid, View};

#[derive(Default)]
pub struct RetainedView(RefCell<Option<View>>);

impl RetainedView {
    pub fn view(&self, presented: bool, build: impl FnOnce() -> View) -> View {
        if !presented {
            return self
                .0
                .borrow()
                .clone()
                .unwrap_or_else(|| Grid::new().into());
        }

        let view = build();
        self.0.replace(Some(view.clone()));
        view
    }
}
