//! Per-(key, model) 60-second sliding-window RPM/TPM and daily exhaustion tracking.

use std::time::{Duration, Instant};

use super::models::GeminiModelLimits;

#[derive(Debug, Clone)]
pub(super) struct GeminiWindowEntry {
    pub(super) id: u64,
    pub(super) at: Instant,
    pub(super) tokens: u64,
}

#[derive(Debug, Default, Clone)]
pub(super) struct GeminiSlotState {
    pub(super) window: Vec<GeminiWindowEntry>,
    pub(super) in_flight: u64,
    pub(super) daily_calls: u64,
    pub(super) daily_day: u64,
    pub(super) consecutive_429: u64,
    pub(super) cooldown_until: Option<Instant>,
    pub(super) exhausted_until_epoch: Option<u64>,
    pub(super) last_used: Option<Instant>,
}

impl GeminiSlotState {
    pub(super) fn refresh_epoch(&mut self, now_epoch: u64) {
        let day = now_epoch / 86_400;
        if self.daily_day != day {
            self.daily_day = day;
            self.daily_calls = 0;
        }
        if let Some(until) = self.exhausted_until_epoch
            && now_epoch >= until
        {
            self.exhausted_until_epoch = None;
            self.consecutive_429 = 0;
        }
    }

    pub(super) fn prune(&mut self, now: Instant) {
        let window_len = Duration::from_secs(60);
        self.window
            .retain(|entry| now.saturating_duration_since(entry.at) < window_len);
        if let Some(until) = self.cooldown_until
            && now >= until
        {
            self.cooldown_until = None;
        }
    }

    pub(super) fn used_rpm(&self) -> u64 {
        self.window.len() as u64
    }

    pub(super) fn used_tpm(&self) -> u64 {
        self.window.iter().map(|entry| entry.tokens).sum()
    }

    pub(super) fn is_daily_exhausted(&self, now_epoch: u64, limits: GeminiModelLimits) -> bool {
        if self.daily_calls >= limits.rpd {
            return true;
        }
        self.exhausted_until_epoch
            .is_some_and(|until| now_epoch < until)
    }

    /// Checks whether this `(key, model)` slot can accept `est_tokens` right now, or returns the wait duration.
    pub(super) fn check_ready(
        &mut self,
        now: Instant,
        now_epoch: u64,
        est_tokens: u64,
        limits: GeminiModelLimits,
    ) -> Result<(), Option<Duration>> {
        self.refresh_epoch(now_epoch);
        self.prune(now);
        if self.is_daily_exhausted(now_epoch, limits) {
            return Err(None);
        }
        let mut wait: Option<Duration> = None;
        if let Some(until) = self.cooldown_until
            && until > now
        {
            wait = Some(until.duration_since(now));
        }
        let window_len = Duration::from_secs(60);
        if self.used_rpm() >= limits.rpm
            && let Some(oldest) = self.window.first()
        {
            let expires = oldest.at + window_len;
            if expires > now {
                let d = expires.duration_since(now);
                wait = Some(wait.map_or(d, |w| w.max(d)));
            }
        }
        // Always allow a single request when the 60s window is completely empty
        // (even if a large header prompt estimates slightly over 15K tokens).
        let capped_est = est_tokens.min(limits.tpm);
        if !self.window.is_empty() && self.used_tpm() + capped_est > limits.tpm {
            let mut freed = 0u64;
            let needed = (self.used_tpm() + capped_est).saturating_sub(limits.tpm);
            for entry in &self.window {
                freed += entry.tokens;
                if freed >= needed {
                    let expires = entry.at + window_len;
                    if expires > now {
                        let d = expires.duration_since(now);
                        wait = Some(wait.map_or(d, |w| w.max(d)));
                    }
                    break;
                }
            }
        }
        match wait {
            Some(d) => Err(Some(d)),
            None => Ok(()),
        }
    }
}
