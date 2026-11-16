use super::*;

#[handler]
fn period(In(this, SelectCpuPeriod(period), cx): In<ProcessChartActor, SelectCpuPeriod>) {
    this.period = period.filter(|p| p.from < p.to);
    this.top.clear();
    this.push.send(ProcessChartMsg::Selected(this.period));

    if this.period.is_none() {
        this.frozen = None;
        this.frozen_window = None;
    } else if this.frozen.is_none() {
        this.frozen = Some(this.book.clone());
    }

    this.inspection_epoch += 1;
    this.inspect();

    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn persistent(
    In(this, SetPersistentCpuComposition(value), cx): In<
        ProcessChartActor,
        SetPersistentCpuComposition,
    >,
) {
    this.persistent = value;
    this.settings.persistent().set(value);
    this.push.send(ProcessChartMsg::Persistent(value));
    this.inspection_epoch += 1;
    this.inspect();

    if let Some(work) = this.work() {
        cx.task().spawn(work);
    }
}

#[handler]
fn freeze(In(this, FreezeCpuWindow(window), cx): In<ProcessChartActor, FreezeCpuWindow>) {
    if this.frozen.is_none() && window.from < window.to {
        this.frozen = Some(this.book.clone());
        this.frozen_window = Some(window);
        this.inspection_epoch += 1;
        this.inspect();

        if let Some(work) = this.work() {
            cx.task().spawn(work);
        }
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

        if !active && this.period.is_none() {
            this.frozen = None;
            this.frozen_window = None;
        }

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
