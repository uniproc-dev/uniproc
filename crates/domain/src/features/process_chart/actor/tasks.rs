use futures::{StreamExt, stream::BoxStream};
use uniproc_windows_agent::agent::{Agent, Watch};

use super::super::rates::{Rates, spec};
use super::{Streamed, now_ms};

pub(super) fn stream(agent: Agent, interval: u64, epoch: u64) -> BoxStream<'static, Streamed> {
    futures::stream::unfold(
        Some((agent, None::<Watch>, Rates::default())),
        move |state| async move {
            let (agent, mut watch, mut rates) = state?;

            if watch.is_none() {
                match agent.watch(spec(interval)).await {
                    Ok(opened) => watch = Some(opened),
                    Err(error) => {
                        return Some((
                            Streamed::Ended {
                                epoch,
                                error: error.to_string(),
                            },
                            None,
                        ));
                    }
                }
            }

            match watch.as_mut().unwrap().next().await {
                Ok(update) => {
                    let batch = rates.take(&update, now_ms());

                    Some((
                        Streamed::Sample { epoch, batch },
                        Some((agent, watch, rates)),
                    ))
                }
                Err(error) => Some((
                    Streamed::Ended {
                        epoch,
                        error: error.to_string(),
                    },
                    None,
                )),
            }
        },
    )
    .boxed()
}
