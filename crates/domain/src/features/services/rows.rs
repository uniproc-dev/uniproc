use app_contracts::features::agents::WindowsServiceStats;
use app_contracts::features::services::{ServiceColumn, ServiceRow};

pub(super) fn to_row(svc: &WindowsServiceStats) -> ServiceRow {
    ServiceRow {
        name: svc.name.clone(),
        display_name: svc.display_name.clone(),
        pid: svc.pid,
        state: svc.state,
        group: svc.load_group.clone(),
        description: svc.description.clone(),
        image_path: svc.image_path.clone(),
        startup_type: svc.startup_type,
        delayed_auto: svc.delayed_auto,
        account: svc.account.clone(),
        service_type: svc.service_type,
        accepted_controls: svc.accepted_controls,
    }
}

fn folded(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(char::to_lowercase)
}

pub(super) fn sort_rows(rows: &mut [ServiceRow], column: ServiceColumn, descending: bool) {
    rows.sort_by(|a, b| {
        let ord = match column {
            ServiceColumn::Status => a.state.id().cmp(b.state.id()),
            ServiceColumn::Group => a.group.cmp(&b.group),
            ServiceColumn::Pid => a.pid.cmp(&b.pid),
            ServiceColumn::Name => folded(&a.display_name).cmp(folded(&b.display_name)),
            ServiceColumn::Description => folded(&a.description).cmp(folded(&b.description)),
            ServiceColumn::ServiceName => folded(&a.name).cmp(folded(&b.name)),
            ServiceColumn::ImagePath => folded(&a.image_path).cmp(folded(&b.image_path)),
            ServiceColumn::StartupType => {
                (a.startup_type as u8, a.delayed_auto).cmp(&(b.startup_type as u8, b.delayed_auto))
            }
            ServiceColumn::Account => folded(&a.account).cmp(folded(&b.account)),
            ServiceColumn::ServiceType => a.service_type.cmp(&b.service_type),
        };

        let ord = ord.then_with(|| a.name.cmp(&b.name));

        if descending {
            ord.reverse()
        } else {
            ord
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    use app_contracts::features::agents::WindowsServiceState;

    fn row(name: &str, state: WindowsServiceState) -> ServiceRow {
        ServiceRow {
            name: name.into(),
            display_name: name.into(),
            pid: 0,
            state,
            group: "".into(),
            description: "".into(),
            image_path: "".into(),
            startup_type: Default::default(),
            delayed_auto: false,
            account: "".into(),
            service_type: 0,
            accepted_controls: 0,
        }
    }

    #[test]
    fn sorts_by_name_case_insensitively_by_default() {
        let mut rows = vec![
            row("beta", WindowsServiceState::Running),
            row("Alpha", WindowsServiceState::Stopped),
        ];
        sort_rows(&mut rows, ServiceColumn::Name, false);
        assert_eq!(&*rows[0].name, "Alpha");
        assert_eq!(&*rows[1].name, "beta");
    }

    #[test]
    fn the_name_column_sorts_by_the_name_it_shows() {
        let mut rows = vec![
            ServiceRow {
                display_name: "Windows Audio".into(),
                ..row("AudioSrv", WindowsServiceState::Running)
            },
            ServiceRow {
                display_name: "DHCP Client".into(),
                ..row("Dhcp", WindowsServiceState::Running)
            },
        ];
        sort_rows(&mut rows, ServiceColumn::Name, false);
        assert_eq!(&*rows[0].display_name, "DHCP Client");
        assert_eq!(&*rows[1].display_name, "Windows Audio");
    }

    #[test]
    fn sorts_by_status_when_requested() {
        let mut rows = vec![
            row("a", WindowsServiceState::Running),
            row("b", WindowsServiceState::Paused),
        ];
        sort_rows(&mut rows, ServiceColumn::Status, false);
        assert_eq!(rows[0].state, WindowsServiceState::Paused);
    }

    #[test]
    fn controls_follow_status_and_keep_old_peer_support() {
        let mut service = row("sample", WindowsServiceState::Stopped);
        assert!(service.can_start());
        assert!(!service.can_stop());
        service.startup_type = app_contracts::features::agents::WindowsServiceStartType::Disabled;
        assert!(!service.can_start());
        service.state = WindowsServiceState::Running;
        assert!(service.can_stop());
        service.service_type = 0x10;
        assert!(!service.can_stop());
        service.accepted_controls = 1;
        assert!(service.can_stop());
        service.state = WindowsServiceState::StopPending;
        assert!(!service.can_start());
        assert!(!service.can_stop());
    }
}
