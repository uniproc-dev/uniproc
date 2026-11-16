use std::sync::Arc;

use app_contracts::features::agents::{TemperatureCategory, TemperatureSample, TemperatureStatus};
use app_contracts::features::performance::CoreTemperature;

pub fn cores(sample: &TemperatureSample) -> Arc<[CoreTemperature]> {
    sample
        .devices
        .iter()
        .filter(|device| device.category == TemperatureCategory::Cpu)
        .flat_map(|device| {
            device.sensors.iter().filter_map(move |sensor| {
                let core = sensor
                    .name
                    .strip_prefix("CPU Core #")?
                    .parse::<u32>()
                    .ok()
                    .filter(|core| *core > 0)?;

                Some(CoreTemperature {
                    id: sensor.id.clone(),
                    device: device.name.clone(),
                    core,
                    celsius: sensor.celsius.filter(|value| {
                        value.is_finite()
                            && sample.status == TemperatureStatus::Available
                            && device.status == TemperatureStatus::Available
                    }),
                })
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_contracts::features::agents::{TemperatureDevice, TemperatureSensor};

    #[test]
    fn core_readings_are_not_package_aggregates_or_distances_and_keep_missing_values() {
        let mut sample = TemperatureSample {
            status: TemperatureStatus::Available,
            devices: vec![TemperatureDevice {
                name: "Fixture CPU".into(),
                category: TemperatureCategory::Cpu,
                status: TemperatureStatus::Available,
                sensors: [
                    ("CPU Core #1", Some(0.0)),
                    ("CPU Core #2", None),
                    ("CPU Core #3", Some(f64::NAN)),
                    ("CPU Package", Some(81.0)),
                    ("Core Max", Some(90.0)),
                    ("CPU Core #1 Distance to TjMax", Some(30.0)),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, (name, celsius))| TemperatureSensor {
                    id: index.to_string().into(),
                    name: name.into(),
                    celsius,
                })
                .collect(),
                ..Default::default()
            }]
            .into(),
            ..Default::default()
        };
        let readings = cores(&sample);
        assert_eq!(
            readings
                .iter()
                .map(|core| (core.core, core.celsius))
                .collect::<Vec<_>>(),
            vec![(1, Some(0.0)), (2, None), (3, None)]
        );
        assert_eq!(&*readings[0].device, "Fixture CPU");
        sample.status = TemperatureStatus::Error;
        assert!(cores(&sample).iter().all(|core| core.celsius.is_none()));
    }
}
