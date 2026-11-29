use std::cell::RefCell;
use std::rc::Rc;

use super::operations::{ServiceOperations, presentation_context};
use crate::routes::ServicesRoute;
use amethystate::Store;
use app_contracts::features::services::{Deselect, ServicesState};
use app_contracts::features::window::WindowPresentationState;
use domain::features::services::settings::ServicesSettings;
use guinea::feature::Install;
use guinea::winui::{NavigatorExt, Page, PageCx, UpdateCx, page};
use guinea_plugin_store::StoreAccess;
use ui::l10n::use_tr;
use ui::pages::services::OperationsProps;
use ui::pages::services::ServicesSettingsMaps;
use ui::pages::services::{ServicesMsg, ServicesPage};
use ui::theme::{Palette, scheme_context};
use ui::widgets::list_search::search_context;
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Callback, View, provide};

pub(super) fn open_settings(store: &Store) -> anyhow::Result<ServicesSettingsMaps> {
    let settings = store.try_settings::<ServicesSettings>()?;

    Ok(ServicesSettingsMaps {
        columns: settings.columns().clone(),
        order: settings.order().clone(),
    })
}

#[derive(Default)]
pub struct Services(ServicesPage, RetainedView, RefCell<Rc<str>>);

#[page]
impl Page for Services {
    type Message = ServicesMsg;

    fn install(_ctx: &Install, store: Store) -> anyhow::Result<Self> {
        Ok(Self(
            ServicesPage::new(open_settings(&store)?),
            RetainedView::default(),
            RefCell::default(),
        ))
    }

    fn update(&mut self, message: ServicesMsg, _cx: &mut UpdateCx<'_, Self>) {
        self.0.update(message);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let menu = forward.clone();

        crate::table_events::watch(
            cx,
            Some(Callback::new(move |()| menu.call(ServicesMsg::MenuDismiss))),
            None,
        );

        let presented = cx.read::<WindowPresentationState>().0.presented;

        let view = self.1.view(presented, || {
            let (state, dispatch) = cx.read::<ServicesState>();
            let search = cx.use_context(search_context());
            let query = &search.query;
            let changed = self.2.replace(query.clone()) != *query;
            let clear = dispatch.clone();
            let dismiss = forward.clone();
            cx.use_effect(
                "uniproc::services::search_selection",
                query.clone(),
                move || {
                    if changed {
                        clear.emit(Deselect);
                        dismiss.call(ServicesMsg::MenuDismiss);
                    }

                    None
                },
            );
            let nav = cx.navigate::<ServicesRoute>();
            let settings = nav.to_callback(ServicesRoute::Settings);

            let operations = windows_reactor::component::<ServiceOperations>(
                "services-operations",
                OperationsProps {
                    operations: state.operations.clone(),
                },
            )
            .into();

            self.0.view(
                &state, &dispatch, &l10n, palette, forward, settings, operations, &search,
            )
        });

        provide(presentation_context(), presented, view)
    }
}
