use app_contracts::features::compact::{CompactBehavior, CompactPosition};
use domain::features::compact::settings::CompactSettings;
use guinea::winui::{PanelHost, PanelMaterial};
use ui::theme::radius::Overlay;
use windows_reactor::PanelEdge;

pub fn edge(position: CompactPosition) -> PanelEdge {
    match position {
        CompactPosition::Top => PanelEdge::Top,
        CompactPosition::Right => PanelEdge::Right,
        CompactPosition::Bottom => PanelEdge::Bottom,
        CompactPosition::Left => PanelEdge::Left,
    }
}

pub fn host(settings: &CompactSettings) -> PanelHost {
    PanelHost::new(600.0, 500.0)
        .edge_centered(edge(settings.position_choice()), 12.0)
        .auto_hide(settings.behavior_choice() == CompactBehavior::Transient)
        .material(PanelMaterial::Acrylic)
        .corner_radius(Overlay)
        .border(true)
        .noise_opacity(0.02)
        .shade_opacity(0.08)
        .shadow(true)
}
