use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use app_contracts::features::wsl::WslState;
use domain::features::wsl::{WslDeps, WslFeature};
use guinea::feature::Install;
use guinea::winui::{Page, PageCx, UpdateCx, page};
use ui::l10n::use_tr;
use ui::pages::wsl::{WslMsg, WslPage};
use ui::theme::{Palette, scheme_context};
use windows_reactor::Grid;
use windows_reactor::{Callback, View};

#[derive(Default)]
pub struct Wsl(WslPage);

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
        let forward = cx.on(|message: WslMsg| message);
        let clear = forward.clone();

        crate::table_events::watch(
            cx,
            None,
            Some(Callback::new(move |()| clear.call(WslMsg::Select(None)))),
        );

        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        let (state, _) = cx.read::<WslState>();
        let (settings, _) = cx.read::<SettingsState>();
        self.0
            .view(&state, &l10n, palette, forward, settings.units.bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use app_contracts::features::agents::{LinuxMachineStats, RemoteScan, RemoteScanResult};
    use domain::features::wsl::DistroScan;
    use guinea::app::Harness;

    use super::*;

    thread_local! { static ADDED_DISTRO: Cell<bool> = const { Cell::new(false) }; }

    fn listed(_: Duration) -> DistroScan {
        use app_contracts::features::wsl::{AgentPresence, DistroRow};
        let names = if ADDED_DISTRO.get() { vec!["Aardvark", "Alpha", "Beta", "Gamma"] } else { vec!["Alpha", "Beta", "Gamma"] };
        Box::pin(async move {
            Ok(names.into_iter().map(|name| DistroRow {
                name: name.into(), running: true, is_default: false,
                agent: AgentPresence::NotChecked, metrics: None,
            }).collect())
        })
    }

    #[guinea::test(iterations = 4)]
    fn hidden_wsl_keeps_scanning_and_restores_selected_position(h: &mut Harness) {
        use app_contracts::features::window::{SetWindowPresented, WindowPresentationState};
        use guinea::winui::harness::Mounted;
        use ui::pages::wsl::WslMark;
        ADDED_DISTRO.set(false);
        crate::test_support::install_with(
            h,
            crate::platform::PlatformDeps {
                wsl: WslDeps { scan: listed },
                ..Default::default()
            },
        );
        h.install::<domain::features::settings::SettingsFeature>(&())
            .unwrap();
        let mut page: Mounted<'_, Wsl> =
            Mounted::mount_at(h.child(), (), crate::routes::Route::Wsl {}).unwrap();
        page.settle();
        page.item_where(|item| says(item, "Beta")).click_here();
        page.settle();
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(false));
        page.settle();
        assert!(!crate::test_support::has_kind(&page.tree(), "ItemsRepeater"));
        ADDED_DISTRO.set(true);
        h.advance(Duration::from_secs(3));
        page.settle();
        assert!(!crate::test_support::has_kind(&page.tree(), "ItemsRepeater"));
        h.dispatch::<WindowPresentationState>()
            .emit(SetWindowPresented(true));
        page.settle();
        assert_eq!(page.items().len(), 4);
        assert!(page.find(WslMark::SelectedIndicator).is_some());
        assert_eq!(
            page.items().iter().position(|item| says(item, "Beta")),
            Some(1)
        );
    }

    #[guinea::test(iterations = 4)]
    fn distro_selection_uses_the_shared_indicator_and_clears_on_press_away(h: &mut Harness) {
        use guinea::winui::harness::{Mounted, PropertyId, PropertyValue};
        use ui::pages::wsl::WslMark;
        ADDED_DISTRO.set(false);
        crate::test_support::install_with(h, crate::platform::PlatformDeps {
            wsl: WslDeps { scan: listed },
            ..Default::default()
        },
        );
        h.install::<domain::features::settings::SettingsFeature>(&()).unwrap();
        h.install::<WslFeature>(&WslDeps { scan: listed }).unwrap();
        let mut page: Mounted<'_, Wsl> = Mounted::mount_at(h.child(), (), crate::routes::Route::Wsl {}).unwrap();
        page.settle();
        assert!(page.find(WslMark::SelectedIndicator).is_none());
        page.item_where(|item| says(item, "Beta")).click_here();
        page.settle();
        let indicator = page.find(WslMark::SelectedIndicator).unwrap();
        assert_eq!(page.property(indicator, PropertyId::Opacity), Some(&PropertyValue::F64(1.0)));
        assert_eq!(page.items().iter().position(|item| says(item, "Beta")), Some(1));
        ADDED_DISTRO.set(true);
        h.advance(Duration::from_secs(3));
        page.settle();
        assert_eq!(page.items().len(), 4);
        assert_eq!(page.items().iter().position(|item| says(item, "Beta")), Some(1));
        h.publish(app_contracts::features::window::PressedAway).settle();
        page.settle();
        assert!(page.find(WslMark::SelectedIndicator).is_none());
        assert_eq!(page.items().iter().position(|item| says(item, "Beta")), Some(2));
    }

    fn says(node: &guinea::winui::harness::Node, text: &str) -> bool {
        node.text.as_deref() == Some(text) || node.children.iter().any(|child| says(child, text))
    }

    thread_local! {
        static SCANS: Cell<u32> = const { Cell::new(0) };
    }

    fn hanging(_: Duration) -> DistroScan {
        SCANS.set(SCANS.get() + 1);
        Box::pin(std::future::pending())
    }

    fn answering(_: Duration) -> DistroScan {
        SCANS.set(SCANS.get() + 1);
        Box::pin(async { Ok(Vec::new()) })
    }

    fn scans_in_ten_seconds(h: &mut Harness, scan: fn(Duration) -> DistroScan) -> u32 {
        SCANS.set(0);
        crate::test_support::install(h);
        h.install::<WslFeature>(&WslDeps { scan }).unwrap();
        h.advance(Duration::from_secs(10));
        SCANS.get()
    }

    #[guinea::test(iterations = 4)]
    fn a_wsl_that_does_not_answer_is_not_asked_again(h: &mut Harness) {
        assert_eq!(scans_in_ten_seconds(h, hanging), 1);
    }

    #[guinea::test(iterations = 4)]
    fn a_wsl_that_answers_is_asked_every_tick(h: &mut Harness) {
        assert!(scans_in_ten_seconds(h, answering) > 1);
    }

    fn sampled(h: &Harness, busy_ns: u64, at_ns: u64) {
        h.publish(RemoteScanResult::Scan(RemoteScan {
            schema_id: "wsl",
            processes: Vec::new(),
            machine: LinuxMachineStats {
                busy_ns,
                last_tsc: at_ns,
                cpu_count: 4,
                ..LinuxMachineStats::default()
            },
            environments: Vec::new(),
            docker_containers: Vec::new(),
        }))
        .settle();
    }

    #[guinea::test(iterations = 4)]
    fn the_machine_cpu_is_measured_over_the_time_between_the_agents_samples(h: &mut Harness) {
        crate::test_support::install(h);
        h.install::<WslFeature>(&WslDeps { scan: answering }).unwrap();
        let second = Duration::from_secs(1).as_nanos() as u64;

        sampled(h, 0, 10 * second);
        sampled(h, second, 11 * second);

        let percent = h.state::<WslState>().machine.as_ref().and_then(|machine| machine.cpu_percent);
        assert!(percent.is_some_and(|percent| (percent - 25.0).abs() < 0.01), "{percent:?}");
    }
}
