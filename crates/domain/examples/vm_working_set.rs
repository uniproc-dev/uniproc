use std::time::Duration;

use anyhow::{Context, ensure};
use domain::features::agents::providers::windows::WindowsClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let pid: u32 = std::env::args()
        .nth(1)
        .context("usage: vm_working_set <pid>")?
        .parse()?;
    let client = WindowsClient::connect(Duration::from_secs(5), || Duration::from_secs(1)).await?;
    let mut available = 0;

    for _ in 0..10 {
        let report = tokio::time::timeout(Duration::from_secs(5), client.report())
            .await
            .context("report timed out")??
            .context("no report")?;
        let row = report
            .processes
            .iter()
            .find(|row| row.pid == pid)
            .context("PID not in report")?;
        ensure!(
            row.state.vm_host == Some(true),
            "process is not a confirmed VM host"
        );
        println!(
            "pid={pid} raw_ws={} vm_ws={:?} private_ws={} commit={} shown={}",
            row.working_set_bytes,
            row.vm_working_set_bytes,
            row.private_working_set_bytes,
            row.commit_bytes,
            row.memory_bytes()
        );

        if let Some(corrected) = row.vm_working_set_bytes {
            ensure!(
                row.memory_bytes() == corrected,
                "the consumer did not select the VM counter"
            );
            available += 1;
        }
    }
    ensure!(available > 0, "no VM working set estimate arrived");

    Ok(())
}
