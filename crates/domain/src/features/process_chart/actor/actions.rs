use super::*;

#[handler]
fn select(In(this, SelectCpuCells(mut selected), cx): In<ProcessChartActor, SelectCpuCells>) {
    selected.sort_unstable();
    selected.dedup();
    this.selected = selected;
    this.inspection_epoch += 1;
    this.push.send(ProcessChartMsg::Inspection {
        selected: this.selected.clone().into(),
        inspection: Arc::default(),
    });
    this.inspect();
    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn period(In(this, SelectCpuPeriod(period), cx): In<ProcessChartActor, SelectCpuPeriod>) {
    this.period = period.filter(|p| p.from < p.to);
    this.inspection_epoch += 1;
    this.inspect();
    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn interval(In(this, SetCpuInterval(interval), cx): In<ProcessChartActor, SetCpuInterval>) {
    let interval = interval.clamp(100, 60_000);
    if interval != this.interval {
        this.interval = interval;
        this.settings.interval_ms().set(interval);
        this.push.send(ProcessChartMsg::Interval(interval));
        cx.send(Restart);
    }
}

#[handler]
fn present(In(this, PresentProcessChart(active), cx): In<ProcessChartActor, PresentProcessChart>) {
    if this.active != active {
        this.active = active;
        this.push.send(ProcessChartMsg::Active(active));
        if active {
            this.inspect();
            if let Some(work) = this.work() {
                cx.task().spawn(work);
            }
        }
        cx.send(Restart);
    }
}

#[handler]
fn retry(In(this, Retry(epoch), cx): In<ProcessChartActor, Retry>) {
    if epoch == this.epoch && this.active && this.presented {
        cx.send(Restart);
    }
}

#[handler]
fn restart(In(this, _, cx): In<ProcessChartActor, Restart>) {
    this.stop();
    if this.active
        && this.presented
        && let Some(agent) = this.transport.clone()
    {
        let (stream, abort) =
            futures::stream::abortable(tasks::stream(agent, this.interval, this.epoch));
        this.watching = Some(abort);
        cx.task().latest().pour(stream, std::convert::identity);
    }
}
