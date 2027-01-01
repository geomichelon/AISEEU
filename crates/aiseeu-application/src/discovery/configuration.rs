//! SPDX-License-Identifier: Apache-2.0
//! Closed vocabulary shared by committed discovery and private snapshot readers.
pub const MAX_ENTRIES: usize = 32;
pub const MAX_REFERENCES: usize = 128;
pub const MAX_MAPPINGS: usize = 16;

pub fn file_kind(path: &str) -> Option<&'static str> {
    match path.strip_prefix("config/").unwrap_or(path) {
        "litellm.yaml" | "litellm.yml" | "litellm.json" => Some("gateway_candidate"),
        "aiseeu-models.yaml" | "aiseeu-models.yml" | "aiseeu-models.json" => {
            Some("committed_configuration")
        }
        _ => None,
    }
}

pub fn provider(s: &str) -> bool {
    matches!(
        s,
        "openai" | "google" | "anthropic" | "replicate" | "mistral" | "cohere" | "deepseek"
    )
}
pub fn modality(s: &str) -> bool {
    matches!(s, "image" | "text" | "video" | "embedding" | "audio")
}
pub fn public_alias(s: &str) -> bool {
    modality(s)
        || matches!(
            s,
            "chat" | "vision" | "default" | "primary" | "secondary" | "assistant" | "embeddings"
        )
}
