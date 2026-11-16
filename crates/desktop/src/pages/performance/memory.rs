use super::section::section_context;
use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use guinea::winui::{Page, PageCx, page};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{ResourceProps, memory_view};
use ui::theme::{Palette, scheme_context};
use windows_reactor::{Grid, View};

#[derive(Default)]
pub(super) struct Memory {
    chart: Chart,
}

#[page]
impl Page for Memory {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        if !cx.read::<WindowPresentationState>().0.presented {
            return Grid::new().into();
        }

        let (metrics, _) = cx.read::<MetricsState>();
        let (settings, _) = cx.read::<SettingsState>();
        let section = cx.use_context(section_context());
        let l10n = use_tr(cx);
        let palette = Palette::of(cx.use_context(scheme_context()));

        memory_view(
            &ResourceProps {
                state: &metrics.performance,
                metrics: &metrics,
                selected: Resource::Memory,
                l10n: &l10n,
                palette,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                show_temperature_values: settings.show_temperature_values,
            },
            section,
            &self.chart,
        )
    }
}
