use super::*;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
enum Feed {
    Report,
    Machine,
    ProcessEvents,
}

impl Feed {
    fn streams<B: AgentBackend>(self) -> bool {
        match self {
            Feed::Report => true,
            Feed::Machine => B::STREAMS_MACHINE,
            Feed::ProcessEvents => B::STREAMS_PROCESS_EVENTS,
        }
    }

    async fn scan<B: AgentBackend>(
        self,
        client: &B::Client,
        cx: &AsyncContext<GenericAgentActor<B>>,
    ) -> anyhow::Result<()> {
        match self {
            Feed::Report => B::perform_scan(client, cx).await,
            Feed::Machine => B::perform_machine_scan(client, cx).await,
            Feed::ProcessEvents => B::perform_process_events(client, cx).await,
        }
    }
}

pub(super) fn streams<B: AgentBackend>(
    client: B::Client,
    cx: AsyncContext<GenericAgentActor<B>>,
    generation: u64,
) -> (Vec<BoxStream<'static, Streamed>>, Vec<AbortHandle>) {
    let mut feeds = Vec::new();
    let mut streams: Vec<BoxStream<'static, Streamed>> = Vec::new();

    for feed in [Feed::Report, Feed::Machine, Feed::ProcessEvents]
        .into_iter()
        .filter(|feed| feed.streams::<B>())
    {
        let updates = futures::stream::unfold(
            Some((client.clone(), cx.clone())),
            move |input| async move {
                let (client, cx) = input?;

                match feed.scan::<B>(&client, &cx).await {
                    Ok(()) => Some((true, Some((client, cx)))),
                    Err(err) => {
                        warn!("[{}] The {feed:?} stream ended: {err}", B::NAME);

                        Some((false, None))
                    }
                }
            },
        );

        let (updates, closing) = futures::stream::abortable(updates);
        feeds.push(closing);
        streams.push(Box::pin(updates.map(move |ok| Streamed { generation, ok })));
    }

    (streams, feeds)
}

pub(super) fn connect<B: AgentBackend>(
    source: Source,
    timeout: Duration,
    update_interval_ms: Field<u64>,
    epoch: u64,
) -> BoxFuture<'static, ConnectResult<B>> {
    match source {
        Source::Service => Box::pin(async move {
            let result = match B::connect(timeout, update_interval_ms).await {
                Ok(client) => Ok(client),
                Err(err) if err.downcast_ref::<Outdated>().is_some() => {
                    warn!(agent = B::NAME, error = %err, "connect refused");

                    Err(Refused::Outdated)
                }
                Err(err) => {
                    warn!(agent = B::NAME, error = %err, "connect failed");

                    Err(Refused::Failed)
                }
            };
            ConnectResult::<B> { epoch, result }
        }),
        Source::InProcess => Box::pin(async move {
            let result = B::connect_in_process(update_interval_ms)
                .await
                .map_err(Refused::InProcess);
            ConnectResult::<B> { epoch, result }
        }),
    }
}
