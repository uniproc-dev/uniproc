use super::*;

pub(super) async fn act(
    remote: AsyncContext<ServicesActor>,
    action: WindowsAction,
    name: String,
    target: Arc<str>,
) -> Acted {
    let outcome = windows_actions::request(remote, action.clone()).await;
    Acted {
        name,
        action,
        target,
        outcome,
    }
}
