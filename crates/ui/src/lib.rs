#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::all
)]
mod bindings;
pub mod format;
pub mod l10n;
mod layouts;
pub mod pages;
pub mod theme;
pub mod widgets;

pub use layouts::{
    ProcessesPanelMark, ServiceTrouble, ShellNav, ShellProps, SidebarChartsProps, SidebarMark,
    SidebarTileProps, SplashMark, SplashProps, processes_panel, shell_view, sidebar_charts,
    sidebar_tile, splash_view,
};
