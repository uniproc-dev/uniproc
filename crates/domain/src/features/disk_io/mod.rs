mod book;
mod stream;

pub use book::correct_frozen_attribution;

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use amethystate::Store;
use app_contracts::features::performance::disk::*;
use app_contracts::features::settings::{UpdateInterval, UpdateIntervalChanged};
use app_contracts::features::window::WindowPresentationChanged;
use futures::stream::AbortHandle;
#[cfg(debug_assertions)]
use guinea::observability::trace::{self, Point};
use guinea::prelude::*;
use guinea_plugin_store::StoreAccess;
use uniproc_windows_agent::agent::Agent;

use self::book::{Book, Bucket};
use crate::features::agents::cpu::CpuTransport;
use crate::features::settings::settings::GeneralSettings;

feature! { pub DiskIoFeature { exports { DiskDevices, DiskIoState, DiskMiniHistories, DiskLiveRate } } }

#[installs]
fn disk_io(app: &mut FeatureBuilder, store: Store) -> anyhow::Result<DiskIoFeature> {
    let interval = store.try_settings::<GeneralSettings>()?.update_interval();
    let (devices, _) = app.state::<DiskDevices>().driven_by(DiskDevicesActor);
    let (minis, _) = app.state::<DiskMiniHistories>().driven_by(DiskMiniActor);
    let (rate, _) = app.state::<DiskLiveRate>().driven_by(DiskRateActor);
    let (state, _) = app
        .state::<DiskIoState>()
        .driven_by(move |push| DiskIoActor {
            push,
            devices: Arc::default(),
            book: Book::default(),
            agent: None,
            watching: None,
            presented: true,
            inspection: None,
            stream_epoch: 0,
            inspection_epoch: 0,
            pending: false,
            projecting: false,
            interval,
            published_at: None,
            rate_at: None,
        });

    Ok(DiskIoFeature(devices, state, minis, rate))
}

struct DiskIoActor {
    push: Push<DiskIoState>,
    devices: Arc<[DiskDevice]>,
    book: Book,
    agent: Option<Agent>,
    watching: Option<AbortHandle>,
    presented: bool,
    inspection: Option<Option<u32>>,
    stream_epoch: u64,
    inspection_epoch: u64,
    pending: bool,
    projecting: bool,
    interval: Duration,
    published_at: Option<u64>,
    rate_at: Option<u64>,
}

#[cfg_attr(not(feature = "disk-io-sdk"), allow(dead_code))]
enum Input {
    Batch {
        devices: Arc<[DiskDevice]>,
        inventory_complete: bool,
        buckets: Vec<Bucket>,
        gaps: Vec<Range<u64>>,
        process_metadata_gaps: Vec<Range<u64>>,
    },
    Unsupported,
    Closed(String),
}

struct Streamed(u64, Input);
struct Projection(u64, Option<DiskFrame>);
struct Restart;
struct Retry(u64);

#[derive(Clone, Event)]
struct DevicesChanged(Arc<[DiskDevice]>);

struct DiskDevicesActor(Push<DiskDevices>);

#[handler]
fn inventory(In(actor, DevicesChanged(devices), _): In<DiskDevicesActor, DevicesChanged>) {
    actor.0.send(DiskDevicesMsg(devices));
}

actor! { DiskDevicesActor { subscribes { DevicesChanged } } }

#[derive(Clone, Event)]
struct MinisChanged(Arc<[DiskMiniHistory]>);

struct DiskMiniActor(Push<DiskMiniHistories>);

#[handler]
fn minis(In(actor, MinisChanged(histories), _): In<DiskMiniActor, MinisChanged>) {
    actor.0.send(DiskMiniMsg(histories));
}

actor! { DiskMiniActor { subscribes { MinisChanged } } }

#[derive(Clone, Copy, Event)]
struct RateChanged(DiskLiveRate);

struct DiskRateActor(Push<DiskLiveRate>);

#[handler]
fn rate(In(actor, RateChanged(rate), _): In<DiskRateActor, RateChanged>) {
    actor.0.send(DiskLiveRateMsg(rate));
}

actor! { DiskRateActor { subscribes { RateChanged } } }

fn has_elapsed(last: Option<u64>, at: u64, interval: Duration) -> bool {
    last.is_none_or(|last| {
        at.saturating_sub(last) >= interval.as_millis() as u64 * DISK_TICKS_PER_MS
    })
}

impl DiskIoActor {
    fn stop(&mut self) {
        self.stream_epoch += 1;
        if let Some(watch) = self.watching.take() {
            watch.abort();
        }
    }

    fn inspected_number(&self) -> Option<u32> {
        let requested = self.inspection?;
        requested
            .filter(|number| self.devices.iter().any(|device| device.number == *number))
            .or_else(|| self.devices.first().map(|device| device.number))
    }

    fn project(&mut self) -> Option<impl Future<Output = Projection> + Send + 'static + use<>> {
        if self.projecting || !self.pending || !self.presented {
            return None;
        }
        let number = self.inspected_number()?;
        self.pending = false;
        self.projecting = true;
        let book = self.book.clone();
        let epoch = self.inspection_epoch;
        Some(async move { Projection(epoch, book.frame(number)) })
    }
}

impl Drop for DiskIoActor {
    fn drop(&mut self) {
        self.stop();
    }
}

#[handler]
fn transport(In(actor, transport, cx): In<DiskIoActor, CpuTransport>) {
    actor.stop();
    actor.book = Book::default();
    actor.published_at = None;
    actor.rate_at = None;
    cx.publish(MinisChanged(Arc::default()));
    cx.publish(RateChanged(DiskLiveRate::default()));
    actor.inspection_epoch += 1;
    if !actor.devices.is_empty() {
        actor.devices = Arc::default();
        cx.publish(DevicesChanged(actor.devices.clone()));
    }
    actor.agent = match transport {
        CpuTransport::Connected(agent) => Some(agent),
        CpuTransport::Lost => None,
    };
    actor
        .push
        .send(DiskIoMsg::Availability(DiskAvailability::Waiting));
    cx.send(Restart);
}

#[handler]
fn presentation(
    In(actor, WindowPresentationChanged(presented), cx): In<DiskIoActor, WindowPresentationChanged>,
) {
    if actor.presented != presented {
        actor.presented = presented;
        actor.published_at = None;
        actor.rate_at = None;
        cx.send(Restart);
    }
}

#[handler]
fn update_interval(
    In(actor, UpdateIntervalChanged(ms), _): In<DiskIoActor, UpdateIntervalChanged>,
) {
    actor.interval = UpdateInterval::clamp(ms);
}

#[handler]
fn restart(In(actor, _, cx): In<DiskIoActor, Restart>) {
    actor.stop();
    if actor.presented
        && let Some(agent) = actor.agent.clone()
    {
        let (stream, abort) = futures::stream::abortable(stream::watch(agent, actor.stream_epoch));
        actor.watching = Some(abort);
        cx.task().latest().pour(stream, std::convert::identity);
    }
}

#[handler]
fn inspect(In(actor, request, cx): In<DiskIoActor, InspectDisk>) {
    if !request.active && actor.inspection != Some(request.number) {
        return;
    }
    let selection = request.active.then_some(request.number);
    if actor.inspection != selection {
        actor.inspection = selection;
        actor.rate_at = None;
        cx.publish(RateChanged(DiskLiveRate::default()));
        actor.inspection_epoch += 1;
        actor.pending = true;
        cx.task().spawn_optional(actor.project());
    }
}

#[handler]
fn streamed(In(actor, Streamed(epoch, input), cx): In<DiskIoActor, Streamed>) {
    if epoch != actor.stream_epoch {
        return;
    }

    match input {
        Input::Batch {
            devices,
            inventory_complete,
            buckets,
            gaps,
            process_metadata_gaps,
        } => {
            if inventory_complete && devices != actor.devices {
                actor.devices = devices;
                actor.published_at = None;
                actor.rate_at = None;
                actor.inspection_epoch += 1;
                cx.publish(DevicesChanged(actor.devices.clone()));
                actor.push.send(DiskIoMsg::Inventory(actor.devices.clone()));
                if actor.devices.is_empty() {
                    cx.publish(MinisChanged(Arc::default()));
                    cx.publish(RateChanged(DiskLiveRate::default()));
                    actor
                        .push
                        .send(DiskIoMsg::Availability(DiskAvailability::Unavailable));
                }
            }
            for bucket in buckets {
                actor.book.push(bucket);
            }
            for gap in gaps {
                actor.book.gap(gap);
            }
            let mut attribution_changed = false;
            for gap in process_metadata_gaps {
                attribution_changed |= actor.book.process_metadata_gap(gap);
            }
            if attribution_changed {
                actor.inspection_epoch += 1;
                actor.pending = true;
            }
            let Some(end) = actor.book.end_at() else {
                return;
            };
            let rate_interval = actor.interval.min(UpdateInterval::Machine);
            if let Some(number) = actor.inspected_number()
                && has_elapsed(actor.rate_at, end, rate_interval)
            {
                actor.rate_at = Some(end);
                let reading = actor.book.rate(number, end).map(|rate| (number, rate));
                cx.publish(RateChanged(DiskLiveRate(reading)));
            }
            if !actor.devices.is_empty() && has_elapsed(actor.published_at, end, actor.interval) {
                actor.published_at = Some(end);
                cx.publish(MinisChanged(actor.book.minis(end, &actor.devices)));
                actor.pending = true;
            }
            if actor.pending {
                cx.task().spawn_optional(actor.project());
            }
        }
        Input::Unsupported => {
            cx.publish(RateChanged(DiskLiveRate::default()));
            actor
                .push
                .send(DiskIoMsg::Availability(DiskAvailability::Unavailable));
        }
        Input::Closed(error) => {
            tracing::warn!(%error, "disk I/O subscription ended");
            actor.watching.take();
            actor.inspection_epoch += 1;
            actor.rate_at = None;
            cx.publish(RateChanged(DiskLiveRate::default()));
            actor
                .push
                .send(DiskIoMsg::Availability(DiskAvailability::Unavailable));
            cx.task().latest().keyed("disk-io-retry").spawn(async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                Retry(epoch)
            });
        }
    }
}

#[handler]
fn projected(In(actor, Projection(epoch, frame), cx): In<DiskIoActor, Projection>) {
    actor.projecting = false;
    if epoch == actor.inspection_epoch
        && let Some(frame) = frame
    {
        #[cfg(debug_assertions)]
        trace_attribution(&frame);
        actor.push.send(DiskIoMsg::Frame(Arc::new(frame)));
    }
    cx.task().spawn_optional(actor.project());
}

#[cfg(debug_assertions)]
fn trace_attribution(frame: &DiskFrame) {
    trace::mark(|| {
        let mut disk_bytes = 0u64;
        let mut covered = 0usize;
        for bytes in frame.history().iter().flatten() {
            disk_bytes = disk_bytes.saturating_add(bytes.combined());
            covered += 1;
        }

        let mut pid_bytes = 0u64;
        let mut path_bytes = 0u64;
        let mut device_path_bytes = 0u64;
        let device_prefix = r"\Device\";
        for process in &*frame.processes {
            if process.id.pid.is_some() {
                pid_bytes = pid_bytes.saturating_add(process.total.combined());
            }
            for file in &*process.files {
                let Some(path) = &file.path else {
                    continue;
                };
                let bytes = file.total.combined();
                path_bytes = path_bytes.saturating_add(bytes);
                if path
                    .get(..device_prefix.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(device_prefix))
                {
                    device_path_bytes = device_path_bytes.saturating_add(bytes);
                }
            }
        }

        Point::Log {
            level: tracing::Level::DEBUG,
            target: "uniproc::disk_io::attribution",
            file: Some(file!()),
            line: Some(line!()),
            module: Some(module_path!()),
            text: format!(
                "disk={} covered_buckets={covered} disk_bytes={disk_bytes} pid_bytes={pid_bytes} path_bytes={path_bytes} device_path_bytes={device_path_bytes}",
                frame.device,
            ),
        }
    });
}

#[handler]
fn retry(In(actor, Retry(epoch), cx): In<DiskIoActor, Retry>) {
    if epoch == actor.stream_epoch {
        cx.send(Restart);
    }
}

actor! {
    DiskIoActor {
        handlers {
            Restart => { task Streamed }
            InspectDisk => { task Projection }
            Streamed => { task Retry, task Projection }
            Projection => { task Projection loop }
            Retry => { send Restart loop }
        }
        subscribes {
            CpuTransport => { send Restart },
            UpdateIntervalChanged,
            WindowPresentationChanged => { send Restart },
        }
        publishes { DevicesChanged, MinisChanged, RateChanged }
    }
}
