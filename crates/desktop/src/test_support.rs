use crate::platform::{Platform, PlatformDeps};
use amethystate::Store;
use app_contracts::l10n::L10n;
use domain::features::compact::CompactDeps;
use guinea::app::Harness;
use guinea::winui::Window;
use guinea::winui::harness::Mounted;
use guinea_plugin_l10n::{L10nConfig, L10nPlugin};
use guinea_plugin_store::{StoreConfig, StorePlugin};

pub fn install(h: &mut Harness) -> Store {
    install_with(h, PlatformDeps::default())
}

pub fn install_with(h: &mut Harness, mut deps: PlatformDeps) -> Store {
    deps.compact = CompactDeps::without_shortcuts();

    let store = h
        .app(|app| {
            app.plugin::<Platform>(deps)?;
            let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
            app.plugin::<L10nPlugin<L10n>>(L10nConfig::new("en").remembered_in(store.clone()))?;
            app.plugin::<domain::features::window_presentation::ApplicationPresentationPlugin>(())?;
            app.install::<domain::features::process_chart::ProcessChartFeature>()?;
            app.install::<domain::features::compact::CompactFeature>()?;
            Ok(store)
        })
        .unwrap();
    h.install::<domain::features::window_presentation::WindowPresentationFeature>(
        &domain::features::window_presentation::WindowPresentationSource::Manual,
    )
    .unwrap();
    store
}

pub fn mount_application(
    h: &Harness,
    route: crate::routes::Route,
) -> anyhow::Result<Mounted<'_, crate::routes::Route>> {
    Mounted::from_window(h, Window::of::<crate::layouts::MainWindow>().at(route))
}

pub fn has_kind(node: &guinea::winui::harness::Node, kind: &str) -> bool {
    node.kind == kind || node.children.iter().any(|child| has_kind(child, kind))
}
