use app_contracts::features::compact::{CompactBehavior, CompactMonitor, CompactPosition};
use domain::features::compact::settings::CompactSettings;
use guinea::winui::{PanelHost, PanelMaterial, Window};
use ui::theme::radius::Overlay;
use windows_reactor::{PanelEdge, PanelMonitor};

use crate::{layouts::ProcessesPreview, routes::ProcessesRoute};

pub fn window(settings: &CompactSettings) -> Window {
    Window::of::<ProcessesPreview>()
        .named("process-panel")
        .title("Processes")
        .at(ProcessesRoute::Overview)
        .host(host(settings))
}

pub fn edge(position: CompactPosition) -> PanelEdge {
    match position {
        CompactPosition::Top => PanelEdge::Top,
        CompactPosition::Right => PanelEdge::Right,
        CompactPosition::Bottom => PanelEdge::Bottom,
        CompactPosition::Left => PanelEdge::Left,
    }
}

pub fn monitor(selection: CompactMonitor) -> PanelMonitor {
    match selection {
        CompactMonitor::Current => PanelMonitor::Current,
        CompactMonitor::ActiveWindow => PanelMonitor::ForegroundWindow,
    }
}

pub fn host(settings: &CompactSettings) -> PanelHost {
    PanelHost::new(600.0, 500.0)
        .edge_centered(edge(settings.position_choice()), 12.0)
        .monitor(monitor(settings.monitor_choice()))
        .auto_hide(settings.behavior_choice() == CompactBehavior::Transient)
        .material(PanelMaterial::Acrylic)
        .corner_radius(Overlay)
        .border(true)
        .noise_opacity(0.02)
        .shade_opacity(0.08)
        .shadow(true)
}
