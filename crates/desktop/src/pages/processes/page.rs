use super::feedback::ProcessesFeedback;
use super::open_profile_settings;
#[cfg(test)]
use super::open_settings;
use amethystate::Store;
use app_contracts::features::compact::{CompactState, ProcessTableProfile};
use app_contracts::features::processes::{Deselect as ClearProcessSelection, ProcessesState};
use app_contracts::features::services::ServicesState;
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use domain::features::services::ServicesDeps;
use domain::features::services::ServicesFeature;
use guinea::feature::Install;
use guinea::prelude::Dispatch;
use guinea::winui::{Layout, LayoutCx, NavigatorExt, UpdateCx, layout};
use std::cell::RefCell;
use std::rc::Rc;
use ui::l10n::use_tr;
use ui::pages::processes::content_only_context;
use ui::pages::processes::{ProcessesMsg, ProcessesPage, ProcessesSettingsMaps};
use ui::theme::{Palette, scheme_context};
use ui::widgets::list_search::search_context;
use windows_reactor::{Callback, Grid, View};

use crate::routes::ProcessesRoute;
use crate::table_events;

#[path = "retained_table.rs"]
mod retained_table;

pub struct Processes(
    ProcessesPage,
    ProcessesSettingsMaps,
    ProcessTableProfile,
    RefCell<Option<View>>,
    RefCell<Rc<str>>,
);

#[layout]
impl Layout for Processes {
    type Message = ProcessesMsg;
    type Params = ProcessTableProfile;

    fn install(
        _ctx: &Install<ProcessTableProfile>,
        store: Store,
        services: ServicesDeps,
    ) -> anyhow::Result<Self> {
        _ctx.install::<ServicesFeature>(&services)?;
        let profile = *_ctx.params();
        let maps = open_profile_settings(&store, profile)?;

        Ok(Self(
            ProcessesPage::new(Some(maps.clone())),
            maps,
            profile,
            RefCell::new(None),
            RefCell::default(),
        ))
    }

    fn update(&mut self, message: ProcessesMsg, _cx: &mut UpdateCx<'_, Self>) {
        match message {
            ProcessesMsg::ReloadSettings => self.0.reload_settings(self.1.clone()),
            message => self.0.update(message),
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let forward = cx.forward();
        let menu = forward.clone();
        let bus = cx.bus();
        let dismiss_menu = Callback::new(move |()| menu.call(ProcessesMsg::MenuDismiss));
        cx.use_effect_guard("uniproc::table_events", (), move || {
            table_events::subscribe(bus, Some(dismiss_menu), None)
        });

        let feedback: View = cx.mount::<ProcessesFeedback>(&()).into();

        if !cx.read::<WindowPresentationState>().0.presented {
            let retained = retained_table::while_hidden(self.2, self.3.borrow().as_ref());
            if let Some(view) = retained {
                cx.use_effect_guard("uniproc::processes_ready_frame", false, || {
                    None::<crate::frame_ready::Subscription>
                });
                return view;
            }
        }

        if self.2 == ProcessTableProfile::Compact {
            let revision = cx.read::<CompactState>().0.table_revision;
            let reload = forward.clone();
            cx.use_effect("uniproc::compact::table_settings", revision, move || {
                reload.call(ProcessesMsg::ReloadSettings);
                None
            });
        }

        let (state, dispatch) = cx.read::<ProcessesState>();
        let search = cx.use_context(search_context());
        let query = &search.query;
        let changed = self.4.replace(query.clone()) != *query;
        let clear = dispatch.clone();
        let dismiss = forward.clone();
        cx.use_effect("uniproc::processes::search_selection", query.clone(), move || {
            if changed {
                clear.emit(ClearProcessSelection);
                dismiss.call(ProcessesMsg::MenuDismiss);
            }

            None
        });
        let ready = state.rows.ready().is_some();
        let stage = match self.2 {
            ProcessTableProfile::Compact => "compact_table_xaml_rendered",
            ProcessTableProfile::Full => "full_table_xaml_rendered",
        };
        cx.use_effect_guard("uniproc::processes_ready_frame", ready, move || {
            ready.then(|| crate::window_timing::frame(stage)).flatten()
        });

        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        let dismiss = forward.clone();
        let selected = (state.selected, state.selected_linux);
        cx.use_effect(
            "uniproc::processes::menu_needs_a_selection",
            selected,
            move || {
                if selected.0.is_none() {
                    dismiss.call(ProcessesMsg::MenuDismiss);
                }

                if selected == (None, None) {
                    dismiss.call(ProcessesMsg::ClearSelection);
                }

                None
            },
        );

        let nav = cx.navigate::<ProcessesRoute>();
        let open_settings = nav.to_callback(ProcessesRoute::Settings);

        let (settings, _) = cx.read::<SettingsState>();
        let units = settings.units;
        let content_only = cx.use_context(content_only_context());

        let draw = |services: &ServicesState, service_dispatch: &Dispatch| {
            self.0.view(
                &state,
                &dispatch,
                &l10n,
                palette,
                forward.clone(),
                open_settings.clone(),
                units,
                services,
                service_dispatch,
                content_only,
                &search,
            )
        };

        let table = if self.0.needs_services() {
            let (services, service_dispatch) = cx.read::<ServicesState>();

            draw(&services, &service_dispatch)
        } else {
            draw(&Default::default(), &Dispatch::nowhere())
        };

        let view: View = Grid::new().children((table, feedback)).into();
        *self.3.borrow_mut() = Some(view.clone());

        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guinea::app::Harness;

    #[guinea::test(iterations = 1)]
    fn unreadable_settings_return_an_error(h: &mut Harness) {
        use guinea_plugin_store::{StoreConfig, StorePlugin};

        let StorePlugin(store, _) = h
            .app(|app| app.plugin::<StorePlugin>(StoreConfig::in_memory()))
            .unwrap();
        store.set(["processes", "scan_interval_ms"], &"often").unwrap();

        assert!(open_settings(&store).is_err());
    }

    #[guinea::test(iterations = 4)]
    fn bulk_pins_store_each_image_and_remove_the_whole_set(h: &mut Harness) {
        use app_contracts::features::processes::PinnedProcess;
        use std::sync::Arc;
        use ui::pages::processes::ProcessesPage;

        let store = crate::test_support::install(h);
        let maps = open_profile_settings(
            &store,
            app_contracts::features::compact::ProcessTableProfile::Full,
        )
        .unwrap();
        let mut page = ProcessesPage::new(Some(maps.clone()));
        let pins = [
            ("notepad.exe", r"C:\Windows\notepad.exe"),
            ("chrome.exe", r"C:\Apps\chrome.exe"),
        ]
        .map(|(name, path)| {
            (
                Arc::<str>::from(name),
                PinnedProcess {
                    exe_path: path.into(),
                    ..Default::default()
                },
            )
        })
        .to_vec();

        maps.pins.insert("notepad.exe".into(), &pins[0].1).unwrap();
        page.update(ProcessesMsg::Pins(pins.clone(), true));
        for (name, expected) in &pins {
            assert_eq!(
                maps.pins.get(&name.to_string()).unwrap().exe_path,
                expected.exe_path
            );
        }
        assert_eq!(maps.pins.entries().count(), 2);

        page.update(ProcessesMsg::Pins(pins, false));
        assert_eq!(maps.pins.entries().count(), 0);
    }
}
