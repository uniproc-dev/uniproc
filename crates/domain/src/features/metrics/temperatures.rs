use app_contracts::features::agents::{TemperatureCategory, TemperatureSample, TemperatureStatus};

pub(super) fn reading(sample: &TemperatureSample, category: TemperatureCategory) -> Option<f64> {
    if sample.status != TemperatureStatus::Available {
        return None;
    }
    sample
        .devices
        .iter()
        .filter(|device| {
            device.category == category && device.status == TemperatureStatus::Available
        })
        .flat_map(|device| device.sensors.iter())
        .filter(|sensor| match category {
            TemperatureCategory::Cpu => matches!(sensor.name.as_ref(), "CPU Package" | "Package"),
            TemperatureCategory::Gpu => {
                matches!(sensor.name.as_ref(), "GPU Core" | "GPU Temperature")
            }
            _ => false,
        })
        .filter_map(|sensor| sensor.celsius.filter(|value| value.is_finite()))
        .max_by(f64::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::agents::{TemperatureDevice, TemperatureSensor};

    #[test]
    fn gpu_temperature_excludes_hotspot_and_unavailable_devices() {
        let mut sample = TemperatureSample {
            status: TemperatureStatus::Available,
            devices: vec![TemperatureDevice {
                category: TemperatureCategory::Gpu,
                status: TemperatureStatus::Available,
                sensors: [("GPU Core", 65.0), ("GPU Hot Spot", 90.0), ("GPU Core", f64::NAN)]
                    .into_iter().map(|(name, value)| TemperatureSensor { name: name.into(), celsius: Some(value), ..Default::default() }).collect::<Vec<_>>().into(),
                ..Default::default()
            }].into(),
            ..Default::default()
        };
        assert_eq!(reading(&sample, TemperatureCategory::Gpu), Some(65.0));
        assert_eq!(reading(&sample, TemperatureCategory::Cpu), None);
        sample.status = TemperatureStatus::Error;
        assert_eq!(reading(&sample, TemperatureCategory::Gpu), None);
    }
}
