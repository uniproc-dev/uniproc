use std::cell::RefCell;
use std::rc::Rc;

use amethystate::Store;
use app_contracts::features::compact::{
    CompactBehavior, CompactMonitor, CompactPosition, CompactState, ProcessTableProfile,
    RefreshCompactTable, SetCompactBehavior, SetCompactMonitor, SetCompactPosition,
    SetCompactShortcut, default_compact_shortcut,
};
use app_contracts::features::processes::{ProcessColumn, ProcessesState, Sort};
use app_contracts::features::window::{
    SetWindowPresented, WindowPresentationChanged, WindowPresentationState,
};
use domain::features::compact::settings::CompactSettings;
use domain::features::compact::{CompactDeps, CompactFeature};
use domain::features::processes::settings::ProcessesSettings;
use domain::features::processes::{ProcessesDeps, ProcessesFeature, windows_scan::AppWindows};
use domain::features::window_presentation::{
    ApplicationPresentationPlugin, WindowPresentationFeature, WindowPresentationSource,
};
use guinea::app::Harness;
use guinea::hotkeys::{Code, HotKey, Modifiers};
use guinea_plugin_store::{StoreAccess, StoreConfig, StorePlugin};
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage};
use ui::pages::settings::{ShortcutEditor, ShortcutEditorMsg};
use windows_reactor::{ContentDialogResult, InputModifiers, KeyEventInfo, VirtualKey};

#[path = "support/compact_shortcut.rs"]
mod compact_shortcut;
#[path = "../src/platform.rs"]
mod platform;
#[path = "../src/pages/processes/table_settings.rs"]
mod table_settings;

fn start(h: &mut Harness, compact: CompactDeps) -> Store {
    h.app(|app| {
        let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
        app.plugin::<platform::Platform>(platform::PlatformDeps {
            compact,
            ..Default::default()
        })?;
        app.plugin::<ApplicationPresentationPlugin>(())?;
        app.install::<CompactFeature>()?;
        Ok(store)
    })
    .unwrap()
}

#[guinea::test(iterations = 4)]
fn compact_and_full_table_settings_and_sort_are_independent(h: &mut Harness) {
    let store = start(h, CompactDeps::without_shortcuts());
    let compact = store.try_settings::<CompactSettings>().unwrap();
    let full = store.try_settings::<ProcessesSettings>().unwrap();
    let mut compact_page = ProcessesSettingsPage::new(Some(
        table_settings::open_profile_settings(&store, ProcessTableProfile::Compact).unwrap(),
    ));
    assert_eq!(
        table_settings::open_settings(&store).unwrap().profile,
        ProcessTableProfile::Full
    );
    let full_disk = || full.columns().configs().get("disk").unwrap().visible;
    let compact_disk = || compact.columns().configs().get("disk").unwrap().visible;

    assert!(full_disk());
    assert!(!compact_disk());
    compact_page.update(ProcessesSettingsMsg::ShowColumn(ProcessColumn::Disk, true));
    assert!(compact_disk());
    compact_page.update(ProcessesSettingsMsg::ResetColumns);
    assert!(!compact_disk());
    assert!(full_disk());

    let revision = h.state::<CompactState>().table_revision;
    compact_page.update(ProcessesSettingsMsg::GroupByType(false));
    h.act::<CompactState>(RefreshCompactTable).settle();
    assert!(h.state::<CompactState>().table_revision > revision);
    assert!(!compact.grouping().by_type().get());
    assert!(full.grouping().by_type().get());

    let full_area = h.child();
    let compact_area = h.child();
    for area in [&full_area, &compact_area] {
        area.install::<ProcessesFeature>(&ProcessesDeps {
            windows: AppWindows::default,
            shell: |_| {},
        })
        .unwrap();
    }
    full_area
        .act::<ProcessesState>(Sort(ProcessColumn::Memory))
        .settle();
    assert_eq!(
        full_area.state::<ProcessesState>().sort_column,
        ProcessColumn::Memory
    );
    assert_eq!(
        compact_area.state::<ProcessesState>().sort_column,
        ProcessColumn::Cpu
    );
}

#[guinea::test(iterations = 4)]
fn closing_the_last_presented_window_pauses_the_application(h: &mut Harness) {
    start(h, CompactDeps::without_shortcuts());
    let full = h.child();
    let compact = h.child();
    for window in [&full, &compact] {
        window
            .install::<WindowPresentationFeature>(&WindowPresentationSource::Manual)
            .unwrap();
    }
    h.settled();

    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let _subscription = h
        .bus()
        .subscribe_fn(move |WindowPresentationChanged(value)| {
            events.borrow_mut().push(value);
        });
    compact
        .act::<WindowPresentationState>(SetWindowPresented(false))
        .settle();
    assert!(seen.borrow().is_empty());
    full.act::<WindowPresentationState>(SetWindowPresented(false))
        .settle();
    assert_eq!(&*seen.borrow(), &[false]);
    compact
        .act::<WindowPresentationState>(SetWindowPresented(true))
        .settle();
    assert_eq!(&*seen.borrow(), &[false, true]);
    drop(compact);
    h.settled();
    assert_eq!(&*seen.borrow(), &[false, true, false]);
}

#[guinea::test(iterations = 4)]
fn controls_store_the_compact_position_monitor_and_behavior(h: &mut Harness) {
    let store = start(h, CompactDeps::without_shortcuts());
    let settings = store.try_settings::<CompactSettings>().unwrap();
    assert_eq!(h.state::<CompactState>().monitor, CompactMonitor::Current);

    for position in CompactPosition::ALL {
        h.act::<CompactState>(SetCompactPosition(position)).settle();
        assert_eq!(h.state::<CompactState>().position, position);
        assert_eq!(settings.position_choice(), position);
    }

    for monitor in CompactMonitor::ALL {
        h.act::<CompactState>(SetCompactMonitor(monitor)).settle();
        assert_eq!(h.state::<CompactState>().monitor, monitor);
        assert_eq!(settings.monitor_choice(), monitor);
    }

    h.act::<CompactState>(SetCompactBehavior(CompactBehavior::ToggleOnly))
        .settle();
    assert_eq!(
        h.state::<CompactState>().behavior,
        CompactBehavior::ToggleOnly
    );
    assert_eq!(settings.behavior_choice(), CompactBehavior::ToggleOnly);
}

#[guinea::test(iterations = 4)]
fn shortcut_drafts_are_only_persisted_on_save_and_survive_remount(h: &mut Harness) {
    use ShortcutEditorMsg::{Captured, Closed, Open, Reset};

    let store = start(h, CompactDeps::without_shortcuts());
    let settings = store.try_settings::<CompactSettings>().unwrap();
    let original = default_compact_shortcut();
    let mut editor = ShortcutEditor::new(original);
    let mut modifiers = InputModifiers::CONTROL;
    modifiers |= InputModifiers::ALT;
    modifiers |= InputModifiers::SHIFT;
    let captured = KeyEventInfo {
        key: VirtualKey(0x51),
        original_key: VirtualKey(0x51),
        modifiers,
        status: Default::default(),
    };

    editor.update(Open(original));
    assert_eq!(editor.update(Captured(captured)), None);
    assert_eq!(settings.shortcut().get(), Some(original));
    assert_eq!(editor.update(Closed(ContentDialogResult::None)), None);
    assert_eq!(settings.shortcut().get(), Some(original));

    editor.update(Open(original));
    editor.update(Captured(captured));
    let chosen = editor.update(Closed(ContentDialogResult::Primary)).unwrap();
    assert_eq!(chosen.key, Code::KeyQ);
    assert_eq!(
        chosen.mods,
        Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT
    );
    h.act::<CompactState>(SetCompactShortcut(chosen)).settle();
    assert_eq!(h.state::<CompactState>().shortcut, chosen);
    assert_eq!(settings.shortcut().get(), Some(chosen));

    let mut editor = ShortcutEditor::new(settings.shortcut().get().unwrap());
    editor.update(Open(settings.shortcut().get().unwrap()));
    assert_eq!(editor.update(Reset), None);
    assert_eq!(settings.shortcut().get(), Some(chosen));
    let restored = editor.update(Closed(ContentDialogResult::Primary)).unwrap();
    h.act::<CompactState>(SetCompactShortcut(restored)).settle();
    assert_eq!(h.state::<CompactState>().shortcut, original);
    assert_eq!(settings.shortcut().get(), Some(original));
}

#[guinea::test(iterations = 2)]
fn a_shortcut_registration_conflict_keeps_the_effective_shortcut(h: &mut Harness) {
    start(
        h,
        CompactDeps {
            register: compact_shortcut::unavailable,
        },
    );
    h.settled();
    let state = h.state::<CompactState>();
    assert!(state.shortcut_failed);
    assert_eq!(
        state.effective_shortcut,
        Some(HotKey::new(
            Some(Modifiers::CONTROL | Modifiers::ALT),
            Code::KeyP
        ))
    );
}
