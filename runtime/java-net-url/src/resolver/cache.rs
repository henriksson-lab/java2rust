//! Process name cache, separate from each URL's retained positive address.
//!
//! Flights are retained objects with reentrant gates, not promises broadcasting
//! one result. In particular, TTL-zero waiters perform another lookup, and a
//! nested lookup can publish before its outer lookup finishes.
use super::{CachePolicy, LookupFailure, NameBackend};
use crate::object::{Address, Monitor};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

enum Entry {
    Flight(Monitor),
    Cached {
        addresses: Option<Vec<Address>>,
        // None is forever. A timed deadline of zero is still a timed entry.
        expiry: Option<i64>,
    },
}

pub struct NameCache<B, C> {
    backend: B,
    policy: C,
    entries: Mutex<HashMap<Vec<u16>, Arc<Entry>>>,
}

impl<B: NameBackend, C: CachePolicy> NameCache<B, C> {
    pub fn new(backend: B, policy: C) -> Self {
        Self {
            backend,
            policy,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn lookup(&self, host: &[u16]) -> Result<Vec<Address>, LookupFailure> {
        // The frontend performs any Java access check before reaching here.
        // Host keys deliberately retain exact UTF16 spelling, including case.
        let now = self.policy.now_nanos();
        let entry = {
            let mut entries = self.entries.lock().unwrap_or_else(|p| p.into_inner());
            entries.retain(|_, entry| match entry.as_ref() {
                Entry::Cached {
                    expiry: Some(expiry),
                    ..
                } => expiry.wrapping_sub(now) >= 0,
                _ => true,
            });
            entries
                .entry(host.to_vec())
                .or_insert_with(|| Arc::new(Entry::Flight(Monitor::new())))
                .clone()
        };
        self.get_entry(host, entry)
    }

    fn get_entry(
        &self,
        host: &[u16],
        mut entry: Arc<Entry>,
    ) -> Result<Vec<Address>, LookupFailure> {
        loop {
            let gate = match entry.as_ref() {
                Entry::Cached { addresses, .. } => {
                    return addresses.clone().ok_or(LookupFailure::UnknownHost);
                }
                Entry::Flight(gate) => gate,
            };
            let guard = gate.enter();
            let current = {
                let mut entries = self.entries.lock().unwrap_or_else(|p| p.into_inner());
                // An old TTL-zero waiter may reinstall its original flight.
                // If another entry won, release this gate before delegating.
                entries
                    .entry(host.to_vec())
                    .or_insert_with(|| entry.clone())
                    .clone()
            };
            if !Arc::ptr_eq(&entry, &current) {
                drop(guard);
                entry = current;
                continue;
            }

            // No Rust table/cache lock crosses backend or policy callbacks.
            // The logical gate remains held and permits same-thread reentry.
            let result = match self.backend.lookup(host) {
                Ok(addresses) if addresses.is_empty() => Err(LookupFailure::UnknownHost),
                result => result,
            };
            let addresses = match &result {
                Ok(addresses) => Some(addresses.clone()),
                Err(LookupFailure::UnknownHost) => None,
                // A capability failure is not a Java negative result. Retain
                // the flight as a retry gate, without caching that failure.
                Err(LookupFailure::Capability(_)) => return result,
            };
            // A configuration failure follows the same retry-flight path as
            // a backend capability failure, with no negative publication.
            let ttl = self
                .policy
                .ttl_seconds(addresses.is_some())
                .map_err(LookupFailure::Capability)?;
            let replacement = if ttl == 0 {
                None
            } else {
                let expiry = if ttl < 0 {
                    None
                } else {
                    Some(
                        self.policy
                            .now_nanos()
                            .wrapping_add(i64::from(ttl).wrapping_mul(1_000_000_000)),
                    )
                };
                Some(Arc::new(Entry::Cached { addresses, expiry }))
            };
            {
                let mut entries = self.entries.lock().unwrap_or_else(|p| p.into_inner());
                // Reentry may already have replaced or removed our flight.
                // Return this lookup's result regardless, but never overwrite
                // the nested lookup's publication or a newer flight.
                if entries
                    .get(host)
                    .is_some_and(|current| Arc::ptr_eq(current, &entry))
                {
                    if let Some(replacement) = replacement {
                        entries.insert(host.to_vec(), replacement);
                    } else {
                        entries.remove(host);
                    }
                }
            }
            return result;
        }
    }
}
