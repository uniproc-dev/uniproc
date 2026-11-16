use super::super::book::Reading;
use super::*;
use std::collections::BTreeMap;
use std::time::Duration;

#[handler]
fn transport(In(this, event, cx): In<ProcessChartActor, CpuTransport>) {
    this.transport = match event {
        CpuTransport::Connected(agent) => Some(agent),
        CpuTransport::Lost => None,
    };

    if this.transport.is_none() {
        this.book.disconnect();
        this.connection(false);
    }

    cx.send(Restart);
}

#[handler]
fn presentation(
    In(this, WindowPresentationChanged(presented), cx): In<
        ProcessChartActor,
        WindowPresentationChanged,
    >,
) {
    this.presented = presented;
    cx.send(Restart);
}

#[handler]
fn streamed(In(this, message, cx): In<ProcessChartActor, Streamed>) {
    match message {
        Streamed::Sample { epoch, batch } if epoch == this.epoch => {
            let to = batch.to;
            this.book
                .take_total(batch.from, to, batch.total, batch.capacity_ms);
            this.book.take(batch.from, to, batch.readings);
            this.remember(to);

            if this.period.is_none() {
                this.connection(true);
            }

            if this.frozen.is_none() && to.saturating_sub(this.inspection_at) >= 500 {
                this.inspection_at = to;
                this.inspect();

                if let Some(work) = this.work() {
                    cx.task().spawn(work);
                }
            }
        }
        Streamed::Ended { epoch, error } if epoch == this.epoch => {
            tracing::warn!(%error, "process chart CPU subscription ended");
            this.watching = None;
            this.book.disconnect();
            this.connection(false);
            cx.task()
                .latest()
                .keyed("cpu-watch-retry")
                .spawn(async move {
                    tokio::time::sleep(Duration::from_secs(1)).await;

                    Retry(epoch)
                });
        }
        _ => {}
    }
}

#[handler]
fn inspected(In(this, Inspected { epoch, composition }, cx): In<ProcessChartActor, Inspected>) {
    this.inspecting = false;

    if epoch == this.inspection_epoch {
        if composition.period.is_some() {
            this.top = composition
                .layers
                .iter()
                .map(|layer| layer.id)
                .filter(|id| *id != CPU_OTHER_LAYER && *id != CPU_UNATTRIBUTED_LAYER)
                .collect();
        }

        this.push
            .send(ProcessChartMsg::Composition(Arc::new(composition)));
    }

    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn report(In(this, event, _): In<ProcessChartActor, WindowsReportMessage>) {
    if let WindowsReportMessage::Unavailable(_) = event {
        this.report_at = None;
        this.book.clear_reference();
        this.book.disconnect();
        this.connection(false);
    }
}

fn readings(report: &WindowsReport) -> Vec<Reading> {
    let mut groups = BTreeMap::<String, Reading>::new();

    for p in report.processes.iter().filter(|p| p.pid != 0) {
        let key = if p.image_path.is_empty() {
            format!("name:{}", p.name.to_lowercase())
        } else {
            format!("path:{}", p.image_path.to_lowercase())
        };

        let group = groups.entry(key.clone()).or_insert_with(|| Reading {
            key,
            name: p.name.clone(),
            image: p.image_path.clone(),
            processes: 0,
            percent: Some(0.0),
        });

        group.processes += 1;
        group.percent = group
            .percent
            .zip(p.cpu_percent.is_finite().then_some(p.cpu_percent))
            .map(|(a, b)| (a + b).clamp(0.0, 100.0));
    }

    groups.into_values().collect()
}

#[handler]
fn history(In(this, CpuHistorySample { at, report }, cx): In<ProcessChartActor, CpuHistorySample>) {
    let readings = readings(&report);

    if this.watching.is_none() {
        let from = this.report_at.replace(at).unwrap_or(at);
        let capacity = report
            .machine
            .cpu_inventory
            .as_ref()
            .and_then(|c| c.logical_processor_count)
            .or_else(|| {
                (!report.machine.processors.is_empty())
                    .then_some(report.machine.processors.len() as u32)
            });

        this.book.take_total(
            from,
            at,
            Some(report.machine.cpu_percent),
            capacity.map(|n| at.saturating_sub(from) as f64 * n as f64),
        );

        this.book.take(from, at, readings.clone());
    }

    this.book
        .take_reference(at, report.machine.cpu_percent, readings);
    this.remember(at);
    this.connection(true);

    if this.frozen.is_none() {
        this.inspect();

        if let Some(work) = this.work() {
            cx.task().spawn(work);
        }
    }
}
