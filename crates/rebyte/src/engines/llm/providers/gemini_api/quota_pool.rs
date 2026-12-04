//! Process-wide Gemini rate pacer, multi-model lease allocator, and SQLite quota persistence.

use std::collections::HashMap;
#[cfg(test)]
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::Notify;

use super::super::Usage;
use super::models::{gemini_model_limits, split_gemini_model};
use super::quota_slots::{GeminiSlotState, GeminiWindowEntry};
use super::reply::GeminiApiError;
use rebyte_core::{config, db_access, workspace as paths};

/// Process-wide rate pacer and multi-model quota rotator for `gemini-api`.
pub(crate) struct GeminiQuota {
    slots: HashMap<usize, HashMap<String, GeminiSlotState>>,
    next_reservation_id: u64,
}

/// One reserved `(key_index, model)` lease issued by [`GeminiQuota`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GeminiLease {
    pub key_index: usize,
    pub model: String,
    pub reservation_id: u64,
}

/// Outcomes of trying to acquire a `(key, model)` slot from [`GeminiQuota`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GeminiAcquire {
    Ready(GeminiLease),
    Wait(Duration),
    AllExhausted,
}

impl Default for GeminiQuota {
    fn default() -> Self {
        Self::new()
    }
}

impl GeminiQuota {
    /// Creates an empty [`GeminiQuota`] tracker with no active reservations.
    pub(crate) fn new() -> Self {
        Self {
            slots: HashMap::new(),
            next_reservation_id: 1,
        }
    }

    fn base_model(model: &str) -> &str {
        split_gemini_model(model).0
    }

    fn slot_mut(&mut self, key_index: usize, base: &str) -> &mut GeminiSlotState {
        let per_key = self.slots.entry(key_index).or_default();
        if !per_key.contains_key(base) {
            per_key.insert(base.to_string(), GeminiSlotState::default());
        }
        per_key.get_mut(base).expect("slot just inserted")
    }

    /// Selects and reserves the best available `(key_index, model)` slot from `candidates` at `now`.
    pub(crate) fn acquire(
        &mut self,
        candidates: &[String],
        num_keys: usize,
        est_tokens: u64,
        now: Instant,
        now_epoch: u64,
    ) -> GeminiAcquire {
        if candidates.is_empty() || num_keys == 0 {
            return GeminiAcquire::AllExhausted;
        }
        let mut shortest_wait: Option<Duration> = None;
        let mut idx = 0;
        while idx < candidates.len() {
            let group_id = gemini_model_limits(&candidates[idx]).peer_group;
            let mut end = idx + 1;
            while end < candidates.len()
                && gemini_model_limits(&candidates[end]).peer_group == group_id
            {
                end += 1;
            }
            let group_slice = &candidates[idx..end];
            // Collect all ready `(key_index, model)` options within this peer group without cloning model strings.
            let mut ready: Vec<(usize, &str, u64, u64, Option<Instant>)> = Vec::new();
            for model in group_slice {
                let base = Self::base_model(model);
                let limits = gemini_model_limits(base);
                for key_index in 0..num_keys {
                    let slot = self.slot_mut(key_index, base);
                    match slot.check_ready(now, now_epoch, est_tokens, limits) {
                        Ok(()) => {
                            let util_permille = (slot.used_tpm() * 1000) / limits.tpm.max(1);
                            ready.push((
                                key_index,
                                model.as_str(),
                                util_permille,
                                slot.in_flight,
                                slot.last_used,
                            ));
                        }
                        Err(Some(wait)) => {
                            shortest_wait = Some(shortest_wait.map_or(wait, |cur| cur.min(wait)));
                        }
                        Err(None) => {}
                    }
                }
                // For peer group 1 Flash models, models are ordered by capability, so take the
                // strongest ready model before falling down to the next one.
                if group_id == 1 && !ready.is_empty() {
                    break;
                }
            }
            if !ready.is_empty() {
                ready.sort_by(|a, b| {
                    a.2.cmp(&b.2)
                        .then_with(|| a.3.cmp(&b.3))
                        .then_with(|| a.4.cmp(&b.4))
                });
                let (chosen_key, chosen_model, _, _, _) = ready[0];
                let base = Self::base_model(chosen_model);
                let limits = gemini_model_limits(base);
                let reservation_id = self.next_reservation_id;
                self.next_reservation_id += 1;
                let slot = self.slot_mut(chosen_key, base);
                slot.window.push(GeminiWindowEntry {
                    id: reservation_id,
                    at: now,
                    tokens: est_tokens.min(limits.tpm),
                });
                slot.in_flight += 1;
                slot.last_used = Some(now);
                return GeminiAcquire::Ready(GeminiLease {
                    key_index: chosen_key,
                    model: chosen_model.to_string(),
                    reservation_id,
                });
            }
            idx = end;
        }
        match shortest_wait {
            Some(wait) => GeminiAcquire::Wait(wait),
            None => GeminiAcquire::AllExhausted,
        }
    }

    /// Updates the slot's token window and counters after an HTTP call succeeds.
    pub(crate) fn record_success(&mut self, lease: &GeminiLease, usage: &Usage) {
        let base = Self::base_model(&lease.model);
        let slot = self.slot_mut(lease.key_index, base);
        slot.in_flight = slot.in_flight.saturating_sub(1);
        slot.daily_calls += 1;
        slot.consecutive_429 = 0;
        let actual = (usage.input + usage.output).max(1);
        if let Some(entry) = slot
            .window
            .iter_mut()
            .find(|e| e.id == lease.reservation_id)
        {
            entry.tokens = actual;
        }
        gemini_quota_notify().notify_waiters();
    }

    /// Records a failed HTTP call on `lease`, returning `true` if daily-exhausted disk state changed.
    pub(crate) fn record_error(
        &mut self,
        lease: &GeminiLease,
        error: &GeminiApiError,
        now: Instant,
        now_epoch: u64,
    ) -> bool {
        let base = Self::base_model(&lease.model);
        let limits = gemini_model_limits(base);
        let slot = self.slot_mut(lease.key_index, base);
        slot.refresh_epoch(now_epoch);
        slot.in_flight = slot.in_flight.saturating_sub(1);
        slot.window.retain(|e| e.id != lease.reservation_id);
        let changed = match error {
            GeminiApiError::DailyQuotaExhausted(_) => {
                slot.exhausted_until_epoch = Some(now_epoch + 6 * 3600);
                true
            }
            GeminiApiError::ModelUnavailable(_) => {
                slot.exhausted_until_epoch = Some(now_epoch + 24 * 3600);
                true
            }
            GeminiApiError::RateLimited { retry_after, .. } => {
                slot.consecutive_429 += 1;
                if limits.rpd <= 500 && slot.window.is_empty() && slot.consecutive_429 >= 2 {
                    slot.exhausted_until_epoch = Some(now_epoch + 6 * 3600);
                    true
                } else {
                    slot.cooldown_until = Some(now + (*retry_after).max(Duration::from_secs(5)));
                    false
                }
            }
            GeminiApiError::Fatal(_) | GeminiApiError::MaxOutputTokens { .. } => false,
        };
        gemini_quota_notify().notify_waiters();
        changed
    }

    fn apply_persisted_entries(&mut self, entries: Vec<(u32, String, u64)>, now_epoch: u64) {
        for (key_idx, model, until) in entries {
            if until <= now_epoch {
                continue;
            }
            let slot = self.slot_mut(key_idx as usize, &model);
            slot.exhausted_until_epoch = Some(until);
        }
    }

    /// Collects active exhaustion timestamps in memory (no I/O under lock).
    pub(super) fn active_entries(&self, now_epoch: u64) -> Vec<(u32, String, u64)> {
        let mut out = Vec::new();
        for (&key_idx, models) in &self.slots {
            let Ok(key_u32) = u32::try_from(key_idx) else {
                continue;
            };
            for (model, slot) in models {
                if let Some(until) = slot.exhausted_until_epoch
                    && until > now_epoch
                {
                    out.push((key_u32, model.clone(), until));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        out
    }
}

/// Parses legacy `"<key_index>:<model>": <epoch>` quota JSON text into `(key_index, model, epoch)` rows.
pub(in crate::engines::llm::providers) fn parse_legacy_quota_json(
    text: &str,
) -> Vec<(u32, String, u64)> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (k, v) in map {
        let Some(until) = v.as_u64() else {
            continue;
        };
        if let Some((idx_str, model)) = k.split_once(':')
            && let Ok(key_idx) = idx_str.parse::<u32>()
        {
            out.push((key_idx, model.to_string(), until));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    out
}

fn load_persisted_entries(now_epoch: u64) -> Vec<(u32, String, u64)> {
    let Ok(root) = paths::root() else {
        return Vec::new();
    };
    let db_path = db_access::db_path_for(&root);
    if db_path.is_file()
        && let Ok(db) = rebyte_storage::Database::open_ro(&db_path)
        && let Ok(rows) = db.gemini_quota().load_active(now_epoch)
        && !rows.is_empty()
    {
        return rows
            .into_iter()
            .map(|r| (r.key_index, r.model, r.exhausted_until_epoch))
            .collect();
    }
    // Cold fallback: one-time import from legacy quota JSON if present.
    let ws = paths::legacy_workstation_for(&root);
    let Some(legacy_text) = config::legacy::read_legacy_gemini_quota_json(&ws) else {
        return Vec::new();
    };
    let active: Vec<(u32, String, u64)> = parse_legacy_quota_json(&legacy_text)
        .into_iter()
        .filter(|(_, _, until)| *until > now_epoch)
        .collect();
    if !active.is_empty() {
        persist_quota_entries(active.clone(), now_epoch);
    }
    active
}

/// Persists active Gemini exhaustion entries into `rebyte.db` (`gemini_quota`) outside locks.
pub(super) fn persist_quota_entries(entries: Vec<(u32, String, u64)>, now_epoch: u64) {
    let Ok(root) = paths::root() else {
        return;
    };
    let _ = db_access::write_db(&root, move |db, _| {
        db.gemini_quota()
            .replace_active(&entries, now_epoch, now_epoch as i64)
    });
}

#[cfg(test)]
pub(in crate::engines::llm::providers) fn persist_quota_entries_in(
    db_path: &Path,
    entries: &[(u32, String, u64)],
    now_epoch: u64,
) -> Result<usize, crate::Error> {
    let owned = entries.to_vec();
    db_access::write_db_at(db_path, move |db| {
        db.gemini_quota()
            .replace_active(&owned, now_epoch, now_epoch as i64)
    })
    .map_err(Into::into)
}

static GEMINI_QUOTA: OnceLock<Mutex<GeminiQuota>> = OnceLock::new();
static GEMINI_QUOTA_NOTIFY: OnceLock<Notify> = OnceLock::new();

pub(super) fn gemini_quota() -> &'static Mutex<GeminiQuota> {
    GEMINI_QUOTA.get_or_init(|| {
        let now_epoch = current_epoch_secs();
        let entries = load_persisted_entries(now_epoch);
        let mut quota = GeminiQuota::new();
        quota.apply_persisted_entries(entries, now_epoch);
        Mutex::new(quota)
    })
}

pub(super) fn gemini_quota_notify() -> &'static Notify {
    GEMINI_QUOTA_NOTIFY.get_or_init(Notify::new)
}

pub(super) fn current_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
