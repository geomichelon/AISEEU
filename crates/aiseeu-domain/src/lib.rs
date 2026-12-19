//! SPDX-License-Identifier: Apache-2.0
//! Dependency-free, normalized evidence contracts. No I/O or provider SDKs.

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    pub project: String,
    pub revision: String,
}

/// USD millionths; integer arithmetic only. Unknown is represented by None.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstimatedCost {
    pub usd_micros: u64,
    pub catalog_version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Success,
    Timeout,
    Error,
    Unknown,
}

/// Normalized source event; not a raw OTLP span or a prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub scope: Scope,
    pub source: String,
    pub event_id: String,
    pub operation_id: String,
    pub attempt_id: String,
    pub retry_of: Option<String>,
    pub started_ms: u64,
    pub duration_ms: u64,
    pub outcome: Outcome,
    pub callsite: String,
    pub cost: Option<EstimatedCost>,
}

/// Optional allowlisted runtime metadata. No arbitrary span attributes or text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeEvidence {
    pub observation: Observation,
    pub provider: Option<String>,
    pub requested_model: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub pricing_profile: Option<String>,
    pub image_resolution: Option<String>,
    pub output_images: Option<u64>,
    pub output_text_tokens: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeEvidence {
    pub scope: Scope,
    pub evidence_id: String,
    pub callsite: String,
    pub relative_path: String,
    pub line: u32,
    pub policy_path: String,
    pub policy_line: u32,
}

/// One explicit Go marker and its bounded syntax candidates. Missing fields are
/// not proof that a policy is absent. A selector match is not type resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoCandidate {
    pub callsite: String,
    pub relative_path: String,
    pub blob: String,
    pub marker_line: u32,
    pub method: Option<String>,
    pub invocation_line: Option<u32>,
    pub loop_line: Option<u32>,
    pub timeout_line: Option<u32>,
}

/// Supported source languages for the instrumentation preview. Only Go has
/// a structural parser and runtime correlation in this development increment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceLanguage {
    Go,
    Python,
    TypeScript,
    JavaScript,
    Java,
    Swift,
    CSharp,
}

impl SourceLanguage {
    pub fn from_path(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "go" => Some(Self::Go),
            "py" => Some(Self::Python),
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "js" | "mjs" | "cjs" => Some(Self::JavaScript),
            "java" => Some(Self::Java),
            "swift" => Some(Self::Swift),
            "cs" => Some(Self::CSharp),
            _ => None,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "go" => Some(Self::Go),
            "python" => Some(Self::Python),
            "typescript" => Some(Self::TypeScript),
            "javascript" => Some(Self::JavaScript),
            "java" => Some(Self::Java),
            "swift" => Some(Self::Swift),
            "csharp" => Some(Self::CSharp),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Python => "python",
            Self::TypeScript => "typescript",
            Self::JavaScript => "javascript",
            Self::Java => "java",
            Self::Swift => "swift",
            Self::CSharp => "csharp",
        }
    }
}

/// Syntax-only advice for one possible provider invocation. No source
/// snippets, receiver names, literal values, runtime claims or inferred identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvocationHint {
    pub language: SourceLanguage,
    pub relative_path: String,
    pub blob: String,
    pub line: u32,
    pub method: String,
    pub callsite: Option<String>,
    pub same_line_calls: usize,
    pub in_block: bool,
    pub loop_line: Option<u32>,
    pub timeout_line: Option<u32>,
    pub start_hint: bool,
    pub end_hint: bool,
    pub attributes_hint: bool,
    pub attribute_keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeScan {
    pub scope: Scope,
    pub files: Vec<String>,
    pub candidates: Vec<GoCandidate>,
    pub unmarked_invocations: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSet {
    pub observations: Vec<Observation>,
    pub code: CodeEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub scope: Scope,
    pub code: CodeEvidence,
    pub attempts: u64,
    pub confirmed_retries: u64,
    pub timeout_retries: u64,
    pub unresolved_retry_links: u64,
    pub known_cost_attempts: u64,
    pub known_cost_usd_micros: Option<u64>,
    pub retry_cost_usd_micros: Option<u64>,
    pub evidence_ids: Vec<String>,
    pub catalog_versions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvidenceError {
    Invalid(&'static str),
    ScopeMismatch,
    DuplicateConflict,
    Overflow,
}

impl std::fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(field) => write!(f, "invalid evidence field: {field}"),
            Self::ScopeMismatch => f.write_str("evidence scope mismatch"),
            Self::DuplicateConflict => f.write_str("conflicting event or attempt identity"),
            Self::Overflow => f.write_str("numeric aggregate overflow"),
        }
    }
}

impl std::error::Error for EvidenceError {}

/// Deliberately narrow identifier grammar for this synthetic foundation.
pub fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub fn valid_relative_path(value: &str) -> bool {
    value.len() <= 256
        && value
            .split('/')
            .all(|part| valid_identifier(part) && part != "." && part != "..")
}

impl Scope {
    pub fn validate(&self) -> Result<(), EvidenceError> {
        if !valid_identifier(&self.project) || !valid_identifier(&self.revision) {
            return Err(EvidenceError::Invalid("scope"));
        }
        Ok(())
    }
}

impl Observation {
    pub fn validate(&self) -> Result<(), EvidenceError> {
        self.scope.validate()?;
        for (field, value) in [
            ("source", &self.source),
            ("event_id", &self.event_id),
            ("operation_id", &self.operation_id),
            ("attempt_id", &self.attempt_id),
            ("callsite", &self.callsite),
        ] {
            if !valid_identifier(value) {
                return Err(EvidenceError::Invalid(field));
            }
        }
        if self
            .retry_of
            .as_ref()
            .is_some_and(|parent| !valid_identifier(parent) || parent == &self.attempt_id)
        {
            return Err(EvidenceError::Invalid("retry_of"));
        }
        if self
            .cost
            .as_ref()
            .is_some_and(|cost| !valid_identifier(&cost.catalog_version))
        {
            return Err(EvidenceError::Invalid("catalog_version"));
        }
        self.started_ms
            .checked_add(self.duration_ms)
            .ok_or(EvidenceError::Overflow)?;
        Ok(())
    }
}

impl CodeEvidence {
    pub fn validate(&self) -> Result<(), EvidenceError> {
        self.scope.validate()?;
        if !valid_identifier(&self.evidence_id) || !valid_identifier(&self.callsite) {
            return Err(EvidenceError::Invalid("code identity"));
        }
        if !valid_relative_path(&self.relative_path)
            || !valid_relative_path(&self.policy_path)
            || self.line == 0
            || self.policy_line == 0
        {
            return Err(EvidenceError::Invalid("code location"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_rejects_content_and_oversized_values() {
        for invalid in ["", "unsafe\nvalue", "../scope", "a b", "a/b"] {
            assert!(!valid_identifier(invalid));
        }
        assert!(!valid_identifier(&"a".repeat(129)));
        assert!(valid_identifier("revision-001"));
    }

    #[test]
    fn relative_path_is_scoped() {
        for invalid in ["", "/etc/passwd", "a/../b", "a//b", "C:/file", "a\\b"] {
            assert!(!valid_relative_path(invalid));
        }
        assert!(valid_relative_path("internal/generation/gateway.go"));
    }

    #[test]
    fn unknown_cost_differs_from_known_zero() {
        let unknown: Option<EstimatedCost> = None;
        let zero = Some(EstimatedCost {
            usd_micros: 0,
            catalog_version: "v1".into(),
        });
        assert_ne!(unknown, zero);
    }
}
