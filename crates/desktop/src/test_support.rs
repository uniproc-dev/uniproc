use crate::platform::{Platform, PlatformDeps};
use amethystate::Store;
use app_contracts::l10n::L10n;
use domain::features::compact::CompactDeps;
use guinea::app::Harness;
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
            app.install::<domain::features::processes::ParticipantProcessesFeature>()?;
            app.install::<domain::features::disk_io::DiskIoFeature>()?;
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
