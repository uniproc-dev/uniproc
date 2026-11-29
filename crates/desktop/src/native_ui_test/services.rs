use app_contracts::features::agents::{WindowsReport, WindowsServiceState, WindowsServiceStats};
use domain::features::services::ServicesDeps;
use domain::platform::shell::{Launch, ShellRequest};

use super::record_action;
use crate::{platform::PlatformDeps, test_agent};

pub(super) fn configure(deps: &mut PlatformDeps) {
    test_agent::serve(WindowsReport {
        services: (1..=128)
            .map(|index| WindowsServiceStats {
                name: format!("fixture-service-{index:03}").into(),
                display_name: format!("Fixture Service {index:03}").into(),
                image_path: r#""C:\Service Fixtures\host.exe" --service"#.into(),
                state: WindowsServiceState::Running,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    deps.services = ServicesDeps { shell, launch };
}

fn shell(request: ShellRequest) {
    match request {
        ShellRequest::RunNewTask => record_action(format_args!("shell\tRunNewTask")),
        ShellRequest::FileProperties(path) => {
            record_action(format_args!("shell\tFileProperties\t{path}"))
        }
        request => panic!("unexpected Services shell request: {request:?}"),
    }
}

fn launch(Launch { file, args }: Launch) {
    record_action(format_args!("launch\t{file}\t{args}"));
}
