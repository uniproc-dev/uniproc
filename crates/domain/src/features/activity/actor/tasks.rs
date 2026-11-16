use super::*;
use app_contracts::features::activity::Clock;

pub(super) async fn work(
    mut log: Log,
    heard: Vec<Heard>,
    asked: Option<Asked>,
    hover: Option<(Option<ProcessInstance>, Vec<Group>)>,
    clock: fn(u64) -> Clock,
) -> Worked {
    for heard in heard {
        match heard {
            Heard::Events(batch) => log.take(&batch),
            Heard::Running(report) => log.note_running(&report.processes),
        }
    }

    let view = asked.map(|asked| {
        let ask = Ask {
            now: asked.now,
            span: asked.span,
            filter: &asked.filter,
            groups: &asked.groups,
            area: asked.area,
            clock,
        };
        (asked.asked, view(&log, &ask))
    });

    let hovered = hover.map(|(key, groups)| key.and_then(|key| row(&log, &groups, key, clock)));
    Worked { log, view, hovered }
}
