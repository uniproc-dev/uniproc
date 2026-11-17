use amethystate::Store;
use app_contracts::features::compact::{
    CompactState, ProcessTableProfile, RefreshCompactTable, SetCompactShortcut,
    default_compact_shortcut,
};
use domain::features::compact::settings::CompactSettings as CompactPreferences;
use guinea::feature::Install;
#[cfg(feature = "panel-preview")]
use guinea::winui::WindowContextExt;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use guinea_plugin_store::StoreAccess;
use ui::l10n::use_tr;
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage};
use ui::pages::settings::{
    CompactSettingsProps, ShortcutEditor, ShortcutEditorMsg, compact_settings_view,
};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, ContentDialogResult, View};

use crate::pages::processes::open_profile_settings;
use crate::routes::SettingsRoute;
use crate::shortcut_capture;

pub struct CompactSettings {
    table: ProcessesSettingsPage,
    back_hovered: bool,
    shortcut: ShortcutEditor,
    window: usize,
    #[cfg(feature = "panel-preview")]
    preferences: CompactPreferences,
}

pub enum CompactSettingsMsg {
    Table(ProcessesSettingsMsg),
    BackHovered(bool),
    Shortcut(ShortcutEditorMsg),
}

#[page]
impl Page for CompactSettings {
    type Message = CompactSettingsMsg;

    fn install(_cx: &Install, store: Store) -> anyhow::Result<Self> {
        let maps = open_profile_settings(&store, ProcessTableProfile::Compact)?;

        Ok(Self {
            table: ProcessesSettingsPage::new(Some(maps)),
            back_hovered: false,
            shortcut: ShortcutEditor::new(
                store
                    .try_settings::<CompactPreferences>()?
                    .shortcut()
                    .get()
                    .unwrap_or_else(default_compact_shortcut),
            ),
            #[cfg(feature = "panel-preview")]
            window: _cx
                .with_native_window(|native| native.as_raw() as usize)
                .unwrap_or(0),
            #[cfg(not(feature = "panel-preview"))]
            window: 0,
            #[cfg(feature = "panel-preview")]
            preferences: store.try_settings::<CompactPreferences>()?,
        })
    }

    fn update(&mut self, message: CompactSettingsMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Closed(result)) => {
                if result == ContentDialogResult::Primary {
                    if let Some(shortcut) = self.shortcut.shortcut() {
                        cx.read::<CompactState>()
                            .1
                            .emit(SetCompactShortcut(shortcut));
                    }
                }
                self.shortcut.update(ShortcutEditorMsg::Closed(result));
            }
            CompactSettingsMsg::Shortcut(message) => self.shortcut.update(message),
            CompactSettingsMsg::BackHovered(hovered) => self.back_hovered = hovered,
            CompactSettingsMsg::Table(message) => {
                self.table.update(message);

                if !matches!(
                    message,
                    ProcessesSettingsMsg::BackHovered(_) | ProcessesSettingsMsg::Expand(..)
                ) {
                    cx.read::<CompactState>().1.emit(RefreshCompactTable);
                }
            }
        }
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let capture =
            cx.on(|event| CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Captured(event)));
        let window = self.window;
        let capturing = self.shortcut.capturing();
        cx.use_effect_guard("uniproc::shortcut_capture", capturing, move || {
            if !capturing || window == 0 {
                return None;
            }
            match shortcut_capture::install(window, move |event| capture.call(event)) {
                Ok(guard) => Some(guard),
                Err(error) => {
                    tracing::warn!(%error, "could not capture shortcut");
                    None
                }
            }
        });

        let (state, dispatch) = cx.read::<CompactState>();
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let nav = cx.navigate::<SettingsRoute>();
        let back = Callback::new(move |()| {
            let _ = nav.to(SettingsRoute::Overview);
        });
        let table = self
            .table
            .controls(&l10n, palette, cx.on(CompactSettingsMsg::Table));

        #[cfg(feature = "panel-preview")]
        let show = Some(cx.show_window(crate::compact_window::window(&self.preferences)));

        #[cfg(not(feature = "panel-preview"))]
        let show = None;

        compact_settings_view(CompactSettingsProps {
            state: &state,
            dispatch: &dispatch,
            l10n: &l10n,
            palette,
            back_hovered: self.back_hovered,
            on_back_hover: cx.on(CompactSettingsMsg::BackHovered),
            back,
            table_controls: table,
            show,
            shortcut: &self.shortcut,
            on_shortcut: cx.on(CompactSettingsMsg::Shortcut),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::compact::{CompactBehavior, CompactMonitor, CompactPosition, SetCompactMonitor};
    use app_contracts::features::processes::ProcessColumn;
    use domain::features::compact::settings::CompactSettings as Stored;
    use domain::features::processes::settings::ProcessesSettings as Full;
    use guinea::app::Harness;
    use guinea::winui::harness::{Mounted, PropertyId, PropertyValue};
    use guinea_plugin_store::StoreAccess;
    use ui::pages::processes::{Group, ProcessesSettingsMark};
    use ui::pages::settings::CompactSettingsMark;

    #[guinea::test(iterations = 4)]
    fn compact_controls_store_position_behavior_and_only_the_compact_table(h: &mut Harness) {
        let store = crate::test_support::install(h);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();

        for position in CompactPosition::ALL {
            page.click(CompactSettingsMark::position(position)).settle();
            assert_eq!(h.state::<CompactState>().position, position);
            assert_eq!(store.try_settings::<Stored>().unwrap().position_choice(), position);
        }

        h.dispatch::<CompactState>().emit(app_contracts::features::compact::SetCompactBehavior(CompactBehavior::ToggleOnly));
        page.settle();
        assert_eq!(h.state::<CompactState>().behavior, CompactBehavior::ToggleOnly);
        assert_eq!(store.try_settings::<Stored>().unwrap().behavior_choice(), CompactBehavior::ToggleOnly);

        page.send(CompactSettingsMsg::Table(ProcessesSettingsMsg::Expand(Group::Columns, true)));
        page.within(ProcessColumn::Disk).click(ProcessesSettingsMark::Shown).settle();
        assert!(store.try_settings::<Stored>().unwrap().columns().configs().get("disk").unwrap().visible);
        page.click(ProcessesSettingsMark::ResetColumns).settle();
        assert!(!store.try_settings::<Stored>().unwrap().columns().configs().get("disk").unwrap().visible);
        assert!(store.try_settings::<Full>().unwrap().columns().configs().get("disk").unwrap().visible);

        let before = h.state::<CompactState>().table_revision;
        page.click(ProcessesSettingsMark::GroupByType).settle();
        assert!(h.state::<CompactState>().table_revision > before);
        assert!(!store.try_settings::<Stored>().unwrap().grouping().by_type().get());
        assert!(store.try_settings::<Full>().unwrap().grouping().by_type().get());

        drop(page);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        let control = page.find(CompactSettingsMark::Behavior).unwrap();
        assert_eq!(page.property(control, PropertyId::SelectedIndex), Some(&PropertyValue::SelectionIndex(Some(1))));
    }

    #[guinea::test(iterations = 4)]
    fn shortcut_changes_are_drafts_until_applied_and_survive_remount(h: &mut Harness) {
        use guinea::hotkeys::{Code, Modifiers};
        use windows_reactor::{InputModifiers, KeyEventInfo, PhysicalKeyStatus, VirtualKey};

        let store = crate::test_support::install(h);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        let original = default_compact_shortcut();

        let captured = KeyEventInfo { key: VirtualKey(0x51), original_key: VirtualKey(0x51), modifiers: { let mut modifiers = InputModifiers::CONTROL; modifiers |= InputModifiers::ALT; modifiers |= InputModifiers::SHIFT; modifiers }, status: PhysicalKeyStatus::default() };
        page.click(CompactSettingsMark::ShortcutEdit).settle();
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Captured(captured)));
        page.settle();
        assert_eq!(store.try_settings::<Stored>().unwrap().shortcut().get(), Some(original));
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Closed(ContentDialogResult::None)));
        page.settle();
        assert_eq!(store.try_settings::<Stored>().unwrap().shortcut().get(), Some(original));
        page.click(CompactSettingsMark::ShortcutEdit).settle();
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Captured(captured)));
        page.settle();
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Closed(ContentDialogResult::Primary)));
        page.settle();
        let chosen = h.state::<CompactState>().shortcut;
        assert_eq!(chosen.key, Code::KeyQ);
        assert!(chosen.mods.contains(Modifiers::SHIFT));
        assert_eq!(store.try_settings::<Stored>().unwrap().shortcut().get(), Some(chosen));

        drop(page);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        page.click(CompactSettingsMark::ShortcutEdit).settle();
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Reset));
        page.settle();
        assert_eq!(store.try_settings::<Stored>().unwrap().shortcut().get(), Some(chosen));
        page.send(CompactSettingsMsg::Shortcut(ShortcutEditorMsg::Closed(ContentDialogResult::Primary)));
        page.settle();
        assert_eq!(h.state::<CompactState>().shortcut, original);
        assert_eq!(store.try_settings::<Stored>().unwrap().shortcut().get(), Some(original));
    }

    #[guinea::test(iterations = 2)]
    fn shortcut_conflict_reports_the_previous_working_combination(h: &mut Harness) {
        use guinea::hotkeys::{HotkeyBinding, HotkeyError, HotkeyRegistration, HotkeyStatus};
        use guinea::feature::ScopeContext;
        use guinea_plugin_l10n::{L10nConfig, L10nPlugin};
        use guinea_plugin_store::{StoreConfig, StorePlugin};
        use domain::features::compact::{CompactDeps, CompactFeature};
        use app_contracts::l10n::L10n;
        use crate::platform::{Platform, PlatformDeps};

        fn unavailable(cx: &ScopeContext, _: HotkeyBinding) -> anyhow::Result<Option<HotkeyRegistration>> {
            let writer = cx.feed::<HotkeyStatus>();
            writer.set(HotkeyStatus { requested: Some(default_compact_shortcut()), effective: Some(default_compact_shortcut()), error: Some(HotkeyError("occupied fixture".into())) });
            let status = writer.feed();
            cx.follow(status, move |_| { let _ = &writer; });
            Ok(Some(HotkeyRegistration { status }))
        }

        h.app(|app| {
            app.plugin::<Platform>(PlatformDeps { compact: CompactDeps { register: unavailable }, ..Default::default() })?;
            let StorePlugin(store, _) = app.plugin::<StorePlugin>(StoreConfig::in_memory())?;
            app.plugin::<L10nPlugin<L10n>>(L10nConfig::new("en").remembered_in(store))?;
            app.install::<CompactFeature>()?;
            Ok(())
        }).unwrap();
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        assert!(h.state::<CompactState>().shortcut_failed);
        assert!(page.find(CompactSettingsMark::ShortcutError).is_some());
        let error = page.find(CompactSettingsMark::ShortcutError).unwrap();
        let Some(PropertyValue::String(message)) = page.property(error, PropertyId::Text) else { panic!("missing shortcut error text") };
        let visible: String = message.chars().filter(|character| !matches!(character, '\u{2068}' | '\u{2069}')).collect();
        assert_eq!(visible, "This shortcut is unavailable. Ctrl+Alt+P still works.");
    }

    use crate::routes::Route;

    #[guinea::test(iterations = 4)]
    fn compact_monitor_policy_is_stored_and_reappears_after_remount(h: &mut Harness) {
        let store = crate::test_support::install(h);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        assert_eq!(h.state::<CompactState>().monitor, CompactMonitor::Current);

        for monitor in CompactMonitor::ALL {
            h.dispatch::<CompactState>().emit(SetCompactMonitor(monitor));
            page.settle();
            assert_eq!(h.state::<CompactState>().monitor, monitor);
            assert_eq!(store.try_settings::<Stored>().unwrap().monitor_choice(), monitor);
        }
        drop(page);
        let mut page: Mounted<'_, CompactSettings> = Mounted::mount_at(h.child(), (), Route::Settings(SettingsRoute::Compact)).unwrap();
        page.settle();
        let control = page.find(CompactSettingsMark::Monitor).unwrap();
        assert_eq!(page.property(control, PropertyId::SelectedIndex), Some(&PropertyValue::SelectionIndex(Some(1))));
    }
}
