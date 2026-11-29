use std::collections::BTreeMap;
use std::rc::Rc;

use super::cpu::Cpu;
use super::disk::{Disk, selected_device};
use super::memory::Memory;
use super::resources::{Resources, selected_resource_context};
use super::section::section_context;
use app_contracts::features::performance::Resource;
use app_contracts::features::performance::disk::{DiskDevice, DiskDevices};
use guinea::Mark;
use guinea::winui::{Layout, LayoutCx, UpdateCx, WindowContextExt, layout};
use ui::l10n::use_tr;
use ui::pages::performance::{
    PerformanceMark, PerformanceMsg, PerformanceProps, PerformanceSection, performance_view,
};
use windows_reactor::{View, provide};

#[derive(Default)]
pub struct Performance {
    selected: Resource,
    cpu_section: PerformanceSection,
    memory_section: PerformanceSection,
    disk_sections: BTreeMap<Option<u32>, PerformanceSection>,
}

#[layout]
impl Layout for Performance {
    type Message = PerformanceMsg;

    fn update(&mut self, message: PerformanceMsg, cx: &mut UpdateCx<'_, Self>) {
        match message {
            PerformanceMsg::SelectResource(resource) => self.selected = resource,
            PerformanceMsg::SelectSection(section) => match self.selected {
                Resource::Cpu => self.cpu_section = section,
                Resource::Memory if section != PerformanceSection::Details => {
                    self.memory_section = section;
                }
                Resource::Memory => {}
                Resource::Disk(requested) if section != PerformanceSection::Details => {
                    let devices = cx.read::<DiskDevices>().0;
                    self.disk_sections
                        .insert(disk_number(requested, &devices.0), section);
                }
                Resource::Disk(_) => {}
            },
        }
    }

    fn view(&self, cx: &mut LayoutCx<'_, '_, Self>) -> View {
        let select = cx.on(PerformanceMsg::SelectResource);
        let selected = match self.selected {
            Resource::Disk(requested) => {
                let devices = cx.read::<DiskDevices>().0;
                Resource::Disk(disk_number(requested, &devices.0))
            }
            selected => selected,
        };

        let resources = provide(
            selected_resource_context(),
            selected,
            cx.mount::<Resources>(&select),
        );
        let section = match selected {
            Resource::Cpu => self.cpu_section,
            Resource::Memory => self.memory_section,
            Resource::Disk(number) => self.disk_sections.get(&number).copied().unwrap_or_default(),
        };
        let body: View = match selected {
            Resource::Cpu => cx.mount::<Cpu>(&()).keep().into(),
            Resource::Memory => cx.mount::<Memory>(&()).keep().into(),
            Resource::Disk(_) => provide(
                selected_resource_context(),
                selected,
                cx.mount::<Disk>(&()).keep(),
            ),
        };

        let l10n = use_tr(cx);
        let window = cx.with_native_window(|native| native.as_raw() as usize);
        performance_view(PerformanceProps {
            resource: selected,
            section,
            select_section: cx.on(PerformanceMsg::SelectSection),
            read_section: Rc::new(move || selected_section_index(window)),
            l10n: &l10n,
            resources,
            body: provide(section_context(), section, body),
        })
    }
}

fn disk_number(requested: Option<u32>, devices: &[DiskDevice]) -> Option<u32> {
    selected_device(requested, devices).map(|disk| disk.number)
}

fn selected_section_index(window: Option<usize>) -> Option<usize> {
    match crate::window_press::selector_index(window, PerformanceMark::Selector.name()) {
        Ok(index) => index,
        Err(error) => {
            tracing::warn!(%error, "could not read Performance selector");
            None
        }
    }
}
