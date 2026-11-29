use std::time::Duration;

use ui::pages::services::{OperationsProps, operations, operations_height};
use windows_reactor::{
    Component, ComponentContext, ComponentTimer, Context, Grid, View, ViewContext,
};

pub(super) fn presentation_context() -> &'static Context<bool> {
    thread_local! {
        static PRESENTED: &'static Context<bool> = Box::leak(Box::new(Context::new(true)));
    }
    PRESENTED.with(|context| *context)
}

pub(super) struct ServiceOperations {
    shown: OperationsProps,
    height: f64,
    from: f64,
    target: f64,
    frame: u32,
    timer: Option<ComponentTimer>,
    active: bool,
}

// TODO: Replace timer-driven height animation with the reactor's native property animation API when available.
struct Motion;

#[expect(non_upper_case_globals)]
impl Motion {
    const Frames: u32 = 12;
    const Frame: Duration = Duration::from_nanos(16_666_667);
}

pub(super) enum Message {
    Frame,
    Presented(bool),
}

impl Component for ServiceOperations {
    type Input = OperationsProps;
    type Message = Message;

    fn create(input: &OperationsProps, cx: &ComponentContext<Self>) -> Self {
        let target = operations_height(input.operations.len());
        Self {
            shown: input.clone(),
            height: 0.0,
            from: 0.0,
            target,
            frame: 0,
            timer: (target > 0.0).then(|| cx.set_timeout(Motion::Frame, Message::Frame)),
            active: true,
        }
    }

    fn input_changed(&mut self, input: &OperationsProps, cx: &ComponentContext<Self>) {
        if !input.operations.is_empty() {
            self.shown = input.clone();
        }

        let target = operations_height(input.operations.len());

        if self.target != target {
            self.from = self.height;
            self.target = target;
            self.frame = 0;
            self.timer = self
                .active
                .then(|| cx.set_timeout(Motion::Frame, Message::Frame));
        }
    }

    fn update(&mut self, message: Message, cx: &ComponentContext<Self>) {
        if let Message::Presented(active) = message {
            self.active = active;
            self.timer = (active && self.height != self.target)
                .then(|| cx.set_timeout(Motion::Frame, Message::Frame));
            return;
        }

        if !self.active {
            self.timer = None;
            return;
        }

        self.frame += 1;
        let progress = (self.frame as f64 / Motion::Frames as f64).min(1.0);
        let eased = if progress < 0.5 {
            4.0 * progress.powi(3)
        } else {
            1.0 - 4.0 * (1.0 - progress).powi(3)
        };

        self.height = self.from + (self.target - self.from) * eased;
        self.timer =
            (self.frame < Motion::Frames).then(|| cx.set_timeout(Motion::Frame, Message::Frame));
    }

    fn view(&self, _: &OperationsProps, cx: &mut ViewContext<Self>) -> View {
        let active = cx.use_context(presentation_context());
        let notify = cx.callback(Message::Presented);
        cx.use_effect("service_operations_presentation", active, move || {
            notify.call(active);
            None
        });

        if self.height == 0.0 && self.target == 0.0 {
            #[cfg(feature = "native-ui-test")]
            crate::native_ui_test::services_pointer::observe_panel(0, active);
            return Grid::new().into();
        }

        #[cfg(feature = "native-ui-test")]
        crate::native_ui_test::services_pointer::observe_panel(self.shown.operations.len(), active);
        operations(&self.shown, self.target > 0.0, self.height, active)
    }
}
