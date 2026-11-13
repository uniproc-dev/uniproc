use super::*;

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
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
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
        this.push
            .send(ProcessChartMsg::Composition(Arc::new(composition)));
    }
    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn report(In(this, event, _): In<ProcessChartActor, WindowsReportMessage>) {
    let WindowsReportMessage::Report(report) = event else {
        this.report_at = None;
        this.book.disconnect();
        this.connection(false);
        return;
    };
    if this
        .report
        .as_ref()
        .is_some_and(|held| Arc::ptr_eq(held, &report))
    {
        return;
    }
    this.report = Some(report.clone());
    if this.watching.is_some() || (this.active && this.presented) {
        return;
    }
    let to = this
        .report_clock
        .0
        .saturating_add(this.report_clock.1.elapsed().as_millis() as u64);
    let from = this.report_at.replace(to).unwrap_or(to);
    let mut groups = std::collections::BTreeMap::<String, super::super::book::Reading>::new();
    for p in report.processes.iter().filter(|p| p.pid != 0) {
        let key = if p.image_path.is_empty() {
            format!("name:{}", p.name.to_lowercase())
        } else {
            format!("path:{}", p.image_path.to_lowercase())
        };
        let group = groups
            .entry(key.clone())
            .or_insert_with(|| super::super::book::Reading {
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
        to,
        Some(report.machine.cpu_percent),
        capacity.map(|n| (to - from) as f64 * n as f64),
    );
    this.book.take(from, to, groups.into_values().collect());
    this.remember(to);
    this.connection(true);
}
