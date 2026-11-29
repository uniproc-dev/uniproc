use crate::features::agents::{
    TemperatureCategory, TemperatureSample, TemperatureStatus, WindowsCpuInventory,
    WindowsMemoryDetails, WindowsSystemStats,
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct CoreTemperature {
    pub id: Arc<str>,
    pub device: Arc<str>,
    pub core: u32,
    pub celsius: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Resource {
    #[default]
    Cpu,
    Memory,
    Disk(Option<u32>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PerformanceSample {
    pub cpu_package_power_watts: Option<f64>,
    pub system_stats: Option<WindowsSystemStats>,
    pub cpu_inventory: Option<Arc<WindowsCpuInventory>>,
    pub cpu_name: Option<Arc<str>>,
    pub cpu_percent: f32,
    pub user_percent: f32,
    pub kernel_percent: f32,
    pub current_mhz: u64,
    pub max_mhz: u64,
    pub logical_processors: usize,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub committed_bytes: u64,
    pub commit_limit_bytes: u64,
    pub memory_details: WindowsMemoryDetails,
    pub temperatures: TemperatureSample,
    pub cores: Arc<[CoreTemperature]>,
}

impl PerformanceSample {
    pub fn temperature(&self, resource: Resource) -> Option<f64> {
        if self.temperatures.status != TemperatureStatus::Available {
            return None;
        }

        let category = match resource {
            Resource::Cpu => TemperatureCategory::Cpu,
            Resource::Memory => TemperatureCategory::Memory,
            Resource::Disk(_) => return None,
        };

        self.temperatures
            .devices
            .iter()
            .filter(|device| {
                device.category == category && device.status == TemperatureStatus::Available
            })
            .flat_map(|device| device.sensors.iter())
            .filter(|sensor| {
                resource != Resource::Cpu
                    || matches!(sensor.name.as_ref(), "CPU Package" | "Package")
            })
            .filter_map(|sensor| sensor.celsius.filter(|value| value.is_finite()))
            .max_by(f64::total_cmp)
    }

    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn memory_percent(&self) -> Option<f32> {
        (self.total_bytes > 0).then(|| self.used_bytes() as f32 / self.total_bytes as f32 * 100.0)
    }
}
pub const OTHER_PROCESSES_LAYER: u64 = u64::MAX - 1;
pub const UNATTRIBUTED_LAYER: u64 = u64::MAX;
