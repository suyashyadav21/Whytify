//! In-memory per-provider health tracking (last success timestamp and last error).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use super::provider::ProviderId;

/// Remote providers shown in the Settings health indicator.
pub const MONITORED_PROVIDERS: [ProviderId; 5] = [
    ProviderId::YouTube,
    ProviderId::SoundCloud,
    ProviderId::Audius,
    ProviderId::Jamendo,
    ProviderId::InternetArchive,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderHealthEntry {
    pub last_success_ms: Option<u64>,
    pub last_error: Option<(u64, String)>,
}

impl ProviderHealthEntry {
    pub fn is_healthy(&self) -> bool {
        self.last_success_ms.is_some() && self.last_error.is_none()
    }
}

#[derive(Clone, Default)]
pub struct ProviderHealth {
    entries: Arc<Mutex<HashMap<ProviderId, ProviderHealthEntry>>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl ProviderHealth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_success(&self, id: ProviderId) {
        self.record_success_at(id, now_ms());
    }

    pub fn record_error(&self, id: ProviderId, msg: impl Into<String>) {
        self.record_error_at(id, now_ms(), msg);
    }

    pub fn record_success_at(&self, id: ProviderId, at_ms: u64) {
        let mut map = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(id).or_default();
        entry.last_success_ms = Some(at_ms);
        entry.last_error = None;
    }

    pub fn record_error_at(&self, id: ProviderId, at_ms: u64, msg: impl Into<String>) {
        let mut map = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(id).or_default();
        entry.last_error = Some((at_ms, msg.into()));
    }

    #[cfg(test)]
    pub fn get(&self, id: ProviderId) -> ProviderHealthEntry {
        let map = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(&id).cloned().unwrap_or_default()
    }

    pub fn snapshot(&self) -> Vec<(ProviderId, ProviderHealthEntry)> {
        let map = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        MONITORED_PROVIDERS
            .iter()
            .map(|&id| (id, map.get(&id).cloned().unwrap_or_default()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_starts_idle_for_all_monitored_providers() {
        let health = ProviderHealth::new();
        let snap = health.snapshot();
        assert_eq!(snap.len(), MONITORED_PROVIDERS.len());
        for (_, entry) in snap {
            assert_eq!(entry.last_success_ms, None);
            assert_eq!(entry.last_error, None);
            assert!(!entry.is_healthy());
        }
    }

    #[test]
    fn health_transitions_between_success_error_and_recovery() {
        let health = ProviderHealth::new();

        health.record_success_at(ProviderId::Audius, 1_000);
        let e1 = health.get(ProviderId::Audius);
        assert!(e1.is_healthy());
        assert_eq!(e1.last_success_ms, Some(1_000));
        assert_eq!(e1.last_error, None);

        health.record_error_at(ProviderId::Audius, 2_000, "timeout");
        let e2 = health.get(ProviderId::Audius);
        assert!(!e2.is_healthy());
        assert_eq!(e2.last_success_ms, Some(1_000));
        assert_eq!(e2.last_error, Some((2_000, "timeout".into())));

        health.record_success_at(ProviderId::Audius, 3_000);
        let e3 = health.get(ProviderId::Audius);
        assert!(e3.is_healthy());
        assert_eq!(e3.last_success_ms, Some(3_000));
        assert_eq!(e3.last_error, None);
    }
}
