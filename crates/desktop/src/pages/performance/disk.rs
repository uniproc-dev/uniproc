use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use app_contracts::features::performance::Resource;
use app_contracts::features::performance::disk::{
    DISK_HISTORY_SECONDS, DiskAvailability, DiskDevice, DiskDevices, DiskFrame, DiskIoState,
    DiskLiveRate, InspectDisk,
};
use app_contracts::features::settings::SettingsState;
use app_contracts::features::window::WindowPresentationState;
use domain::features::disk_io::correct_frozen_attribution;
use guinea::winui::{Layout, LayoutCx, Page, PageCx, UpdateCx, layout, page};
use guinea_widgets::chart::Chart;
use ui::l10n::use_tr;
use ui::pages::performance::{
    DiskProps, DiskSelection, DiskSort, DiskUiAction, PerformanceSection, disk_rate_values,
    disk_view,
};
use ui::theme::{Palette, scheme_context};
use ui::widgets::retained_view::RetainedView;
use windows_reactor::{Border, Callback, Component, ComponentContext, View, ViewContext};

use super::resources::selected_resource_context;
use super::section::section_context;

#[derive(Default)]
pub(super) struct Disk {
    chart: Rc<Chart>,
    operations_chart: Chart,
    content: RetainedView,
    inspections: BTreeMap<u32, Inspection>,
}

#[derive(Default)]
struct Inspection {
    frozen: RefCell<Option<Arc<DiskFrame>>>,
    selection: DiskSelection,
    sort: DiskSort,
}

pub(super) struct Message(u32, DiskUiAction);

#[layout]
impl Layout for Disk {
    type Message = Message;

    fn update(&mut self, Message(device, message): Message, cx: &mut UpdateCx<'_, Self>) {
        let inspection = self.inspections.entry(device).or_default();
        match message {
            DiskUiAction::Process(process, extend) => {
                let state = cx.read::<DiskIoState>().0;
                inspection.selection.select_process(process, extend);
                inspection.retain_files(state.frame(device));
            }
            DiskUiAction::File(file, extend) => {
                inspection.selection.select_file(file, extend);
            }
            DiskUiAction::Period(frame, process, second, extend) => {
                if frame.device != device || second >= DISK_HISTORY_SECONDS {
                    return;
                }
                let selection = &mut inspection.selection;
                let same =
                    selection.second == Some(second) && selection.processes.contains(&process);
                if !extend && same && selection.processes.len() == 1 {
                    selection.second = None;
                    *inspection.frozen.get_mut() = None;
                } else {
                    if !extend {
                        selection.processes.clear();
                    }
                    if extend && same {
                        selection.processes.remove(&process);
                    } else {
                        selection.processes.insert(process);
                    }
                    selection.second = Some(second);
                    *inspection.frozen.get_mut() = Some(frame);
                    inspection.retain_files(None);
                }
            }
            DiskUiAction::Clear => inspection.clear(),
            DiskUiAction::ClearFiles => inspection.selection.files.clear(),
            DiskUiAction::Sort(sort) => inspection.sort = sort,
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let Resource::Disk(requested) = cx.use_context(selected_resource_context()) else {
            return Border::new().into();
        };
        let shown = cx.read::<WindowPresentationState>().0.presented;
        let processes = cx.use_context(section_context()) == PerformanceSection::Processes;
        self.chart.set_active(shown);
        self.operations_chart.set_active(shown && !processes);

        self.content.view(shown, || {
            let (devices, _) = cx.read::<DiskDevices>();
            let (state, inspect) = cx.read::<DiskIoState>();
            let (settings, _) = cx.read::<SettingsState>();
            let palette = Palette::of(cx.use_context(scheme_context()));
            let l10n = use_tr(cx);

            let device = selected_device(requested, &devices.0);
            let number = device.map(|disk| disk.number);
            let bus = cx.bus();
            let clear = cx.on(move |()| Message(number.unwrap_or_default(), DiskUiAction::Clear));
            cx.use_effect_guard("uniproc::disk::deselect", number, move || {
                crate::table_events::subscribe(bus, None, Some(clear))
            });
            let empty = Inspection::default();
            let inspection = number
                .and_then(|number| self.inspections.get(&number))
                .unwrap_or(&empty);
            let selection = &inspection.selection;
            let live = number.and_then(|number| state.frame(number));
            let frozen = if processes && state.availability == DiskAvailability::Available {
                let mut frozen = inspection.frozen.borrow_mut();
                if let (Some(frame), Some(live)) = (&*frozen, live)
                    && let Some(corrected) = correct_frozen_attribution(frame, live)
                {
                    *frozen = Some(Arc::new(corrected));
                }
                frozen.clone()
            } else {
                None
            };
            let frame = frozen.as_ref().or(live);
            let live_rates = if frame.is_some() && (!processes || selection.second.is_none()) {
                cx.mount::<DiskReadout>(&()).into()
            } else {
                Border::new().into()
            };
            let _span = tracing::debug_span!("disk_io.view", processes, frozen = frozen.is_some())
                .entered();
            let view = disk_view(DiskProps {
                disk: device,
                frame,
                availability: state.availability,
                chart: &self.chart,
                operations_chart: &self.operations_chart,
                processes,
                selection,
                sort: inspection.sort,
                action: cx.on(move |message| Message(number.unwrap_or_default(), message)),
                live_rates,
                units: settings.units.bytes,
                cadence_ms: settings.update_interval_ms,
                palette,
                l10n: &l10n,
            });

            View::component::<DiskLease>(LeaseInput {
                view,
                number,
                inspect: Callback::new(move |request| inspect.emit(request)),
            })
        })
    }
}

pub(super) fn selected_device(
    requested: Option<u32>,
    devices: &[DiskDevice],
) -> Option<&DiskDevice> {
    requested
        .and_then(|number| devices.iter().find(|disk| disk.number == number))
        .or_else(|| devices.first())
}

#[derive(Default)]
struct DiskReadout(RetainedView);

#[page]
impl Page for DiskReadout {
    fn view(&self, cx: &mut PageCx<'_, '_, Self>) -> View {
        let shown = cx.read::<WindowPresentationState>().0.presented;
        self.0.view(shown, || {
            let _span = tracing::debug_span!("disk_io.readout").entered();
            let requested = match cx.use_context(selected_resource_context()) {
                Resource::Disk(requested) => requested,
                _ => return Border::new().into(),
            };
            let (devices, _) = cx.read::<DiskDevices>();
            let (rates, _) = cx.read::<DiskLiveRate>();
            let (settings, _) = cx.read::<SettingsState>();
            let device = selected_device(requested, &devices.0);
            let reading = rates.0.and_then(|(number, rate)| {
                device
                    .is_some_and(|disk| disk.number == number)
                    .then_some(rate)
            });

            disk_rate_values(
                reading,
                settings.units.bytes,
                &use_tr(cx),
                Palette::of(cx.use_context(scheme_context())),
            )
        })
    }
}

impl Inspection {
    fn clear(&mut self) {
        self.selection = DiskSelection::default();
        *self.frozen.get_mut() = None;
    }

    fn retain_files(&mut self, live: Option<&Arc<DiskFrame>>) {
        if self.selection.processes.is_empty() {
            self.clear();
            return;
        }
        if let Some(frame) = self.frozen.get_mut().as_ref().or(live) {
            let selected = &self.selection.processes;
            self.selection.files.retain(|file| {
                frame
                    .processes
                    .iter()
                    .any(|process| selected.contains(&process.id) && file.find(process).is_some())
            });
        }
    }
}

#[derive(Clone, PartialEq)]
struct LeaseInput {
    view: View,
    number: Option<u32>,
    inspect: Callback<InspectDisk>,
}

struct DiskLease {
    number: Option<u32>,
    inspect: Callback<InspectDisk>,
}

impl Drop for DiskLease {
    fn drop(&mut self) {
        self.inspect.call(InspectDisk {
            active: false,
            number: self.number,
        });
    }
}

impl Component for DiskLease {
    type Input = LeaseInput;
    type Message = ();

    fn create(input: &LeaseInput, _: &ComponentContext<Self>) -> Self {
        input.inspect.call(InspectDisk {
            active: true,
            number: input.number,
        });
        Self {
            number: input.number,
            inspect: input.inspect.clone(),
        }
    }

    fn input_changed(&mut self, input: &LeaseInput, _: &ComponentContext<Self>) {
        self.inspect = input.inspect.clone();
        if self.number != input.number {
            self.number = input.number;
            self.inspect.call(InspectDisk {
                active: true,
                number: input.number,
            });
        }
    }

    fn update(&mut self, _: (), _: &ComponentContext<Self>) {}

    fn view(&self, input: &LeaseInput, _: &mut ViewContext<Self>) -> View {
        input.view.clone()
    }
}
