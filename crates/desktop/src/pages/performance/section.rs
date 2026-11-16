use ui::pages::performance::PerformanceSection;
use windows_reactor::Context;

pub(super) fn section_context() -> &'static Context<PerformanceSection> {
    thread_local! {
        static SECTION: &'static Context<PerformanceSection> =
            Box::leak(Box::new(Context::new(PerformanceSection::Overview)));
    }

    SECTION.with(|context| *context)
}
