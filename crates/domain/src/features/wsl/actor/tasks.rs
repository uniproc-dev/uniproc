use super::*;

pub(super) async fn scan(scan: DistroScan) -> ScanResult {
    match scan.await {
        Ok(distros) => ScanResult::Distros(distros),
        Err(err) => {
            tracing::warn!(%err, "wsl distribution scan failed");
            ScanResult::Failed
        }
    }
}
