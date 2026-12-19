//! SPDX-License-Identifier: Apache-2.0

use aiseeu_application::{AppendSummary, IngestError, RuntimeSink, RuntimeSource};
use aiseeu_domain::{RuntimeEvidence, Scope};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
struct Index {
    events: BTreeMap<String, RuntimeEvidence>,
    attempts: BTreeMap<String, String>,
}

/// Single-project, single-revision volatile store; no persistence or raw payloads.
pub struct MemorySink {
    scope: Scope,
    capacity: usize,
    index: Mutex<Index>,
}

impl MemorySink {
    pub fn new(scope: Scope, capacity: usize) -> Result<Self, IngestError> {
        if scope.validate().is_err() || capacity == 0 || capacity > 100_000 {
            return Err(IngestError::Invalid);
        }
        Ok(Self {
            scope,
            capacity,
            index: Mutex::new(Index::default()),
        })
    }
}

impl RuntimeSink for MemorySink {
    fn append(&self, events: Vec<RuntimeEvidence>) -> Result<AppendSummary, IngestError> {
        let mut index = self.index.lock().map_err(|_| IngestError::Unavailable)?;
        let mut pending = Index::default();
        let mut summary = AppendSummary::default();

        let mut source = index
            .events
            .values()
            .next()
            .map(|event| event.observation.source.clone());
        // Stage the entire batch. A conflict or capacity failure writes nothing.
        for event in events {
            let observation = &event.observation;
            super::validate_runtime(&event, &self.scope)?;
            if source.as_ref().is_some_and(|s| s != &observation.source) {
                return Err(IngestError::Conflict);
            }
            source.get_or_insert_with(|| observation.source.clone());
            let id = &observation.event_id;
            let attempt = &observation.attempt_id;
            if let Some(previous) = index.events.get(id).or_else(|| pending.events.get(id)) {
                if previous != &event {
                    return Err(IngestError::Conflict);
                }
                summary.duplicates += 1;
                continue;
            }
            if index.attempts.contains_key(attempt) || pending.attempts.contains_key(attempt) {
                return Err(IngestError::Conflict);
            }
            if index.events.len() + pending.events.len() >= self.capacity {
                return Err(IngestError::Capacity);
            }
            pending.attempts.insert(attempt.clone(), id.clone());
            pending.events.insert(id.clone(), event);
            summary.inserted += 1;
        }
        index.events.append(&mut pending.events);
        index.attempts.append(&mut pending.attempts);
        Ok(summary)
    }

    fn count(&self) -> Result<usize, IngestError> {
        self.index
            .lock()
            .map(|i| i.events.len())
            .map_err(|_| IngestError::Unavailable)
    }
}

impl RuntimeSource for MemorySink {
    fn load_runtime(&self, scope: &Scope) -> Result<Vec<RuntimeEvidence>, IngestError> {
        if scope != &self.scope {
            return Err(IngestError::Invalid);
        }
        let index = self.index.lock().map_err(|_| IngestError::Unavailable)?;
        Ok(index.events.values().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiseeu_domain::{Observation, Outcome};

    fn scope() -> Scope {
        Scope {
            project: "pilot".into(),
            revision: "rev-1".into(),
        }
    }

    fn event(id: &str) -> RuntimeEvidence {
        RuntimeEvidence {
            observation: Observation {
                scope: scope(),
                source: "otlp-http".into(),
                event_id: id.into(),
                operation_id: "op".into(),
                attempt_id: id.into(),
                retry_of: None,
                started_ms: 1,
                duration_ms: 2,
                outcome: Outcome::Unknown,
                callsite: "generate".into(),
                cost: None,
            },
            provider: Some("google".into()),
            requested_model: None,
            input_tokens: None,
            output_tokens: None,
            pricing_profile: None,
            image_resolution: None,
            output_images: None,
            output_text_tokens: None,
        }
    }

    #[test]
    fn replay_is_idempotent_and_capacity_is_atomic() {
        let sink = MemorySink::new(scope(), 2).unwrap();
        assert_eq!(sink.append(vec![event("e1")]).unwrap().inserted, 1);
        assert_eq!(sink.append(vec![event("e1")]).unwrap().duplicates, 1);
        assert_eq!(
            sink.append(vec![event("e2"), event("e3")]),
            Err(IngestError::Capacity)
        );
        assert_eq!(sink.count(), Ok(1));
        assert_eq!(sink.append(vec![event("e2")]).unwrap().inserted, 1);
    }

    #[test]
    fn conflicting_replay_and_attempt_collision_are_atomic() {
        let sink = MemorySink::new(scope(), 5).unwrap();
        sink.append(vec![event("e1")]).unwrap();
        let mut conflict = event("e1");
        conflict.requested_model = Some("different".into());
        assert_eq!(
            sink.append(vec![event("e2"), conflict]),
            Err(IngestError::Conflict)
        );
        let mut collision = event("e2");
        collision.observation.attempt_id = "e1".into();
        assert_eq!(sink.append(vec![collision]), Err(IngestError::Conflict));
        assert_eq!(sink.count(), Ok(1));
    }
}
