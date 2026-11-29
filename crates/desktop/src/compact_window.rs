mod host;

use app_contracts::features::compact::{CompactBehavior, CompactPosition};
use domain::features::compact::settings::CompactSettings;
use guinea::feature::Install;
use guinea::winui::{Window, WindowContextExt, show_window};
use windows_reactor::{Callback, WindowBackdrop, WindowVisuals};

use crate::{layouts::ProcessesPreview, routes::ProcessesRoute};

pub use host::{HEIGHT, WIDTH, install_first_show};

pub fn window(settings: &CompactSettings) -> anyhow::Result<Window> {
    host::prepare(settings)?;
    Ok(declaration())
}

fn declaration() -> Window {
    Window::of::<ProcessesPreview>()
        .named("process-panel")
        .title(host::TITLE)
        .at(ProcessesRoute::Overview)
}

pub fn visuals() -> WindowVisuals {
    WindowVisuals::new()
        .backdrop(WindowBackdrop::Acrylic)
        .always_on_top(true)
        .minimizable(false)
}

pub fn toggle(settings: &CompactSettings, source: &'static str) -> Callback<()> {
    let settings = settings.clone();
    let open = show_window(declaration());

    Callback::new(move |()| {
        crate::window_timing::request(source);
        if let Err(error) = host::toggle(&settings, &open) {
            tracing::warn!(%error, "could not toggle compact view");
        }
        crate::window_timing::mark("compact_command_queued");
    })
}

pub fn install(cx: &Install) -> anyhow::Result<()> {
    if let Some(attachment) = cx.with_native_window(|native| host::attach(native.as_raw().cast())) {
        let guard = attachment?;
        cx.on_teardown(move || drop(guard));
    }
    Ok(())
}

pub fn hide() {
    if let Err(error) = host::hide() {
        tracing::warn!(%error, "could not hide compact view");
    }
}

pub fn apply_settings(edge: CompactPosition, behavior: CompactBehavior) {
    if let Err(error) = host::apply_settings(edge, behavior) {
        tracing::warn!(%error, "could not update compact view settings");
    }
}
