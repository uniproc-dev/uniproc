mod actions;
mod events;
mod tasks;

use super::scanner::DistroScan;
use amethystate::Field;
use app_contracts::features::agents::RemoteScanResult;
use guinea::prelude::*;
use std::rc::Rc;
use std::time::Duration;

use app_contracts::features::wsl::{
    AgentPresence, DistroRow, LinuxMachineSummary, WslMsg, WslState,
};

#[derive(Clone, Copy, Debug)]
struct CpuSample {
    busy_ns: u64,
    at_ns: u64,
}

struct Scan;

#[expect(non_upper_case_globals)]
impl Scan {
    const Timeout: Duration = Duration::from_secs(10);
}

#[derive(Clone, Debug, serde::Deserialize, guinea::Remote)]
#[remote(action)]
pub struct RefreshDistros;

enum ScanResult {
    Distros(Vec<DistroRow>),
    Failed,
}

#[derive(Debug)]
pub struct WslActor {
    push: Push<WslState>,
    distros: Rc<[DistroRow]>,
    configured: Field<String>,
    machine: Option<LinuxMachineSummary>,
    previous_cpu: Option<CpuSample>,
    published: Option<(Rc<[DistroRow]>, Option<LinuxMachineSummary>)>,
    scan: fn(Duration) -> DistroScan,
    scanning: bool,
}

impl WslActor {
    pub fn new(
        push: Push<WslState>,
        configured: Field<String>,
        scan: fn(Duration) -> DistroScan,
    ) -> Self {
        Self {
            push,
            distros: Rc::from(Vec::new()),
            configured,
            machine: None,
            previous_cpu: None,
            published: None,
            scan,
            scanning: false,
        }
    }

    fn publish(&mut self) {
        let unchanged = self
            .published
            .as_ref()
            .is_some_and(|(distros, machine)| *distros == self.distros && *machine == self.machine);

        if unchanged {
            return;
        }

        self.published = Some((self.distros.clone(), self.machine.clone()));
        self.push.send(WslMsg::Set {
            distros: self.distros.clone(),
            machine: self.machine.clone(),
        });
    }

    fn agent_distro(&self) -> Option<String> {
        let configured = self.configured.get();

        if !configured.is_empty() {
            return Some(configured);
        }

        self.distros
            .iter()
            .find(|row| row.is_default)
            .map(|row| row.name.clone())
    }

    fn apply_presence(&mut self) {
        let answering = self.machine.is_some();
        let Some(agent_distro) = self.agent_distro() else {
            return;
        };

        let mut rows = self.distros.to_vec();

        for row in &mut rows {
            if row.name == agent_distro {
                row.agent = if answering {
                    AgentPresence::Answering
                } else {
                    AgentPresence::Silent
                };

                if self.machine.is_some() {
                    row.metrics = self.machine.clone();
                }
            }
        }

        self.distros = Rc::from(rows);
    }

    fn carry_known_metrics(&self, rows: &mut [DistroRow]) {
        for row in rows {
            if row.metrics.is_none()
                && let Some(known) = self
                    .distros
                    .iter()
                    .find(|previous| previous.name == row.name)
            {
                row.metrics = known.metrics.clone();
            }
        }
    }

    fn forget_metrics(&mut self) {
        let Some(agent_distro) = self.agent_distro() else {
            return;
        };

        let mut rows = self.distros.to_vec();

        for row in &mut rows {
            if row.name == agent_distro {
                row.metrics = None;
            }
        }

        self.distros = Rc::from(rows);
    }
}

actor! {
    WslActor {
        handlers {
            RefreshDistros => { task ScanResult }
            ScanResult,
        }
        subscribes { RemoteScanResult }
    }
}

fn cpu_percent(previous: Option<CpuSample>, current: CpuSample, cpu_count: u32) -> Option<f32> {
    let previous = previous?;
    let cores = cpu_count.max(1) as f64;

    let elapsed_ns = current
        .at_ns
        .checked_sub(previous.at_ns)
        .filter(|elapsed| *elapsed > 0)? as f64;
    let busy_ns = current.busy_ns.checked_sub(previous.busy_ns)? as f64;

    Some(((busy_ns / (elapsed_ns * cores)) * 100.0).clamp(0.0, 100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = 1_000_000_000;

    fn sample(busy_ns: u64, at_ns: u64) -> CpuSample {
        CpuSample { busy_ns, at_ns }
    }

    #[test]
    fn the_first_report_has_nothing_to_compare_against() {
        assert_eq!(cpu_percent(None, sample(1_000, SECOND), 4), None);
    }

    #[test]
    fn busy_time_is_divided_by_cores() {
        let start = 10 * SECOND;
        let later = start + SECOND;

        let all_four_cores = cpu_percent(Some(sample(0, start)), sample(4_000_000_000, later), 4);
        assert!((all_four_cores.unwrap() - 100.0).abs() < 0.5);

        let one_of_four = cpu_percent(Some(sample(0, start)), sample(1_000_000_000, later), 4);
        assert!((one_of_four.unwrap() - 25.0).abs() < 0.5);
    }

    #[test]
    fn a_restarted_agent_counting_from_zero_yields_nothing() {
        let start = 10 * SECOND;
        let later = start + SECOND;

        assert_eq!(
            cpu_percent(Some(sample(9_000_000_000, start)), sample(10, later), 4),
            None
        );
    }

    #[test]
    fn a_missing_core_count_is_treated_as_one() {
        let start = 10 * SECOND;
        let later = start + SECOND;

        let percent = cpu_percent(Some(sample(0, start)), sample(1_000_000_000, later), 0);
        assert!((percent.unwrap() - 100.0).abs() < 0.5);
    }

    fn distro(name: &str, running: bool) -> DistroRow {
        DistroRow {
            name: name.to_string(),
            running,
            is_default: false,
            agent: AgentPresence::NotChecked,
            metrics: None,
        }
    }

    fn detached_port(h: &guinea::app::Harness) -> Push<WslState> {
        Push::new(h.segment().scope())
    }

    fn configured_for(h: &guinea::app::Harness, distro: &str, distros: Vec<DistroRow>) -> WslActor {
        let configured = Field::new_volatile(["wsl-test", "distro"], distro.to_string());
        let mut actor = WslActor::new(detached_port(h), configured, |_| {
            Box::pin(std::future::pending())
        });
        actor.distros = Rc::from(distros);
        actor
    }

    fn actor_with(h: &guinea::app::Harness, distros: Vec<DistroRow>) -> WslActor {
        configured_for(h, "Ubuntu", distros)
    }

    #[guinea::test]
    fn with_no_distribution_chosen_the_agent_is_in_the_wsl_default(h: &mut guinea::app::Harness) {
        let mut actor = configured_for(
            h,
            "",
            vec![
                distro("Ubuntu", true),
                DistroRow {
                    is_default: true,
                    ..distro("Ubuntu-24.04", true)
                },
            ],
        );
        actor.apply_presence();

        assert_eq!(actor.distros[0].agent, AgentPresence::NotChecked);
        assert_eq!(actor.distros[1].agent, AgentPresence::Silent);
    }

    #[guinea::test]
    fn only_the_configured_distribution_is_judged(h: &mut guinea::app::Harness) {
        let mut actor = actor_with(h, vec![distro("Ubuntu", true), distro("Debian", true)]);
        actor.apply_presence();

        assert_eq!(actor.distros[0].agent, AgentPresence::Silent);
        assert_eq!(
            actor.distros[1].agent,
            AgentPresence::NotChecked,
            "a distribution nothing was attempted against is not agentless"
        );
    }

    #[guinea::test]
    fn a_report_makes_the_configured_distribution_answering(h: &mut guinea::app::Harness) {
        let mut actor = actor_with(h, vec![distro("Ubuntu", true)]);
        actor.machine = Some(LinuxMachineSummary::default());
        actor.apply_presence();

        assert_eq!(actor.distros[0].agent, AgentPresence::Answering);
    }

    #[guinea::test]
    fn losing_the_agent_takes_the_figures_with_it(h: &mut guinea::app::Harness) {
        let mut actor = actor_with(h, vec![distro("Ubuntu", true)]);
        actor.machine = Some(LinuxMachineSummary::default());
        actor.apply_presence();

        actor.machine = None;
        actor.forget_metrics();
        actor.apply_presence();

        assert_eq!(actor.distros[0].agent, AgentPresence::Silent);
        assert_eq!(actor.distros[0].metrics, None);
    }

    #[guinea::test]
    fn a_report_that_has_not_arrived_yet_leaves_the_figures_alone(h: &mut guinea::app::Harness) {
        let mut actor = actor_with(h, vec![distro("Ubuntu", true)]);
        actor.machine = Some(LinuxMachineSummary {
            memory_used_bytes: 512,
            ..LinuxMachineSummary::default()
        });
        actor.apply_presence();

        actor.machine = None;
        actor.apply_presence();

        assert_eq!(
            actor.distros[0]
                .metrics
                .as_ref()
                .map(|m| m.memory_used_bytes),
            Some(512),
            "a fresh actor with no report yet must not blank what the page already showed"
        );
    }

    #[guinea::test]
    fn a_rescan_carries_the_known_figures_onto_the_new_rows(h: &mut guinea::app::Harness) {
        let actor = actor_with(
            h,
            vec![DistroRow {
                metrics: Some(LinuxMachineSummary {
                    memory_used_bytes: 512,
                    ..LinuxMachineSummary::default()
                }),
                ..distro("Ubuntu", true)
            }],
        );

        let mut scanned = vec![distro("Ubuntu", true)];
        actor.carry_known_metrics(&mut scanned);

        assert_eq!(
            scanned[0].metrics.as_ref().map(|m| m.memory_used_bytes),
            Some(512)
        );
    }
}
