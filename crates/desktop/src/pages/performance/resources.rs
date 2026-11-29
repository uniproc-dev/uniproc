mod native;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use app_contracts::features::metrics::MetricsState;
use app_contracts::features::performance::Resource;
use app_contracts::features::performance::disk::{DiskDevices, DiskMiniHistories};
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use guinea::feature::Install;
use guinea::winui::{Layout, LayoutCx, Page, PageCx, UpdateCx, layout, page};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{
    DiskListProps, ResourceListProps, disk_category, disk_resources_view, resources_view,
};
use ui::theme::{Palette, scheme_context};
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Callback, Context, View, provide};

pub(super) fn selected_resource_context() -> &'static Context<Resource> {
    thread_local! {
        static SELECTED: &'static Context<Resource> =
            Box::leak(Box::new(Context::new(Resource::default())));
    }

    SELECTED.with(|context| *context)
}

fn disks_expanded_context() -> &'static Context<bool> {
    thread_local! {
        static EXPANDED: &'static Context<bool> = Box::leak(Box::new(Context::new(true)));
    }

    EXPANDED.with(|context| *context)
}

pub(super) struct Resources {
    charts: [Rc<Chart>; 2],
    cpu_previews: Option<[Rc<Chart>; 2]>,
    content: RetainedView,
    select: Callback<Resource>,
    disks_expanded: bool,
}

#[layout]
impl Layout for Resources {
    type Params = Callback<Resource>;
    type Message = bool;

    fn install(cx: &Install<Callback<Resource>>) -> anyhow::Result<Self> {
        let cpu_previews = (cfg!(debug_assertions)
            && std::env::var_os("UNIPROC_PERFORMANCE_CPU_PREVIEW").is_some())
        .then(Default::default);

        Ok(Self {
            charts: Default::default(),
            cpu_previews,
            content: RetainedView::default(),
            select: cx.params().clone(),
            disks_expanded: true,
        })
    }

    fn update(&mut self, expanded: bool, _: &mut UpdateCx<'_, Self>) {
        self.disks_expanded = expanded;
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let presented = cx.read::<WindowPresentationState>().0.presented;
        let scheme = cx.use_context(scheme_context());
        cx.use_effect_guard(
            "uniproc::disk_category_spacing",
            (presented, scheme),
            move || presented.then(native::apply_after_frame),
        );

        let cpu_previews = self
            .cpu_previews
            .as_ref()
            .map_or(&[][..], |charts| charts.as_slice());
        for chart in self.charts.iter().chain(cpu_previews) {
            chart.set_active(presented);
        }

        let disk_cards = cx.mount::<DiskCards>(&self.select).keep();
        let disk_cards = provide(disks_expanded_context(), self.disks_expanded, disk_cards);

        self.content.view(presented, || {
            let (metrics, _) = cx.read::<MetricsState>();
            let (settings, _) = cx.read::<SettingsState>();
            let l10n = use_tr(cx);
            let palette = Palette::of(scheme);

            resources_view(ResourceListProps {
                metrics: &metrics,
                disk_cards: disk_category(
                    &l10n,
                    self.disks_expanded,
                    cx.on(|expanded| expanded),
                    disk_cards,
                ),
                charts: &self.charts,
                cpu_previews,
                selected: cx.use_context(selected_resource_context()),
                l10n: &l10n,
                scheme,
                palette,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                select: self.select.clone(),
            })
        })
    }
}

struct DiskCards {
    charts: RefCell<BTreeMap<u32, Rc<Chart>>>,
    content: RetainedView,
    select: Callback<Resource>,
}

#[page]
impl Page for DiskCards {
    type Params = Callback<Resource>;

    fn install(cx: &Install<Callback<Resource>>) -> anyhow::Result<Self> {
        Ok(Self {
            charts: RefCell::default(),
            content: RetainedView::default(),
            select: cx.params().clone(),
        })
    }

    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let presented = cx.read::<WindowPresentationState>().0.presented;
        let expanded = cx.use_context(disks_expanded_context());
        let active = presented && expanded;
        let mut charts = self.charts.borrow_mut();
        for chart in charts.values() {
            chart.set_active(active);
        }

        self.content.view(active, || {
            let (devices, _) = cx.read::<DiskDevices>();
            let (histories, _) = cx.read::<DiskMiniHistories>();
            let (settings, _) = cx.read::<SettingsState>();
            let l10n = use_tr(cx);
            let palette = Palette::of(cx.use_context(scheme_context()));

            charts.retain(|number, _| devices.0.iter().any(|disk| disk.number == *number));
            for disk in devices.0.iter() {
                charts.entry(disk.number).or_default();
            }

            disk_resources_view(DiskListProps {
                disks: &devices.0,
                histories: &histories.0,
                charts: &charts,
                selected: cx.use_context(selected_resource_context()),
                l10n: &l10n,
                palette,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                select: self.select.clone(),
            })
        })
    }
}
