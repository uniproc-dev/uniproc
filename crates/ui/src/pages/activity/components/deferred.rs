use std::any::Any;
use std::rc::Rc;
use windows_reactor::{Callback, Component, ComponentContext, Context, View, ViewContext};

pub type AfterFrame = fn(Callback<()>) -> Box<dyn Any>;

pub fn frame_context() -> &'static Context<Option<AfterFrame>> {
    thread_local! {
        static CONTEXT: &'static Context<Option<AfterFrame>> = Box::leak(Box::new(Context::new(None)));
    }

    CONTEXT.with(|context| *context)
}

#[derive(Clone)]
struct Content {
    placeholder: View,
    build: Rc<dyn Fn() -> View>,
}

impl PartialEq for Content {
    fn eq(&self, other: &Self) -> bool {
        self.placeholder == other.placeholder && Rc::ptr_eq(&self.build, &other.build)
    }
}

struct Deferred(bool);

pub fn deferred(placeholder: View, build: impl Fn() -> View + 'static) -> View {
    View::component::<Deferred>(Content {
        placeholder,
        build: Rc::new(build),
    })
}

impl Component for Deferred {
    type Input = Content;
    type Message = ();

    fn create(_: &Content, _: &ComponentContext<Self>) -> Self {
        Self(false)
    }

    fn update(&mut self, _: (), _: &ComponentContext<Self>) {
        self.0 = true;
    }

    fn view(&self, input: &Content, cx: &mut ViewContext<Self>) -> View {
        let after = cx.use_context(frame_context());

        if self.0 || after.is_none() {
            return (input.build)();
        }

        let ready = cx.message(());
        cx.use_effect_guard("uniproc::activity::first_frame", (), move || {
            after.unwrap()(ready)
        });

        input.placeholder.clone()
    }
}
