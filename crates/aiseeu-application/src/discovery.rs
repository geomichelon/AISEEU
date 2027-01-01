//! SPDX-License-Identifier: Apache-2.0
//! Pure project-discovery policy. No filesystem, SDKs, network or provider calls.

use crate::code::{Link, resolve};
use aiseeu_domain::CodeScan;
use std::collections::BTreeSet;

pub mod configuration;
pub mod models;

pub const MAX_MANIFESTS: usize = 32;
pub const MAX_GO_FILES: usize = 16;

// Match known dependency identifiers, not provider names in arbitrary text.
// These are hints only, never proof of usage, credentials or a live connector.
const REGISTRY: &[(&str, &str, &[&str])] = &[
    (
        "observability",
        "opentelemetry",
        &[
            "go.opentelemetry.io/otel",
            "opentelemetry-api",
            "opentelemetry-sdk",
            "@opentelemetry/api",
            "@opentelemetry/sdk-node",
        ],
    ),
    (
        "observability",
        "datadog",
        &[
            "ddtrace",
            "dd-trace",
            "gopkg.in/datadog/dd-trace-go.v1",
            "github.com/datadog/dd-trace-go/v2",
            "datadog",
        ],
    ),
    (
        "observability",
        "langfuse",
        &["langfuse", "@langfuse/tracing", "@langfuse/otel"],
    ),
    (
        "framework",
        "langchain",
        &[
            "langchain",
            "langchain-core",
            "@langchain/core",
            "github.com/tmc/langchaingo",
        ],
    ),
    (
        "provider",
        "gemini",
        &[
            "google.golang.org/genai",
            "github.com/google/generative-ai-go",
            "google-genai",
            "google-generativeai",
            "@google/genai",
            "@google/generative-ai",
        ],
    ),
    (
        "provider",
        "openai",
        &[
            "github.com/openai/openai-go",
            "github.com/openai/openai-go/v2",
            "github.com/openai/openai-go/v3",
            "github.com/sashabaranov/go-openai",
            "openai",
        ],
    ),
    (
        "provider",
        "anthropic",
        &[
            "github.com/anthropics/anthropic-sdk-go",
            "anthropic",
            "@anthropic-ai/sdk",
        ],
    ),
    (
        "provider",
        "replicate",
        &["github.com/replicate/replicate-go", "replicate"],
    ),
    ("observability", "langsmith", &["langsmith"]),
    ("framework", "litellm", &["litellm"]),
];

pub fn dependency_hints<'a>(
    identifiers: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<(&'static str, &'static str)> {
    let mut hints = BTreeSet::new();
    for identifier in identifiers {
        let lower = identifier.to_ascii_lowercase().replace('_', "-");
        for &(category, name, aliases) in REGISTRY {
            if aliases.contains(&lower.as_str()) {
                hints.insert((category, name));
            }
        }
    }
    hints
}

/// One unique supported explicit marker in the complete inspected Go scope.
/// Never auto-select when any eligible file was skipped or failed.
pub fn automatic_selection(scan: &CodeScan, complete: bool) -> Option<(String, String)> {
    if !complete || scan.candidates.len() != 1 {
        return None;
    }
    let candidate = &scan.candidates[0];
    if !matches!(
        resolve(scan, &scan.scope, &candidate.callsite),
        Ok(Link::Matched(_))
    ) {
        return None;
    }
    Some((candidate.callsite.clone(), candidate.relative_path.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_known_identifiers() {
        let hints = dependency_hints([
            "google-genai",
            "OPENAI",
            "langchain_core",
            "not-openai",
            "example.com/datadog",
        ]);
        assert!(hints.contains(&("provider", "gemini")));
        assert!(hints.contains(&("provider", "openai")));
        assert!(hints.contains(&("framework", "langchain")));
        assert_eq!(hints.len(), 3);
    }
}
