use std::collections::BTreeMap;
use std::sync::Arc;

use guinea::prelude::*;
use serde::Deserialize;

use crate::features::settings::UpdateInterval;

pub const DISK_BUCKET_TICKS: u64 = 1_000_000;
pub const DISK_TICKS_PER_MS: u64 = 10_000;
pub const DISK_BUCKETS_PER_SECOND: usize = 10;
pub const DISK_HISTORY_SECONDS: usize = 60;
pub const DISK_HISTORY_BUCKETS: usize = DISK_HISTORY_SECONDS * DISK_BUCKETS_PER_SECOND;
// The live viewport trails the newest sample. The extra second covers the mini chart's whole-second bins.
pub const DISK_PLOT_SECONDS: usize =
    DISK_HISTORY_SECONDS + UpdateInterval::Max.as_secs() as usize + 1;
pub const DISK_PLOT_BUCKETS: usize = DISK_PLOT_SECONDS * DISK_BUCKETS_PER_SECOND;
pub const DISK_HISTORY_START: usize = DISK_PLOT_BUCKETS - DISK_HISTORY_BUCKETS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskDevice {
    pub number: u32,
    pub name: Arc<str>,
    pub volumes: Arc<[Arc<str>]>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct DiskBytes {
    pub read: u64,
    pub write: u64,
}

impl DiskBytes {
    pub fn combined(self) -> u64 {
        self.read.saturating_add(self.write)
    }

    pub fn add(&mut self, value: Self) {
        self.read = self.read.saturating_add(value.read);
        self.write = self.write.saturating_add(value.write);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskOperations {
    pub read: u64,
    pub write: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiskProcessId {
    pub pid: Option<u32>,
    pub started: Option<u64>,
}

impl DiskProcessId {
    pub const UNATTRIBUTED: Self = Self {
        pid: None,
        started: None,
    };
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiskFileId(pub Arc<str>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskFileUsage {
    pub id: Option<DiskFileId>,
    pub path: Option<Arc<str>>,
    pub total: DiskBytes,
    pub buckets: Arc<[(usize, DiskBytes)]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskProcessUsage {
    pub id: DiskProcessId,
    pub name: Option<Arc<str>>,
    pub total: DiskBytes,
    pub buckets: Arc<[(usize, DiskBytes)]>,
    pub files: Arc<[DiskFileUsage]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskFrame {
    pub device: u32,
    pub end_at: u64,
    /// `None` is an unavailable interval. Zero is a covered interval without transfers.
    pub buckets: Arc<[Option<DiskBytes>]>,
    /// Completion counts per 100 ms, aligned with the throughput buckets.
    pub operations: Arc<[Option<DiskOperations>]>,
    /// Aligned with the throughput buckets. True means process identity was unreliable.
    pub incomplete_attribution: Arc<[bool]>,
    pub processes: Arc<[DiskProcessUsage]>,
}

impl DiskFrame {
    pub fn history(&self) -> &[Option<DiskBytes>] {
        &self.buckets[DISK_HISTORY_START..]
    }

    pub fn has_incomplete_attribution(&self, second: Option<usize>) -> bool {
        let range = match second {
            Some(second) => {
                let start = DISK_HISTORY_START + second * DISK_BUCKETS_PER_SECOND;
                start..start + DISK_BUCKETS_PER_SECOND
            }
            None => DISK_HISTORY_START..DISK_PLOT_BUCKETS,
        };
        self.incomplete_attribution
            .get(range)
            .is_some_and(|buckets| buckets.iter().any(|incomplete| *incomplete))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskDevices(pub Arc<[DiskDevice]>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskMiniHistory {
    pub device: u32,
    pub end_at: u64,
    pub buckets: [Option<DiskBytes>; DISK_PLOT_SECONDS],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskMiniHistories(pub Arc<[DiskMiniHistory]>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskMiniMsg(pub Arc<[DiskMiniHistory]>);

#[reducer]
fn disk_mini_histories(state: &mut DiskMiniHistories, msg: DiskMiniMsg) {
    state.0 = msg.0;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskLiveRate(pub Option<(u32, DiskBytes)>);

#[reducer]
fn disk_live_rate(state: &mut DiskLiveRate, msg: DiskLiveRateMsg) {
    *state = msg.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskLiveRateMsg(pub DiskLiveRate);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskDevicesMsg(pub Arc<[DiskDevice]>);

#[reducer]
fn disk_devices(state: &mut DiskDevices, msg: DiskDevicesMsg) {
    state.0 = msg.0;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiskAvailability {
    #[default]
    Waiting,
    Available,
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskIoState {
    frames: BTreeMap<u32, Arc<DiskFrame>>,
    pub availability: DiskAvailability,
}

impl DiskIoState {
    pub fn frame(&self, number: u32) -> Option<&Arc<DiskFrame>> {
        self.frames.get(&number)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiskIoMsg {
    Frame(Arc<DiskFrame>),
    Inventory(Arc<[DiskDevice]>),
    Availability(DiskAvailability),
}

#[reducer]
fn disk_io(state: &mut DiskIoState, msg: DiskIoMsg) {
    match msg {
        DiskIoMsg::Frame(frame) => {
            state.frames.insert(frame.device, frame);
            state.availability = DiskAvailability::Available;
        }
        DiskIoMsg::Inventory(devices) => {
            state
                .frames
                .retain(|number, _| devices.iter().any(|disk| disk.number == *number));
        }
        DiskIoMsg::Availability(availability) => {
            state.frames.clear();
            state.availability = availability;
        }
    }
}

#[derive(Clone, Debug, Deserialize, guinea::Remote)]
#[remote(action)]
pub struct InspectDisk {
    pub active: bool,
    pub number: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_frames_survive_switching_and_expire_with_the_inventory() {
        let mut state = DiskIoState::default();
        for device in [0, 1] {
            disk_io(
                &mut state,
                DiskIoMsg::Frame(Arc::new(DiskFrame {
                    device,
                    end_at: 42,
                    buckets: vec![None; DISK_PLOT_BUCKETS].into(),
                    operations: vec![None; DISK_PLOT_BUCKETS].into(),
                    incomplete_attribution: Arc::default(),
                    processes: Arc::default(),
                })),
            );
        }
        assert!(state.frame(0).is_some());
        assert!(state.frame(1).is_some());

        disk_io(
            &mut state,
            DiskIoMsg::Inventory(Arc::new([DiskDevice {
                number: 1,
                name: "".into(),
                volumes: Arc::default(),
            }])),
        );
        assert!(state.frame(0).is_none());
        assert!(state.frame(1).is_some());

        disk_io(
            &mut state,
            DiskIoMsg::Availability(DiskAvailability::Waiting),
        );
        assert!(state.frame(1).is_none());
    }
}
