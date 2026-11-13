use super::*;

#[handler]
fn transport(In(this, event, cx): In<ProcessChartActor, CpuTransport>) {
    this.transport = match event {
        CpuTransport::Connected(agent) => Some(agent),
        CpuTransport::Lost => None,
    };
    if this.transport.is_none() {
        this.book.disconnect();
        this.cells(false);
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
            this.book.take(batch.from, to, batch.readings);
            this.remember(to);
            this.cells(true);
            if to.saturating_sub(this.inspection_at) >= 500 {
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
            this.cells(false);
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
fn inspected(
    In(
        this,
        Inspected {
            epoch,
            selected,
            inspection,
            history,
        },
        cx,
    ): In<ProcessChartActor, Inspected>,
) {
    this.inspecting = false;
    this.push.send(ProcessChartMsg::History(Arc::new(history)));
    if epoch == this.inspection_epoch {
        this.push.send(ProcessChartMsg::Inspection {
            selected: selected.into(),
            inspection: Arc::new(inspection),
        });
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
        this.cells(false);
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
    let to = now_ms();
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
    this.book.take(from, to, groups.into_values().collect());
    this.remember(to);
    this.cells(true);
}
