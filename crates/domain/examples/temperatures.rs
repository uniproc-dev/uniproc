use std::collections::HashSet;
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use app_contracts::features::agents::{TemperatureSample, TemperatureStatus};
use domain::features::agents::providers::windows::WindowsClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = WindowsClient::connect(Duration::from_secs(5), || Duration::from_secs(1)).await?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut readings = 0;

    while Instant::now() < deadline {
        let sample = tokio::time::timeout(Duration::from_secs(5), client.report())
            .await
            .context("temperature report timed out")??
            .context("no Windows report")?;
        let sample = &sample.machine.temperatures;

        validate(sample)?;
        println!("backend: {:?} {}", sample.status, sample.error);

        for device in sample.devices.iter() {
            println!(
                "  {:?}: {} [{}] {:?} {}",
                device.category, device.name, device.id, device.status, device.error
            );

            for sensor in device.sensors.iter() {
                match sensor.celsius {
                    Some(value) => {
                        readings += 1;
                        println!("    {} [{}]: {value:.1} °C", sensor.name, sensor.id);
                    }
                    None => println!("    {} [{}]: unavailable", sensor.name, sensor.id),
                }
            }
        }
    }
    ensure!(
        readings > 0,
        "no temperature readings arrived within 30 seconds"
    );

    Ok(())
}

fn validate(sample: &TemperatureSample) -> anyhow::Result<()> {
    let mut devices = HashSet::new();
    let mut sensors = HashSet::new();

    for device in sample.devices.iter() {
        ensure!(!device.id.is_empty(), "empty device ID");
        ensure!(
            devices.insert(&device.id),
            "duplicate device ID: {}",
            device.id
        );

        for sensor in device.sensors.iter() {
            ensure!(!sensor.id.is_empty(), "empty sensor ID on {}", device.id);
            ensure!(
                sensors.insert(&sensor.id),
                "duplicate sensor ID: {}",
                sensor.id
            );

            if let Some(value) = sensor.celsius {
                ensure!(value.is_finite(), "non-finite temperature: {}", sensor.id);
                ensure!(
                    sample.status == TemperatureStatus::Available,
                    "reading from unavailable backend"
                );
                ensure!(
                    device.status == TemperatureStatus::Available,
                    "reading from unavailable device"
                );
            }
        }
    }

    Ok(())
}
