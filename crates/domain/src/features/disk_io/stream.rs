#[cfg(feature = "disk-io-sdk")]
use std::sync::Arc;

#[cfg(feature = "disk-io-sdk")]
use app_contracts::features::performance::disk::{
    DiskBytes, DiskDevice, DiskOperations, DiskProcessId,
};
use futures::{StreamExt, stream::BoxStream};
use uniproc_windows_agent::agent::Agent;
#[cfg(feature = "disk-io-sdk")]
use uniproc_windows_agent::api::DiskIoGapReason;

#[cfg(feature = "disk-io-sdk")]
use super::book::{Bucket, Row};
use super::{Input, Streamed};

// The currently pinned SDK predates the disk feed. Enable this when building against the new SDK.
#[cfg(not(feature = "disk-io-sdk"))]
pub(super) fn watch(_: Agent, epoch: u64) -> BoxStream<'static, Streamed> {
    futures::stream::once(async move { Streamed(epoch, Input::Unsupported) }).boxed()
}

#[cfg(feature = "disk-io-sdk")]
pub(super) fn watch(agent: Agent, epoch: u64) -> BoxStream<'static, Streamed> {
    futures::stream::unfold(Some((agent, None)), move |state| async move {
        let (agent, watch) = state?;
        let mut watch = match watch {
            Some(watch) => watch,
            None if !agent.can_watch_disk_io() => {
                return Some((Streamed(epoch, Input::Unsupported), None));
            }
            None => match agent.watch_disk_io().await {
                Ok(watch) => watch,
                Err(error) => {
                    return Some((Streamed(epoch, Input::Closed(error.to_string())), None));
                }
            },
        };

        let batch = match watch.next().await {
            Ok(batch) => batch,
            Err(error) => return Some((Streamed(epoch, Input::Closed(error.to_string())), None)),
        };

        let devices = batch
            .disks
            .iter()
            .filter_map(|disk| {
                Some(DiskDevice {
                    number: disk.number?,
                    name: Arc::from(disk.name.as_deref().unwrap_or_default()),
                    volumes: disk
                        .volumes
                        .iter()
                        .map(|volume| Arc::from(volume.as_str()))
                        .collect(),
                })
            })
            .collect();
        let buckets = batch
            .buckets
            .iter()
            .map(|bucket| Bucket {
                start_at: bucket.start_at,
                complete: bucket.complete,
                operations: bucket.operations.as_ref().map(|operations| {
                    operations
                        .iter()
                        .map(|counts| {
                            (
                                counts.disk,
                                DiskOperations {
                                    read: counts.read,
                                    write: counts.write,
                                },
                            )
                        })
                        .collect()
                }),
                rows: bucket
                    .rows
                    .iter()
                    .map(|row| Row {
                        disk: row.disk,
                        process: DiskProcessId {
                            pid: row.pid,
                            started: row.process_start,
                        },
                        name: row.process.as_deref().map(Arc::from),
                        path: row.path.as_deref().map(Arc::from),
                        file_key: row
                            .path
                            .as_deref()
                            .map(|path| Arc::from(path.to_lowercase())),
                        bytes: DiskBytes {
                            read: row.read_bytes,
                            write: row.write_bytes,
                        },
                    })
                    .collect(),
            })
            .collect();

        let mut gaps = Vec::new();
        let mut process_metadata_gaps = Vec::new();
        for gap in &*batch.gaps {
            let range = gap.start_at..gap.end_at;
            if gap.reason == DiskIoGapReason::ProcessMetadataLoss {
                process_metadata_gaps.push(range);
            } else {
                gaps.push(range);
            }
        }
        let input = Input::Batch {
            devices,
            inventory_complete: batch.inventory_complete,
            buckets,
            gaps,
            process_metadata_gaps,
        };
        Some((Streamed(epoch, input), Some((agent, Some(watch)))))
    })
    .boxed()
}
