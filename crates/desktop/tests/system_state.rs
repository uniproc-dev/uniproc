use app_contracts::features::system::{
    ForgetTool, GetTool, OpenTool, PinTool, SystemState, SystemTool,
};
use std::path::PathBuf;
use std::sync::Mutex;

use domain::features::system::settings::SystemSettings;
use domain::features::system::{SystemDeps, SystemFeature};
use domain::platform::shell::Launch;
use guinea::app::Harness;
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};

static LAUNCHED: Mutex<Vec<Launch>> = Mutex::new(Vec::new());

fn launched() -> Vec<Launch> {
    LAUNCHED.lock().unwrap().clone()
}

fn record(launch: Launch) {
    LAUNCHED.lock().unwrap().push(launch);
}

fn procexp_only(name: &str) -> Option<PathBuf> {
    (name == "procexp64.exe").then(|| PathBuf::from(r"C:\Tools\procexp64.exe"))
}

fn launch(file: &str, args: &str) -> Launch {
    Launch {
        file: file.into(),
        args: args.into(),
    }
}

fn deps() -> SystemDeps {
    SystemDeps {
        locate: procexp_only,
        launch: record,
    }
}

fn stored(store: &amethystate::Store) -> SystemSettings {
    store
        .try_settings::<SystemSettings>()
        .expect("open test settings")
}

fn start(h: &mut Harness) -> amethystate::Store {
    LAUNCHED.lock().unwrap().clear();
    let StorePlugin(store, _) = h.plugin::<StorePlugin>(StoreConfig::in_memory()).unwrap();
    h.install::<SystemFeature>(&deps()).unwrap();
    store
}

#[guinea::test(iterations = 4, exclusive = "system")]
fn favourites_rank_pins_before_usage_and_keep_order_when_unpinned(h: &mut Harness) {
    start(h);
    assert_eq!(h.state::<SystemState>().favourites().next(), None);
    for tool in [
        SystemTool::EventViewer,
        SystemTool::RegistryEditor,
        SystemTool::EventViewer,
    ] {
        h.act::<SystemState>(OpenTool(tool)).settle();
    }
    h.act::<SystemState>(PinTool(SystemTool::ProcessExplorer, true))
        .settle();
    assert_eq!(
        h.state::<SystemState>().favourites().collect::<Vec<_>>(),
        [
            SystemTool::ProcessExplorer,
            SystemTool::EventViewer,
            SystemTool::RegistryEditor,
        ]
    );
    assert_eq!(
        launched(),
        [
            launch("eventvwr.msc", ""),
            launch("regedit.exe", ""),
            launch("eventvwr.msc", ""),
        ]
    );

    h.act::<SystemState>(PinTool(SystemTool::ProcessExplorer, false))
        .settle();
    assert_eq!(
        h.state::<SystemState>().favourites().collect::<Vec<_>>(),
        [SystemTool::EventViewer, SystemTool::RegistryEditor]
    );
}

#[guinea::test(iterations = 4, exclusive = "system")]
fn forgetting_a_tool_clears_its_stored_pin_and_usage(h: &mut Harness) {
    let store = start(h);
    for tool in [
        SystemTool::EventViewer,
        SystemTool::EventViewer,
        SystemTool::Services,
    ] {
        h.act::<SystemState>(OpenTool(tool)).settle();
    }
    h.act::<SystemState>(PinTool(SystemTool::ProcessExplorer, true))
        .settle();
    assert_eq!(
        h.state::<SystemState>().favourites().collect::<Vec<_>>(),
        [
            SystemTool::ProcessExplorer,
            SystemTool::EventViewer,
            SystemTool::Services,
        ]
    );

    h.act::<SystemState>(ForgetTool(SystemTool::ProcessExplorer))
        .settle();
    h.act::<SystemState>(ForgetTool(SystemTool::EventViewer))
        .settle();
    assert_eq!(
        h.state::<SystemState>().favourites().collect::<Vec<_>>(),
        [SystemTool::Services]
    );
    assert_eq!(launched().len(), 3);
    let stored = stored(&store);
    assert!(
        stored
            .pinned()
            .get(SystemTool::ProcessExplorer.id())
            .is_none()
    );
    assert!(stored.uses().get(SystemTool::EventViewer.id()).is_none());
}

#[guinea::test(iterations = 4, exclusive = "system")]
fn opening_and_downloading_a_tool_only_count_local_uses(h: &mut Harness) {
    let store = start(h);
    h.settled();
    let state = h.state::<SystemState>();
    assert_eq!(state.found(SystemTool::ProcessExplorer), Some(true));
    assert_eq!(state.found(SystemTool::ProcessMonitor), Some(false));

    h.act::<SystemState>(OpenTool(SystemTool::ProcessExplorer))
        .settle();
    h.act::<SystemState>(GetTool(SystemTool::ProcessMonitor))
        .settle();
    for tool in [
        SystemTool::ReliabilityMonitor,
        SystemTool::EnvironmentVariables,
        SystemTool::StartupApps,
    ] {
        h.act::<SystemState>(OpenTool(tool)).settle();
    }

    assert_eq!(
        launched(),
        [
            launch(r"C:\Tools\procexp64.exe", ""),
            launch(
                "https://learn.microsoft.com/sysinternals/downloads/procmon",
                ""
            ),
            launch("perfmon.exe", "/rel"),
            launch("rundll32.exe", "sysdm.cpl,EditEnvironmentVariables"),
            launch("ms-settings:startupapps", ""),
        ]
    );
    let settings = stored(&store);
    let uses = settings
        .uses()
        .get(SystemTool::ProcessExplorer.id())
        .unwrap();
    assert_eq!(uses.count, 1);
    assert!(
        settings
            .uses()
            .get(SystemTool::ProcessMonitor.id())
            .is_none()
    );
}

#[guinea::test(iterations = 4, exclusive = "system")]
fn pinning_a_tool_updates_state_and_settings_without_launching_it(h: &mut Harness) {
    let store = start(h);
    h.act::<SystemState>(PinTool(SystemTool::DeviceManager, true))
        .settle();
    assert!(
        h.state::<SystemState>()
            .is_pinned(SystemTool::DeviceManager)
    );
    assert!(
        stored(&store)
            .pinned()
            .get(SystemTool::DeviceManager.id())
            .is_some()
    );
    assert!(launched().is_empty());
}
