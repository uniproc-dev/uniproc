use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use app_contracts::features::wsl::WslState;
use domain::features::wsl::{WslDeps, WslFeature};
use guinea::feature::Install;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::wsl::{WslMsg, WslPage};
use ui::theme::{Palette, scheme_context};
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct Wsl(WslPage, RetainedView);

#[page]
impl Page for Wsl {
    type Message = WslMsg;

    fn install(ctx: &Install, deps: WslDeps) -> anyhow::Result<Self> {
        ctx.install::<WslFeature>(&deps)?;

        Ok(Self::default())
    }

    fn update(&mut self, message: WslMsg, _cx: &mut UpdateCx<'_, Self>) {
        self.0.update(message);
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));
        let forward = cx.forward();
        let clear = forward.clone();

        crate::table_events::watch(
            cx,
            None,
            Some(Callback::new(move |()| clear.call(WslMsg::Select(None)))),
        );

        let presented = cx.read::<WindowPresentationState>().0.presented;

        self.1.view(presented, || {
            let (state, _) = cx.read::<WslState>();
            let (settings, _) = cx.read::<SettingsState>();
            self.0
                .view(&state, &l10n, palette, forward, settings.units.bytes)
        })
    }
}
