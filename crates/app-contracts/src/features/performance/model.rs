use crate::features::agents::{TemperatureSample, WindowsCpuInventory, WindowsSystemStats};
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
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PerformanceSample {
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
    pub temperatures: TemperatureSample,
    pub cores: Arc<[CoreTemperature]>,
}

impl PerformanceSample {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn memory_percent(&self) -> Option<f32> {
        (self.total_bytes > 0).then(|| self.used_bytes() as f32 / self.total_bytes as f32 * 100.0)
    }
}
