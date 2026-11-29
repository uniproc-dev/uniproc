use std::path::PathBuf;

use app_contracts::features::agents::WindowsReport;
use domain::features::system::SystemDeps;
use domain::platform::shell::Launch;

use crate::{platform::PlatformDeps, test_agent};

pub(super) fn configure(deps: &mut PlatformDeps) {
    test_agent::serve(WindowsReport::default());
    deps.system = SystemDeps {
        locate: |name| (name == "procexp64.exe").then(|| PathBuf::from(r"C:\Tools\procexp64.exe")),
        launch: |Launch { file, args }| {
            super::record_action(format_args!("launch\t{file}\t{args}"))
        },
    };
}
