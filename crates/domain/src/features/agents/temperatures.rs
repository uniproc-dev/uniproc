use app_contracts::features::agents::{
    TemperatureCategory, TemperatureDevice, TemperatureSample, TemperatureSensor, TemperatureStatus,
};
use uniproc_windows_agent::api;

pub fn sample(sample: Option<&api::MachineTemperatures>) -> TemperatureSample {
    let Some(sample) = sample else {
        return TemperatureSample::default();
    };
    TemperatureSample {
        status: status(sample.status),
        error: sample.error.as_str().into(),
        devices: sample
            .devices
            .iter()
            .map(|device| TemperatureDevice {
                id: device.id.as_str().into(),
                name: device.name.as_str().into(),
                category: match device.category {
                    api::TemperatureCategory::Unknown => TemperatureCategory::Unknown,
                    api::TemperatureCategory::Cpu => TemperatureCategory::Cpu,
                    api::TemperatureCategory::Gpu => TemperatureCategory::Gpu,
                    api::TemperatureCategory::Memory => TemperatureCategory::Memory,
                    api::TemperatureCategory::Storage => TemperatureCategory::Storage,
                },
                status: status(device.status),
                error: device.error.as_str().into(),
                sensors: device
                    .sensors
                    .iter()
                    .map(|sensor| TemperatureSensor {
                        id: sensor.id.as_str().into(),
                        name: sensor.name.as_str().into(),
                        celsius: sensor.celsius.filter(|value| {
                            value.is_finite()
                                && sample.status == api::TemperatureStatus::Available
                                && device.status == api::TemperatureStatus::Available
                        }),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn status(status: api::TemperatureStatus) -> TemperatureStatus {
    match status {
        api::TemperatureStatus::Unknown => TemperatureStatus::Unknown,
        api::TemperatureStatus::Available => TemperatureStatus::Available,
        api::TemperatureStatus::Unavailable => TemperatureStatus::Unavailable,
        api::TemperatureStatus::Error => TemperatureStatus::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_backend_data_remains_unknown() {
        assert_eq!(sample(None), TemperatureSample::default());
    }

    #[test]
    fn keeps_sensor_identity_and_valid_zero_without_inventing_missing_readings() {
        let source = api::MachineTemperatures {
            status: api::TemperatureStatus::Available,
            error: String::new(),
            devices: vec![api::TemperatureDevice {
                id: "/cpu/0".into(),
                name: "CPU".into(),
                category: api::TemperatureCategory::Cpu,
                status: api::TemperatureStatus::Available,
                error: String::new(),
                sensors: [
                    Some(0.0),
                    None,
                    Some(f64::NAN),
                    Some(f64::INFINITY),
                    Some(-2.0),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, celsius)| api::TemperatureSensor {
                    id: format!("/cpu/0/temperature/{index}"),
                    name: "Same display name".into(),
                    celsius,
                })
                .collect(),
            }],
        };
        let result = sample(Some(&source));
        let device = &result.devices[0];
        assert_eq!(&*device.id, "/cpu/0");
        assert_eq!(device.category, TemperatureCategory::Cpu);
        assert_eq!(
            device
                .sensors
                .iter()
                .map(|sensor| sensor.celsius)
                .collect::<Vec<_>>(),
            vec![Some(0.0), None, None, None, Some(-2.0)]
        );
        assert_eq!(&*device.sensors[1].id, "/cpu/0/temperature/1");
    }

    #[test]
    fn failure_and_unsupported_devices_are_preserved() {
        let source = api::MachineTemperatures {
            status: api::TemperatureStatus::Error,
            error: "Update timed out".into(),
            devices: vec![api::TemperatureDevice {
                id: "/memory/0".into(),
                name: "DIMM".into(),
                category: api::TemperatureCategory::Memory,
                status: api::TemperatureStatus::Unavailable,
                error: "No thermal sensor".into(),
                sensors: vec![],
            }],
        };
        let result = sample(Some(&source));
        assert_eq!(result.status, TemperatureStatus::Error);
        assert_eq!(&*result.error, "Update timed out");
        assert_eq!(result.devices[0].status, TemperatureStatus::Unavailable);
        assert_eq!(&*result.devices[0].error, "No thermal sensor");
        assert!(result.devices[0].sensors.is_empty());
    }

    #[test]
    fn an_unavailable_backend_cannot_publish_a_cached_reading() {
        let source = api::MachineTemperatures {
            status: api::TemperatureStatus::Error,
            error: "Update timed out".into(),
            devices: vec![api::TemperatureDevice {
                id: "/storage/0".into(),
                name: "SSD".into(),
                category: api::TemperatureCategory::Storage,
                status: api::TemperatureStatus::Available,
                error: String::new(),
                sensors: vec![api::TemperatureSensor {
                    id: "/storage/0/temperature/0".into(),
                    name: "Composite".into(),
                    celsius: Some(42.0),
                }],
            }],
        };
        assert_eq!(sample(Some(&source)).devices[0].sensors[0].celsius, None);
    }
}
