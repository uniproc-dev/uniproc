use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use domain::features::agents::providers::windows::WindowsClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = WindowsClient::connect(Duration::from_secs(5), || Duration::from_secs(1)).await?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut readings = 0;

    while Instant::now() < deadline {
        let report = tokio::time::timeout(Duration::from_secs(5), client.report())
            .await
            .context("CPU power report timed out")??
            .context("no Windows report")?;

        match report.machine.cpu_package_power_watts {
            Some(watts) => {
                ensure!(
                    watts.is_finite() && watts >= 0.0,
                    "invalid CPU package power: {watts}"
                );
                readings += 1;
                println!("CPU package: {watts:.2} W");
            }
            None => println!("CPU package: unavailable"),
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    ensure!(
        readings > 0,
        "no CPU package power readings arrived within 30 seconds"
    );

    Ok(())
}
