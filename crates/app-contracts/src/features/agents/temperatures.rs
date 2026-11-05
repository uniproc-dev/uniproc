use std::sync::Arc;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize)]
pub enum TemperatureStatus {
    #[default]
    Unknown,
    Available,
    Unavailable,
    Error,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize)]
pub enum TemperatureCategory {
    #[default]
    Unknown,
    Cpu,
    Gpu,
    Memory,
    Storage,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TemperatureSensor {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub celsius: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TemperatureDevice {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub category: TemperatureCategory,
    pub status: TemperatureStatus,
    pub error: Arc<str>,
    pub sensors: Arc<[TemperatureSensor]>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TemperatureSample {
    pub status: TemperatureStatus,
    pub error: Arc<str>,
    pub devices: Arc<[TemperatureDevice]>,
}
