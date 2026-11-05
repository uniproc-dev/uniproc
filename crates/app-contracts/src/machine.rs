#[derive(Clone, PartialEq, Debug, Default)]
pub struct MachineSummary {
    pub cpu_percent: f32,
    pub cpu_temperature: Option<f64>,
    pub gpu_temperature: Option<f64>,
    pub cpu_current_mhz: u64,
    pub cpu_max_mhz: u64,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub gpu_percent: f32,
    pub gpu_memory_used_bytes: u64,
    pub disk_bytes_per_sec: u64,
    pub network_bytes_per_sec: u64,
}
