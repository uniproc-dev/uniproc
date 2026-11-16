use app_contracts::features::agent_link::{AgentLinkState, StartInProcess};
use app_contracts::features::agents::AgentConnectionState;
use domain::features::agent_link::{AgentLinkDeps, AgentLinkFeature};
use domain::features::agents::providers::windows::SERVICE_DISPLAY_NAME;
use guinea::feature::Install;
use guinea::winui::{Page, PageCx, page};
use ui::ServiceTrouble;
use ui::SplashProps;
use ui::l10n::use_tr;
use ui::theme::{Palette, scheme_context};
use ui::widgets::nothing;
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct Connecting;

fn trouble(windows: AgentConnectionState) -> Option<ServiceTrouble<'static>> {
    match windows {
        AgentConnectionState::GaveUp => Some(ServiceTrouble::Unreachable(SERVICE_DISPLAY_NAME)),
        AgentConnectionState::Outdated => Some(ServiceTrouble::Outdated(SERVICE_DISPLAY_NAME)),
        _ => None,
    }
}

#[page]
impl Page for Connecting {
    fn install(ctx: &Install, deps: AgentLinkDeps) -> anyhow::Result<Self> {
        ctx.install::<AgentLinkFeature>(&deps)?;

        Ok(Self::default())
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let (link, dispatch) = cx.read::<AgentLinkState>();

        if !link.awaiting_first_connection() {
            return nothing();
        }

        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        ui::splash_view(SplashProps {
            l10n: &l10n,
            palette,
            in_process_offered: link.in_process_offered,
            in_process: link.in_process,
            elevated: link.elevated,
            service_trouble: trouble(link.windows),
            on_start_in_process: Callback::new(move |()| dispatch.emit(StartInProcess)),
        })
    }
}
