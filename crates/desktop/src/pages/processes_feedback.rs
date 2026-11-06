use app_contracts::features::processes::{DismissFailure, ProcessesState};
use app_contracts::features::services::{self, ServicesState};
use guinea::winui::{Page, PageCx, page};
use windows_reactor::View;

#[derive(Default)]
pub(super) struct ProcessesFeedback;

#[page]
impl Page for ProcessesFeedback {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        if !cx
            .read::<app_contracts::features::window::WindowPresentationState>()
            .0
            .presented
        {
            return windows_reactor::Grid::new().into();
        }
        let (processes, dispatch) = cx.read::<ProcessesState>();
        let (services, service_dispatch) = cx.read::<ServicesState>();
        let l10n = ui::l10n::use_tr(cx);
        let process_failed = processes.failure.is_some();
        ui::widgets::action_failure::action_failure(
            processes.failure.as_ref().or(services.failure.as_ref()),
            &l10n,
            move || {
                if process_failed {
                    dispatch.emit(DismissFailure);
                } else {
                    service_dispatch.emit(services::DismissFailure);
                }
            },
        )
    }
}
