use std::time::Duration;

use anyhow::Result;
use futures_util::StreamExt;
use serde::Serialize;

use crate::events::FQueueMessage;

#[derive(Clone)]
pub struct NatsBus {
    client: async_nats::Client,
    jetstream: async_nats::jetstream::Context,
}

impl NatsBus {
    pub async fn connect(url: &str) -> Result<Self> {
        let parsed = url::Url::parse(url)?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let addr = match parsed.port() {
            Some(port) => format!("{}://{host}:{port}", parsed.scheme()),
            None => format!("{}://{host}", parsed.scheme()),
        };
        let mut options = async_nats::ConnectOptions::new();
        if !parsed.username().is_empty() {
            options = options.user_and_password(
                parsed.username().to_string(),
                parsed.password().unwrap_or("").to_string(),
            );
        }
        let client = options.connect(&addr).await?;
        let jetstream = async_nats::jetstream::new(client.clone());
        Ok(Self { client, jetstream })
    }

    pub async fn publish_json<T: Serialize>(&self, subject: &str, message: &T) -> Result<()> {
        let bytes = serde_json::to_vec(message)?;
        self.client
            .publish(subject.to_string(), bytes.into())
            .await?;
        self.client.flush().await?;
        Ok(())
    }

    pub async fn consume<F, Fut>(
        &self,
        stream: &str,
        consumer: &str,
        _subject: &str,
        handler: F,
    ) -> Result<()>
    where
        F: Fn(FQueueMessage) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        use async_nats::jetstream::consumer::PullConsumer;
        use async_nats::jetstream::AckKind;
        let stream = self.jetstream.get_stream(stream).await?;
        let consumer: PullConsumer = stream
            .get_consumer(consumer)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        loop {
            let mut messages = match consumer
                .fetch()
                .max_messages(10)
                .expires(Duration::from_secs(1))
                .messages()
                .await
            {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!("nats fetch error: {e}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };
            while let Some(item) = messages.next().await {
                let message = match item {
                    Ok(m) => m,
                    Err(e) => {
                        tracing::warn!("nats message error: {e}");
                        continue;
                    }
                };
                let parsed: Result<FQueueMessage, _> = serde_json::from_slice(&message.payload);
                match parsed {
                    Ok(msg) => match handler(msg).await {
                        Ok(()) => {
                            if let Err(e) = message.ack().await {
                                tracing::warn!("nats ack error: {e}");
                            }
                        }
                        Err(e) => {
                            tracing::warn!("handler failed: {e}");
                            let _ = message
                                .ack_with(AckKind::Nak(Some(Duration::from_secs(1))))
                                .await;
                        }
                    },
                    Err(e) => {
                        tracing::warn!("bad nats payload: {e}");
                        let _ = message.ack_with(AckKind::Term).await;
                    }
                }
            }
        }
    }
}
