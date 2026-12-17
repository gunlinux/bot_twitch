use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use bot_twitch::events::{FQueueEvent, FQueueMessage};
use bot_twitch::sender::{MessageSender, RateLimiter, Sender};
use bot_twitch::twitch::api::TwitchAccessError;

#[derive(Clone, Default)]
struct FakeSender {
    calls: Arc<Mutex<Vec<String>>>,
    refreshes: Arc<Mutex<u32>>,
    fail_first: bool,
    outcomes: Arc<Mutex<HashMap<String, bool>>>,
}

impl MessageSender for FakeSender {
    async fn send_message(&self, message: &str) -> std::result::Result<(), TwitchAccessError> {
        let mut calls = self.calls.lock().unwrap();
        calls.push(message.to_string());
        let should_fail = self.fail_first && calls.len() == 1;
        if should_fail {
            Err(TwitchAccessError)
        } else {
            Ok(())
        }
    }

    async fn refresh_token(&self) -> Result<()> {
        *self.refreshes.lock().unwrap() += 1;
        Ok(())
    }
}

fn msg(text: &str) -> FQueueMessage {
    FQueueMessage {
        event: "mssg".into(),
        source: String::new(),
        data: FQueueEvent {
            event_type: "mssg".into(),
            billing_system: None,
            user_name: None,
            amount: None,
            currency: None,
            message: Some(text.into()),
            event: None,
        },
    }
}

#[tokio::test(start_paused = true)]
async fn rate_limiter_spaces_messages_per_channel() {
    let limiter = RateLimiter::new(Duration::from_millis(300));
    let start = tokio::time::Instant::now();
    limiter.wait("c1").await;
    let after_first = tokio::time::Instant::now();
    assert_eq!(after_first.duration_since(start), Duration::ZERO);
    limiter.wait("c1").await;
    let after_second = tokio::time::Instant::now();
    assert!(after_second.duration_since(after_first) >= Duration::from_millis(300));

    let c2_start = tokio::time::Instant::now();
    limiter.wait("c2").await;
    assert_eq!(tokio::time::Instant::now().duration_since(c2_start), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn process_refreshes_and_retries_once_on_access_error() {
    let fake = FakeSender {
        fail_first: true,
        ..Default::default()
    };
    let sender = Sender::new(
        fake.clone(),
        RateLimiter::new(Duration::from_millis(0)),
        "b1".into(),
    );
    sender.process(msg("hi")).await.unwrap();
    assert_eq!(fake.calls.lock().unwrap().len(), 2);
    assert_eq!(*fake.refreshes.lock().unwrap(), 1);
}

#[tokio::test(start_paused = true)]
async fn process_skips_empty_message() {
    let fake = FakeSender::default();
    let sender = Sender::new(
        fake.clone(),
        RateLimiter::new(Duration::from_millis(0)),
        "b1".into(),
    );
    sender.process(msg("")).await.unwrap();
    assert!(fake.calls.lock().unwrap().is_empty());
}
