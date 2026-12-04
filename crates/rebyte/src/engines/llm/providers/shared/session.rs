//! Session ids, the stop check every transport polls, and the in-memory conversation history
//! of providers whose session mode replays earlier turns.

use std::collections::HashMap;
use std::sync::Mutex;

/// Conversations a history store keeps before dropping the oldest.
const MAX_SESSIONS: usize = 128;

/// A random version-4 UUID string.
pub(in crate::engines::llm::providers) fn fresh_session_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id() as u128;
    let mut bits = (nanos << 64) | (pid << 32) | (count as u128);
    bits = bits.wrapping_mul(0x9e3779b97f4a7c15_9e3779b97f4a7c15);
    bits ^= bits >> 47;
    bits = (bits & 0xffffffffffff0fff_3fffffffffffffff) | 0x0000000000004000_8000000000000000;
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Whether an immediate stop was requested or `quota_group` is paused by an outage.
pub(in crate::engines::llm::providers) fn stop_requested_for(quota_group: Option<&str>) -> bool {
    if rebyte_core::job_context::is_immediate_stop() {
        return true;
    }
    if let Some(quota_group) = quota_group
        && !quota_group.is_empty()
        && crate::runtime::quota_outage::pool_outage_reason(quota_group).is_some()
    {
        return true;
    }
    false
}

/// One replayed conversation turn.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApiMessage {
    pub role: String,
    pub content: String,
}

/// Earlier turns of the most recent conversations, by session id.
#[derive(Default)]
pub(in crate::engines::llm::providers) struct History {
    sessions: HashMap<String, Vec<ApiMessage>>,
    order: Vec<String>,
}

impl History {
    /// The turns of `sid` so far.
    pub(in crate::engines::llm::providers) fn get(&self, sid: &str) -> Vec<ApiMessage> {
        self.sessions.get(sid).cloned().unwrap_or_default()
    }

    /// Appends a user turn and the reply (`reply_role`), keeping the last `max_messages`.
    pub(in crate::engines::llm::providers) fn push(
        &mut self,
        sid: &str,
        user: String,
        reply_role: &str,
        reply: String,
        max_messages: Option<u32>,
    ) {
        if !self.sessions.contains_key(sid) {
            self.order.push(sid.to_string());
            while self.order.len() > MAX_SESSIONS {
                let oldest = self.order.remove(0);
                self.sessions.remove(&oldest);
            }
        }
        let turns = self.sessions.entry(sid.to_string()).or_default();
        turns.push(ApiMessage {
            role: "user".to_string(),
            content: user,
        });
        turns.push(ApiMessage {
            role: reply_role.to_string(),
            content: reply,
        });
        if let Some(max) = max_messages.map(|max| max as usize)
            && turns.len() > max
        {
            let drain = turns.len() - max;
            turns.drain(0..drain);
        }
    }

    /// Forgets `sid`.
    pub(in crate::engines::llm::providers) fn drop_session(&mut self, sid: &str) {
        self.sessions.remove(sid);
    }
}

/// Locks `store`, recovering from a poisoned lock.
pub(in crate::engines::llm::providers) fn lock(
    store: &Mutex<History>,
) -> std::sync::MutexGuard<'_, History> {
    store.lock().unwrap_or_else(|error| error.into_inner())
}
