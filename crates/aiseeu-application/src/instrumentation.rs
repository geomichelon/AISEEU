//! SPDX-License-Identifier: Apache-2.0
//! Pure review policy for assisted instrumentation; never applies changes.

use aiseeu_domain::{EvidenceError, InvocationHint, Scope, SourceLanguage};
use std::collections::BTreeMap;

pub const MAX_FILES: usize = 16;
pub const MAX_SITES: usize = 256;
pub const REQUIRED_KEYS: &[&str] = &[
    "aiseeu.project_id",
    "aiseeu.revision",
    "aiseeu.operation_id",
    "aiseeu.attempt_id",
    "aiseeu.callsite",
];
pub const OPTIONAL_KEYS: &[&str] = &[
    "aiseeu.retry_of_attempt_id",
    "aiseeu.outcome",
    "gen_ai.provider.name",
    "gen_ai.request.model",
    "gen_ai.usage.input_tokens",
    "gen_ai.usage.output_tokens",
    "aiseeu.pricing_profile",
    "aiseeu.usage.image_resolution",
    "aiseeu.usage.output_images",
    "aiseeu.usage.output_text_tokens",
];

pub trait InstrumentationSource {
    fn invocation_hints(
        &self,
        scope: &Scope,
        file: &str,
    ) -> Result<Vec<InvocationHint>, EvidenceError>;
}

#[derive(Debug, PartialEq, Eq)]
pub struct Advice {
    pub action: &'static str,
    pub suggested_callsite: Option<String>,
    pub required_keys_not_seen: Vec<&'static str>,
    pub retry_pattern_hint: bool,
}

pub fn review(sites: &[InvocationHint]) -> Vec<Advice> {
    let mut marker_counts = BTreeMap::new();
    for site in sites {
        if let Some(id) = &site.callsite {
            *marker_counts.entry(id.as_str()).or_insert(0usize) += 1;
        }
    }
    sites
        .iter()
        .map(|site| {
            if site.language != SourceLanguage::Go {
                // Lexical adapters cannot establish marker placement, span
                // boundaries, attribute coverage or the Go correlation rule.
                return Advice {
                    action: "review_language_instrumentation",
                    suggested_callsite: None,
                    required_keys_not_seen: Vec::new(),
                    retry_pattern_hint: false,
                };
            }
            let ambiguous = site.same_line_calls != 1
                || !site.in_block
                || site
                    .callsite
                    .as_deref()
                    .is_some_and(|id| marker_counts.get(id).copied().unwrap_or(0) > 1);
            let (action, suggested_callsite) = if ambiguous {
                ("manual_review_ambiguous", None)
            } else if site.callsite.is_some() {
                ("review_existing_marker", None)
            } else {
                // The proposal is a starting ID for owner review; preserve it
                // across later revisions once selected, never regenerate it.
                (
                    "review_marker_insertion",
                    Some(format!(
                        "go-{}-{}",
                        site.blob.chars().take(12).collect::<String>(),
                        site.line
                    )),
                )
            };
            Advice {
                action,
                suggested_callsite,
                required_keys_not_seen: REQUIRED_KEYS
                    .iter()
                    .copied()
                    .filter(|key| !site.attribute_keys.iter().any(|seen| seen.as_str() == *key))
                    .collect(),
                retry_pattern_hint: !ambiguous
                    && site.loop_line.is_some()
                    && site.timeout_line.is_some(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> InvocationHint {
        InvocationHint {
            language: SourceLanguage::Go,
            relative_path: "gateway.go".into(),
            blob: "1".repeat(40),
            line: 12,
            method: "GenerateContent".into(),
            callsite: None,
            same_line_calls: 1,
            in_block: true,
            loop_line: Some(8),
            timeout_line: Some(9),
            start_hint: false,
            end_hint: false,
            attributes_hint: false,
            attribute_keys: vec!["aiseeu.callsite".into()],
        }
    }

    #[test]
    fn proposes_review_not_a_patch() {
        let first = site();
        let advice = review(&[first]);
        assert_eq!(advice[0].action, "review_marker_insertion");
        assert_eq!(
            advice[0].suggested_callsite.as_deref(),
            Some("go-111111111111-12")
        );
        assert_eq!(advice[0].required_keys_not_seen.len(), 4);
        assert!(advice[0].retry_pattern_hint);
    }

    #[test]
    fn lexical_candidates_do_not_claim_go_correlation() {
        let mut first = site();
        first.language = SourceLanguage::Python;
        let result = review(&[first]);
        assert_eq!(result[0].action, "review_language_instrumentation");
        assert!(result[0].suggested_callsite.is_none());
        assert!(result[0].required_keys_not_seen.is_empty());
        assert!(!result[0].retry_pattern_hint);
    }

    #[test]
    fn ambiguous_and_duplicate_markers_are_manual() {
        let mut first = site();
        first.same_line_calls = 2;
        assert_eq!(
            review(&[first.clone()])[0].action,
            "manual_review_ambiguous"
        );
        first.same_line_calls = 1;
        first.callsite = Some("existing".into());
        assert_eq!(review(&[first.clone()])[0].action, "review_existing_marker");
        let advice = review(&[first.clone(), first]);
        assert!(
            advice
                .iter()
                .all(|item| item.action == "manual_review_ambiguous")
        );
        assert!(advice.iter().all(|item| item.suggested_callsite.is_none()));
    }
}
