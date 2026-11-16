use super::*;

pub(super) async fn open(tool: SystemTool, deps: SystemDeps) -> Opened {
    match tools::resolve(tool, deps.locate) {
        Some(launch) => {
            (deps.launch)(launch);

            Opened::Launched(tool)
        }
        None => Opened::Gone(tool),
    }
}
