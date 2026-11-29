use amethystate::Store;
use app_contracts::features::compact::{
    CompactState, ProcessTableProfile, RefreshCompactTable, SetCompactShortcut,
    default_compact_shortcut,
};
use domain::features::compact::settings::CompactSettings as CompactPreferences;
use guinea::feature::Install;
#[cfg(feature = "panel-preview")]
use guinea::winui::WindowContextExt;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use guinea_plugin_store::StoreAccess;
use ui::l10n::use_tr;
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage};
use ui::pages::settings::{
    CompactSettingsProps, ShortcutEditor, ShortcutEditorMsg, compact_settings_view,
};
use ui::theme::{Palette, scheme_context};
use windows_reactor::View;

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
            CompactSettingsMsg::Shortcut(message) => {
                if let Some(shortcut) = self.shortcut.update(message) {
                    cx.read::<CompactState>()
                        .1
                        .emit(SetCompactShortcut(shortcut));
                }
            }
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
        let back = nav.to_callback(SettingsRoute::Overview);
        let table = self
            .table
            .controls(&l10n, palette, cx.on(CompactSettingsMsg::Table));

        #[cfg(feature = "panel-preview")]
        let show = Some(crate::compact_window::toggle(
            &self.preferences,
            "compact_button_dispatched",
        ));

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
