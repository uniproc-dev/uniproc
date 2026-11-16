#[cfg(feature = "panel-preview")]
use crate::{layouts::ProcessesPreview, routes::ProcessesRoute};
use amethystate::Store;
use app_contracts::features::compact::{CompactState, ProcessTableProfile, RefreshCompactTable};
#[cfg(feature = "panel-preview")]
use domain::features::compact::settings::CompactSettings as CompactPreferences;
use guinea::feature::Install;
#[cfg(feature = "panel-preview")]
use guinea::winui::Window;
use guinea::winui::{Page, PageCx, UpdateCx, page};
#[cfg(feature = "panel-preview")]
use guinea_plugin_store::StoreAccess;
use ui::l10n::use_tr;
use ui::pages::processes::{ProcessesSettingsMsg, ProcessesSettingsPage};
use ui::pages::settings::{CompactSettingsProps, compact_settings_view};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Callback, View};

use crate::pages::processes::open_profile_settings;
use crate::routes::SettingsRoute;

pub struct CompactSettings {
    table: ProcessesSettingsPage,
    back_hovered: bool,
    #[cfg(feature = "panel-preview")]
    preferences: CompactPreferences,
}

pub enum CompactSettingsMsg {
    Table(ProcessesSettingsMsg),
    BackHovered(bool),
}

#[page]
impl Page for CompactSettings {
    type Message = CompactSettingsMsg;

    fn install(_cx: &Install, store: Store) -> anyhow::Result<Self> {
        let maps = open_profile_settings(&store, ProcessTableProfile::Compact)?;

        Ok(Self {
            table: ProcessesSettingsPage::new(Some(maps)),
            back_hovered: false,
            #[cfg(feature = "panel-preview")]
            preferences: store.try_settings::<CompactPreferences>()?,
        })
    }

    fn update(&mut self, message: CompactSettingsMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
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
        let show = Some(
            cx.show_window(
                Window::of::<ProcessesPreview>()
                    .named("process-panel")
                    .title("Processes")
                    .at(ProcessesRoute::Overview)
                    .host(crate::compact_window::host(&self.preferences)),
            ),
        );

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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::compact::{CompactBehavior, CompactPosition};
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

    use crate::routes::Route;
}
