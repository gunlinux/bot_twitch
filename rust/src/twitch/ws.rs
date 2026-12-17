use std::collections::{HashSet, VecDeque};

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsAction {
    Welcome(String),
    KeepAlive,
    Reconnect(String),
    Revocation,
    Notification,
    Ignore,
}

pub fn handle_metadata(event: &Value) -> WsAction {
    let message_type = event
        .get("metadata")
        .and_then(|m| m.get("message_type"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    match message_type {
        "session_welcome" => {
            let id = event
                .get("payload")
                .and_then(|p| p.get("session"))
                .and_then(|s| s.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            WsAction::Welcome(id)
        }
        "session_keepalive" => WsAction::KeepAlive,
        "session_reconnect" => {
            let url = event
                .get("payload")
                .and_then(|p| p.get("session"))
                .and_then(|s| s.get("reconnect_url"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            WsAction::Reconnect(url)
        }
        "revocation" => WsAction::Revocation,
        "notification" => WsAction::Notification,
        _ => WsAction::Ignore,
    }
}

pub fn build_ws_url(base: &str, keepalive_timeout_secs: u64, is_reconnect: bool) -> String {
    if is_reconnect {
        base.to_string()
    } else {
        format!("{base}?keepalive_timeout_seconds={keepalive_timeout_secs}")
    }
}

pub struct DedupCache {
    max_size: usize,
    order: VecDeque<String>,
    seen: HashSet<String>,
}

impl DedupCache {
    pub fn new(max_size: usize) -> Self {
        Self {
            max_size,
            order: VecDeque::new(),
            seen: HashSet::new(),
        }
    }

    /// Returns true when the id is new, false when already seen.
    pub fn insert(&mut self, id: &str) -> bool {
        if !self.seen.insert(id.to_string()) {
            return false;
        }
        self.order.push_back(id.to_string());
        if self.order.len() > self.max_size {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
            }
        }
        true
    }
}
