use std::time::Duration;

use anyhow::Context;
use domain::features::agents::providers::windows::WindowsClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let name = std::env::args().nth(1).context("pass an executable name")?;
    let client = WindowsClient::connect(Duration::from_secs(5), || Duration::from_secs(1)).await?;
    let report = tokio::time::timeout(Duration::from_secs(5), client.report())
        .await??
        .context("no Windows report")?;

    for process in report
        .processes
        .iter()
        .filter(|process| process.name.eq_ignore_ascii_case(&name))
    {
        println!("{process:#?}");
    }

    Ok(())
}
